//! Чтение: страница дня, «Когда-нибудь», недоделанное, сводка по дням.
//!
//! Страница собирается из записей каждый раз: дни ищутся по указателям базы ([`INDEXES`]), которые SQLite ведёт сам, — в
//! том числе для записей, пришедших с другого устройства. Повторы в базе не размножены: дни каждой серии считаются здесь.

use crate::clock::{add_days, days_between, Clock, Hm};
use crate::ink::{self, Seen};
use crate::parse::{self, Ctx, Part, Read, What};
use crate::photos::Shot;
use crate::records::*;
use crate::repeat::Rule;
use crate::tags::{self, Tag};
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::calendar;
use kit_core::store::Store;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Указатели по дням: у мест, отметок и следов — `day`, у событий на несколько дней — ещё `until`. Потом тексты, что
/// поменялись недавно, — по ним подсказывают цвет, — и строки с метками.
pub(crate) const INDEXES: &str = "
    CREATE INDEX IF NOT EXISTS doska_day ON items(kind, json_extract(body, '$.day')) WHERE deleted = 0;
    CREATE INDEX IF NOT EXISTS doska_until ON items(json_extract(body, '$.until')) WHERE deleted = 0 AND json_extract(body, '$.until') IS NOT NULL;
    CREATE INDEX IF NOT EXISTS doska_words ON items(lamport) WHERE kind = 'item';
    CREATE INDEX IF NOT EXISTS doska_tags ON items(json_extract(body, '$.tags'), id) WHERE deleted = 0 AND kind = 'item' AND json_extract(body, '$.tags') IS NOT NULL;";

/// События, которые начались раньше и ещё идут. Указатель назван прямо: по дню начала SQLite перебирал бы все прошлые
/// страницы (на пяти годах — 20 мс вместо долей миллисекунды).
pub const LONG: &str = "SELECT id, body FROM items INDEXED BY doska_until WHERE deleted = 0 AND kind = 'place'
    AND json_extract(body, '$.until') IS NOT NULL AND json_extract(body, '$.until') >= ?1 AND json_extract(body, '$.day') < ?1";

/// Метки всех строк. Указатель назван прямо: без него читались бы все тексты.
pub const TAGS: &str = "SELECT json_extract(body, '$.tags') FROM items i INDEXED BY doska_tags WHERE deleted = 0 AND kind = 'item' AND json_extract(body, '$.tags') IS NOT NULL
    AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = i.id AND g.deleted = 0)";

/// Тексты, которые поменялись после правки `?1`: последние — первыми.
pub const WORDS: &str = "SELECT id, CASE WHEN deleted = 0 THEN body END, lamport FROM items INDEXED BY doska_words
    WHERE kind = 'item' AND lamport > ?1 AND id NOT GLOB '*@*' ORDER BY lamport DESC LIMIT 3000";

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
    /// За сколько минут напомнить; `None` — как в общей настройке.
    pub remind: Option<Vec<u32>>,
    pub tags: Vec<String>,
    /// Подпункты дела, по порядку.
    pub subs: Vec<Point>,
    /// К какому повтору относится строка.
    pub repeat: Option<Every>,
    /// Фото, по порядку; у повтора — только этого дня.
    pub photos: Vec<Shot>,
    #[serde(skip)]
    pub order: String,
}

impl Line {
    /// Стоит ли строка на этой странице: событие на несколько дней — на каждой из них.
    fn on(&self, day: Date) -> bool {
        self.day.is_some_and(|d| d == day || d < day && self.until.is_some_and(|u| day <= u))
    }
}

/// Повтор строки: правило, оно же словами, и день, за который эта строка, — её могли перенести на другой.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Every {
    pub rule: Rule,
    pub label: String,
    pub day: Date,
}

/// Подпункт дела.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Point {
    pub id: String,
    pub text: String,
    pub done: bool,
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

/// Как читать строку, которую пишут.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Reading {
    /// Что было в готовой строке, когда её открыли: понимаем только новые слова — «отчёт за 25.12» от правки опечатки не
    /// уедет на 25-е.
    pub was: Option<String>,
    /// Слова, которые велели оставить текстом ([`Part::words`]).
    pub skip: Vec<String>,
    /// Ручка в руке.
    pub pen: Ink,
    /// Подсказывать ли цвет по словам.
    pub guess: bool,
    /// Ещё пишут: недописанное короткое слово на цвет не влияет, иначе «акт» мигал бы в «актёре».
    pub typing: bool,
}

/// Каким цветом писали какие слова — по последним строкам. Строку читают на каждую букву, поэтому слова считаются один
/// раз, а дальше — только у строк, которые с тех пор поменялись.
#[derive(Default)]
pub struct Colours {
    seen: Seen,
    lines: HashMap<String, (HashSet<String>, Ink)>,
    /// Сколько изменений было в базе — здесь и из другого процесса — и номер последней учтённой правки.
    at: Option<(u64, i64)>,
    last: i64,
}

impl Colours {
    pub fn of(&mut self, book: &Book) -> Res<&Seen> {
        let conn = book.st.conn();
        let now = (conn.total_changes(), outside(book.st)?);
        if self.at != Some(now) {
            let mut st = conn.prepare_cached(WORDS).map_err(text)?;
            let rows = st.query_map([self.last], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?))).map_err(text)?;
            for row in rows {
                let (id, body, lamport) = row.map_err(text)?;
                self.last = self.last.max(lamport);
                if let Some((stems, ink)) = self.lines.remove(&id) {
                    self.seen.forget(&stems, ink);
                }
                if let Some(item) = body.and_then(|b| serde_json::from_str::<Item>(&b).ok()) {
                    let stems = ink::stems(&item.text);
                    self.seen.add(&stems, item.ink);
                    self.lines.insert(id, (stems, item.ink));
                }
            }
            self.at = Some(now);
        }
        Ok(&self.seen)
    }
}

/// Меняется, когда в базу записал кто-то другой: на телефоне «Сделано» из уведомления и виджета пишет второй процесс.
pub fn outside(st: &Store) -> Res<i64> {
    st.conn().query_row("PRAGMA data_version", [], |r| r.get(0)).map_err(text)
}

