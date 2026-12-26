//! Напоминания: когда напомнить, что сказать и что делают кнопки. Одни и те же — на телефоне, где их показывает приёмник без
//! окна, и на компьютере, где «Доска» работает в трее.
//!
//! О строке со временем напоминают в срок или заранее, о деле без времени — в [`MORNING`]. Своего выбора у строки нет —
//! действует общая настройка ([`BEFORE`]). Сделанное, вычеркнутое и ушедшее на другой день молчит. О привычке напоминают в её
//! время, если к этому часу она ещё не отмечена.
//!
//! Расписания среди записей нет: оно каждый раз считается заново, поэтому правка с другого устройства, повтор, изменённый у
//! всей серии, и переезд в другой пояс учитываются сами. На устройстве остаётся только список того, что впереди ([`PLAN`]):
//! напоминают о том, что в нём было. Поэтому дело, которое записали задним числом, не звонит, а пропущенное, пока телефон
//! был выключен, — не теряется.

use crate::book::{Book, Line};
use crate::clock::{add_days, days_between, Clock, Hm};
use crate::edit::{leads, Change, Desk, Spot};
use crate::habits::{Amount, View};
use crate::records::*;
use crate::stats::term_of;
use crate::words::{self, clock as hours, plural};
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::store::Store;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Общая настройка: за сколько минут напоминать о строке со временем.
pub const BEFORE: &str = "remind.before";
/// Дело без времени: «в срок» для него — девять утра этого дня.
pub const MORNING: Hm = Hm::new(9 * 60);

// Местные значения: у каждого устройства свои.
const PREFS: &str = "remind.prefs";
const PLAN: &str = "remind.plan";
const LATER: &str = "remind.later";
const SHOWN: &str = "remind.shown";
const LAST: &str = "remind.last";
const TEST: &str = "remind.test";
const COVERED: &str = "remind.hidden";

/// Сколько ближайших напоминаний держать в списке и на сколько дней вперёд их искать.
const KEEP: usize = 64;
const AHEAD: [i32; 2] = [3, 40];
/// Опоздало на столько секунд — значит, пропущено: телефон был выключен, компьютер спал.
const LATE: i64 = 5 * 60;
/// Утренняя сводка днём и вечерний итог ночью уже не нужны.
const STALE_SUMMARY: i64 = 3 * 3600;

/// Настройки напоминаний на этом устройстве.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub on: bool,
    /// Утром — что на сегодня, вечером — что осталось: во сколько; `None` — не нужно.
    pub morning: Option<Hm>,
    pub evening: Option<Hm>,
    /// Показывать текст дел в уведомлениях и виджетах, даже если стоит PIN-код.
    pub open: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { on: true, morning: None, evening: None, open: false }
    }
}

impl Prefs {
    pub fn of(st: &Store) -> Prefs {
        local(st, PREFS).unwrap_or_default()
    }

    pub fn keep(&self, st: &Store) -> Res<()> {
        set_local(st, PREFS, self)
    }
}

/// Почему спросили.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// Подошло время.
    Time,
    /// Поменялись записи: время, которое поставили в прошлом, не звонит.
    Edit,
    /// Часы или пояс стали другими, телефон включили.
    Clock,
    /// «Доску» открыли: пропущенное видно на странице.
    Open,
}

/// Кнопка уведомления; `act` — имя действия ([`Act`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub act: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    /// По метке уведомление заменяют и убирают: номер строки, `habit:` и номер привычки, `morning`, `evening`, `missed`,
    /// `said`, `test`.
    pub tag: String,
    pub title: String,
    pub text: String,
    /// На заблокированном экране, если телефон скрывает содержание.
    pub cover: String,
    /// На какое время пришлось, секунды Unix.
    pub at: i64,
    /// Страница, которую открыть по нажатию.
    pub day: Date,
    pub buttons: Vec<Button>,
    /// Без звука: ответ на кнопку или уведомление, которое вернули.
    pub quiet: bool,
}

