//! Чтение: страница дня, «Когда-нибудь», недоделанное, сводка по дням.
//!
//! Страница собирается из записей каждый раз: дни ищутся по указателям базы ([`INDEXES`]), которые SQLite ведёт сам, — в
//! том числе для записей, пришедших с другого устройства.

use crate::clock::{add_days, Clock, Hm};
use crate::records::*;
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::calendar;
use kit_core::store::Store;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::HashSet;

/// Указатели по дням: у мест, отметок и следов — `day`, у событий на несколько дней — ещё `until`.
pub(crate) const INDEXES: &str = "
    CREATE INDEX IF NOT EXISTS doska_day ON items(kind, json_extract(body, '$.day')) WHERE deleted = 0;
    CREATE INDEX IF NOT EXISTS doska_until ON items(json_extract(body, '$.until')) WHERE deleted = 0 AND json_extract(body, '$.until') IS NOT NULL;";

/// События, которые начались раньше и ещё идут. Указатель назван прямо: по дню начала SQLite перебирал бы все прошлые
/// страницы (на пяти годах — 20 мс вместо долей миллисекунды).
pub const LONG: &str = "SELECT id, body FROM items INDEXED BY doska_until WHERE deleted = 0 AND kind = 'place'
    AND json_extract(body, '$.until') IS NOT NULL AND json_extract(body, '$.until') >= ?1 AND json_extract(body, '$.day') < ?1";

/// Строка страницы — для экрана.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub id: String,
    /// Страница, на которой строка стоит здесь; `None` — «Когда-нибудь».
    pub day: Option<Date>,
    pub until: Option<Date>,
    pub kind: Kind,
    pub ink: Ink,
    pub text: String,
    /// Местное время.
    pub time: Option<Hm>,
    pub dur: Option<u32>,
    /// Закреплено за поясом: как записано.
    pub zoned: Option<InZone>,
    pub state: Option<State>,
    /// Место среди главных дел: 1–3, 0 — не главное.
    pub top: u8,
    /// Это след: само дело ушло на другую страницу.
    pub moved: Option<Moved>,
    pub note: String,
    pub tags: Vec<String>,
    #[serde(skip)]
    pub order: String,
}

/// Время по часам пояса, за которым закреплено дело.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct InZone {
    pub day: Option<Date>,
    pub time: Hm,
    pub zone: String,
}

/// Куда ушло дело; `None` — в «Когда-нибудь».
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Moved {
    pub to: Option<Date>,
}

/// Страница: события на несколько дней, главные дела, остальное.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    pub day: Option<Date>,
    /// Выходной или праздник.
    pub off: bool,
    /// Рабочий день короче на час.
    pub short: bool,
    pub spans: Vec<Line>,
    pub top: Vec<Line>,
    pub rest: Vec<Line>,
}

impl Page {
    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.spans.iter().chain(&self.top).chain(&self.rest)
    }

    /// Сколько дел сделано и сколько их всего.
    pub fn done(&self) -> (usize, usize) {
        let tasks = || self.lines().filter(|l| l.kind == Kind::Task && l.moved.is_none());
        (tasks().filter(|l| l.state == Some(State::Done)).count(), tasks().count())
    }
}

/// День в календаре: выходной ли и что на нём стоит.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DaySum {
    pub day: Date,
    pub off: bool,
    pub short: bool,
    /// Дела и события дня: чем написано и сделано ли.
    pub dots: Vec<Dot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Dot {
    pub ink: Ink,
    pub done: bool,
}

/// Нерабочий ли день и сокращён ли — по производственному календарю.
pub fn day_kind(day: Date) -> (bool, bool) {
    match kit_core::Date::new(day.year() as i32, day.month() as u32, day.day() as u32) {
        Some(d) => (calendar::is_day_off(d), calendar::is_short(d)),
        None => (false, false),
    }
}

/// Записи и часы: всё, что нужно, чтобы показать страницу.
#[derive(Clone, Copy)]
pub struct Book<'a> {
    pub st: &'a Store,
    pub clock: &'a Clock,
}

