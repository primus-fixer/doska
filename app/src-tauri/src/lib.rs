//! «Доска»: мост между экранами и ядром `doska-core`.
//!
//! Вход по PIN-коду, отпечатку и Windows Hello (`kit_tauri::guard`), связь по Wi-Fi, облако и резервные
//! копии — общие, из kit. Пока приложение заблокировано, команды с данными отвечают `locked`. Свои команды экранов
//! добавляются сюда и в `generate_handler!` ниже.
//!
//! Напоминания — `ring`: на компьютере показывает их сама «Доска» (`toast`), которая после закрытия окна остаётся значком
//! рядом с часами (`background`), на телефоне — процесс без окна (`nowindow` и `plugins/day-bg`). Окошко быстрого ввода на
//! компьютере — `quick`.

use doska_core::book::Colours;
use doska_core::edit::History;
use doska_core::find::Index;
use doska_core::remind::Why;
use doska_core::Store;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{Manager, State};

mod backup;
mod claude;
mod cloud;
mod day;
mod find;
mod habits;
mod lan;
mod names;
mod nowindow;
mod photos;
mod ring;
mod sets;
mod stats;

#[cfg(desktop)]
mod background;
#[cfg(desktop)]
mod quick;
#[cfg(desktop)]
mod toast;

// Функция, которую зовёт Android-часть, когда окна нет.
#[cfg(target_os = "android")]
tauri_plugin_kit_bg::answer!(nowindow::answer);

use kit_tauri::guard::{self, Lock};

/// Версия приложения — для экрана настроек.
pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct AppState {
    /// База — общая с обменом по Wi-Fi и облаком.
    store: Arc<Mutex<Store>>,
    /// Вход по PIN-коду: заблокировано ли приложение.
    guard: Lock,
    /// Часовой пояс, который назвал экран: о переезде он узнаёт раньше.
    zone: Mutex<Option<String>>,
    /// Сделанное с запуска — для «Вернуть» и Ctrl+Z.
    history: Mutex<History>,
    /// Какими чернилами писали какие слова — для подсказки цвета.
    colours: Mutex<Colours>,
    /// Слова всех строк — для поиска.
    index: Mutex<Index>,
    /// Записи поменялись — напоминания и виджеты считаются заново.
    bell: ring::Bell,
    /// Страница, которую просили открыть кнопкой уведомления, — пока экран её не забрал.
    #[cfg(desktop)]
    opened: Mutex<tauri_plugin_doska_day::Opened>,
}

impl AppState {
    /// База для команд с данными: пока приложение заблокировано, ответ — `locked`.
    fn store(&self) -> Res<MutexGuard<'_, Store>> {
        self.guard.check()?;
        self.store.lock().map_err(|_| "база занята — попробуйте ещё раз".to_string())
    }
}

/// Местные значения базы — для входа: там лежат хеш PIN-кода и счётчик ошибок.
struct StoreMeta(Arc<Mutex<Store>>, ring::Bell);

impl guard::Meta for StoreMeta {
    fn get(&self, key: &str) -> Res<Option<String>> {
        self.0.lock().map_err(err)?.meta(key).map_err(err)
    }

    fn set(&self, key: &str, value: &str) -> Res<()> {
        self.0.lock().map_err(err)?.set_meta(key, value).map_err(err)?;
        // PIN-код поставили или сняли: текст дел в виджетах и уведомлениях прячется или возвращается сразу.
        if key == kit_core::pin::META_HASH {
            self.1.ring(Why::Edit);
        }
        Ok(())
    }
}

// ——— Устройство и ключ базы ———

/// Как называть это устройство при связи: имя компьютера, на телефоне — «Телефон».
fn device_name() -> String {
    if cfg!(mobile) {
        return "Телефон".into();
    }
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .unwrap_or_default();
    let name: String = raw.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if name.is_empty() {
        "Компьютер".into()
    } else {
        name
    }
}

/// Номер этого устройства — в журнале записей и при связи.
#[derive(Serialize, Deserialize)]
struct Identity {
    id: String,
}

fn load_identity(dir: &Path) -> Res<Identity> {
    let path = dir.join("device.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(id) = serde_json::from_str::<Identity>(&text) {
            if !id.id.is_empty() {
                return Ok(id);
            }
        }
    }
    let id = Identity { id: doska_core::new_id()? };
    write_atomic(&path, serde_json::to_string_pretty(&id).map_err(err)?.as_bytes())?;
    Ok(id)
}