/// Что показать, что убрать и когда спросить снова.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tick {
    pub show: Vec<Notice>,
    /// Метки уведомлений, которые больше не нужны: дело сделали, перенесли или наступил новый день.
    pub drop: Vec<String>,
    /// Ближайшие напоминания, секунды Unix.
    pub wake: Vec<i64>,
}

/// Показанное уведомление и каким тогда было дело.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Shown {
    notice: Notice,
    /// Страница, которая была сегодняшней.
    on: Date,
    line: Option<(Option<Date>, Option<Hm>)>,
}

/// Кнопка уведомления или знак в виджете.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Act {
    Done { id: String },
    /// Привычка с количеством: ещё один шаг — «+1».
    More { id: String },
    /// Клетка привычки в виджете: отметить, снять отметку или прибавить шаг.
    Habit { id: String },
    /// Знак в виджете: отметить или снять отметку.
    Toggle { id: String },
    /// Напомнить через час.
    Hour { id: String },
    /// Напомнить ещё раз, когда событие начнётся.
    Start { id: String },
    Tomorrow { id: String },
    /// Недоделанное с прошлых страниц — на сегодня.
    TodayAll,
    /// Недоделанное за сегодня — на завтра.
    TomorrowAll,
    Undo,
}

/// Последняя кнопка: что вернёт «Вернуть».
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Last {
    change: Change,
    /// Напоминание, которое отложили.
    later: Option<String>,
    notice: Option<Notice>,
}

/// О чём напомнить: ключ в списке, время и что показать.
struct Due {
    key: String,
    at: i64,
    what: What,
}

enum What {
    Line(Box<Line>),
    Habit(Box<View>),
    Morning,
    Evening,
    Test,
}

fn local<T: DeserializeOwned>(st: &Store, key: &str) -> Option<T> {
    st.meta(key).ok().flatten().and_then(|v| serde_json::from_str(&v).ok())
}

fn set_local<T: Serialize>(st: &Store, key: &str, value: &T) -> Res<()> {
    let new = serde_json::to_string(value).map_err(text)?;
    // Одно и то же второй раз не пишется: спрашивают часто.
    if st.meta(key).map_err(text)?.as_deref() == Some(new.as_str()) {
        return Ok(());
    }
    st.set_meta(key, &new).map_err(text)
}

/// За сколько минут напоминать о строке со временем, если у неё нет своего.
pub fn common(st: &Store) -> Vec<u32> {
    st.get::<Vec<u32>>(SETTING, BEFORE).ok().flatten().map_or_else(|| vec![0], |b| leads(&b))
}

/// Меняет общую настройку — у всех устройств; пусто — о делах со временем не напоминать.
pub fn set_common(st: &mut Store, before: &[u32]) -> Res<()> {
    st.put(SETTING, BEFORE, &leads(before)).map_err(text)
}

/// Метка уведомления о привычке.
const HABIT_TAG: &str = "habit:";

/// Привычка, которая в этот день ещё ждёт.
fn waiting(book: &Book, id: &str, day: Date) -> Res<Option<View>> {
    Ok(book.habits_of(day)?.into_iter().find(|h| h.id == id && h.waits(day)))
}

