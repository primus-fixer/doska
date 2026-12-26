//! Уведомления Windows: с кнопками и меткой — по ней уведомление заменяют и убирают.
//!
//! Нажатия Windows передаёт через COM (`INotificationActivationCallback`): так кнопки работают и в центре уведомлений, и когда
//! «Доска» уже закрыта, — тогда Windows запускает её значком рядом с часами и нажатие приходит ей. Как «Доску» запустить,
//! записано в реестре у пользователя (`register`), каждый раз заново: программу могли переставить в другую папку.
//!
//! В Linux (разработка) уведомления пишутся в журнал.

use doska_core::remind::Notice;
use tauri::AppHandle;

/// Имя «Доски» для Windows — как у ярлыка, который ставит установщик.
#[cfg_attr(not(windows), allow(dead_code))]
pub const APP_ID: &str = "io.github.primusfixer.doska";
/// Номер, по которому Windows находит, кому отдать нажатие. Не меняется: он записан в реестре на компьютерах.
#[cfg_attr(not(windows), allow(dead_code))]
pub const CLSID: &str = "{75d29b27-9ba8-442b-b32e-39ebfa8fa891}";

/// Готовит уведомления: до первого показа.
pub fn start(app: &AppHandle) {
    #[cfg(windows)]
    win::start(app);
    #[cfg(not(windows))]
    let _ = app;
}

pub fn show(app: &AppHandle, n: &Notice) {
    #[cfg(windows)]
    win::said(win::show(n), "показать");
    #[cfg(not(windows))]
    eprintln!("уведомление: {}", xml(n));
    let _ = app;
}

/// Убирает уведомления с этими метками, где бы они ни были.
pub fn drop(tags: &[String]) {
    #[cfg(windows)]
    tags.iter().for_each(|t| win::said(win::drop(t), "убрать"));
    #[cfg(not(windows))]
    let _ = tags;
}

/// Нажатие: действие, метка уведомления и его страница.
#[cfg_attr(not(windows), allow(dead_code))]
fn pressed(app: &AppHandle, words: &str) {
    let mut it = words.splitn(3, '|');
    let (act, tag, day) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
    match act {
        "" | "open" => crate::open_page(app, day, ""),
        // «Разобрать» — недоделанное с прошлых дней.
        "sort" => crate::open_page(app, day, "left"),
        // «Итоги» недели или месяца, которые кончаются.
        "stats_week" | "stats_month" => crate::open_page(app, day, act),
        _ => crate::ring::pressed(app, act, tag),
    }
}

