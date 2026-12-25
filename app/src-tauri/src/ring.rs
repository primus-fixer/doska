//! Напоминания в приложении: кто о них помнит и настройки. Когда и что сказать, решает ядро (`doska_core::remind`).
//!
//! На телефоне напоминает процесс без окна (`nowindow`): окно только говорит ему, что записи или вид поменялись. На
//! компьютере напоминает сама «Доска», пока работает — хотя бы значком рядом с часами (`background`).

use crate::{err, nowindow, AppState, Res};
use doska_core::book::Book;
use doska_core::clock::Clock;
use doska_core::remind::{self, Prefs, Why};
use doska_core::Store;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Listener, Manager, State};

/// Пока пишут, записи сохраняются одна за другой: ждём паузы, но не дольше [`LONG`].
const PAUSE: Duration = Duration::from_millis(400);
const LONG: Duration = Duration::from_secs(3);

/// Сюда говорят, что записи, настройки или часы стали другими; слушает поток напоминаний.
#[derive(Clone)]
pub struct Bell(Sender<Why>);

impl Bell {
    pub fn new() -> (Bell, Receiver<Why>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Bell(tx), rx)
    }

    pub fn ring(&self, why: Why) {
        let _ = self.0.send(why);
    }
}

/// Записи поменяли без экрана — кнопкой уведомления или в окошке быстрого ввода: пусть перечитает.
#[cfg_attr(mobile, allow(dead_code))]
pub fn changed(app: &AppHandle) {
    let _ = app.emit(tauri_plugin_doska_day::CHANGED, ());
    app.state::<AppState>().bell.ring(Why::Edit);
}

/// Запускает поток. `why` — «Доску» открыли или она стартовала вместе с компьютером, без окна.
pub fn start(app: &AppHandle, rx: Receiver<Why>, why: Why) {
    // Пришло с другого устройства или из копии.
    for event in ["lan", "cloud", "backup"] {
        let bell = app.state::<AppState>().bell.clone();
        app.listen(event, move |_| bell.ring(Why::Edit));
    }
    let app = app.clone();
    std::thread::Builder::new().name("ring".into()).spawn(move || run(&app, &rx, why)).expect("поток напоминаний");
}

