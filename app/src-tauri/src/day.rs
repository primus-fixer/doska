//! Страница дня: команды экранов. Чтение и правки — в ядре (`doska_core::book`, `doska_core::edit`), здесь — часы,
//! «Вернуть» и блокировка: пока «Доска» закрыта PIN-кодом, каждая команда отвечает `locked`.

use crate::ring::clock;
use crate::{AppState, Res};
use doska_core::book::{Book, DaySum, Deleted, Line, Page, Reading};
use doska_core::clock::{add_days, Hm};
use doska_core::edit::{Change, Desk, NewLine, Patch, Spot, SubEdit, Written, Wrote};
use doska_core::parse::Read;
use doska_core::records::State as Mark;
use doska_core::remind::{self, Why};
use doska_core::repeat::Rule;
use doska_core::Date;
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;

/// Который сейчас день и час — экран спрашивает при запуске, раз в полминуты и когда к нему вернулись.
#[derive(Serialize)]
pub struct Now {
    day: Date,
    time: Hm,
    /// Пояс этого устройства: «Europe/Moscow».
    zone: Option<String>,
    /// С какого часа начинается новый день.
    start: u8,
    /// Через сколько секунд он наступит.
    next: i64,
    /// Сколько недоделанного на прошлых страницах…
    left: usize,
    /// …и всё ли оно вчерашнее: «Вчера осталось 3» или «С прошлых дней осталось 5».
    yesterday: bool,
    /// За сколько минут напоминать о деле со временем, если у него нет своего.
    before: Vec<u32>,
    /// С какого часа и по какой идёт шкала «По часам».
    hours: [u8; 2],
}

/// Действие сделано; `undo` — его номер для «Вернуть» (`null` — ничего не поменялось).
#[derive(Serialize)]
pub struct Done {
    undo: Option<u64>,
    /// Новый номер строки: у повтора он свой на каждый день.
    line: Option<String>,
    #[serde(flatten)]
    wrote: Wrote,
}

/// Читает записи.
pub(crate) fn read<T>(state: &AppState, f: impl FnOnce(Book) -> Res<T>) -> Res<T> {
    let st = state.store()?;
    let clock = clock(state, &st);
    f(Book::new(&st, &clock))
}

/// Меняет записи и запоминает, как вернуть. `session` — строка или карточка, в которой сейчас пишут: все правки с одним
/// `session` подряд возвращаются разом.
pub(crate) fn act(state: &AppState, session: Option<&str>, f: impl FnOnce(&mut Desk) -> Res<Change>) -> Res<Done> {
    act_with(state, session, |d| Ok((f(d)?, Wrote::default())))
}