/// Напоминания впереди и те, чьё время подошло сегодня.
fn all(book: &Book, prefs: &Prefs) -> Res<Vec<Due>> {
    let (c, st) = (book.clock, book.store());
    let (today, now) = (c.today(), c.now.as_second());
    let mut out: Vec<Due> = Vec::new();
    if let Some(at) = local::<i64>(st, TEST) {
        out.push(Due { key: "test".into(), at, what: What::Test });
    }
    if !prefs.on {
        return Ok(out);
    }
    let before = common(st);
    for days in AHEAD {
        out.retain(|d| !matches!(d.what, What::Line(_)));
        let end = c.unix(add_days(today, days), Hm::new(0));
        // Напоминание «за неделю» — о деле, до которого ещё неделя.
        for l in book.timed(today, add_days(today, days + 7))? {
            let Some(day) = l.day else { continue };
            let start = c.unix(day, l.time.unwrap_or(MORNING));
            for m in l.remind.as_deref().unwrap_or(if l.time.is_some() { &before } else { &[] }) {
                let at = start - *m as i64 * 60;
                if at < end {
                    out.push(Due { key: format!("{}#{m}", l.id), at, what: What::Line(Box::new(l.clone())) });
                }
            }
        }
        if out.iter().filter(|d| d.at > now).count() >= 8 {
            break;
        }
    }
    // Отложенные кнопкой.
    for (id, at) in local::<BTreeMap<String, i64>>(st, LATER).unwrap_or_default() {
        if let Some(habit) = id.strip_prefix(HABIT_TAG) {
            out.extend(waiting(book, habit, today)?.map(|h| Due { key: format!("{id}#later"), at, what: What::Habit(Box::new(h)) }));
        } else if let Some(l) = book.line(&id)?.filter(waits) {
            out.push(Due { key: format!("{id}#later"), at, what: What::Line(Box::new(l)) });
        }
    }
    if book.habits_ring()? {
        for day in [today, add_days(today, 1)] {
            for h in book.habits_of(day)?.into_iter().filter(|h| h.waits(day)) {
                if let Some(t) = h.remind {
                    out.push(Due { key: format!("{HABIT_TAG}{}#{day}", h.id), at: c.unix(day, t), what: What::Habit(Box::new(h)) });
                }
            }
        }
    }
    for day in [today, add_days(today, 1)] {
        out.extend(prefs.morning.map(|t| Due { key: format!("morning@{day}"), at: c.unix(day, t), what: What::Morning }));
        out.extend(prefs.evening.map(|t| Due { key: format!("evening@{day}"), at: c.unix(day, t), what: What::Evening }));
    }
    Ok(out)
}

/// О строке ещё можно напомнить.
fn waits(l: &Line) -> bool {
    l.kind != Kind::Note && l.state.is_none()
}