/// Ждёт пачку правок до конца. Другая причина важнее правки.
fn gather(rx: &Receiver<Why>, first: Why) -> Why {
    let (since, mut why) = (Instant::now(), first);
    while since.elapsed() < LONG {
        match rx.recv_timeout(PAUSE) {
            Ok(next) if next != Why::Edit => why = next,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    why
}

/// Телефон: сказать процессу без окна. Будильники и часы — у него.
#[cfg(mobile)]
fn run(app: &AppHandle, rx: &Receiver<Why>, first: Why) {
    use tauri_plugin_doska_day::DayBgExt;
    let mut why = first;
    loop {
        if let Err(e) = app.day_bg().refresh(name(why)) {
            eprintln!("напоминания: {e}");
        }
        why = match rx.recv() {
            Ok(w) => gather(rx, w),
            Err(_) => return,
        };
    }
}

#[cfg(mobile)]
fn name(why: Why) -> &'static str {
    match why {
        Why::Time => "time",
        Why::Edit => "edit",
        Why::Clock => "clock",
        Why::Open => "open",
    }
}

/// Компьютер: показать, что пора, и ждать следующего — не дольше полуминуты: часы могли перевести, а компьютер — уснуть.
#[cfg(desktop)]
fn run(app: &AppHandle, rx: &Receiver<Why>, first: Why) {
    use std::sync::mpsc::RecvTimeoutError;
    const STEP: Duration = Duration::from_secs(30);
    let mut why = first;
    loop {
        let next = match tick(app, why) {
            Ok(next) => next,
            Err(e) => {
                eprintln!("напоминания: {e}");
                None
            }
        };
        why = loop {
            let (now, since) = (unix(), Instant::now());
            let left = next.map_or(STEP, |at| Duration::from_secs((at - now).max(0) as u64).min(STEP));
            match rx.recv_timeout(left) {
                Ok(w) => break gather(rx, w),
                Err(RecvTimeoutError::Disconnected) => return,
                // Прошло больше, чем ждали: компьютер спал или часы перевели.
                Err(RecvTimeoutError::Timeout) if (unix() - now - since.elapsed().as_secs() as i64).abs() > 60 => break Why::Clock,
                Err(RecvTimeoutError::Timeout) if next.is_some_and(|at| at <= unix()) => break Why::Time,
                Err(RecvTimeoutError::Timeout) => {}
            }
        };
    }
}

#[cfg(desktop)]
fn unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Спрашивает ядро и показывает; возвращает, когда спросить снова.
#[cfg(desktop)]
fn tick(app: &AppHandle, why: Why) -> Res<Option<i64>> {
    let state = app.state::<AppState>();
    let t = {
        // Блокировка PIN-кодом напоминаниям не мешает: прячет только текст.
        let st = raw(&state)?;
        remind::tick(&st, &clock(&state, &st), why, nowindow::hidden(&st))?
    };
    crate::toast::drop(&t.drop);
    t.show.iter().for_each(|n| crate::toast::show(app, n));
    Ok(t.wake.first().copied())
}

/// Кнопка уведомления на компьютере.
#[cfg(desktop)]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pressed(app: &AppHandle, act: &str, tag: &str) {
    let done = || -> Res<()> {
        let act: remind::Act = serde_json::from_value(serde_json::json!({ "act": act, "id": tag })).map_err(err)?;
        let state = app.state::<AppState>();
        let said = {
            let mut st = raw(&state)?;
            let clock = clock(&state, &st);
            remind::act(&mut st, &clock, &act)?
        };
        // Ответили — в центре уведомлений ему больше делать нечего.
        crate::toast::drop(&[tag.to_string()]);
        said.iter().for_each(|n| crate::toast::show(app, n));
        changed(app);
        Ok(())
    };
    if let Err(e) = done() {
        eprintln!("кнопка «{act}»: {e}");
    }
}

/// База мимо блокировки PIN-кодом: напоминаниям и быстрому вводу она не мешает.
pub fn raw<'a>(state: &'a State<'_, AppState>) -> Res<std::sync::MutexGuard<'a, Store>> {
    state.store.lock().map_err(|_| "база занята — попробуйте ещё раз".to_string())
}

pub fn clock(state: &AppState, st: &Store) -> Clock {
    let zone = state.zone.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Clock::here(zone.as_deref(), Book::day_start(st))
}

/* ---------- Настройки ---------- */

/// Раздел «Напоминания».
#[derive(Serialize)]
pub struct Reminders {
    #[serde(flatten)]
    prefs: Prefs,
    /// За сколько минут — о деле со временем; у всех устройств одинаково.
    before: Vec<u32>,
    /// Стоит PIN-код.
    pin: bool,
    /// Телефон: что он разрешает и какие виджеты стоят.
    phone: Option<tauri_plugin_doska_day::Status>,
    /// Компьютер: работа в фоне и быстрый ввод.
    computer: Option<Computer>,
}

#[derive(Serialize)]
pub struct Computer {
    /// Закрытое окно остаётся значком рядом с часами.
    tray: bool,
    autostart: bool,
    /// Сочетание клавиш быстрого ввода; `None` — выключено.
    keys: Option<String>,
    /// Это сочетание заняла другая программа.
    taken: bool,
}

/// Что поменять; чего нет — остаётся.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Change {
    prefs: Option<Prefs>,
    before: Option<Vec<u32>>,
    #[cfg_attr(mobile, allow(dead_code))]
    tray: Option<bool>,
    #[cfg_attr(mobile, allow(dead_code))]
    autostart: Option<bool>,
    /// Пустая строка — выключить.
    #[cfg_attr(mobile, allow(dead_code))]
    keys: Option<String>,
}

