//! Окошко быстрого ввода на компьютере: сочетание клавиш — и строка поверх всех окон. Понимает то же, что строка на
//! странице; прежних дел в нём не видно, поэтому работает и под PIN-кодом.
//!
//! Окно одно на всё время работы: показать готовое быстрее, чем открыть новое, — первые же буквы попадают в него.

use crate::{err, ring, AppState, Res};
use doska_core::parse::Read;
use doska_core::quick::{self, Added, Quick};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const LABEL: &str = "quick";
/// Сочетание клавиш этого компьютера: «Ctrl+Alt+D»; пусто — выключено, нет — [`USUAL`].
const KEYS: &str = "quick.keys";
const USUAL: &str = "Ctrl+Alt+D";
const SIZE: (f64, f64) = (660.0, 190.0);

/// Сочетание не дали: его держит другая программа.
static TAKEN: AtomicBool = AtomicBool::new(false);

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Сколько ждать с окошком после запуска: сначала — страница дня, ради которой «Доску» открыли.
const LATER: Duration = Duration::from_millis(1500);

/// Окно — заранее, скрытым; потом клавиши.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LATER);
        open(&app);
        register(&app);
    });
}

fn open(app: &AppHandle) {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#quick".into()))
        .title("Новое дело — Доска")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Иначе спрятанное окошко сразу забирает себе клавиатуру у главного.
        .focused(false)
        .visible(false);
    // Как у главного окна в tauri.conf.json: рядом с ним WebView2 не откроет окно с другими полосами прокрутки.
    #[cfg(windows)]
    let window = window.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay);
    match window.build() {
        Ok(w) => {
            let hide = w.clone();
            // Нажали мимо или Alt+F4 — окошко прячется, а недописанное остаётся в нём.
            w.on_window_event(move |e| match e {
                WindowEvent::Focused(false) => {
                    let _ = hide.hide();
                }
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = hide.hide();
                }
                _ => {}
            });
        }
        Err(e) => eprintln!("окошко быстрого ввода: {e}"),
    }
}

/// Ставит окошко посередине того экрана, на котором курсор, на треть высоты сверху.
fn place(app: &AppHandle, w: &WebviewWindow) {
    let at = app.cursor_position().ok();
    let screen = at.and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten()).or_else(|| app.primary_monitor().ok().flatten());
    let (Some(m), Ok(size)) = (screen, w.outer_size()) else { return };
    let (area, room) = (m.work_area(), size.width as i32);
    let x = area.position.x + (area.size.width as i32 - room) / 2;
    let y = area.position.y + area.size.height as i32 / 4;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

pub fn show(app: &AppHandle) {
    let Some(w) = window(app) else { return };
    place(app, &w);
    let _ = w.show();
    let _ = w.set_focus();
}

/// Нажали сочетание: показать, а если уже на экране — спрятать.
fn toggle(app: &AppHandle) {
    match window(app) {
        Some(w) if w.is_visible().unwrap_or(false) => {
            let _ = w.hide();
        }
        _ => show(app),
    }
}

fn chosen(app: &AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let st = ring::raw(&state).ok()?;
    let keys = st.meta(KEYS).ok().flatten().unwrap_or_else(|| USUAL.into());
    Some(keys).filter(|k| !k.is_empty())
}

fn register(app: &AppHandle) {
    let all = app.global_shortcut();
    let _ = all.unregister_all();
    let Some(keys) = chosen(app) else { return TAKEN.store(false, Ordering::Relaxed) };
    let done = all.on_shortcut(keys.as_str(), |app, _, e| {
        if e.state() == ShortcutState::Pressed {
            toggle(app);
        }
    });
    if let Err(e) = &done {
        eprintln!("сочетание {keys}: {e}");
    }
    TAKEN.store(done.is_err(), Ordering::Relaxed);
}

/// Какое сочетание выбрано и не занято ли оно.
pub fn keys(app: &AppHandle) -> (Option<String>, bool) {
    (chosen(app), TAKEN.load(Ordering::Relaxed))
}

pub fn set_keys(app: &AppHandle, keys: &str) -> Res<()> {
    {
        let state = app.state::<AppState>();
        let st = ring::raw(&state)?;
        st.set_meta(KEYS, keys.trim()).map_err(err)?;
    }
    register(app);
    Ok(())
}

/* ---------- Команды окошка ---------- */

/// Цвет по словам говорит о прежних делах: под блокировкой его не подсказываем.
fn fair(state: &AppState, q: Quick) -> Quick {
    Quick { guess: q.guess && !state.guard.locked(), ..q }
}

#[tauri::command]
pub fn quick_read(state: State<'_, AppState>, quick: Quick) -> Res<Read> {
    let q = fair(&state, quick);
    let st = ring::raw(&state)?;
    let mut colours = state.colours.lock().unwrap_or_else(|e| e.into_inner());
    quick::read(&st, &ring::clock(&state, &st), &mut colours, &q)
}

#[tauri::command]
pub fn quick_add(app: AppHandle, state: State<'_, AppState>, quick: Quick) -> Res<Added> {
    let q = fair(&state, quick);
    let added = {
        let mut st = ring::raw(&state)?;
        let clock = ring::clock(&state, &st);
        let mut colours = state.colours.lock().unwrap_or_else(|e| e.into_inner());
        quick::add(&mut st, &clock, &mut colours, &q, &[])?
    };
    ring::changed(&app);
    Ok(added)
}

/// Высота — по тому, что в окошке: понятое может занять вторую строку.
#[tauri::command]
pub fn quick_fit(window: WebviewWindow, height: f64) {
    let _ = window.set_size(LogicalSize::new(SIZE.0, height.clamp(120.0, 480.0)));
}

#[tauri::command]
pub fn quick_hide(window: WebviewWindow) {
    let _ = window.hide();
}

#[cfg(test)]
mod tests {
    /// Настройки WebView2 у окон обязаны совпадать, иначе в Windows окошко быстрого ввода не откроется. Главное окно
    /// создаётся скрытым: показывает его `desktop_start`.
    #[test]
    fn the_windows_get_along() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let main = &conf["app"]["windows"][0];
        assert_eq!((main["scrollBarStyle"].as_str(), main["additionalBrowserArgs"].as_str()), (Some("fluentOverlay"), None));
        assert_eq!(main["visible"].as_bool(), Some(false));
    }
}
