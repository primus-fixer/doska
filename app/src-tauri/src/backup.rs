//! Резервные копии: пароль копий, папка, автокопии и восстановление из файла — общие, из kit
//! (`kit_tauri::backup`). Своё у «Доски» — формат файла (`doska_core::BACKUP`), что посчитать в копии и
//! где лежит общая запись «когда была последняя копия».

use doska_core::book::Book;
use doska_core::Store;
use kit_core::backup::journal::Counts;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

kit_tauri::backup_commands!(Store);

/// Копии в приложении — состояние для `app.manage`.
pub type Copies = kit_tauri::backup::Copies<Store>;

/// Когда и где была последняя копия — общая настройка всех устройств.
const LAST: &str = "backup.last";

/// Что посчитать в копии: пока всё по нулям, автокопия не делается. Слова — на экране (`screens/Backup.tsx`).
fn counts(st: &Store) -> Counts {
    let (lines, days) = Book::count(st).unwrap_or_default();
    let habits = doska_core::habits::count(st).unwrap_or_default();
    let photos = doska_core::photos::count(st).unwrap_or_default();
    Counts::of([("lines", lines), ("days", days), ("habits", habits), ("photos", photos)])
}

pub fn copies(store: Arc<Mutex<Store>>, device: String) -> Copies {
    let cfg = kit_tauri::backup::Settings {
        backup: &doska_core::BACKUP,
        cloud: Some(&doska_core::CLOUD),
        version: crate::APP_VERSION,
        device,
        counts,
        last: |st| st.get::<String>("setting", LAST).ok().flatten(),
        set_last: |st, v| st.put("setting", LAST, &v),
    };
    Copies::new(cfg, store, || ())
}

/// Автокопии на компьютере.
pub fn start(app: AppHandle) {
    kit_tauri::backup::start::<_, Store>(app);
}