pub(crate) fn act_with(state: &AppState, session: Option<&str>, f: impl FnOnce(&mut Desk) -> Res<(Change, Wrote)>) -> Res<Done> {
    let mut st = state.store()?;
    let clock = clock(state, &st);
    let (change, wrote) = f(&mut Desk::new(&mut st, &clock))?;
    let line = change.line.clone();
    let undo = lock(&state.history).push(change, session);
    if undo.is_some() {
        state.bell.ring(Why::Edit);
    }
    Ok(Done { undo, line, wrote })
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `zone` — часовой пояс, который видит экран.
#[tauri::command]
pub fn now(state: State<'_, AppState>, zone: Option<String>) -> Res<Now> {
    if zone.is_some() {
        let mut was = lock(&state.zone);
        if *was != zone {
            *was = zone;
            drop(was);
            state.bell.ring(Why::Clock);
        }
    }
    read(&state, |b| {
        let (c, left) = (b.clock, b.leftovers()?);
        let before = add_days(c.today(), -1);
        let yesterday = left.iter().all(|l| l.day == Some(before));
        Ok(Now { day: c.today(), time: c.time(), zone: c.zone_name().map(str::to_string), start: c.start, next: c.till_next_day(), left: left.len(), yesterday, before: remind::common(b.store()), hours: Book::hours(b.store()) })
    })
}

/// Страницы по дням; `null` — «Когда-нибудь».
#[tauri::command]
pub fn pages(state: State<'_, AppState>, days: Vec<Option<Date>>) -> Res<Vec<Page>> {
    read(&state, |b| b.pages(&days[..days.len().min(62)]))
}

/// Что стоит по дням — для календаря.
#[tauri::command]
pub fn days(state: State<'_, AppState>, from: Date, to: Date) -> Res<Vec<DaySum>> {
    read(&state, |b| b.days(from, to))
}

#[tauri::command]
pub fn leftovers(state: State<'_, AppState>) -> Res<Vec<Line>> {
    read(&state, |b| b.leftovers())
}

#[tauri::command]
pub fn line(state: State<'_, AppState>, id: String) -> Res<Option<Line>> {
    read(&state, |b| b.line(&id))
}

#[tauri::command]
pub fn line_add(state: State<'_, AppState>, line: NewLine, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.add(line))
}

/// `next` — у этого дня повтора и у всех следующих.
#[tauri::command]
pub fn line_change(state: State<'_, AppState>, id: String, patch: Patch, next: bool, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.change(&id, &patch, next))
}

/// Что понятно из строки, которую пишут на странице `day`: дата, время, повтор, цвет.
#[tauri::command]
pub fn line_read(state: State<'_, AppState>, id: String, text: String, day: Option<Date>, how: Reading) -> Res<Read> {
    read(&state, |b| b.read(&text, &id, day, &how, lock(&state.colours).of(&b)?))
}

/// Строку дописали: понятое становится полями дела.
#[tauri::command]
pub fn line_write(state: State<'_, AppState>, line: Written, session: Option<String>) -> Res<Done> {
    act_with(&state, session.as_deref(), |d| d.write(line, &mut lock(&state.colours)))
}

/// Повтор: появился, поменялся с этого дня или (`null`) больше не нужен.
#[tauri::command]
pub fn line_repeat(state: State<'_, AppState>, id: String, rule: Option<Rule>, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.repeat(&id, rule))
}

#[tauri::command]
pub fn line_mark(state: State<'_, AppState>, id: String, mark: Option<Mark>, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.mark(&id, mark))
}

/// Подпункт `n`: новый текст, отметка или удаление.
#[tauri::command]
pub fn line_sub(state: State<'_, AppState>, id: String, n: String, edit: SubEdit, next: bool, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.sub(&id, &n, &edit, next))
}

#[tauri::command]
pub fn line_star(state: State<'_, AppState>, id: String, on: bool, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.star(&id, on))
}

/// Перенести строки на день (`null` — «Когда-нибудь») или переставить на странице.
#[tauri::command]
pub fn line_send(state: State<'_, AppState>, ids: Vec<String>, day: Option<Date>, spot: Option<Spot>, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.send(&ids, day, &spot.unwrap_or_default()))
}

/// Перенести на другой день и этот повтор, и все следующие.
#[tauri::command]
pub fn line_send_next(state: State<'_, AppState>, id: String, day: Date, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.send_next(&id, day))
}

/// `next` — этот день повтора и все следующие.
#[tauri::command]
pub fn line_remove(state: State<'_, AppState>, id: String, next: bool) -> Res<Done> {
    act(&state, None, |d| d.remove(&id, next))
}

#[tauri::command]
pub fn line_restore(state: State<'_, AppState>, id: String) -> Res<Done> {
    act(&state, None, |d| d.restore(&id))
}

/// Убрать след «→ 26 декабря» со страницы `day`.
#[tauri::command]
pub fn line_untrace(state: State<'_, AppState>, id: String, day: Date) -> Res<Done> {
    act(&state, None, |d| d.untrace(&id, day))
}

/// Недоделанное с прошлых страниц оставить там.
#[tauri::command]
pub fn settle(state: State<'_, AppState>) -> Res<Done> {
    act(&state, None, |d| d.settle())
}

/// «Вернуть»: действие по номеру или последнее. `false` — возвращать нечего.
#[tauri::command]
pub fn undo(state: State<'_, AppState>, number: Option<u64>) -> Res<bool> {
    let mut st = state.store()?;
    let Some(change) = lock(&state.history).take(number) else { return Ok(false) };
    let clock = clock(&state, &st);
    Desk::new(&mut st, &clock).undo(&change)?;
    // Записал Claude — пусть и в журнале будет видно, что вернули.
    let _ = doska_core::journal::returned(st.conn(), &change);
    state.bell.ring(Why::Edit);
    Ok(true)
}

/// Удалённое за 30 дней.
#[tauri::command]
pub fn deleted(state: State<'_, AppState>) -> Res<Vec<Deleted>> {
    read(&state, |b| b.deleted())
}

/// С какого часа начинается новый день: 0–5.
#[tauri::command]
pub fn day_start(state: State<'_, AppState>, hour: u8) -> Res<Done> {
    act(&state, None, |d| d.set_day_start(hour))
}

/// С какого часа и по какой идёт шкала «По часам».
#[tauri::command]
pub fn day_hours(state: State<'_, AppState>, from: u8, to: u8) -> Res<Done> {
    act(&state, None, |d| d.set_hours(from, to))
}