/// Который час и что пора показать. `hidden` — текст дел скрыт PIN-кодом.
pub fn tick(st: &Store, clock: &Clock, why: Why, hidden: bool) -> Res<Tick> {
    let book = Book::new(st, clock);
    let prefs = Prefs::of(st);
    let (now, today) = (clock.now.as_second(), clock.today());
    let was: BTreeMap<String, i64> = local(st, PLAN).unwrap_or_default();
    let (mut next, mut lines, mut missed, mut show) = (Vec::new(), Vec::<(i64, Line)>::new(), Vec::<(i64, Line)>::new(), Vec::new());
    for d in all(&book, &prefs)? {
        if d.at > now {
            next.push((d.at, d.key));
            continue;
        }
        let late = now - d.at;
        // Время подошло — или наступило само: в новом поясе уже позже.
        let planned = was.get(&d.key).is_some_and(|at| *at <= now || why == Why::Clock);
        match d.what {
            What::Test => {
                st.delete_meta(TEST).map_err(text)?;
                show.push(tested(now, today));
            }
            _ if !planned || why == Why::Open && late > LATE => {}
            What::Line(l) if late > LATE => missed.push((d.at, *l)),
            What::Line(l) => lines.push((d.at, *l)),
            // Привычка — на каждый день: вчерашнюю и давно пропущенную не догоняют.
            What::Habit(h) if late < STALE_SUMMARY => show.push(habit(clock, &h, d.at, hidden)),
            What::Morning if late < STALE_SUMMARY => show.extend(morning(&book, hidden, d.at)?),
            What::Evening if late < STALE_SUMMARY => show.extend(evening(&book, hidden, d.at)?),
            _ => {}
        }
    }
    // Об одном деле — одно уведомление: последнее.
    for list in [&mut lines, &mut missed] {
        list.sort_by_key(|(at, _)| -*at);
        let mut seen = std::collections::HashSet::new();
        list.retain(|(_, l)| seen.insert(l.id.clone()));
        list.reverse();
    }
    missed.retain(|(_, l)| !lines.iter().any(|(_, x)| x.id == l.id));
    if missed.len() == 1 {
        lines.insert(0, missed.remove(0));
    }
    let mut shown: BTreeMap<String, Shown> = local(st, SHOWN).unwrap_or_default();
    show.extend(lines.iter().map(|(at, l)| line(clock, l, *at, hidden)));
    if !missed.is_empty() {
        show.push(skipped(clock, &missed, hidden));
    }

    let mut drop = Vec::new();
    shown.retain(|tag, s| {
        let same = |l: Option<Line>| l.is_some_and(|l| waits(&l) && s.line == Some((l.day, l.time)));
        let keep = s.on == today
            && match tag.strip_prefix(HABIT_TAG) {
                Some(id) => waiting(&book, id, today).is_ok_and(|h| h.is_some()),
                None => s.line.is_none() || book.line(tag).is_ok_and(same),
            };
        if !keep {
            drop.push(tag.clone());
        }
        keep
    });
    // PIN-код поставили или сняли: показанное переписывается без звука — текст пропадает или возвращается сразу.
    if local::<bool>(st, COVERED).is_some_and(|was| was != hidden) {
        st.delete_meta(LAST).map_err(text)?;
        for (tag, s) in &mut shown {
            let again = match tag.as_str() {
                "morning" => morning(&book, hidden, s.notice.at)?,
                "evening" => evening(&book, hidden, s.notice.at)?,
                id => match id.strip_prefix(HABIT_TAG) {
                    Some(id) => waiting(&book, id, today)?.map(|h| habit(clock, &h, s.notice.at, hidden)),
                    None => book.line(id)?.map(|l| line(clock, &l, s.notice.at, hidden)),
                },
            };
            match again {
                Some(n) => s.notice = Notice { quiet: true, ..n },
                None => drop.push(tag.clone()),
            }
            if !show.iter().any(|n| n.tag == *tag) && !drop.contains(tag) {
                show.push(s.notice.clone());
            }
        }
        shown.retain(|tag, _| !drop.contains(tag));
    }
    set_local(st, COVERED, &hidden)?;
    for n in &show {
        let line = lines.iter().find(|(_, l)| l.id == n.tag).map(|(_, l)| (l.day, l.time)).or_else(|| shown.get(&n.tag).and_then(|s| s.line));
        shown.insert(n.tag.clone(), Shown { notice: n.clone(), on: today, line });
        drop.retain(|t| *t != n.tag);
    }

    next.sort();
    next.truncate(KEEP);
    set_local(st, PLAN, &next.iter().map(|(at, key)| (key, at)).collect::<BTreeMap<_, _>>())?;
    set_local(st, SHOWN, &shown)?;
    let mut later: BTreeMap<String, i64> = local(st, LATER).unwrap_or_default();
    if !later.is_empty() {
        later.retain(|id, _| next.iter().any(|(_, k)| k.strip_suffix("#later") == Some(id)));
        set_local(st, LATER, &later)?;
    }
    let mut wake: Vec<i64> = next.into_iter().map(|(at, _)| at).collect();
    wake.dedup();
    Ok(Tick { show, drop, wake })
}

/// Проверить, что напоминания доходят: пробное — через `secs` секунд.
pub fn test(st: &Store, clock: &Clock, secs: i64) -> Res<()> {
    set_local(st, TEST, &(clock.now.as_second() + secs))
}

fn tested(at: i64, day: Date) -> Notice {
    let title = "Напоминания работают".to_string();
    Notice { tag: "test".into(), cover: title.clone(), title, text: "Так «Доска» напомнит о деле, даже если она закрыта.".into(), at, day, buttons: Vec::new(), quiet: false }
}

fn button(act: &str, label: impl Into<String>) -> Button {
    Button { act: act.into(), label: label.into() }
}

