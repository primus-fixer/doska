//! Фото к строкам. Снимок уменьшает экран (или приёмник «Поделиться» на телефоне), здесь он хранится: целиком и маленький —
//! для страницы. Сами снимки — вложения хранилища kit: зашифрованы вместе с базой, ходят обменом и попадают в копии. В записи
//! ([`PHOTO`]) — только их номера, поэтому страница открывается так же быстро, как без фото.
//!
//! Удалённый снимок лежит ещё сутки, чтобы сработало «Вернуть», а снимки удалённой строки — столько же, сколько её можно
//! вернуть. Чистит [`sweep`].

use crate::book::{Book, KEEP_DELETED};
use crate::clock::Clock;
use crate::edit::{Change, Desk};
use crate::order;
use crate::records::*;
use crate::{text, Res};
use kit_core::store::Store;
use serde::Serialize;
use std::collections::BTreeMap;

/// Больше фото у одной строки не нужно, а базе тяжело.
pub const MAX_PHOTOS: usize = 10;
/// Снимок в 1600 точек весит 200–400 КБ, самый подробный — вдвое больше.
pub const MAX_BYTES: usize = 3 * 1024 * 1024;
pub const MIME: &str = "image/jpeg";
/// Сколько секунд живёт снимок, на который никто не ссылается.
const KEEP_LOOSE: i64 = 24 * 3600;

/// Фото строки — для экрана: `photo` и `small` — номера вложений.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shot {
    pub id: String,
    pub photo: String,
    pub small: String,
    pub w: u32,
    pub h: u32,
    pub size: u64,
}

/// Новое фото: оба снимка — JPEG. Номер даёт экран.
#[derive(Clone, Debug, Default)]
pub struct NewPhoto {
    pub id: String,
    pub full: Vec<u8>,
    pub small: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// Сколько фото у всех строк — для сведений о копии и о том, сколько они занимают.
pub fn count(st: &Store) -> Res<u64> {
    st.conn().query_row("SELECT count(*) FROM items WHERE kind = 'photo' AND deleted = 0", [], |r| r.get::<_, i64>(0)).map(|n| n.max(0) as u64).map_err(text)
}

/// Подходит ли вложение: JPEG не больше предела.
pub fn fits(mime: &str, data: &[u8]) -> bool {
    data.len() <= MAX_BYTES && kit_core::store::is_jpeg(mime, data)
}

impl Book<'_> {
    pub(crate) fn photos(&self, line: &str) -> Res<Vec<Shot>> {
        let mut out: Vec<(String, Shot)> = Vec::new();
        for (key, v) in self.under(PHOTO, line)? {
            let (Some((of, id)), Ok(p)) = (split_sub(&key), serde_json::from_value::<Photo>(v)) else { continue };
            // У серии фото нет: они у её дней.
            if of == line {
                out.push((p.order, Shot { id: id.into(), photo: p.photo, small: p.small, w: p.w, h: p.h, size: p.size }));
            }
        }
        out.sort_by(|a, b| (&a.0, &a.1.id).cmp(&(&b.0, &b.1.id)));
        Ok(out.into_iter().map(|(_, s)| s).collect())
    }
}

impl Desk<'_> {
    pub fn photo_add(&mut self, line: &str, new: &NewPhoto) -> Res<Change> {
        self.put_photo(line, new)?;
        self.commit()
    }

    pub(crate) fn put_photo(&mut self, line: &str, new: &NewPhoto) -> Res<()> {
        self.place(line)?;
        if new.id.is_empty() || new.id.len() > 16 || !new.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("неверный номер фото".into());
        }
        let all = self.book().under(PHOTO, line)?;
        if all.len() >= MAX_PHOTOS {
            return Err(format!("У одной строки — не больше {MAX_PHOTOS} фото"));
        }
        let last = all.iter().filter_map(|(_, v)| v.get("order")?.as_str()).max();
        let order = order::between(last, None);
        let photo = self.put_blob(MIME, &new.full)?;
        let small = self.put_blob(MIME, &new.small)?;
        self.set(PHOTO, &sub_id(line, &new.id), &Photo { photo, small, w: new.w, h: new.h, size: new.full.len() as u64, order, rest: Rest::new() })
    }

    pub fn photo_remove(&mut self, line: &str, id: &str) -> Res<Change> {
        self.unset(PHOTO, &sub_id(line, id))?;
        self.commit()
    }
}

/// Чистка — при запуске и раз в день: фото строк, которые уже не вернуть, и снимки, на которые никто не ссылается. Сколько
/// снимков убрано.
pub fn sweep(st: &mut Store, clock: &Clock) -> Res<usize> {
    let mut gone = Vec::new();
    {
        let book = Book::new(st, clock);
        let mut lines: BTreeMap<String, bool> = BTreeMap::new();
        for (key, _) in book.range(PHOTO, "", "~")? {
            let Some((line, _)) = split_sub(&key) else { continue };
            let over = match lines.get(line) {
                Some(over) => *over,
                None => {
                    let over = long_gone(&book, line)?;
                    lines.insert(line.into(), over);
                    over
                }
            };
            if over {
                gone.push(key);
            }
        }
    }
    if !gone.is_empty() {
        let mut desk = Desk::new(st, clock);
        for key in gone {
            desk.unset(PHOTO, &key)?;
        }
        desk.commit()?;
    }
    st.sweep_blobs(KEEP_LOOSE).map_err(text)
}

/// Строку удалили так давно, что её уже не вернуть.
fn long_gone(book: &Book, line: &str) -> Res<bool> {
    if book.line(line)?.is_some() {
        return Ok(false);
    }
    // Один день повтора, «это и следующие» с какого-то дня — или обычная строка.
    let mut found: Vec<Gone> = book.get(GONE, line)?.into_iter().collect();
    if let Some((series, day)) = split_day(line) {
        found.extend(book.under(GONE, series)?.into_iter().filter(|(id, _)| split_since(id).is_some_and(|(_, from)| from <= day)).filter_map(|(_, v)| serde_json::from_value(v).ok()));
    }
    let days = |g: &Gone| g.at.parse::<jiff::ZonedDateTime>().map_or(0, |at| (book.clock.now.as_second() - at.timestamp().as_second()) / 86_400);
    Ok(!found.is_empty() && found.iter().all(|g| days(g) > KEEP_DELETED))
}
