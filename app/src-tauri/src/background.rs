//! «Доска» на компьютере после закрытия окна: остаётся значком рядом с часами, напоминает и принимает дела. Значок, его
//! меню и запуск вместе с компьютером — общие, из kit (`kit_tauri::tray`).

use crate::{err, ring, AppState, Res};
use doska_core::remind::Notice;
use tauri::{AppHandle, Manager};

/// Закрытое окно остаётся в трее: on / off (по умолчанию — да).
const BACKGROUND: &str = "app.background";
/// Сказали ли, что «Доска» осталась в трее, — один раз.
const TOLD: &str = "app.tray_told";
const TRAY: &str = "main";

fn meta(app: &AppHandle, key: &str) -> Option<String> {
    let state = app.state::<AppState>();
    let st = ring::raw(&state).ok()?;
    st.meta(key).ok().flatten()
}

/// В настройках включено.
pub fn wanted(app: &AppHandle) -> bool {
    meta(app, BACKGROUND).as_deref() != Some("off")
}

pub fn set(app: &AppHandle, on: bool) -> Res<()> {
    let state = app.state::<AppState>();
    let st = ring::raw(&state)?;
    st.set_meta(BACKGROUND, if on { "on" } else { "off" }).map_err(err)
}

/// Закрывать окно в трей, а не выключать «Доску»: включено и значок есть (без него окно не вернуть).
pub fn keep_running(app: &AppHandle) -> bool {
    kit_tauri::tray::exists(app, TRAY) && wanted(app)
}

/// Значок: открыть «Доску», записать дело, выйти.
pub fn tray(app: &AppHandle) -> Res<()> {
    let tray = kit_tauri::tray::Tray { id: TRAY, tooltip: "Доска", open: "Открыть «Доску»", items: &[("new", "Новое дело")], quit: "Выйти" };
    kit_tauri::tray::show(app, &tray, |app, item| {
        if item == "new" {
            crate::quick::show(app);
        }
    })
}

/// Окно закрыли, а «Доска» работает дальше: один раз сказать, где она теперь.
pub fn hidden_to_tray(app: &AppHandle) {
    if meta(app, TOLD).is_some() {
        return;
    }
    let state = app.state::<AppState>();
    let today = {
        let Ok(st) = ring::raw(&state) else { return };
        let _ = st.set_meta(TOLD, "1");
        ring::clock(&state, &st).today()
    };
    let title = "«Доска» работает в фоне".to_string();
    let text = "Напоминания придут вовремя. Открыть или выйти — значок «Доски» рядом с часами.".into();
    crate::toast::show(app, &Notice { tag: "tray".into(), cover: title.clone(), title, text, at: 0, day: today, buttons: Vec::new(), quiet: true });
}