/// «Сегодня в 16:00», «Завтра», «28 декабря в 10:00».
fn when(l: &Line, today: Date) -> String {
    let day = match l.day {
        Some(d) if days_between(today, d) == 0 => "Сегодня".to_string(),
        Some(d) if days_between(today, d) == 1 => "Завтра".to_string(),
        Some(d) => words::day_month(d, today),
        None => String::new(),
    };
    match l.time {
        Some(t) => format!("{day} в {}", hours(t)),
        None => day,
    }
}

const HIDDEN: &str = "Текст скрыт PIN-кодом";

/// Напоминание о строке.
fn line(clock: &Clock, l: &Line, at: i64, hidden: bool) -> Notice {
    let (now, today) = (clock.now.as_second(), clock.today());
    let cover = match l.time {
        Some(t) => format!("Напоминание на {}", hours(t)),
        None => "Напоминание".into(),
    };
    let start = l.day.map(|d| clock.unix(d, l.time.unwrap_or(MORNING))).unwrap_or(at);
    let when = match l.time {
        Some(t) if now - start > LATE && l.day == Some(today) => format!("Было в {}", hours(t)),
        _ => when(l, today),
    };
    let note = l.note.trim();
    let text = if note.is_empty() { when } else { format!("{when}. {note}") };
    let mut buttons = Vec::new();
    if l.kind == Kind::Task {
        buttons.push(button("done", "Сделано"));
        buttons.push(button("hour", "Через час"));
        if l.day.is_some_and(|d| d <= today) {
            buttons.push(button("tomorrow", "Завтра"));
        }
    } else if let Some(t) = l.time.filter(|_| start - now > 60) {
        buttons.push(button("start", format!("Ещё раз в {}", hours(t))));
    }
    let (title, text) = if hidden { (cover.clone(), HIDDEN.into()) } else { (l.text.clone(), text) };
    Notice { tag: l.id.clone(), title, text, cover, at, day: l.day.unwrap_or(today), buttons, quiet: false }
}

/// Напоминание о привычке: сколько уже сделано и какую серию жалко прервать.
fn habit(clock: &Clock, h: &View, at: i64, hidden: bool) -> Notice {
    let today = clock.today();
    let cover = h.remind.map_or("Напоминание".into(), |t| format!("Напоминание на {}", hours(t)));
    let mut said: Vec<String> = Vec::new();
    match (&h.often, h.amount_text(today)) {
        (_, Some(n)) => said.push(n),
        (Often::Times { times }, None) => said.push(format!("На этой неделе {} из {times}", h.done.len())),
        _ => {}
    }
    said.extend(h.run_text());
    if said.is_empty() {
        said.push("Сегодня ещё не отмечено".into());
    }
    let buttons = match &h.goal {
        Some(g) => vec![button("more", format!("+{}", g.step)), button("done", "Всё"), button("hour", "Через час")],
        None => vec![button("done", "Сделано"), button("hour", "Через час")],
    };
    let (title, text) = if hidden { (cover.clone(), HIDDEN.into()) } else { (h.text.clone(), said.join(". ")) };
    Notice { tag: format!("{HABIT_TAG}{}", h.id), title, text, cover, at, day: today, buttons, quiet: false }
}

/// Пропущенные напоминания — одним уведомлением.
fn skipped(clock: &Clock, list: &[(i64, Line)], hidden: bool) -> Notice {
    let n = list.len() as u32;
    let title = format!("Пропущено {n} {}", plural(n, "напоминание", "напоминания", "напоминаний"));
    let one = |l: &Line| match l.time {
        Some(t) => format!("{} {}", hours(t), l.text),
        None => l.text.clone(),
    };
    let text = if hidden { HIDDEN.into() } else { list.iter().map(|(_, l)| one(l)).collect::<Vec<_>>().join("\n") };
    let at = list.last().map_or(0, |(at, _)| *at);
    Notice { tag: "missed".into(), cover: title.clone(), title, text, at, day: clock.today(), buttons: Vec::new(), quiet: false }
}