/// Нерабочий ли день и сокращён ли — по производственному календарю.
pub fn day_kind(day: Date) -> (bool, bool) {
    match kit_core::Date::new(day.year() as i32, day.month() as u32, day.day() as u32) {
        Some(d) => (calendar::is_day_off(d), calendar::is_short(d)),
        None => (false, false),
    }
}

/// Правка, которая ещё не записана: чтение видит её поверх базы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Step {
    pub kind: String,
    pub id: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// Серия повторов: правила по порядку дней, с которых они действуют.
#[derive(Clone, Debug)]
pub(crate) struct Series {
    pub id: String,
    pub rules: Vec<(Date, Repeat)>,
    /// С этого дня серия удалена.
    stop: Option<Date>,
}

impl Series {
    /// Правило этого дня; до первого — первое.
    pub fn at(&self, day: Date) -> &(Date, Repeat) {
        self.rules.iter().rev().find(|(from, _)| *from <= day).unwrap_or(&self.rules[0])
    }

    /// Первый день серии.
    pub fn start(&self) -> Date {
        self.rules[0].0
    }
}

/// Строка, у которой прочитано место, но ещё не текст и отметка.
struct Row {
    id: String,
    place: Place,
    repeat: Option<Every>,
}

/// Тексты и отметки многих строк, прочитанные разом: по одной год читается втрое дольше. Строки, которой здесь нет, читается
/// отдельно.
#[derive(Default)]
struct Bulk {
    /// О каких строках известно всё: нет отметки — значит, её и правда нет.
    known: HashSet<String>,
    items: HashMap<String, Item>,
    states: HashMap<String, State>,
    gone: HashSet<String>,
}

#[derive(Deserialize)]
struct OnlyState {
    state: State,
}

/// Записи и часы: всё, что нужно, чтобы показать страницу.
#[derive(Clone, Copy)]
pub struct Book<'a> {
    st: &'a Store,
    pub clock: &'a Clock,
    steps: &'a [Step],
}

