//! Быстрый ввод: дело записывают, не открывая «Доски», — над главным экраном телефона, в окошке по сочетанию клавиш на
//! компьютере и из «Поделиться», в том числе вместе со снимками. Понимается то же, что на странице, а строка ложится на сегодня или куда сказано.

use crate::book::{Book, Colours, Reading};
use crate::clock::Clock;
use crate::edit::{Desk, NewLine, Written};
use crate::parse::Read;
use crate::photos::NewPhoto;
use crate::records::{Ink, Kind};
use crate::words;
use crate::Res;
use jiff::civil::Date;
use kit_core::store::Store;
use serde::{Deserialize, Serialize};

/// Что написано в окошке.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Quick {
    pub text: String,
    /// Ручка в руке.
    pub pen: Ink,
    /// Слова, которые велели оставить текстом.
    pub skip: Vec<String>,
    /// Подсказывать цвет по словам: ручку не выбирали.
    pub guess: bool,
    pub typing: bool,
    /// Остальное из «Поделиться».
    pub note: String,
}

/// Куда легло дело: «Записано: завтра, 15:00».
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Added {
    pub said: String,
    pub day: Option<Date>,
}

impl Quick {
    fn how(&self) -> Reading {
        Reading { was: None, skip: self.skip.clone(), pen: self.pen, guess: self.guess, typing: self.typing }
    }
}

/// Что понятно из написанного.
pub fn read(st: &Store, clock: &Clock, colours: &mut Colours, q: &Quick) -> Res<Read> {
    let book = Book::new(st, clock);
    book.read(&q.text, "", Some(clock.today()), &q.how(), colours.of(&book)?)
}

/// Записывает дело. Пустая строка — ошибка: записывать нечего. Снимки ([`NewPhoto`]) прикрепляются к нему, а одни, без
/// слов, — это заметка «Фото».
pub fn add(st: &mut Store, clock: &Clock, colours: &mut Colours, q: &Quick, photos: &[NewPhoto]) -> Res<Added> {
    if q.text.trim().is_empty() && photos.is_empty() {
        return Err("Нечего записывать".into());
    }
    // К снимку написали только день — это тоже заметка «Фото», но на тот день.
    let bare = !photos.is_empty() && read(st, clock, colours, q)?.text.trim().is_empty();
    let id = crate::new_id()?;
    let today = clock.today();
    let kind = if bare { Kind::Note } else { Kind::Task };
    let new = NewLine { id: id.clone(), day: Some(today), kind, ink: q.pen, note: q.note.clone(), ..NewLine::default() };
    let how = Reading { typing: false, ..q.how() };
    let text = if bare { format!("Фото {}", q.text).trim_end().to_string() } else { q.text.clone() };
    let mut desk = Desk::new(st, clock);
    let (line, wrote) = desk.put_written(Written { id, text, new: Some(new), next: false, how }, colours)?;
    for p in photos {
        desk.put_photo(&line, p)?;
    }
    desk.commit()?;
    let line = Book::new(st, clock).line(&line)?;
    let day = line.as_ref().and_then(|l| l.day);
    let place = match (&wrote.went, line) {
        (Some(w), _) => w.said.clone(),
        (None, Some(l)) => {
            let ink = (l.ink != q.pen).then(|| if l.ink == Ink::Work { "рабочее" } else { "личное" }.to_string());
            [Some("сегодня".to_string()), l.time.map(words::clock), ink].into_iter().flatten().collect::<Vec<_>>().join(", ")
        }
        (None, None) => "сегодня".into(),
    };
    let full = if wrote.full { ". Главных дел на этот день уже три" } else { "" };
    Ok(Added { said: format!("Записано: {place}{full}"), day })
}

/// Присланное из другого приложения: чем станет дело, а что уйдёт в заметку.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shared {
    pub text: String,
    pub note: String,
}

/// Дело длиннее не читается: остальное — в заметке.
const MAX_TITLE: usize = 120;

/// Название — тема письма или страницы, а без неё — первая строка; ссылка и остальной текст — в заметку.
pub fn shared(subject: &str, text: &str) -> Shared {
    let (subject, text) = (one_line(subject), text.trim());
    let link = text.split_whitespace().find(|w| w.starts_with("https://") || w.starts_with("http://"));
    let first = text.lines().map(|l| one_line(&l.split_whitespace().filter(|w| Some(*w) != link).collect::<Vec<_>>().join(" "))).find(|l| !l.is_empty());
    let title = match (subject.is_empty(), first) {
        (false, _) => subject,
        (true, Some(line)) => line,
        // Прислали одну ссылку.
        (true, None) => link.map(|l| format!("Посмотреть {}", host(l))).unwrap_or_default(),
    };
    let short = cut(&title);
    let note = if short == title && one_line(text) == title { String::new() } else { text.to_string() };
    Shared { text: short, note }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn host(link: &str) -> &str {
    let rest = link.split_once("://").map_or(link, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// Обрезает по слову.
fn cut(s: &str) -> String {
    if s.chars().count() <= MAX_TITLE {
        return s.to_string();
    }
    let head: String = s.chars().take(MAX_TITLE - 1).collect();
    let at = head.rfind(' ').filter(|i| *i > head.len() / 2).unwrap_or(head.len());
    format!("{}…", head[..at].trim_end_matches([',', '.', ':', ';', '—', '-', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_page_becomes_a_line_and_a_note() {
        let s = |subject: &str, text: &str| {
            let s = shared(subject, text);
            (s.text, s.note)
        };
        let page = "https://example.com/news/1?utm=2";
        assert_eq!(s("Как утеплить окна", page), ("Как утеплить окна".into(), page.into()));
        assert_eq!(s("", page), ("Посмотреть example.com".into(), page.into()));
        assert_eq!(s("", "https://www.example.com"), ("Посмотреть example.com".into(), "https://www.example.com".into()));
        assert_eq!(s("", &format!("Билеты на поезд {page}")), ("Билеты на поезд".into(), format!("Билеты на поезд {page}")));
        // Просто фраза — вся в деле, заметка не нужна.
        assert_eq!(s("", "  Забрать  заказ\n"), ("Забрать заказ".into(), String::new()));
        assert_eq!(s("Забрать заказ", "Забрать заказ"), ("Забрать заказ".into(), String::new()));
        // Длинное письмо: первая строка — дело, всё целиком — в заметке.
        let long = "Добрый день, просим подтвердить встречу 28 декабря в 11:00 в нашем офисе, взять с собой паспорт и договор, а также копии чертежей и спецификаций.\nС уважением";
        let (text, note) = s("", long);
        assert_eq!((text.as_str(), note.as_str()), ("Добрый день, просим подтвердить встречу 28 декабря в 11:00 в нашем офисе, взять с собой паспорт и договор, а также…", long));
        assert_eq!(s("", " \n "), (String::new(), String::new()));
    }
}