/// «5 дел и 2 события»
fn how_many(tasks: usize, events: usize) -> String {
    let (t, e) = (tasks as u32, events as u32);
    let tasks = (t > 0).then(|| format!("{t} {}", plural(t, "дело", "дела", "дел")));
    let events = (e > 0).then(|| format!("{e} {}", plural(e, "событие", "события", "событий")));
    [tasks, events].into_iter().flatten().collect::<Vec<_>>().join(" и ")
}

/// Утром: что на сегодня и сколько осталось с прошлых дней.
fn morning(book: &Book, hidden: bool, at: i64) -> Res<Option<Notice>> {
    let c = book.clock;
    let today = c.today();
    let page = book.page(Some(today))?;
    let lines: Vec<&Line> = page.lines().filter(|l| l.moved.is_none() && waits(l)).collect();
    let (tasks, events) = (lines.iter().filter(|l| l.kind == Kind::Task).count(), lines.iter().filter(|l| l.kind == Kind::Event).count());
    let left = book.leftovers()?;
    if lines.is_empty() && left.is_empty() {
        return Ok(None);
    }
    let first = lines.iter().filter(|l| l.day == Some(today)).filter_map(|l| l.time).filter(|t| c.rank(*t) >= c.rank(c.time())).min_by_key(|t| c.rank(*t));
    let title = match (lines.len(), first) {
        (0, _) => "На сегодня дел нет".into(),
        (1, Some(t)) => format!("Сегодня {}, в {}", how_many(tasks, events), hours(t)),
        (_, Some(t)) => format!("Сегодня {}, первое в {}", how_many(tasks, events), hours(t)),
        (_, None) => format!("Сегодня {}", how_many(tasks, events)),
    };
    let rest = left.len() as u32;
    let mut said = Vec::new();
    if rest > 0 {
        let yesterday = left.iter().all(|l| l.day == Some(add_days(today, -1)));
        said.push(format!("{} осталось {rest}", if yesterday { "Вчера" } else { "С прошлых дней" }));
    }
    let top: Vec<&str> = page.top.iter().filter(|l| waits(l) && !hidden).map(|l| l.text.as_str()).collect();
    if !top.is_empty() {
        said.push(format!("Главное: {}", top.join(", ")));
    }
    let buttons = if rest > 0 { vec![button("today_all", "Всё на сегодня"), button("sort", "Разобрать")] } else { Vec::new() };
    Ok(Some(Notice { tag: "morning".into(), cover: title.clone(), title, text: said.join(". "), at, day: today, buttons, quiet: false }))
}

/// Неделя или месяц кончаются сегодня: «За неделю сделано 23 из 37» — и кнопка, которая откроет их итоги; кончается и то и
/// другое — итоги месяца.
fn ended(book: &Book) -> Res<(Vec<String>, Option<Button>)> {
    let today = book.clock.today();
    let (mut said, mut go) = (Vec::new(), None);
    for (term, name, act) in [(Term::Week, "неделю", "stats_week"), (Term::Month, words::MONTH_NAMES[today.month() as usize - 1], "stats_month")] {
        let (from, to) = term_of(term, today);
        if to != today {
            continue;
        }
        let (done, all) = book.done_in(from, to)?;
        if all > 0 {
            said.push(format!("За {name} сделано {done} из {all}"));
            go = Some(button(act, "Итоги"));
        }
    }
    Ok((said, go))
}