#[tauri::command(async)]
pub fn reminders(app: AppHandle, state: State<'_, AppState>) -> Res<Reminders> {
    let (prefs, before, pin) = {
        let st = state.store()?;
        let pin = st.meta(kit_core::pin::META_HASH).map_err(err)?.is_some_and(|h| !h.is_empty());
        (Prefs::of(&st), remind::common(&st), pin)
    };
    #[cfg(mobile)]
    let (phone, computer) = {
        use tauri_plugin_doska_day::DayBgExt;
        (Some(app.day_bg().status()?), None)
    };
    #[cfg(desktop)]
    let (phone, computer) = {
        let (keys, taken) = crate::quick::keys(&app);
        (None, Some(Computer { tray: crate::background::wanted(&app), autostart: kit_tauri::tray::autostart_on(&app), keys, taken }))
    };
    Ok(Reminders { prefs, before, pin, phone, computer })
}

#[tauri::command(async)]
pub fn reminders_set(app: AppHandle, state: State<'_, AppState>, change: Change) -> Res<Reminders> {
    {
        let mut st = state.store()?;
        if let Some(p) = &change.prefs {
            p.keep(&st)?;
        }
        if let Some(b) = &change.before {
            remind::set_common(&mut st, b)?;
        }
    }
    #[cfg(desktop)]
    {
        if let Some(on) = change.tray {
            crate::background::set(&app, on)?;
        }
        // Без значка в трее запускаться вместе с компьютером незачем.
        if change.tray == Some(false) || change.autostart == Some(false) {
            kit_tauri::tray::set_autostart(&app, false)?;
        } else if change.autostart == Some(true) {
            kit_tauri::tray::set_autostart(&app, true)?;
        }
        if let Some(keys) = &change.keys {
            crate::quick::set_keys(&app, keys)?;
        }
    }
    state.bell.ring(Why::Edit);
    reminders(app, state)
}

/// Пробное напоминание — через `secs` секунд: как раз закрыть «Доску».
#[tauri::command]
pub fn reminder_test(state: State<'_, AppState>, secs: u8) -> Res<()> {
    let st = state.store()?;
    remind::test(&st, &clock(&state, &st), secs.min(60) as i64)?;
    state.bell.ring(Why::Edit);
    Ok(())
}

/* ---------- Телефон ---------- */

/// Вид «Доски» — виджетам и строке ввода: меняется вместе со страницей. На компьютере виджетов нет.
#[tauri::command]
pub fn outside_style(state: State<'_, AppState>, style: String) -> Res<()> {
    if cfg!(desktop) {
        return Ok(());
    }
    // Вид — не секрет: ставится и под блокировкой.
    let st = raw(&state)?;
    if st.meta(nowindow::STYLE).map_err(err)?.as_deref() != Some(style.as_str()) {
        st.set_meta(nowindow::STYLE, &style).map_err(err)?;
        state.bell.ring(Why::Edit);
    }
    Ok(())
}

/// Спросить у телефона: `ask` и `allow` — разрешение на уведомления, `notices`, `exact`, `battery` — открыть его настройки,
/// `pin` — поставить виджет `name`.
#[tauri::command(async)]
#[cfg_attr(desktop, allow(unused_variables))]
pub fn phone(app: AppHandle, what: String, name: Option<String>) -> Res<()> {
    #[cfg(mobile)]
    {
        use tauri_plugin_doska_day::DayBgExt;
        let bg = app.day_bg();
        match what.as_str() {
            // «Разрешить» в настройках: телефон больше не спрашивает — открыть его настройки. Сами спрашиваем один раз.
            "ask" | "allow" => bg.ask(what == "allow").map(|_| ()),
            "pin" => bg.pin(&name.unwrap_or_default()),
            _ => bg.settings(&what),
        }
    }
    #[cfg(desktop)]
    Err("это есть только на телефоне".into())
}

/// Страница, которую просили открыть нажатием на виджет или уведомление; второй раз — уже ничего.
#[tauri::command(async)]
#[cfg_attr(desktop, allow(unused_variables))]
pub fn opened(app: AppHandle, state: State<'_, AppState>) -> Res<tauri_plugin_doska_day::Opened> {
    #[cfg(mobile)]
    {
        use tauri_plugin_doska_day::DayBgExt;
        app.day_bg().opened()
    }
    #[cfg(desktop)]
    Ok(std::mem::take(&mut *state.opened.lock().unwrap_or_else(|e| e.into_inner())))
}