impl<'a> Book<'a> {
    pub fn new(st: &'a Store, clock: &'a Clock) -> Book<'a> {
        Book { st, clock, steps: &[] }
    }

    /// То же, но видны и правки, которые ещё не записаны.
    pub(crate) fn over(st: &'a Store, clock: &'a Clock, steps: &'a [Step]) -> Book<'a> {
        Book { st, clock, steps }
    }

    pub fn store(&self) -> &'a Store {
        self.st
    }

    /// Запись, которую эта версия не понимает, — как будто её нет.
    pub(crate) fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Res<Option<T>> {
        if let Some(s) = self.steps.iter().find(|s| s.kind == kind && s.id == id) {
            return Ok(s.after.clone().and_then(|v| serde_json::from_value(v).ok()));
        }
        // Запрос готовится один раз: страница спрашивает так десятки записей, а год — тысячи.
        let mut st = self.st.conn().prepare_cached("SELECT body FROM items WHERE kind = ?1 AND id = ?2 AND deleted = 0").map_err(text)?;
        let mut rows = st.query([kind, id]).map_err(text)?;
        let body: Option<String> = match rows.next().map_err(text)? {
            Some(r) => r.get(0).map_err(text)?,
            None => None,
        };
        Ok(body.and_then(|b| serde_json::from_str(&b).ok()))
    }

    /// Отметки привычки, которые ещё не записаны: на сколько они меняют какой день.
    pub(crate) fn habit_steps<'b>(&'b self, id: &'b str) -> impl Iterator<Item = (Date, i64)> + 'b {
        let mine = self.steps.iter().filter(move |s| s.kind == HABIT_DAY && s.id.strip_prefix(id).is_some_and(|r| r.starts_with('@')));
        mine.filter_map(|s| crate::habits::step_of(&s.id, s.before.as_ref(), s.after.as_ref()))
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

    /// Записи вида `kind` с номерами от `from` до `to` (без него), по порядку.
    pub(crate) fn range(&self, kind: &str, from: &str, to: &str) -> Res<Vec<(String, Value)>> {
        let mut out: Vec<(String, Value)> = self.rows("SELECT id, body FROM items WHERE kind = ?1 AND id >= ?2 AND id < ?3 AND deleted = 0 ORDER BY id", &[&kind, &from, &to])?;
        let mut mine = self.steps.iter().filter(|s| s.kind == kind && (from..to).contains(&s.id.as_str())).peekable();
        if mine.peek().is_some() {
            for s in mine {
                out.retain(|(id, _)| *id != s.id);
                out.extend(s.after.clone().map(|v| (s.id.clone(), v)));
            }
            out.sort_by(|a, b| a.0.cmp(&b.0));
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

    /* ---------- Повторы ---------- */

    fn group(&self, rules: Vec<(String, Value)>) -> Res<Vec<Series>> {
        let mut out: Vec<Series> = Vec::new();
        for (id, v) in rules {
            let (Some((series, from)), Ok(rule)) = (split_since(&id), serde_json::from_value(v)) else { continue };
            match out.last_mut() {
                Some(s) if s.id == series => s.rules.push((from, rule)),
                _ => {
                    // Удалили «это и следующие» дважды, с разных дней, — действует самый ранний.
                    let gone = self.range(GONE, &format!("{series}/"), &format!("{series}0"))?;
                    let stop = gone.first().and_then(|(id, _)| split_since(id)).map(|(_, day)| day);
                    out.push(Series { id: series.into(), rules: vec![(from, rule)], stop });
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn all_series(&self) -> Res<Vec<Series>> {
        self.group(self.range(REPEAT, "", "~")?)
    }

    pub(crate) fn series(&self, id: &str) -> Res<Option<Series>> {
        Ok(self.group(self.range(REPEAT, &format!("{id}/"), &format!("{id}0"))?)?.pop())
    }

    /// Дни с `from` по `to`, в которые стоит серия.
    fn days_of(&self, s: &Series, from: Date, to: Date) -> Res<BTreeSet<Date>> {
        let (a, b) = (day_id(&s.id, from), day_id(&s.id, add_days(to, 1)));
        let dates = |kind: &str| -> Res<BTreeSet<Date>> { Ok(self.range(kind, &a, &b)?.iter().filter_map(|(id, _)| Some(split_day(id)?.1)).collect()) };
        let mut out = BTreeSet::new();
        for (i, (start, r)) in s.rules.iter().enumerate() {
            let end = s.rules.get(i + 1).map(|(next, _)| add_days(*next, -1));
            let days = from.max(*start)..=end.map_or(to, |e| e.min(to));
            if let Rule::After { n } = r.rule {
                out.extend(Some(self.pending(&s.id, *start, end, n)?).filter(|d| days.contains(d)));
                continue;
            }
            let mut day = *days.start();
            while day <= *days.end() {
                if r.rule.hits(*start, day) {
                    out.insert(day);
                }
                day = add_days(day, 1);
            }
        }
        if let Some(stop) = s.stop {
            out.retain(|d| *d < stop);
        }
        // Отмеченное остаётся на своей странице, даже если серию потом поменяли или удалили.
        out.extend(dates(MARK)?.into_iter().filter(|d| s.stop != Some(*d)));
        let gone = dates(GONE)?;
        out.retain(|d| !gone.contains(d));
        Ok(out)
    }

    /// Ближайший день серии — сегодня или позже, а если их больше нет, последний из прошлых; не раньше `from` и до `end`.
    pub(crate) fn near(&self, s: &Series, from: Date, end: Option<Date>) -> Res<Option<Date>> {
        // Самый редкий повтор — раз в год.
        const FAR: i32 = 400;
        let today = self.clock.today();
        let last = |b: Date| end.map_or(b, |e| b.min(add_days(e, -1)));
        let a = from.max(today);
        let b = last(add_days(a, FAR));
        if a <= b {
            if let Some(day) = self.days_of(s, a, b)?.first() {
                return Ok(Some(*day));
            }
        }
        let b = last(add_days(today, -1));
        let a = from.max(add_days(b, -FAR));
        Ok(if a <= b { self.days_of(s, a, b)?.last().copied() } else { None })
    }

    /// День, на котором сейчас стоит повтор «через `n` дней после выполнения»: считается от местного дня последней отметки.
    /// Удалённый день («только это») пропускается — считаем от него самого.
    fn pending(&self, series: &str, start: Date, end: Option<Date>, n: u16) -> Res<Date> {
        let (a, b) = (day_id(series, start), end.map_or_else(|| format!("{series}A"), |e| day_id(series, add_days(e, 1))));
        let done = self.range(MARK, &a, &b)?.pop().and_then(|(id, v)| Some((split_day(&id)?.1, serde_json::from_value::<Mark>(v).ok()?.day)));
        let gone = self.range(GONE, &a, &b)?.pop().and_then(|(id, _)| split_day(&id).map(|(_, day)| (day, day)));
        // Последний из них — по дню самой строки; следующая всегда позже.
        Ok(done.max(gone).map_or(start, |(day, from)| add_days(from, n as i32).max(add_days(day, 1))))
    }

    /// Запись, которая действует для этого дня серии: с самым поздним днём, а до первой такой — общая.
    pub(crate) fn version(&self, kind: &str, series: &str, day: Date) -> Res<Option<Value>> {
        match self.range(kind, &format!("{series}/"), &since_id(series, add_days(day, 1)))?.pop() {
            Some((_, v)) => Ok(Some(v)),
            None => self.get(kind, series),
        }
    }

    /// Строка серии за день; `own` — что у этого дня своё.
    fn row_of(&self, s: &Series, day: Date, own: Option<Value>) -> Row {
        let (_, r) = s.at(day);
        let mut place = r.place(day);
        if own.is_some() {
            place = serde_json::to_value(&place).ok().and_then(|v| merged(v, own)).unwrap_or(place);
        }
        let repeat = (r.rule != Rule::Once).then(|| Every { label: r.rule.label(), rule: r.rule.clone(), day });
        Row { id: day_id(&s.id, day), place, repeat }
    }

    /// Строка по номеру: где бы она ни стояла.
    fn row(&self, id: &str) -> Res<Option<Row>> {
        let Some((series, day)) = split_day(id) else {
            // Дело, которое стало повтором, стоит только по его правилу.
            let place = if self.series(id)?.is_some() { None } else { self.get(PLACE, id)? };
            return Ok(place.map(|place| Row { id: id.into(), place, repeat: None }));
        };
        match self.series(series)? {
            Some(s) if self.days_of(&s, day, day)?.contains(&day) => Ok(Some(self.row_of(&s, day, self.get(PLACE, id)?))),
            _ => Ok(None),
        }
    }

    pub(crate) fn place(&self, id: &str) -> Res<Option<Place>> {
        Ok(self.row(id)?.map(|r| r.place))
    }

    pub(crate) fn item(&self, id: &str) -> Res<Option<Item>> {
        match split_day(id) {
            None => self.get(ITEM, id),
            Some((series, day)) => match self.version(ITEM, series, day)? {
                Some(v) => Ok(merged(v, self.get(ITEM, id)?)),
                None => Ok(None),
            },
        }
    }

    /// Запись строки целиком: у дня повтора своей нет — та, что действует у серии.
    fn whole<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Res<Option<T>> {
        Ok(match (self.get(kind, id)?, split_day(id)) {
            (None, Some((series, day))) => self.version(kind, series, day)?.and_then(|v| serde_json::from_value(v).ok()),
            (own, _) => own,
        })
    }

    /* ---------- Подпункты ---------- */

    /// Записи с номерами `of/…`.
    pub(crate) fn under(&self, kind: &str, of: &str) -> Res<Vec<(String, Value)>> {
        self.range(kind, &format!("{of}/"), &format!("{of}0"))
    }

    /// Подпункты серии, какими их задала последняя правка к этому дню; `None` — у обычной строки: день ни при чём.
    pub(crate) fn subs_since(&self, series: &str, day: Option<Date>) -> Res<BTreeMap<String, Sub>> {
        let mut found: BTreeMap<String, (Option<Date>, Sub)> = BTreeMap::new();
        for (key, v) in self.under(SUB, series)? {
            let (Some((of, n)), Ok(sub)) = (split_sub(&key), serde_json::from_value(v)) else { continue };
            let since = split_since(of).map(|(_, d)| d);
            let fits = since.is_none_or(|s| day.is_some_and(|d| s <= d));
            if fits && found.get(n).is_none_or(|(was, _)| *was < since) {
                found.insert(n.into(), (since, sub));
            }
        }
        Ok(found.into_iter().filter(|(_, (_, s))| !s.off).map(|(n, (_, s))| (n, s)).collect())
    }

    /// Подпункт серии на этот день, без того, что поменяли только у него.
    pub(crate) fn sub_since(&self, series: &str, day: Date, n: &str) -> Res<Option<Sub>> {
        Ok(self.subs_since(series, Some(day))?.remove(n))
    }

    /// Подпункты строки. У дня повтора — как у серии на этот день, а поверх — свои.
    pub(crate) fn subs(&self, id: &str) -> Res<BTreeMap<String, Sub>> {
        let Some((series, day)) = split_day(id) else { return self.subs_since(id, None) };
        let mut out = self.subs_since(series, Some(day))?;
        for (key, v) in self.under(SUB, id)? {
            let (Some((_, n)), Ok(own)) = (split_sub(&key), serde_json::from_value::<Sub>(v)) else { continue };
            match out.get_mut(n) {
                _ if own.off => drop(out.remove(n)),
                Some(s) => s.text = own.text.or(s.text.take()),
                // Свой подпункт этого дня. Без места — это правка подпункта, которого у серии уже нет.
                None if own.order.is_some() => drop(out.insert(n.into(), own)),
                None => {}
            }
        }
        Ok(out)
    }

    /// Они же — для экрана: по порядку и с отметками.
    fn points(&self, id: &str) -> Res<Vec<Point>> {
        let mut found: Vec<(String, String, String)> = self.subs(id)?.into_iter().filter_map(|(n, s)| Some((s.order.unwrap_or_default(), n, s.text?))).collect();
        if found.is_empty() {
            return Ok(Vec::new());
        }
        found.sort();
        let done: HashSet<String> = self.under(TICK, id)?.iter().filter_map(|(key, _)| Some(split_sub(key)?.1.to_string())).collect();
        Ok(found.into_iter().map(|(_, id, text)| Point { done: done.contains(&id), id, text }).collect())
    }

    /// Все метки: частые — первыми. Удалённые строки не считаются.
    pub fn tags(&self) -> Res<Vec<Tag>> {
        let mut st = self.st.conn().prepare_cached(TAGS).map_err(text)?;
        let rows = st.query_map([], |r| r.get::<_, String>(0)).map_err(text)?;
        let mut all: Vec<String> = Vec::new();
        for row in rows {
            all.extend(serde_json::from_str::<Vec<String>>(&row.map_err(text)?).unwrap_or_default());
        }
        Ok(tags::count(all))
    }

    /* ---------- Страницы ---------- */

    /// Строки по записям о местах: обычные — как есть, дни повторов, у которых день свой, — если серия в этот день ещё стоит.
    fn known(&self, found: Vec<(String, Value)>, series: &[Series]) -> Res<Vec<Row>> {
        let mut out = Vec::new();
        for (id, v) in found {
            match split_day(&id) {
                None if series.iter().any(|s| s.id == id) => {}
                None => out.extend(serde_json::from_value(v).ok().map(|place| Row { id, place, repeat: None })),
                Some((s, day)) if v.get("day").is_some() => {
                    if let Some(s) = series.iter().find(|x| x.id == s) {
                        if self.days_of(s, day, day)?.contains(&day) {
                            out.push(self.row_of(s, day, Some(v)));
                        }
                    }
                }
                Some(_) => {}
            }
        }
        Ok(out)
    }

    /// Строки с `from` по `to`, в том числе события, которые начались раньше.
    fn between(&self, from: Date, to: Date) -> Res<Vec<Row>> {
        let series = self.all_series()?;
        // На день шире: дело с поясом здесь может стоять на соседней странице.
        let (a, b) = (add_days(from, -1), add_days(to, 1));
        let mut found: Vec<(String, Value)> =
            self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') BETWEEN ?1 AND ?2", &[&a.to_string(), &b.to_string()])?;
        let seen: HashSet<String> = found.iter().map(|(id, _)| id.clone()).collect();
        let long: Vec<(String, Value)> = self.rows(LONG, &[&from.to_string()])?;
        found.extend(long.into_iter().filter(|(id, _)| !seen.contains(id)));
        let mut out = self.known(found, &series)?;
        for s in &series {
            let long = s.rules.iter().filter_map(|(_, r)| r.long).max().unwrap_or(0);
            let a = add_days(a, -(long as i32));
            let days = self.days_of(s, a, b)?;
            if days.is_empty() {
                continue;
            }
            let mut own: HashMap<String, Value> = self.range(PLACE, &day_id(&s.id, a), &day_id(&s.id, add_days(b, 1)))?.into_iter().collect();
            for day in days {
                let own = own.remove(&day_id(&s.id, day));
                // Перенесённый на другой день уже найден по своему дню.
                if own.as_ref().is_none_or(|v| v.get("day").is_none()) {
                    out.push(self.row_of(s, day, own));
                }
            }
        }
        Ok(out)
    }

    /// Тексты и отметки строк, которые стоят с `from` по `to`, — разом. `rows` — эти строки.
    fn bulk(&self, from: Date, to: Date, rows: &[Row]) -> Res<Bulk> {
        let mut out = Bulk::default();
        // Поверх незаписанных правок — по одной: так видно и их.
        if !self.steps.is_empty() {
            return Ok(out);
        }
        let (a, b) = (add_days(from, -1), add_days(to, 1));
        let mut st = self
            .st
            .conn()
            .prepare_cached(
                "SELECT p.id, i.kind, i.body FROM items p LEFT JOIN items i ON i.kind IN ('item', 'mark', 'gone') AND i.id = p.id AND i.deleted = 0
                   WHERE p.deleted = 0 AND p.kind = 'place' AND json_extract(p.body, '$.day') BETWEEN ?1 AND ?2 AND p.id NOT GLOB '*@*'",
            )
            .map_err(text)?;
        let mut found = st.query([a.to_string(), b.to_string()]).map_err(text)?;
        while let Some(r) = found.next().map_err(text)? {
            let id: String = r.get(0).map_err(text)?;
            let (kind, body): (Option<String>, Option<String>) = (r.get(1).map_err(text)?, r.get(2).map_err(text)?);
            let body = body.as_deref().unwrap_or("null");
            match kind.as_deref() {
                Some(ITEM) => out.items.extend(serde_json::from_str(body).ok().map(|i| (id.clone(), i))),
                Some(MARK) => out.states.extend(serde_json::from_str::<OnlyState>(body).ok().map(|m| (id.clone(), m.state))),
                Some(GONE) => drop(out.gone.insert(id.clone())),
                _ => {}
            }
            out.known.insert(id);
        }
        // Дни повторов — серия за серией; пока дней мало, по одной быстрее.
        let mut series: BTreeMap<&str, Vec<Date>> = BTreeMap::new();
        for (s, day) in rows.iter().filter_map(|r| split_day(&r.id)) {
            series.entry(s).or_default().push(day);
        }
        for (s, days) in series.into_iter().filter(|(_, days)| days.len() > 4) {
            let (a, b) = (day_id(s, a), day_id(s, add_days(b, 1)));
            let mut own: HashMap<String, Value> = self.range(ITEM, &a, &b)?.into_iter().collect();
            let states: HashMap<String, State> = self.range(MARK, &a, &b)?.into_iter().filter_map(|(id, v)| Some((id, serde_json::from_value::<OnlyState>(v).ok()?.state))).collect();
            let common: Option<Value> = self.get(ITEM, s)?;
            let later: Vec<(Date, Value)> = self.range(ITEM, &format!("{s}/"), &format!("{s}0"))?.into_iter().filter_map(|(id, v)| Some((split_since(&id)?.1, v))).collect();
            // Чаще всего у всех дней текст один и тот же.
            let mut last: Option<(Option<Date>, Item)> = None;
            for id in days.into_iter().map(|d| (d, day_id(s, d))).filter(|(_, id)| (a.as_str()..b.as_str()).contains(&id.as_str())) {
                let (day, id) = id;
                let since = later.iter().rev().find(|(from, _)| *from <= day);
                let Some(base) = since.map(|(_, v)| v).or(common.as_ref()) else { continue };
                let from = since.map(|(from, _)| *from);
                let item = match (own.remove(&id), &last) {
                    (None, Some((was, item))) if *was == from => item.clone(),
                    (None, _) => {
                        let Ok(item) = serde_json::from_value::<Item>(base.clone()) else { continue };
                        last = Some((from, item.clone()));
                        item
                    }
                    (own, _) => {
                        let Some(item) = merged(base.clone(), own) else { continue };
                        item
                    }
                };
                out.states.extend(states.get(&id).map(|s| (id.clone(), *s)));
                out.items.insert(id.clone(), item);
                out.known.insert(id);
            }
        }
        Ok(out)
    }

    /// Строка по записям; `None` — удалена или без текста.
    fn build(&self, row: Row) -> Res<Option<Line>> {
        self.build_from(row, &mut Bulk::default())
    }

    fn build_from(&self, row: Row, bulk: &mut Bulk) -> Res<Option<Line>> {
        let Some(mut line) = self.outline(row, bulk)? else { return Ok(None) };
        line.note = self.whole::<Note>(NOTE, &line.id)?.map(|n| n.text).unwrap_or_default();
        line.remind = self.whole::<Remind>(REMIND, &line.id)?.map(|r| r.before);
        line.photos = self.photos(&line.id)?;
        if line.kind == Kind::Task {
            line.subs = self.points(&line.id)?;
        }
        Ok(Some(line))
    }

    /// То же без заметки, напоминаний, подпунктов и фото: календарю и итогам они не нужны.
    fn outline(&self, row: Row, bulk: &mut Bulk) -> Res<Option<Line>> {
        let Row { id, place: p, repeat } = row;
        let known = bulk.known.contains(&id);
        if if known { bulk.gone.contains(&id) } else { self.get::<Gone>(GONE, &id)?.is_some() } {
            return Ok(None);
        }
        let item = if known { bulk.items.remove(&id) } else { self.item(&id)? };
        let Some(item) = item else { return Ok(None) };
        let state = if known { bulk.states.get(&id).copied() } else { self.get::<OnlyState>(MARK, &id)?.map(|m| m.state) };
        let (day, time) = self.here(&p);
        let zoned = match (p.time, &p.zone) {
            (Some(time), Some(zone)) => Some(InZone { day: p.day, time, zone: zone.clone() }),
            _ => None,
        };
        Ok(Some(Line {
            day,
            // Несколько дней длится только событие: вид и срок могли поменять на разных устройствах.
            until: p.until.filter(|u| item.kind == Kind::Event && p.day.is_some_and(|d| *u > d)),
            kind: item.kind,
            ink: item.ink,
            text: item.text,
            time,
            dur: p.dur,
            zoned,
            state: state.filter(|_| item.kind == Kind::Task),
            top: 0,
            moved: None,
            note: String::new(),
            remind: None,
            tags: item.tags,
            subs: Vec::new(),
            repeat,
            photos: Vec::new(),
            order: p.order,
            id,
        }))
    }

    /// Строка по номеру: где бы она ни стояла.
    pub fn line(&self, id: &str) -> Res<Option<Line>> {
        let Some(row) = self.row(id)? else { return Ok(None) };
        let Some(mut line) = self.build(row)? else { return Ok(None) };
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
        Ok(self.pages(&[day])?.remove(0))
    }

    /// Несколько страниц. Соседние дни читаются вместе: неделя и месяц собираются в два-три раза быстрее.
    pub fn pages(&self, days: &[Option<Date>]) -> Res<Vec<Page>> {
        let mut dates: Vec<Date> = days.iter().flatten().copied().collect();
        dates.sort_unstable();
        let mut lines = Vec::new();
        for near in dates.chunk_by(|a, b| days_between(*a, *b) < 8) {
            lines.extend(self.lines(near[0], near[near.len() - 1], Book::build_from)?);
        }
        days.iter()
            .map(|day| match day {
                Some(d) => {
                    // Долгое событие могло попасть в два отрезка.
                    let mut seen = HashSet::new();
                    self.sheet(Some(*d), lines.iter().filter(|l| l.on(*d) && seen.insert(&l.id)).cloned().collect())
                }
                None => {
                    let found = self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') IS NULL", &[])?;
                    let mut lines = Vec::new();
                    for row in self.known(found, &self.all_series()?)? {
                        lines.extend(self.build(row)?);
                    }
                    self.sheet(None, lines)
                }
            })
            .collect()
    }

    /// Все страницы с `from` по `to` без подробностей: заметки, напоминания, подпункты и фото не читаются — итогам хватает
    /// остального, а так в несколько раз быстрее.
    pub(crate) fn outlines(&self, from: Date, to: Date) -> Res<Vec<Page>> {
        let mut found: HashMap<Date, Vec<Line>> = HashMap::new();
        for l in self.lines(from, to, Book::outline)? {
            let Some(first) = l.day else { continue };
            for n in 0..=days_between(first.max(from), l.until.unwrap_or(first).min(to)) {
                found.entry(add_days(first.max(from), n)).or_default().push(l.clone());
            }
        }
        let mut tops: HashMap<Date, Vec<(u8, String)>> = HashMap::new();
        for (key, v) in self.range(TOP, &from.to_string(), &add_days(to, 1).to_string())? {
            let Some((day, n)) = key.split_once('/').and_then(|(d, n)| Some((d.parse().ok()?, n.parse().ok()?))) else { continue };
            tops.entry(day).or_default().extend(serde_json::from_value::<Top>(v).ok().map(|t| (n, t.line)));
        }
        let mut traces: HashMap<Date, Vec<Line>> = HashMap::new();
        for l in self.traces(from, to)? {
            traces.entry(l.day.unwrap_or(from)).or_default().push(l);
        }
        let days = (0..=days_between(from, to)).map(|n| add_days(from, n));
        Ok(days.map(|d| self.lay(Some(d), found.remove(&d).unwrap_or_default(), &tops.remove(&d).unwrap_or_default(), traces.remove(&d).unwrap_or_default())).collect())
    }

    /// Самый ранний день, на котором что-то стоит: дальше назад смотреть нечего.
    pub(crate) fn first(&self) -> Res<Option<Date>> {
        let sql = "SELECT json_extract(p.body, '$.day') FROM items p WHERE p.deleted = 0 AND p.kind = 'place' AND json_extract(p.body, '$.day') IS NOT NULL
            AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = p.id AND g.deleted = 0) ORDER BY json_extract(p.body, '$.day') LIMIT 1";
        let mut st = self.st.conn().prepare_cached(sql).map_err(text)?;
        let day: Option<String> = st.query_row([], |r| r.get(0)).map(Some).or_else(|e| if e == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(e) }).map_err(text)?;
        let mut first = day.and_then(|d| d.parse::<Date>().ok());
        for s in self.all_series()? {
            if self.get::<Gone>(GONE, &s.id)?.is_none() && s.stop != Some(s.start()) {
                first = Some(first.map_or(s.start(), |f| f.min(s.start())));
            }
        }
        Ok(first)
    }

    /// Строки, которые стоят на днях с `from` по `to`, прочитанные целиком или нет (`read`); следы — отдельно.
    fn lines(&self, from: Date, to: Date, read: fn(&Self, Row, &mut Bulk) -> Res<Option<Line>>) -> Res<Vec<Line>> {
        let mut rows = self.between(from, to)?;
        rows.retain(|r| self.here(&r.place).0.is_some_and(|d| d <= to && r.place.until.map_or(d, |u| u.max(d)) >= from));
        let mut bulk = self.bulk(from, to, &rows)?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.extend(read(self, row, &mut bulk)?);
        }
        Ok(out)
    }

    /// Строки, о которых есть о чём напомнить: ждут, и у них есть время или своё напоминание. Остальные не читаются — вперёд
    /// смотрят на полтора месяца и делают это часто.
    pub(crate) fn timed(&self, from: Date, to: Date) -> Res<Vec<Line>> {
        let mut out = Vec::new();
        for row in self.between(from, to)? {
            let day = self.here(&row.place).0;
            if day.is_some_and(|d| (from..=to).contains(&d)) && (row.place.time.is_some() || self.whole::<Remind>(REMIND, &row.id)?.is_some()) {
                out.extend(self.build(row)?.filter(|l| l.kind != Kind::Note && l.state.is_none()));
            }
        }
        Ok(out)
    }

    /// Недоделанные дела страницы `from`, которых на странице `to` ещё нет: ежедневное дело завтра стоит и так.
    pub(crate) fn undone(&self, from: Date, to: Date) -> Res<Vec<String>> {
        let mut out = Vec::new();
        for l in self.page(Some(from))?.lines().filter(|l| l.kind == Kind::Task && l.moved.is_none() && l.state.is_none()) {
            let again = match split_day(&l.id) {
                Some((series, _)) => self.series(series)?.map(|s| self.days_of(&s, to, to)).transpose()?.is_some_and(|d| d.contains(&to)),
                None => false,
            };
            if !again {
                out.push(l.id.clone());
            }
        }
        Ok(out)
    }

    /// Страница из её строк: главные дела и следы читаются здесь.
    fn sheet(&self, day: Option<Date>, lines: Vec<Line>) -> Res<Page> {
        let Some(d) = day else { return Ok(self.lay(None, lines, &[], Vec::new())) };
        let mut tops = Vec::new();
        for n in 1..=TOPS {
            tops.extend(self.get::<Top>(TOP, &top_id(d, n))?.map(|t| (n, t.line)));
        }
        Ok(self.lay(day, lines, &tops, self.traces(d, d)?))
    }

    /// Раскладывает строки страницы: события на несколько дней, главные, остальные — и следы.
    fn lay(&self, day: Option<Date>, mut lines: Vec<Line>, tops: &[(u8, String)], traces: Vec<Line>) -> Page {
        let (off, short) = day.map_or((false, false), day_kind);
        for (n, id) in tops {
            if let Some(l) = lines.iter_mut().find(|l| l.id == *id && l.top == 0 && l.kind == Kind::Task && l.until.is_none()) {
                l.top = *n;
            }
        }
        lines.extend(traces);
        lines.sort_by(by_order);
        let (spans, lines): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.until.is_some());
        let (mut top, rest): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.top > 0);
        top.sort_by_key(|l| l.top);
        Page { day, off, short, spans, top, rest: self.by_clock(rest) }
    }

    /// Следы дел, ушедших со страниц с `from` по `to`.
    fn traces(&self, from: Date, to: Date) -> Res<Vec<Line>> {
        let rows: Vec<(String, Trace)> =
            self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'trace' AND json_extract(body, '$.day') BETWEEN ?1 AND ?2", &[&from.to_string(), &to.to_string()])?;
        let mut out = Vec::new();
        for (_, t) in rows {
            let Some(row) = self.row(&t.line)? else { continue };
            let Some(line) = self.outline(row, &mut Bulk::default())? else { continue };
            let day = t.day;
            // Дело вернулось на эту страницу — следа не нужно.
            if line.day == Some(day) {
                continue;
            }
            let moved = Some(Moved { to: line.day });
            // Чьё это дело и с какими метками — след помнит: по ним его находит фильтр.
            out.push(Line { day: Some(day), until: None, time: t.time, dur: None, zoned: None, state: None, top: 0, moved, note: String::new(), remind: None, subs: Vec::new(), repeat: None, photos: Vec::new(), order: t.order, ..line });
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
        let found = self.rows(
            "SELECT p.id, p.body FROM items p WHERE p.deleted = 0 AND p.kind = 'place' AND json_extract(p.body, '$.day') BETWEEN ?1 AND ?2
               AND NOT EXISTS(SELECT 1 FROM items m WHERE m.kind = 'mark' AND m.id = p.id AND m.deleted = 0)
               AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = p.id AND g.deleted = 0)
               AND NOT EXISTS(SELECT 1 FROM items i WHERE i.kind = 'item' AND i.id = p.id AND json_extract(i.body, '$.kind') IN ('event', 'note'))",
            &[&a, &today.to_string()],
        )?;
        let series = self.all_series()?;
        let past = |row: &Row| self.here(&row.place).0.is_some_and(|d| d < today && from.is_none_or(|f| d >= f)) && row.place.until.is_none();
        let mut out = Vec::new();
        for row in self.known(found, &series)?.into_iter().filter(|r| r.repeat.is_none() && split_day(&r.id).is_none() && past(r)) {
            out.extend(self.build(row)?.filter(|l| l.kind == Kind::Task));
        }
        for s in &series {
            if let Some(row) = self.last_of(s, from, today)?.filter(past) {
                out.extend(self.build(row)?.filter(|l| l.kind == Kind::Task && l.state.is_none()));
            }
        }
        out.sort_by(|a, b| a.day.cmp(&b.day).then_with(|| by_order(a, b)));
        Ok(out)
    }

    /// Последняя строка серии на прошлых страницах: более ранние она заменила. Серия стоит и сегодня — значит, `None`: на
    /// вчерашней странице повтор остаётся неотмеченным.
    fn last_of(&self, s: &Series, from: Option<Date>, today: Date) -> Res<Option<Row>> {
        let own = self.range(PLACE, &day_id(&s.id, s.start()), &format!("{}A", s.id))?;
        let own = |day: Date| own.iter().find(|(id, _)| split_day(id).is_some_and(|(_, d)| d == day)).map(|(_, v)| v.clone());
        // Раз в год — самый редкий повтор; завтрашний мог стоять вчера, если его перенесли раньше.
        for (a, b) in [(-40, 40), (-400, -41)] {
            let (a, b) = (add_days(today, a).max(from.map_or(s.start(), |f| add_days(f, -40))), add_days(today, b));
            let rows: Vec<Row> = self.days_of(s, a, b)?.into_iter().map(|day| self.row_of(s, day, own(day))).collect();
            let page = |r: &Row| self.here(&r.place).0;
            if rows.iter().any(|r| page(r) == Some(today)) {
                return Ok(None);
            }
            if let Some(r) = rows.into_iter().rev().find(|r| page(r).is_some_and(|d| d < today)) {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }

    /// Понимает строку `id`, которую пишут на странице `page`.
    pub fn read(&self, text: &str, id: &str, page: Option<Date>, how: &Reading, seen: &Seen) -> Res<Read> {
        let ctx = Ctx { today: self.clock.today(), now: self.clock.time(), page, skip: &[] };
        let mut skip = how.skip.clone();
        if let Some(was) = &how.was {
            skip.extend(parse::read(was, ctx).parts.into_iter().flat_map(|p| p.words));
        }
        let mut r = parse::read(text, Ctx { skip: &skip, ..ctx });
        if r.ink.is_none() && how.guess {
            let half = r.text.rsplit(|c: char| !c.is_alphabetic()).next().filter(|w| how.typing && !w.is_empty() && w.chars().count() <= 4);
            let words = &r.text[..r.text.len() - half.map_or(0, str::len)];
            let now: Option<Item> = self.item(id)?;
            let hint = ink::guess(words, seen, now.as_ref().map(|i| (i.text.as_str(), i.ink)));
            // Ручка и так пишет этим цветом — подсказывать нечего.
            if let Some((ink, why)) = hint.filter(|(ink, _)| *ink != how.pen) {
                let label = if ink == Ink::Work { "рабочее" } else { "личное" };
                let key = format!("цвет {label}");
                if !skip.contains(&key) {
                    r.ink = Some(ink);
                    r.parts.push(Part { what: What::Ink, label: label.into(), words: vec![key], why: Some(why) });
                }
            }
        }
        Ok(r)
    }

    /// Недоделанное до этого дня уже разобрано: больше о нём не спрашиваем.
    pub fn settled(&self) -> Res<Option<Date>> {
        self.get(SETTING, crate::edit::SETTLED)
    }

    /// Что стоит по дням с `from` по `to` — для календаря и недели. Заметки и следы не считаются.
    pub fn days(&self, from: Date, to: Date) -> Res<Vec<DaySum>> {
        let mut lines = self.lines(from, to, Book::outline)?;
        lines.retain(|l| l.kind != Kind::Note);
        lines.sort_by(by_order);
        let mut out = Vec::new();
        let mut day = from;
        while day <= to && out.len() < 400 {
            let (off, short) = day_kind(day);
            let dots = lines.iter().filter(|l| l.on(day)).map(|l| Dot { ink: l.ink, done: l.state.is_some() }).collect();
            out.push(DaySum { day, off, short, dots });
            day = add_days(day, 1);
        }
        Ok(out)
    }

    /// Сколько строк и сколько страниц с ними — для сведений о резервной копии.
    pub fn count(st: &Store) -> Res<(u64, u64)> {
        let one = |sql: &str| st.conn().query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n.max(0) as u64).map_err(text);
        // Повтор — одна строка: записи его дней и поздних версий не считаются.
        let lines = one("SELECT count(*) FROM items i WHERE i.kind = 'item' AND i.deleted = 0 AND i.id NOT GLOB '*[@/]*' AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = i.id AND g.deleted = 0)")?;
        let days = one("SELECT count(DISTINCT json_extract(body, '$.day')) FROM items WHERE deleted = 0 AND kind = 'place'")?;
        Ok((lines, days))
    }

    /// С какого часа начинается новый день (0–5).
    pub fn day_start(st: &Store) -> u8 {
        st.get::<u8>(SETTING, crate::edit::DAY_START).ok().flatten().unwrap_or(0).min(5)
    }

    /// С какого часа и по какой идёт шкала «По часам».
    pub fn hours(st: &Store) -> [u8; 2] {
        st.get::<[u8; 2]>(SETTING, crate::edit::DAY_HOURS).ok().flatten().filter(|[a, b]| *b <= 24 && a + 4 <= *b).unwrap_or([8, 22])
    }

    /// Удалённое за последние 30 дней: последнее — первым.
    pub fn deleted(&self) -> Res<Vec<Deleted>> {
        let rows: Vec<(String, Gone)> = self.rows("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'gone'", &[])?;
        let mut out = Vec::new();
        for (id, g) in rows {
            let Ok(at) = g.at.parse::<jiff::ZonedDateTime>() else { continue };
            let days = (self.clock.now.as_second() - at.timestamp().as_second()) / 86_400;
            if days >= KEEP_DELETED {
                continue;
            }
            // Один день повтора, «это и следующие» с какого-то дня — или обычная строка.
            let one = split_day(&id);
            if let Some(h) = self.get::<Habit>(HABIT, &id)? {
                out.push(Deleted { id, text: h.text, ink: h.ink, day: None, repeat: None, habit: true, at: at.timestamp().as_second() });
                continue;
            }
            let (item, day, repeat) = match one.or_else(|| split_since(&id)) {
                None => (self.get(ITEM, &id)?, self.get::<Place>(PLACE, &id)?.and_then(|p| self.here(&p).0), None),
                Some((series, day)) => match self.series(series)? {
                    Some(s) => (self.item(&day_id(series, day))?, Some(day), one.is_none().then(|| s.at(day).1.rule.label())),
                    None => (None, None, None),
                },
            };
            let Some(item) = item else { continue };
            out.push(Deleted { id, text: item.text, ink: item.ink, day, repeat, habit: false, at: at.timestamp().as_second() });
        }
        out.sort_by_key(|d| -d.at);
        Ok(out)
    }
}

/// Сколько дней удалённое можно вернуть.
pub(crate) const KEEP_DELETED: i64 = 30;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Deleted {
    pub id: String,
    pub text: String,
    pub ink: Ink,
    pub day: Option<Date>,
    /// Удалили повтор, начиная с этого дня: его правило словами.
    pub repeat: Option<String>,
    /// Это привычка.
    pub habit: bool,
    /// Когда удалили: секунды Unix.
    pub at: i64,
}

/// Общая запись серии, поверх которой — то, что у этого дня своё; `null` — у него этого нет.
fn merged<T: DeserializeOwned>(mut base: Value, own: Option<Value>) -> Option<T> {
    if let (Value::Object(b), Some(Value::Object(own))) = (&mut base, own) {
        for (k, v) in own {
            if v.is_null() {
                b.remove(&k);
            } else {
                b.insert(k, v);
            }
        }
    }
    serde_json::from_value(base).ok()
}

/// Чем строка этого дня отличается от общей: только это у него и записывается. `None` — ничем.
pub(crate) fn own(base: &Value, now: &Value) -> Option<Value> {
    let (Value::Object(base), Value::Object(now)) = (base, now) else { return Some(now.clone()) };
    let mut out = serde_json::Map::new();
    for (k, v) in now.iter().filter(|(k, v)| base.get(*k) != Some(v)) {
        out.insert(k.clone(), v.clone());
    }
    for k in base.keys().filter(|k| !now.contains_key(*k)) {
        out.insert(k.clone(), Value::Null);
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// По месту на странице; одинаковые места (их выбрали на двух устройствах) — по номеру строки.
pub(crate) fn by_order(a: &Line, b: &Line) -> Ordering {
    (&a.order, &a.id).cmp(&(&b.order, &b.id))
}