/// Вечером: сколько сделано и что осталось — и какие привычки ещё не отмечены; в воскресенье и в последний день месяца — ещё
/// и счёт за неделю и за месяц.
fn evening(book: &Book, hidden: bool, at: i64) -> Res<Option<Notice>> {
    let today = book.clock.today();
    let page = book.page(Some(today))?;
    let (done, all) = page.done();
    let left: Vec<&Line> = page.lines().filter(|l| l.kind == Kind::Task && l.moved.is_none() && waits(l)).collect();
    let habits = book.habits_of(today)?;
    let missing: Vec<&View> = habits.iter().filter(|h| h.waits(today)).collect();
    let (mut said, go) = ended(book)?;
    if all == 0 && missing.is_empty() && said.is_empty() {
        return Ok(None);
    }
    let (n, m) = (left.len() as u32, missing.len() as u32);
    let title = match (all, n) {
        (0, _) if m == 0 => said.remove(0),
        (0, _) => format!("Не отмечено {m} {}", plural(m, "привычка", "привычки", "привычек")),
        (_, 0) => format!("Сделано всё: {done} из {all}"),
        _ => format!("Осталось {n} {} из {all}", plural(n, "дело", "дела", "дел")),
    };
    if hidden {
        said.extend((m > 0 && all > 0).then(|| format!("Не отмечено {m} {}", plural(m, "привычка", "привычки", "привычек"))));
    } else {
        said.extend(left.iter().map(|l| l.text.clone()));
        let names: Vec<String> = missing.iter().map(|h| h.amount_text(today).filter(|_| h.begun(today)).map_or(h.text.clone(), |n| format!("{} — {n}", h.text))).collect();
        said.extend((m > 0).then(|| if all > 0 { format!("Привычки: {}", names.join(", ")) } else { names.join("\n") }));
    }
    let text = said.join("\n");
    let buttons = (n > 0).then(|| button("tomorrow_all", "Всё на завтра")).into_iter().chain(go).collect();
    Ok(Some(Notice { tag: "evening".into(), cover: title.clone(), title, text, at, day: today, buttons, quiet: false }))
}

/// Кнопка нажата. Возвращает короткий ответ — его показывают без звука, с «Вернуть»; знаку в виджете отвечать нечего: он и
/// так переменился.
pub fn act(st: &mut Store, clock: &Clock, a: &Act) -> Res<Option<Notice>> {
    let (now, today) = (clock.now.as_second(), clock.today());
    let mut shown: BTreeMap<String, Shown> = local(st, SHOWN).unwrap_or_default();
    // Уведомление могло дождаться полуночи: «завтра» тогда — уже сегодняшний день.
    let after = |s: Option<&Shown>| s.map_or(add_days(today, 1), |s| add_days(s.on, 1).max(today));
    let mut last = Last::default();
    let (tag, said) = match a {
        Act::Undo => return undo(st, clock),
        Act::Toggle { id } => {
            let done = Book::new(st, clock).line(id)?.is_some_and(|l| l.state.is_some());
            Desk::new(st, clock).mark(id, (!done).then_some(State::Done))?;
            return Ok(None);
        }
        Act::Habit { id } => {
            let mut desk = Desk::new(st, clock);
            desk.tap_habit(id, today)?;
            desk.commit()?;
            return Ok(None);
        }
        Act::Done { id } | Act::More { id } if id.starts_with(HABIT_TAG) => {
            let habit = &id[HABIT_TAG.len()..];
            // Уведомление могло дождаться полуночи: отмечается тот день, о котором оно.
            let day = shown.get(id).map_or(today, |s| s.on).min(today);
            let h = Book::new(st, clock).habits_of(day)?.into_iter().find(|h| h.id == habit).ok_or("Этой привычки уже нет")?;
            let by = match a {
                Act::More { .. } => Amount::By { by: h.goal.as_ref().map_or(1, |g| g.step as i64) },
                _ => Amount::Exact { n: h.amount(day).1.max(h.amount(day).0) },
            };
            last.change = Desk::new(st, clock).habit_mark(habit, day, by)?;
            let now = Book::new(st, clock).habits_of(day)?.into_iter().find(|h| h.id == habit);
            (id.as_str(), now.and_then(|h| h.amount_text(day)).unwrap_or_else(|| "Сделано".into()))
        }
        Act::More { .. } => return Err("Прибавляют только привычке".into()),
        Act::Hour { id } if id.starts_with(HABIT_TAG) => {
            let at = (now + 3600) / 60 * 60;
            let mut later: BTreeMap<String, i64> = local(st, LATER).unwrap_or_default();
            later.insert(id.clone(), at);
            set_local(st, LATER, &later)?;
            last.later = Some(id.clone());
            (id.as_str(), format!("Напомню в {}", hours(clock.moved(at).time())))
        }
        Act::Done { id } => {
            last.change = Desk::new(st, clock).mark(id, Some(State::Done))?;
            (id.as_str(), "Сделано".to_string())
        }
        Act::Hour { id } | Act::Start { id } => {
            let l = Book::new(st, clock).line(id)?.ok_or("Этой строки уже нет")?;
            let at = match (a, l.day, l.time) {
                (Act::Start { .. }, Some(day), Some(time)) => clock.unix(day, time),
                // На целую минуту: «напомню в 16:05» — это 16:05:00.
                _ => (now + 3600) / 60 * 60,
            };
            let mut later: BTreeMap<String, i64> = local(st, LATER).unwrap_or_default();
            later.insert(id.clone(), at);
            set_local(st, LATER, &later)?;
            last.later = Some(id.clone());
            (id.as_str(), format!("Напомню в {}", hours(clock.moved(at).time())))
        }
        Act::Tomorrow { id } => {
            let day = after(shown.get(id));
            last.change = Desk::new(st, clock).send(std::slice::from_ref(id), Some(day), &Spot::Keep)?;
            (id.as_str(), format!("Перенесено на {}", words::when(Some(day), today)))
        }
        Act::TodayAll => {
            let ids: Vec<String> = Book::new(st, clock).leftovers()?.into_iter().map(|l| l.id).collect();
            last.change = Desk::new(st, clock).send(&ids, Some(today), &Spot::End)?;
            ("morning", all_moved(today, today, ids.len()))
        }
        Act::TomorrowAll => {
            let s = shown.get("evening");
            let (from, to) = (s.map_or(today, |s| s.on), after(s));
            let ids = Book::new(st, clock).undone(from, to)?;
            last.change = Desk::new(st, clock).send(&ids, Some(to), &Spot::End)?;
            ("evening", all_moved(to, today, ids.len()))
        }
    };
    last.notice = shown.remove(tag).map(|s| Notice { quiet: true, ..s.notice });
    let day = last.notice.as_ref().map_or(today, |n| n.day);
    // О каком деле речь — как оно и было названо в уведомлении: с PIN-кодом там только время.
    let what = last.notice.as_ref().filter(|n| n.tag != "morning" && n.tag != "evening").map(|n| n.title.clone());
    set_local(st, SHOWN, &shown)?;
    set_local(st, LAST, &last)?;
    Ok(Some(answer(said, what.unwrap_or_default(), now, day, vec![button("undo", "Вернуть")])))
}

