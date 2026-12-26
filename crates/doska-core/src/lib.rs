//! Ядро «Доски»: записи и чем «Доска» отличается от других приложений на общем модуле kit.
//!
//! Хранилище записей (журнал «вид, номер, содержимое»), обмен по Wi-Fi, облако и формат копий — общие,
//! из kit (`kit_core::store`, `lan`, `cloud`, `backup`). Здесь — название, порты, метки и имена файлов.
//!
//! **Строки ниже у выпущенного приложения не меняются:** с другими метками и портами устройства перестанут
//! узнавать друг друга, облако и резервные копии — открываться. Проверка `strings_are_kept` падает, если их тронуть.
//!
//! Страница дня: записи — [`records`], чтение — [`book`], правки и «Вернуть» — [`edit`], место строки — [`order`],
//! часы и пояса — [`clock`], правила повторов — [`repeat`], разбор строки — [`parse`], цвет по словам — [`ink`], метки —
//! [`tags`], даты словами — [`words`], наборы — [`sets`], поиск — [`find`], фильтр — [`filter`], итоги — [`stats`],
//! напоминания — [`remind`], виджеты телефона — [`glance`], быстрый ввод — [`quick`], привычки — [`habits`], фото —
//! [`photos`], коннектор Claude — [`mcp`], а что он делал — [`journal`].

use std::path::Path;

pub mod book;
pub mod clock;
pub mod edit;
pub mod filter;
pub mod find;
pub mod glance;
pub mod habits;
pub mod ink;
pub mod journal;
pub mod mcp;
pub mod order;
pub mod parse;
pub mod photos;
pub mod quick;
pub mod records;
pub mod remind;
pub mod repeat;
pub mod sets;
pub mod stats;
pub mod tags;
pub mod words;

/// Ошибки ядра — фразами для экрана.
pub type Res<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub use jiff::civil::Date;
pub use kit_core::store::{Event, EventBody, Store};

/// Как «Доска» называется в сообщениях.
pub const NAMES: kit_core::AppNames = kit_core::AppNames { id: "doska", name: "Доска", name_acc: "Доску", name_gen: "Доски", feminine: true };

/// Версия — уходит другим устройствам при обмене.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Вложения записей — снимки: JPEG целиком и маленький, оба названы в записи о фото.
pub static BLOBS: kit_core::store::Blobs = kit_core::store::Blobs { max: photos::MAX_BYTES, check: photos::fits, refs: &["photo/$.photo", "photo/$.small"] };

/// Обмен записями между устройствами: версия; больших файлов кусками нет.
pub const PROFILE: kit_core::sync::Profile = kit_core::sync::Profile { version: APP_VERSION, files_flag: false, old_peer: "", chunked_since: None };

/// Связь по Wi-Fi: свои порты и метки, чтобы приложения на kit в одной сети не мешали друг другу.
pub const LAN: kit_core::lan::Lan = kit_core::lan::Lan {
    names: NAMES,
    profile: &PROFILE,
    tcp_port: 47530,
    discovery_port: 47531,
    magic: *b"DSKL",
    query_magic: *b"DSKQ",
    answer_magic: *b"DSKA",
    joiner: b"doska-joiner",
    host: b"doska-host",
    personal: b"doska-lan",
    not_ours: "это не «Доска»",
    qr_scheme: "doska://pair?",
    qr_version: 1,
};

/// Облако: файл ключа, метка файлов и расширения.
pub static CLOUD: kit_core::cloud::Format = kit_core::cloud::Format {
    names: NAMES,
    key_file: "doska.key",
    magic: *b"DSKC",
    events_ext: ".dev",
    // Номера событий в базе — i64.
    max_seq: i64::MAX as u64,
    blobs: kit_core::cloud::Blobs { ext: ".dbl", max_file: photos::MAX_BYTES + 64 * 1024, what: "снимок", this: "этот снимок", of: "снимка", feminine: false, check: photos::fits },
    files: None,
};

/// Резервная копия: метка в начале файла, расширение и слова-пароли, которые перебирают первыми.
/// Пароль копий нужен и облаку: из него выводится ключ облака.
pub const BACKUP: kit_core::backup::Format = kit_core::backup::Format { magic: b"DOSKAXBK", ext: "doska", names: NAMES, common: &["doska", "доска"], records: &[] };

/// Открывает зашифрованную базу «Доски». `device` — номер этого устройства.
pub fn open(path: &Path, key: &[u8; 32], device: &str) -> Res<Store> {
    let store = Store::open(path, key, device, &BLOBS).map_err(|e| match e {
        kit_core::db::Open::WrongKey => "ключ не подходит к базе — восстановите файл key.sec или резервную копию".to_string(),
        kit_core::db::Open::Db(e) => format!("база не открылась: {e}"),
    })?;
    store.conn().execute_batch(book::INDEXES).and_then(|_| store.conn().execute_batch(journal::TABLE)).map_err(text)?;
    Ok(store)
}

/// Новый номер записи или устройства: 16 шестнадцатеричных знаков.
pub fn new_id() -> Result<String, String> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).map_err(|e| format!("генератор случайных чисел: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Строки, которые у выпущенного приложения менять нельзя.
    #[test]
    fn strings_are_kept() {
        assert_eq!(NAMES.id, "doska");
        assert_eq!((LAN.tcp_port, LAN.discovery_port), (47530, 47531));
        assert_eq!(&LAN.magic, b"DSKL");
        assert_eq!(LAN.personal, b"doska-lan");
        assert_eq!(CLOUD.key_file, "doska.key");
        assert_eq!(&CLOUD.magic, b"DSKC");
        assert_eq!(BACKUP.magic, b"DOSKAXBK");
    }

    #[test]
    fn records_live_in_the_store() {
        let dir = std::env::temp_dir().join(format!("doska-core-{}", new_id().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = open(&dir.join("doska.db"), &[9u8; 32], "aaaa").unwrap();
        store.put("setting", "view", &"list").unwrap();
        assert_eq!(store.get::<String>("setting", "view").unwrap().as_deref(), Some("list"));
        drop(store);
        assert!(open(&dir.join("doska.db"), &[8u8; 32], "aaaa").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_are_random_hex() {
        let a = new_id().unwrap();
        assert_eq!(a.len(), 16);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(a, new_id().unwrap());
    }
}