impl<'a> Book<'a> {
    pub fn new(st: &'a Store, clock: &'a Clock) -> Book<'a> {
        Book { st, clock }
    }

    pub(crate) fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Res<Option<T>> {
        // Запись, которую эта версия не понимает, — как будто её нет.
        Ok(self.st.get::<serde_json::Value>(kind, id).map_err(text)?.and_then(|v| serde_json::from_value(v).ok()))
    }

    fn rows<T: DeserializeOwned>(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Res<Vec<(String, T)>> {
        let mut st = self.st.conn().prepare_cached(sql).map_err(text)?;
        let rows = st.query_map(params, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(text)?;
        let mut out = Vec::new();
        for row in rows {
            let (id, body) = row.map_err(text)?;
            if let Ok(v) = serde_json::from_str(&body) {
                out.push((id, v));
            }
        }
        Ok(out)
    }

    /// Где строка стоит здесь: дело с поясом — по местным часам.
    pub(crate) fn here(&self, p: &Place) -> (Option<Date>, Option<Hm>) {
        match (p.day, p.time, &p.zone) {
            (Some(day), Some(time), Some(zone)) => {
                let (day, time) = self.clock.from_zone(day, time, zone);
                (Some(day), Some(time))
            }
            _ => (p.day, p.time),
        }
    }

    /// Места строк с `from` по `to`, в том числе событий, которые начались раньше.
    fn places(&self, from: Date, to: Date) -> Res<Vec<(String, Place)>> {
        // На день шире: дело с поясом здесь может стоять на соседней странице.
        let (a, b) = (add_days(from, -1).to_string(), add_days(to, 1).to_string());
        let mut out: Vec<(String, Place)> =
            self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') BETWEEN ?1 AND ?2", &[&a, &b])?;
        let seen: HashSet<String> = out.iter().map(|(id, _)| id.clone()).collect();
        let long: Vec<(String, Place)> = self.rows(LONG, &[&from.to_string()])?;
        out.extend(long.into_iter().filter(|(id, _)| !seen.contains(id)));
        Ok(out)
    }

    /// Строка по записям; `None` — удалена или без текста.
    fn build(&self, id: &str, p: &Place) -> Res<Option<Line>> {
        if self.get::<Gone>(GONE, id)?.is_some() {
            return Ok(None);
        }
        let Some(item) = self.get::<Item>(ITEM, id)? else { return Ok(None) };
        let (day, time) = self.here(p);
        let zoned = match (p.time, &p.zone) {
            (Some(time), Some(zone)) => Some(InZone { day: p.day, time, zone: zone.clone() }),
            _ => None,
        };
        Ok(Some(Line {
            id: id.to_string(),
            day,
            until: p.until.filter(|u| p.day.is_some_and(|d| *u > d)),
            kind: item.kind,
            ink: item.ink,
            text: item.text,
            time,
            dur: p.dur,
            zoned,
            state: self.get::<Mark>(MARK, id)?.map(|m| m.state),
            top: 0,
            moved: None,
            note: self.get::<Note>(NOTE, id)?.map(|n| n.text).unwrap_or_default(),
            tags: item.tags,
            order: p.order.clone(),
        }))
    }

    /// Строка по номеру: где бы она ни стояла.
    pub fn line(&self, id: &str) -> Res<Option<Line>> {
        let Some(p) = self.get::<Place>(PLACE, id)? else { return Ok(None) };
        let Some(mut line) = self.build(id, &p)? else { return Ok(None) };
        if let Some(day) = line.day {
            line.top = self.slot_of(day, id)?.unwrap_or(0);
        }
        Ok(Some(line))
    }

    /// Номер места, на котором дело главное.
    pub(crate) fn slot_of(&self, day: Date, id: &str) -> Res<Option<u8>> {
        for n in 1..=TOPS {
            if self.get::<Top>(TOP, &top_id(day, n))?.is_some_and(|t| t.line == id) {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }

    /// Страница дня; `None` — «Когда-нибудь».
    pub fn page(&self, day: Option<Date>) -> Res<Page> {
        let places = match day {
            Some(d) => self.places(d, d)?,
            None => self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') IS NULL", &[])?,
        };
        let mut lines = Vec::new();
        for (id, p) in &places {
            let (at, _) = self.here(p);
            let covers = at == day || matches!((at, p.until, day), (Some(a), Some(u), Some(d)) if a <= d && d <= u);
            if covers {
                lines.extend(self.build(id, p)?);
            }
        }
        let (mut off, mut short) = (false, false);
        if let Some(d) = day {
            (off, short) = day_kind(d);
            for n in 1..=TOPS {
                let Some(t) = self.get::<Top>(TOP, &top_id(d, n))? else { continue };
                if let Some(l) = lines.iter_mut().find(|l| l.id == t.line && l.top == 0 && l.kind == Kind::Task && l.until.is_none()) {
                    l.top = n;
                }
            }
            lines.extend(self.traces(d)?);
        }
        lines.sort_by(by_order);
        let (spans, lines): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.until.is_some());
        let (mut top, rest): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.top > 0);
        top.sort_by_key(|l| l.top);
        Ok(Page { day, off, short, spans, top, rest: self.by_clock(rest) })
    }

    /// Следы дел, ушедших с этой страницы.
    fn traces(&self, day: Date) -> Res<Vec<Line>> {
        let rows: Vec<(String, Trace)> = self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'trace' AND json_extract(body, '$.day') = ?1", &[&day.to_string()])?;
        let mut out = Vec::new();
        for (_, t) in rows {
            let Some(line) = self.line(&t.line)? else { continue };
            // Дело вернулось на эту страницу — следа не нужно.
            if line.day == Some(day) {
                continue;
            }
            let moved = Some(Moved { to: line.day });
            out.push(Line { day: Some(day), until: None, time: t.time, dur: None, zoned: None, state: None, top: 0, moved, note: String::new(), order: t.order, ..line });
        }
        Ok(out)
    }

    /// Дела со временем стоят по часам, остальные — где поставили: время занимает те же места, что занимали эти дела.
    fn by_clock(&self, lines: Vec<Line>) -> Vec<Line> {
        let mut timed: Vec<Line> = lines.iter().filter(|l| l.time.is_some()).cloned().collect();
        timed.sort_by_key(|l| l.time.map(|t| self.clock.rank(t)));
        let mut timed = timed.into_iter();
        lines.into_iter().map(|l| if l.time.is_some() { timed.next().unwrap_or(l) } else { l }).collect()
    }

    /// Недоделанное с прошлых страниц, по порядку страниц. Страницы раньше [`Book::settled`] уже разобраны.
    pub fn leftovers(&self) -> Res<Vec<Line>> {
        let today = self.clock.today();
        let from = self.settled()?;
        let a = from.map_or_else(String::new, |d| add_days(d, -1).to_string());
        let rows: Vec<(String, Place)> = self.rows(
            "SELECT p.id, p.body FROM items p WHERE p.deleted = 0 AND p.kind = 'place' AND json_extract(p.body, '$.day') BETWEEN ?1 AND ?2
               AND NOT EXISTS(SELECT 1 FROM items m WHERE m.kind = 'mark' AND m.id = p.id AND m.deleted = 0)
               AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = p.id AND g.deleted = 0)",
            &[&a, &today.to_string()],
        )?;
        let mut out = Vec::new();
        for (id, p) in &rows {
            let Some(day) = self.here(p).0 else { continue };
            if day < today && from.is_none_or(|f| day >= f) && p.until.is_none() {
                out.extend(self.build(id, p)?.filter(|l| l.kind == Kind::Task));
            }
        }
        out.sort_by(|a, b| a.day.cmp(&b.day).then_with(|| by_order(a, b)));
        Ok(out)
    }

    /// Недоделанное до этого дня уже разобрано: больше о нём не спрашиваем.
    pub fn settled(&self) -> Res<Option<Date>> {
        self.get(SETTING, crate::edit::SETTLED)
    }

    /// Что стоит по дням с `from` по `to` — для календаря и недели. Заметки и следы не считаются.
    pub fn days(&self, from: Date, to: Date) -> Res<Vec<DaySum>> {
        let mut lines = Vec::new();
        for (id, p) in &self.places(from, to)? {
            lines.extend(self.build(id, p)?.filter(|l| l.kind != Kind::Note));
        }
        lines.sort_by(by_order);
        let mut out = Vec::new();
        let mut day = from;
        while day <= to && out.len() < 400 {
            let (off, short) = day_kind(day);
            let on = |l: &&Line| l.day == Some(day) || matches!((l.day, l.until), (Some(a), Some(u)) if a <= day && day <= u);
            let dots = lines.iter().filter(on).map(|l| Dot { ink: l.ink, done: l.state.is_some() }).collect();
            out.push(DaySum { day, off, short, dots });
            day = add_days(day, 1);
        }
        Ok(out)
    }

    /// Сколько строк и сколько страниц с ними — для сведений о резервной копии.
    pub fn count(st: &Store) -> Res<(u64, u64)> {
        let one = |sql: &str| st.conn().query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n.max(0) as u64).map_err(text);
        let lines = one("SELECT count(*) FROM items i WHERE i.kind = 'item' AND i.deleted = 0 AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = i.id AND g.deleted = 0)")?;
        let days = one("SELECT count(DISTINCT json_extract(body, '$.day')) FROM items WHERE deleted = 0 AND kind = 'place'")?;
        Ok((lines, days))
    }

    /// С какого часа начинается новый день (0–5).
    pub fn day_start(st: &Store) -> u8 {
        st.get::<u8>(SETTING, crate::edit::DAY_START).ok().flatten().unwrap_or(0).min(5)
    }

    /// Удалённое за последние 30 дней: последнее — первым.
    pub fn deleted(&self) -> Res<Vec<Deleted>> {
        let rows: Vec<(String, Gone)> = self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'gone'", &[])?;
        let mut out = Vec::new();
        for (id, g) in rows {
            let Ok(at) = g.at.parse::<jiff::ZonedDateTime>() else { continue };
            let days = (self.clock.now.as_second() - at.timestamp().as_second()) / 86_400;
            let Some(item) = self.get::<Item>(ITEM, &id)?.filter(|_| days < KEEP_DELETED) else { continue };
            let day = self.get::<Place>(PLACE, &id)?.and_then(|p| self.here(&p).0);
            out.push(Deleted { id, text: item.text, ink: item.ink, day, at: at.timestamp().as_second() });
        }
        out.sort_by_key(|d| -d.at);
        Ok(out)
    }
}

/// Сколько дней удалённое можно вернуть.
const KEEP_DELETED: i64 = 30;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Deleted {
    pub id: String,
    pub text: String,
    pub ink: Ink,
    pub day: Option<Date>,
    /// Когда удалили: секунды Unix.
    pub at: i64,
}

/// По месту на странице; одинаковые места (их выбрали на двух устройствах) — по номеру строки.
pub(crate) fn by_order(a: &Line, b: &Line) -> Ordering {
    (&a.order, &a.id).cmp(&(&b.order, &b.id))
}
