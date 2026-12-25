//! Коннектор для приложения Claude на компьютере.
//!
//! Приложение Claude запускает `doska --mcp` (расширение `.mcpb`) и говорит с ним по протоколу MCP через stdio. Посредник сам
//! отвечает на `initialize` и `tools/list`, а вызовы инструментов передаёт запущенной «Доске» по 127.0.0.1 — запросы из сети она
//! не принимает. Ключ связи новый при каждом запуске и лежит в папке данных; по сети он не ходит: стороны доказывают друг другу,
//! что знают его. Посредник и приём запросов — общие из kit (`kit_core::link`), инструменты — в ядре (`doska_core::mcp`).
//!
//! Чтение — когда подключение включено в настройках, запись — только если она разрешена отдельно. Пока «Доска» закрыта
//! PIN-кодом, Claude не получает ничего. Каждое обращение видно в журнале («Что делал Claude»), а записанное возвращается —
//! оттуда или кнопкой в сообщении.

// На телефоне коннектора нет: там остаются только команды экрана.
#![cfg_attr(not(desktop), allow(unused_imports, dead_code))]

use crate::day::lock;
use crate::{err, ring, AppState, Res};
use doska_core::book::Book;
use doska_core::edit::Desk;
use doska_core::remind::Why;
use doska_core::{journal, mcp, Store};
use kit_core::link::{self, Connector};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager, State};

const META_ON: &str = "claude.on";
const META_WRITE: &str = "claude.write";
/// Окну: Claude что-то сделал.
const EVENT: &str = "claude";
/// Сколько обращений показать сразу и сколько ещё.
const PAGE: u32 = 20;

/// Идентификатор — имя папки данных (`identifier` в `tauri.conf.json`); его, как и строку ключа связи, менять нельзя.
pub const CONNECTOR: Connector = Connector { server: mcp::SERVER, extension: mcp::EXTENSION, names: crate::names::APP, identifier: "io.github.primusfixer.doska" };

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Обращение — на экран: сообщение с «Вернуть» и строчка журнала.
#[derive(Clone, Serialize)]
struct Seen {
    entry: journal::Entry,
    /// Номер действия для «Вернуть».
    undo: Option<u64>,
}

fn flag(st: &Store, key: &str) -> bool {
    st.meta(key).ok().flatten().is_some_and(|v| v == "1")
}

/// Выполняет инструмент по запросу посредника.
#[cfg(desktop)]
fn execute(app: &AppHandle, tool: &str, args: &Value) -> Res<Value> {
    let state = app.state::<AppState>();
    let write = mcp::tools().iter().find(|t| t.name == tool).ok_or_else(|| format!("нет инструмента «{tool}»"))?.write;
    let mut st = match state.store() {
        Ok(st) => st,
        Err(e) if e == kit_tauri::guard::LOCKED => {
            kit_tauri::tray::show_main(app);
            return Err("«Доска» заблокирована: её окно открыто — войдите по PIN-коду (или Windows Hello) и повторите запрос.".into());
        }
        Err(e) => return Err(e),
    };
    if !flag(&st, META_ON) {
        return Err("Подключение для Claude выключено: включите его в «Доске» — Настройки → Claude.".into());
    }
    if write && !flag(&st, META_WRITE) {
        return Err("Запись для Claude выключена: разрешите её в «Доске» — Настройки → Claude → «Разрешить запись». Читать «Доску» можно и так.".into());
    }
    let clock = ring::clock(&state, &st);
    let reply = if write {
        mcp::write(&mut Desk::new(&mut st, &clock), &mut lock(&state.colours), tool, args)?
    } else {
        mcp::read(&Book::new(&st, &clock), &mut lock(&state.index), tool, args)?
    };
    let entry = journal::add(st.conn(), clock.zoned().timestamp().as_second(), &reply.said, reply.change.as_ref())?;
    let undo = reply.change.and_then(|c| lock(&state.history).push(c, None));
    drop(st);
    if undo.is_some() {
        ring::changed(app);
    }
    let _ = app.emit(EVENT, Seen { entry, undo });
    Ok(reply.value)
}

/// После того как база открыта: ждём посредника на 127.0.0.1 и записываем, где нас искать.
#[cfg(desktop)]
pub fn start(app: AppHandle, dir: PathBuf) {
    let _ = DATA_DIR.set(dir.clone());
    if let Err(e) = link::listen(&CONNECTOR, &dir, crate::APP_VERSION, move |tool, args| execute(&app, tool, args)) {
        eprintln!("коннектор для Claude: {e}");
    }
}

/// `doska --mcp`: MCP по stdio для приложения Claude. Код выхода — 0, когда приложение Claude закрыло поток.
#[cfg(desktop)]
pub fn relay() -> i32 {
    link::relay(&CONNECTOR, &mcp::tools(), crate::APP_VERSION)
}

// ——— Команды экрана ———

#[derive(Serialize)]
pub struct ClaudeStatus {
    /// Коннектор есть только на компьютере.
    desktop: bool,
    on: bool,
    write: bool,
    /// Последние обращения, новые сверху.
    log: Vec<journal::Entry>,
}