fn write_atomic(path: &Path, data: &[u8]) -> Res<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(err)?;
    std::fs::rename(&tmp, path).map_err(err)
}

/// Секрет на диске: на Windows и Android — зашифрованный средствами системы (DPAPI, Android Keystore),
/// на Linux (разработка) — как есть.
fn read_secret(dir: &Path, name: &str) -> Res<Option<Vec<u8>>> {
    match std::fs::read(dir.join(format!("{name}.sec"))) {
        Ok(blob) => names::unprotect(&blob).map(Some).map_err(|e| format!("{name}: не достать из хранилища системы: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}

fn write_secret(dir: &Path, name: &str, data: &[u8]) -> Res<()> {
    let blob = names::protect(data).map_err(err)?;
    write_atomic(&dir.join(format!("{name}.sec")), &blob)
}

/// Ключ базы. Новый создаётся только для новой базы: если база есть, а ключа нет, — это ошибка,
/// а не повод начать с пустой базы.
fn load_key(dir: &Path, db: &Path) -> Res<[u8; 32]> {
    if let Some(k) = read_secret(dir, "key")? {
        return <[u8; 32]>::try_from(k.as_slice()).map_err(|_| "ключ базы повреждён".to_string());
    }
    if db.exists() {
        return Err("база есть, а ключа к ней нет — восстановите файл key.sec или резервную копию".into());
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(err)?;
    write_secret(dir, "key", &key)?;
    Ok(key)
}

// ——— Команды экранов ———

/// О приложении — для экрана настроек: версия, чем защищён ключ базы, номер устройства.
#[derive(Serialize)]
struct About {
    version: &'static str,
    key_method: &'static str,
    device: String,
    records: u64,
    /// Сколько фото и сколько байт занимают они все.
    photos: (u64, u64),
}

#[tauri::command]
fn about(state: State<'_, AppState>) -> Res<About> {
    let st = state.store()?;
    let photos = (doska_core::photos::count(&st)?, st.blobs_size().map_err(err)?.1);
    Ok(About { version: APP_VERSION, key_method: kit_secure::method(), device: st.device().to_string(), records: st.event_count().map_err(err)?, photos })
}

/// Из текста дела открывается только то, что открывают браузер, звонилка и почта.
fn safe_link(url: &str) -> bool {
    ["https://", "http://", "mailto:", "tel:"].iter().any(|k| url.len() > k.len() && url.starts_with(k)) && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

/// Открывает ссылку, телефон или почту из дела — тем, чем их открывает система. На телефоне ответа ждут, поэтому не в главном
/// потоке.
#[tauri::command(async)]
fn open_link(app: tauri::AppHandle, url: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    if !safe_link(&url) {
        return Err("Такую ссылку «Доска» не открывает".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| {
        eprintln!("ссылка не открылась: {e}");
        "Открыть нечем: для этого нет приложения".into()
    })
}

/// Кнопка уведомления: показать окно и страницу; `what` — `left`, если нужно ещё и недоделанное.
#[cfg(desktop)]
#[cfg_attr(not(windows), allow(dead_code))]
fn open_page(app: &tauri::AppHandle, day: &str, what: &str) {
    use tauri::Emitter;
    let state = app.state::<AppState>();
    *state.opened.lock().unwrap_or_else(|e| e.into_inner()) = tauri_plugin_doska_day::Opened { day: day.into(), what: what.into() };
    kit_tauri::tray::show_main(app);
    let _ = app.emit(tauri_plugin_doska_day::OPENED, ());
}

/// Главное окно — посередине экрана и не больше его: на ноутбуке с крупным масштабом обычная высота не помещается.
#[cfg(desktop)]
fn settle(app: &tauri::AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let screen = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten());
    let (Some(screen), Ok(whole), Ok(inner)) = (screen, w.outer_size(), w.inner_size()) else { return };
    let area = screen.work_area();
    // В Linux у окна, которого ещё не видно, рамки нет вовсе.
    let whole = tauri::PhysicalSize::new(whole.width.max(inner.width), whole.height.max(inner.height));
    let size = tauri::PhysicalSize::new(whole.width.min(area.size.width), whole.height.min(area.size.height));
    if size != whole {
        // Размер задаётся без рамки, а помещаться окну — с ней.
        let _ = w.set_size(tauri::PhysicalSize::new(size.width + inner.width - whole.width, size.height + inner.height - whole.height));
    }
    let middle = |from: i32, room: u32, len: u32| from + (room - len) as i32 / 2;
    let _ = w.set_position(tauri::PhysicalPosition::new(middle(area.position.x, area.size.width, size.width), middle(area.position.y, area.size.height, size.height)));
}

/// Уведомления, значок рядом с часами, окошко быстрого ввода — и главное окно: оно создано скрытым, потому что вместе с
/// компьютером «Доска» запускается без него.
#[cfg(desktop)]
fn desktop_start(app: &tauri::AppHandle) -> Why {
    toast::start(app);
    // Не вышло (на компьютере нет области значков) — «Доска» работает и без значка.
    if let Err(e) = background::tray(app) {
        eprintln!("{e}");
    }
    settle(app);
    let hidden = kit_tauri::tray::started_hidden() && background::keep_running(app);
    if hidden {
        guard::on_focus(app, false);
    } else {
        kit_tauri::tray::show_main(app);
    }
    quick::start(app);
    if hidden {
        Why::Clock
    } else {
        Why::Open
    }
}

/// `doska --mcp` — посредник коннектора для приложения Claude.
#[cfg(desktop)]
pub fn mcp_relay() -> i32 {
    claude::relay()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        // Второй запуск — показать уже открытое окно; Windows запускает и без окна, ради нажатой кнопки уведомления.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|a| a == kit_tauri::tray::HIDDEN) {
                kit_tauri::tray::show_main(app);
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![kit_tauri::tray::HIDDEN])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_biometric::init()).plugin(tauri_plugin_barcode_scanner::init());
    builder
        .plugin(tauri_plugin_opener::init())
        // Обновления из выпусков на GitHub: на компьютере — плагин обновлений Tauri, на Android — установка APK.
        .plugin(tauri_plugin_kit_update::init())
        // Без окна на Android: где база и какую библиотеку загружать; напоминания, виджеты и быстрый ввод.
        .plugin(tauri_plugin_kit_bg::init("doska_app_lib"))
        .plugin(tauri_plugin_doska_day::init())
        // Печать, «Поделиться» и снимки HEIC на Android.
        .plugin(tauri_plugin_kit_media::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            // Файлы копий, которые начали загружать для восстановления и бросили.
            kit_tauri::backup::clean_uploads(&dir);
            let db = dir.join("doska.db");
            let me = load_identity(&dir)?;
            let key = load_key(&dir, &db)?;
            let store = Arc::new(Mutex::new(doska_core::open(&db, &key, &me.id)?));
            let handle = app.handle().clone();
            let hooks = guard::Hooks {
                // Пока приложение заблокировано, по прежнему коду связи не подключиться.
                on_lock: Box::new(move || lan::on_lock(&handle)),
                // Вернулись в приложение — заодно обменяться с облаком, если давно не обменивались.
                on_resume: Box::new(cloud::resumed),
            };
            let (bell, heard) = ring::Bell::new();
            let guard = Lock::new(names::APP, StoreMeta(store.clone(), bell.clone()), hooks);
            app.manage(guard.clone());
            app.manage(cloud::Sky::new(cloud::settings(), store.clone(), None));
            app.manage(lan::Wifi::new(&doska_core::LAN, &names::KEYS, store.clone(), me.id.clone(), device_name()));
            app.manage(backup::copies(store.clone(), device_name()));
            app.manage(AppState {
                store,
                guard,
                zone: Mutex::default(),
                history: Mutex::default(),
                colours: Mutex::default(),
                index: Mutex::default(),
                bell,
                #[cfg(desktop)]
                opened: Mutex::default(),
            });
            lan::start(app.handle().clone());
            cloud::start(app.handle().clone());
            backup::start(app.handle().clone());
            photos::start(app.handle().clone());
            #[cfg(desktop)]
            let why = desktop_start(app.handle());
            #[cfg(mobile)]
            let why = Why::Open;
            ring::start(app.handle(), heard, why);
            // Первый запрос Claude может прийти сразу — поэтому после всего остального.
            #[cfg(desktop)]
            claude::start(app.handle().clone(), dir);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                // Свернули или вернулись: через 5 минут в фоне — блокировка (с PIN-кодом).
                tauri::WindowEvent::Focused(focused) => guard::on_focus(window.app_handle(), *focused),
                // Закрыли окно, а «Доска» работает в фоне: напоминания придут дальше.
                #[cfg(desktop)]
                tauri::WindowEvent::CloseRequested { api, .. } if background::keep_running(window.app_handle()) => {
                    api.prevent_close();
                    let _ = window.hide();
                    guard::on_focus(window.app_handle(), false);
                    background::hidden_to_tray(window.app_handle());
                }
                // Окошко быстрого ввода спрятано, но открыто: без главного окна оно держало бы «Доску» запущенной.
                #[cfg(desktop)]
                tauri::WindowEvent::Destroyed => window.app_handle().exit(0),
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            guard::lock_status,
            guard::pin_unlock,
            guard::pin_set,
            guard::pin_off,
            guard::bio_unlock,
            guard::bio_set,
            guard::pin_recover,
            guard::lock_now,
            guard::app_visible,
            lan::lan_status,
            lan::lan_scan,
            lan::lan_code_start,
            lan::lan_code_stop,
            lan::lan_pair,
            lan::lan_pair_qr,
            lan::lan_sync_now,
            lan::lan_unpair,
            lan::lan_firewall_allow,
            cloud::cloud_status,
            cloud::cloud_app_passwords,
            cloud::cloud_dav_login,
            cloud::cloud_password,
            cloud::cloud_sync_now,
            cloud::cloud_every,
            cloud::cloud_disconnect,
            backup::backup_status,
            backup::backup_password,
            backup::backup_every,
            backup::backup_dir,
            backup::backup_pick_dir,
            backup::backup_now,
            backup::backup_upload,
            backup::backup_inspect,
            backup::backup_restore,
            backup::backup_discard,
            about,
            open_link,
            day::now,
            day::pages,
            day::days,
            day::leftovers,
            day::line,
            day::line_add,
            day::line_change,
            day::line_read,
            day::line_write,
            day::line_repeat,
            day::line_mark,
            day::line_star,
            day::line_send,
            day::line_send_next,
            day::line_remove,
            day::line_restore,
            day::line_untrace,
            day::settle,
            day::undo,
            day::deleted,
            day::day_start,
            day::day_hours,
            day::line_sub,
            claude::claude_status,
            claude::claude_set,
            claude::claude_log,
            claude::claude_log_clear,
            claude::claude_undo,
            claude::claude_bundle,
            find::find,
            find::tags,
            habits::habits,
            habits::habit_save,
            habits::habit_mark,
            habits::habit_move,
            habits::habit_end,
            habits::habit_remove,
            photos::photo_add,
            photos::photo_remove,
            photos::blob_url,
            photos::photo_share,
            sets::sets,
            sets::set_plan,
            sets::set_place,
            sets::set_save,
            sets::set_remove,
            sets::set_restore,
            stats::stats,
            stats::words_save,
            ring::reminders,
            ring::reminders_set,
            ring::reminder_test,
            ring::outside_style,
            ring::phone,
            ring::opened,
            #[cfg(desktop)]
            quick::quick_read,
            #[cfg(desktop)]
            quick::quick_add,
            #[cfg(desktop)]
            quick::quick_fit,
            #[cfg(desktop)]
            quick::quick_hide,
        ])
        .run(tauri::generate_context!())
        .expect("«Доска»: не удалось запустить");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_links_are_opened() {
        for good in ["https://example.com/okna?a=1#b", "http://192.168.1.1", "mailto:info@i-mt.net", "tel:+79123456789"] {
            assert!(safe_link(good), "{good}");
        }
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "C:\\Windows\\System32\\calc.exe", "ms-settings:", "https://a b", "tel:", "https://a\"&calc"] {
            assert!(!safe_link(bad), "{bad}");
        }
    }

    #[test]
    fn key_is_created_once_and_never_replaced() {
        let dir = std::env::temp_dir().join(format!("doska-app-{}", doska_core::new_id().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("doska.db");
        let k1 = load_key(&dir, &db).unwrap();
        assert_ne!(k1, [0u8; 32]);
        assert_eq!(load_key(&dir, &db).unwrap(), k1);
        // База есть, ключа нет — не создаём новый молча.
        std::fs::write(&db, b"x").unwrap();
        std::fs::remove_file(dir.join("key.sec")).unwrap();
        assert!(load_key(&dir, &db).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn device_keeps_its_number() {
        let dir = std::env::temp_dir().join(format!("doska-id-{}", doska_core::new_id().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = load_identity(&dir).unwrap().id;
        assert_eq!(load_identity(&dir).unwrap().id, a);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