/// Разметка уведомления.
fn xml(n: &Notice) -> String {
    let safe = |s: &str| {
        let s: String = s.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    };
    let args = |act: &str| safe(&format!("{act}|{}|{}", n.tag, n.day));
    let text = if n.text.is_empty() { String::new() } else { format!("<text>{}</text>", safe(&n.text)) };
    let buttons: String = n.buttons.iter().map(|b| format!(r#"<action activationType="background" content="{}" arguments="{}"/>"#, safe(&b.label), args(&b.act))).collect();
    let actions = if buttons.is_empty() { String::new() } else { format!("<actions>{buttons}</actions>") };
    // Напоминание с кнопками ждёт на экране, пока на него не ответят; остальное уходит само.
    let stay = if n.quiet || n.buttons.is_empty() || matches!(n.tag.as_str(), "morning" | "evening") { "" } else { r#" scenario="reminder""# };
    let audio = if n.quiet { r#"<audio silent="true"/>"# } else { r#"<audio src="ms-winsoundevent:Notification.Reminder"/>"# };
    format!(r#"<toast launch="{}"{stay}><visual><binding template="ToastGeneric"><text>{}</text>{text}</binding></visual>{actions}{audio}</toast>"#, args("open"), safe(&n.title))
}

#[cfg(windows)]
mod win {
    use super::{xml, APP_ID, CLSID};
    use doska_core::remind::Notice;
    use std::ffi::c_void;
    use std::path::Path;
    use std::sync::OnceLock;
    use tauri::{AppHandle, Manager};
    use windows::core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, HSTRING, PCWSTR};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::{DateTime, IReference, PropertyValue};
    use windows::Win32::Foundation::CLASS_E_NOAGGREGATION;
    use windows::Win32::System::Com::{CoInitializeEx, CoRegisterClassObject, IClassFactory, IClassFactory_Impl, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, REGCLS_MULTIPLEUSE};
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows::Win32::UI::Notifications::{INotificationActivationCallback, INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// Не вышло — в журнал: «Доска» работает и без уведомлений.
    pub fn said(done: Result<()>, what: &str) {
        if let Err(e) = done {
            eprintln!("уведомление не получилось {what}: {e}");
        }
    }

    #[implement(INotificationActivationCallback)]
    struct Pressed;

    impl INotificationActivationCallback_Impl for Pressed_Impl {
        fn Activate(&self, _app: &PCWSTR, words: &PCWSTR, _typed: *const NOTIFICATION_USER_INPUT_DATA, _count: u32) -> Result<()> {
            // SAFETY: строку даёт Windows, она с нулём на конце и живёт весь вызов.
            let words = unsafe { words.to_string() }.unwrap_or_default();
            if let Some(app) = APP.get() {
                let app = app.clone();
                // Windows ждать не заставляем: база может быть занята.
                std::thread::spawn(move || super::pressed(&app, &words));
            }
            Ok(())
        }
    }

    #[implement(IClassFactory)]
    struct Factory;

    impl IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, object: *mut *mut c_void) -> Result<()> {
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let callback: INotificationActivationCallback = Pressed.into();
            // SAFETY: `iid` и `object` даёт COM по правилам IClassFactory.
            unsafe { callback.query(iid, object) }.ok()
        }

        fn LockServer(&self, _lock: BOOL) -> Result<()> {
            Ok(())
        }
    }

    fn write(key: &str, name: Option<&str>, value: &str) -> Result<()> {
        let (key, name, value) = (HSTRING::from(format!(r"Software\Classes\{key}")), name.map(HSTRING::from), HSTRING::from(value));
        let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
        // SAFETY: строка с нулём на конце, длина — в байтах вместе с ним.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(value.as_ptr().cast()), (value.len() as u32 + 1) * 2) }.ok()
    }

    /// Как «Доска» называется в уведомлениях и как её запустить, если нажали, когда она закрыта.
    fn register(icon: &Path) -> Result<()> {
        let app = format!(r"AppUserModelId\{APP_ID}");
        write(&app, Some("DisplayName"), "Доска")?;
        write(&app, Some("IconUri"), &icon.to_string_lossy())?;
        write(&app, Some("CustomActivator"), CLSID)?;
        let exe = std::env::current_exe().unwrap_or_default();
        write(&format!(r"CLSID\{CLSID}\LocalServer32"), None, &format!("\"{}\" {}", exe.display(), kit_tauri::tray::HIDDEN))
    }

    pub fn start(app: &AppHandle) {
        let _ = APP.set(app.clone());
        let icon = app.path().app_data_dir().unwrap_or_default().join("icon.png");
        let _ = std::fs::write(&icon, include_bytes!("../icons/128x128.png"));
        said(register(&icon), "записать в реестр");
        std::thread::spawn(|| {
            let id = GUID::try_from(CLSID.trim_matches(['{', '}'])).unwrap_or_default();
            let factory: IClassFactory = Factory.into();
            // SAFETY: у этого потока свой COM; он не кончается, пока работает «Доска», поэтому и класс всегда на месте.
            let done = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().and_then(|_| CoRegisterClassObject(&id, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)) };
            said(done.map(|_| ()), "связать с кнопками");
            loop {
                std::thread::park();
            }
        });
    }

    pub fn show(n: &Notice) -> Result<()> {
        let page = XmlDocument::new()?;
        page.LoadXml(&HSTRING::from(xml(n)))?;
        let toast = ToastNotification::CreateToastNotification(&page)?;
        toast.SetTag(&HSTRING::from(&n.tag))?;
        toast.SetGroup(&HSTRING::from("doska"))?;
        if n.tag == "said" {
            // Ответ на кнопку в центре уведомлений не копится.
            toast.SetExpirationTime(&soon(10)?)?;
        }
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
    }

    pub fn drop(tag: &str) -> Result<()> {
        ToastNotificationManager::History()?.RemoveGroupedTagWithId(&HSTRING::from(tag), &HSTRING::from("doska"), &HSTRING::from(APP_ID))
    }

    /// Момент через `secs` секунд: Windows считает десятые доли микросекунды с 1601 года.
    fn soon(secs: u64) -> Result<IReference<DateTime>> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        PropertyValue::CreateDateTime(DateTime { UniversalTime: ((now + secs + 11_644_473_600) * 10_000_000) as i64 })?.cast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use doska_core::remind::Button;

    #[test]
    fn the_words_are_safe_for_windows() {
        let n = Notice {
            tag: "0f/2026-12-25".into(),
            title: "Счёт <№5> & «акт»".into(),
            text: "Сегодня в 16:00.\nВзять \"папку\"".into(),
            cover: String::new(),
            at: 0,
            day: "2026-12-25".parse().unwrap(),
            buttons: vec![Button { act: "done".into(), label: "Сделано".into() }],
            quiet: false,
        };
        let page = xml(&n);
        assert!(page.contains("<text>Счёт &lt;№5&gt; &amp; «акт»</text><text>Сегодня в 16:00.\nВзять &quot;папку&quot;</text>"), "{page}");
        assert!(page.contains(r#"content="Сделано" arguments="done|0f/2026-12-25|2026-12-25""#) && page.contains(r#"launch="open|0f/2026-12-25|2026-12-25" scenario="reminder""#), "{page}");
        // Ответ на кнопку — без звука и сам уходит с экрана.
        let page = xml(&Notice { quiet: true, tag: "said".into(), ..n });
        assert!(!page.contains("scenario") && page.contains(r#"silent="true""#), "{page}");
    }
}