fn status(st: &Store) -> Res<ClaudeStatus> {
    Ok(ClaudeStatus { desktop: cfg!(desktop), on: flag(st, META_ON), write: flag(st, META_WRITE), log: journal::recent(st.conn(), None, PAGE)? })
}

#[tauri::command]
pub fn claude_status(state: State<'_, AppState>) -> Res<ClaudeStatus> {
    status(&*state.store()?)
}

/// Включить подключение и отдельно — запись.
#[tauri::command]
pub fn claude_set(state: State<'_, AppState>, on: bool, write: bool) -> Res<ClaudeStatus> {
    if !cfg!(desktop) {
        return Err("Коннектор для Claude — в «Доске» на компьютере".into());
    }
    let st = state.store()?;
    st.set_meta(META_ON, if on { "1" } else { "0" }).map_err(err)?;
    st.set_meta(META_WRITE, if on && write { "1" } else { "0" }).map_err(err)?;
    status(&st)
}

/// Журнал дальше — раньше обращения `before`.
#[tauri::command]
pub fn claude_log(state: State<'_, AppState>, before: i64) -> Res<Vec<journal::Entry>> {
    journal::recent(state.store()?.conn(), Some(before), PAGE)
}

#[tauri::command]
pub fn claude_log_clear(state: State<'_, AppState>) -> Res<()> {
    journal::clear(state.store()?.conn())
}

/// Возвращает записанное обращением — и после перезапуска «Доски».
#[tauri::command]
pub fn claude_undo(state: State<'_, AppState>, id: i64) -> Res<()> {
    let mut st = state.store()?;
    let change = journal::change(st.conn(), id)?.ok_or("Этого обращения в журнале уже нет")?;
    let clock = ring::clock(&state, &st);
    if Desk::new(&mut st, &clock).undo(&change)?.is_empty() {
        return Err("С тех пор это уже поменяли — поправьте сами".into());
    }
    journal::returned(st.conn(), &change)?;
    state.bell.ring(Why::Edit);
    Ok(())
}

/// Расширение для приложения Claude: `manifest.json` и значок в одном файле `.mcpb`.
fn bundle(command: &str, dir: &str) -> Res<Vec<u8>> {
    let platform = if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    let manifest = kit_core::mcp::manifest(&mcp::SERVER, &mcp::EXTENSION, &mcp::tools(), crate::APP_VERSION, command, dir, platform);
    kit_core::mcp::bundle(&manifest, include_bytes!("../icons/icon.png"))
}

/// Сохраняет расширение в «Загрузки»; `open` — сразу открывает: приложение Claude предложит его установить.
#[tauri::command]
pub fn claude_bundle(app: AppHandle, open: bool) -> Res<String> {
    if !cfg!(desktop) {
        return Err("Коннектор для Claude — в «Доске» на компьютере".into());
    }
    use tauri_plugin_opener::OpenerExt;
    let command = std::env::current_exe().map_err(err)?.display().to_string();
    let dir = DATA_DIR.get().cloned().or_else(|| app.path().app_data_dir().ok()).ok_or("нет папки данных")?;
    let data = bundle(&command, &dir.display().to_string())?;
    let downloads = app.path().download_dir().map_err(|_| "Не найдена папка «Загрузки»".to_string())?;
    std::fs::create_dir_all(&downloads).map_err(err)?;
    let path = downloads.join("Доска для Claude.mcpb");
    std::fs::write(&path, data).map_err(|e| format!("Расширение не сохранилось: {e}"))?;
    let shown = path.display().to_string();
    if open && app.opener().open_path(&shown, None::<&str>).is_ok() {
        return Ok(shown);
    }
    let _ = app.opener().reveal_item_in_dir(&path);
    if open { Err("Файл сохранён в «Загрузки», но не открылся. Есть ли на этом компьютере приложение Claude? В нём: Настройки → Extensions → Install Extension…".into()) } else { Ok(shown) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_is_a_zip_with_a_manifest() {
        let data = bundle(r"C:\Users\Пётр\AppData\Local\Doska\doska.exe", r"C:\Users\Пётр\AppData\Roaming\io.github.primusfixer.doska").unwrap();
        assert_eq!(&data[..4], b"PK\x03\x04");
        let text = String::from_utf8_lossy(&data);
        assert!(text.contains("manifest.json") && text.contains("icon.png"));
    }

    /// Строки связи менять нельзя: посредник прежней версии не найдёт папку данных и не узнает «Доску».
    #[test]
    fn link_strings_are_kept() {
        assert_eq!((CONNECTOR.identifier, CONNECTOR.server.link_personal, CONNECTOR.extension.dir_env), ("io.github.primusfixer.doska", &b"doska-link"[..], "DOSKA_DIR"));
        assert!(include_str!("../tauri.conf.json").contains(&format!("\"identifier\": \"{}\"", CONNECTOR.identifier)));
    }
}