fn all_moved(to: Date, today: Date, n: usize) -> String {
    let n = n as u32;
    match n {
        0 => "Переносить уже нечего".into(),
        _ => format!("На {} перенесено {n} {}", words::when(Some(to), today), plural(n, "дело", "дела", "дел")),
    }
}

fn answer(title: String, text: String, at: i64, day: Date, buttons: Vec<Button>) -> Notice {
    Notice { tag: "said".into(), cover: title.clone(), title, text, at, day, buttons, quiet: true }
}

/// «Вернуть»: всё, как до кнопки, — и само уведомление тоже.
fn undo(st: &mut Store, clock: &Clock) -> Res<Option<Notice>> {
    let Some(last) = local::<Last>(st, LAST) else { return Ok(None) };
    st.delete_meta(LAST).map_err(text)?;
    Desk::new(st, clock).undo(&last.change)?;
    if let Some(id) = &last.later {
        let mut later: BTreeMap<String, i64> = local(st, LATER).unwrap_or_default();
        later.remove(id);
        set_local(st, LATER, &later)?;
    }
    if let Some(n) = &last.notice {
        let line = Book::new(st, clock).line(&n.tag)?.map(|l| (l.day, l.time));
        let mut shown: BTreeMap<String, Shown> = local(st, SHOWN).unwrap_or_default();
        shown.insert(n.tag.clone(), Shown { notice: n.clone(), on: clock.today(), line });
        set_local(st, SHOWN, &shown)?;
    }
    Ok(last.notice)
}
