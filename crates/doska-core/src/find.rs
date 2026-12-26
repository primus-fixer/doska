//! Поиск по всем страницам: текст, заметки, подпункты и метки. Слово находится в любой форме, в транслите и набранное не в той
//! раскладке (`kit_core::search`); `#слово` ищет только метки.
//!
//! Слова всех строк держатся в памяти ключами: первый поиск их готовит, дальше догоняется только то, что поменялось, — по
//! журналу событий, поэтому видно и правки другого устройства, и сделанное кнопкой уведомления.
//!
//! Повтор показывается один раз, ближайшим днём. Но если слово есть только у одного его дня — в заметке к планёрке 12 декабря,
//! — находится этот день.
//!
//! Включён фильтр — находится только подходящее под него ([`crate::filter`]), и слов тогда может не быть вовсе: «всё рабочее с
//! меткой #объект». Итоги своими словами ([`SAID`]) ищутся вместе со строками, пока фильтра нет: ни цвета, ни меток у них нет.

use crate::book::{outside, Book, Line, Series};
use crate::clock::{add_days, Hm};
use crate::filter::{Filter, Hide};
use crate::records::*;
use crate::tags;
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::search::{index_text, other_layout, Query};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

/// Записи, по которым ищут; `gone` — чтобы не показывать удалённое, `place` — чтобы не читать день у каждой строки, которая
/// подошла: по короткому слову их тысячи.
const KINDS: [&str; 6] = [ITEM, NOTE, SUB, GONE, PLACE, SAID];
/// Сколько строк показать впереди, на прошлых страницах и без даты.
const SHOW: [usize; 3] = [100, 100, 50];
/// И сколько итогов своими словами.
const SHOW_SAID: usize = 20;
/// Пришло больше — дешевле прочитать всё заново.
const MANY: i64 = 3_000;

/// Что нашлось.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    /// Сегодня и дальше: ближайшие — первыми.
    pub ahead: Vec<Hit>,
    /// На прошлых страницах: последние — первыми.
    pub past: Vec<Hit>,
    /// Без даты.
    pub loose: Vec<Hit>,
    /// Итоги своими словами: последние — первыми.
    pub said: Vec<SaidHit>,
    /// Сколько строк и итогов подошло всего; показаны не больше, чем в [`SHOW`].
    pub all: usize,
    /// По набранному ничего нет, а в другой раскладке нашлось: по чему искали.
    pub other: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    #[serde(flatten)]
    pub line: Line,
    /// Подошедшие слова текста: с какого знака и по какой, без него. Счёт — как в JavaScript, по UTF-16.
    pub spots: Vec<(usize, usize)>,
    /// Слова нет в тексте: где оно.
    pub also: Option<Also>,
}

/// Слово нашлось в итогах: за какой срок и рядом с чем.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SaidHit {
    pub term: Term,
    pub from: Date,
    pub text: String,
    pub spots: Vec<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Where {
    Note,
    Sub,
    Tag,
}

/// Кусок заметки, подпункт или метка, в которых нашлось слово.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Also {
    pub what: Where,
    pub text: String,
    pub spots: Vec<(usize, usize)>,
}

/// Что ищут: слова — где угодно, метки — только среди меток; и только подходящее под фильтр.
struct Ask<'a> {
    query: Query,
    /// Начала ключей каждого слова, с пробелом впереди: ключи строки лежат через пробел.
    words: Vec<Vec<String>>,
    tags: Vec<String>,
    filter: &'a Filter,
}

impl<'a> Ask<'a> {
    fn parse(q: &str, filter: &'a Filter) -> Ask<'a> {
        let (tags, words): (Vec<&str>, Vec<&str>) = q.split_whitespace().partition(|w| w.starts_with('#'));
        let query = Query::parse(&words.join(" "));
        let words = query.words().iter().map(|starts| starts.iter().map(|s| format!(" {s}")).collect()).collect();
        Ask { query, words, tags: tags.into_iter().map(tags::key).filter(|t| !t.is_empty()).collect(), filter }
    }

    /// Ни слова: ищут только по фильтру.
    fn wordless(&self) -> bool {
        self.words.is_empty() && self.tags.is_empty()
    }

    /// Все слова и метки есть хотя бы в одной из записей.
    fn fits(&self, all: &[&Entry]) -> bool {
        self.words.iter().all(|w| all.iter().any(|e| e.has(w))) && self.tags.iter().all(|t| all.iter().any(|e| e.tagged(t)))
    }

    /// Хоть что-то из запроса есть именно здесь.
    fn touches(&self, e: &Entry) -> bool {
        self.words.iter().any(|w| e.has(w)) || self.tags.iter().any(|t| e.tagged(t))
    }

    /// Подходит ли под фильтр обычная строка — по тому, что о ней известно без чтения.
    fn passes(&self, e: &Entry, id: &str, day: Option<Date>, more: &More) -> bool {
        let main = || day.is_some_and(|d| more.tops.contains(&(d, id.to_string())));
        self.filter.ink(e.ink) && (self.filter.kind(e.kind, false) || self.filter.asks_main() && main()) && self.filter.tagged(e.tags.values().flatten().cloned()) && !more.marked.contains(id)
    }

    /// Подходит ли строка, какой она показана.
    fn fits_line(&self, l: &Line) -> bool {
        if !self.filter.fits(l) {
            return false;
        }
        let mut e = Entry::default();
        e.put(ITEM, "", Some(Words { text: l.text.clone(), tags: l.tags.clone(), ..Words::default() }));
        e.put(NOTE, "", Some(Words { text: l.note.clone(), ..Words::default() }));
        for s in &l.subs {
            e.put(SUB, &s.id, Some(Words { text: s.text.clone(), ..Words::default() }));
        }
        self.fits(&[&e])
    }

    fn spots(&self, text: &str) -> Vec<(usize, usize)> {
        self.query.spots(text).into_iter().map(|r| utf16(text, r)).collect()
    }

    fn hit(&self, line: Line) -> Hit {
        let own = keyed(&line.text);
        let missing: Vec<&Vec<String>> = self.words.iter().filter(|w| !has(&own, w)).collect();
        let here = |text: &str| missing.iter().any(|w| has(&keyed(text), w));
        let also = if missing.is_empty() {
            None
        } else if here(&line.note) {
            Some((Where::Note, self.cut(&line.note, &here)))
        } else if let Some(s) = line.subs.iter().find(|s| here(&s.text)) {
            Some((Where::Sub, self.cut(&s.text, &here)))
        } else {
            line.tags.iter().find(|t| here(t)).map(|t| (Where::Tag, format!("#{t}")))
        };
        let also = also.map(|(what, text)| Also { what, spots: self.spots(&text), text });
        Hit { spots: self.spots(&line.text), also, line }
    }

    /// Строчка заметки с первым подошедшим словом; длинная — только вокруг него.
    fn cut(&self, text: &str, here: &dyn Fn(&str) -> bool) -> String {
        const BEFORE: usize = 30;
        const ALL: usize = 110;
        let at = self.query.spots(text).into_iter().find(|r| here(&text[r.clone()])).map_or(0, |r| r.start);
        let head = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let tail = text[at..].find('\n').map_or(text.len(), |i| at + i);
        // От слова назад — до начала какого-то слова, но не дальше `BEFORE` знаков.
        let near = text[head..at].char_indices().rev().take(BEFORE).last().map_or(at, |(i, _)| head + i);
        let from = if near == head { head } else { text[near..at].find(char::is_whitespace).map_or(at, |n| near + n) };
        let rest = &text[from..tail];
        let (to, more) = match rest.char_indices().nth(ALL) {
            Some((i, _)) => (rest[..i].rfind(char::is_whitespace).filter(|n| from + n > at).unwrap_or(i), true),
            None => (rest.len(), false),
        };
        format!("{}{}{}", if from > head { "… " } else { "" }, rest[..to].trim(), if more { "…" } else { "" })
    }
}

/// Чего нет в словах строк, а фильтру нужно: главные дела — «день, строка» — и отмеченные. Не спрашивали — пусто.
#[derive(Default)]
struct More {
    tops: HashSet<(Date, String)>,
    marked: HashSet<String>,
}

impl More {
    fn of(book: &Book, f: &Filter) -> Res<More> {
        let mut out = More::default();
        if f.asks_main() {
            for (key, v) in book.range(TOP, "", "~")? {
                let day = key.split_once('/').and_then(|(d, _)| d.parse().ok());
                out.tops.extend(day.zip(serde_json::from_value::<Top>(v).ok().map(|t| t.line)));
            }
        }
        if f.hides(Hide::Done) {
            let mut st = book.store().conn().prepare_cached("SELECT id FROM items WHERE kind = 'mark' AND deleted = 0").map_err(text)?;
            let ids = st.query_map([], |r| r.get::<_, String>(0)).map_err(text)?;
            for id in ids {
                out.marked.insert(id.map_err(text)?);
            }
        }
        Ok(out)
    }
}

/// Границы в байтах — знаками UTF-16.
fn utf16(text: &str, r: Range<usize>) -> (usize, usize) {
    let n = |s: &str| s.encode_utf16().count();
    let from = n(&text[..r.start]);
    (from, from + n(&text[r]))
}

/// Ключи слов текста: « otchet smeta ». Пусто — слов нет.
fn keyed(text: &str) -> String {
    let keys = index_text(text);
    if keys.is_empty() { keys } else { format!(" {keys}") }
}

fn has(keyed: &str, starts: &[String]) -> bool {
    starts.iter().any(|s| keyed.contains(s.as_str()))
}

/// Что в записи ищут; у записи о месте — где стоит строка.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Words {
    text: String,
    kind: Kind,
    ink: Ink,
    tags: Vec<String>,
    off: bool,
    day: Option<Date>,
    until: Option<Date>,
    time: Option<Hm>,
    zone: Option<String>,
}

/// Слова одной строки, серии или одного дня серии — по записям.
#[derive(Default)]
struct Entry {
    words: Vec<(String, String)>,
    tags: BTreeMap<String, Vec<String>>,
    /// Вид и цвет обычной строки.
    kind: Kind,
    ink: Ink,
    gone: bool,
    /// Место обычной строки.
    place: Option<Place>,
}

impl Entry {
    fn put(&mut self, kind: &str, id: &str, now: Option<Words>) {
        match kind {
            GONE => {
                self.gone = now.is_some();
                return;
            }
            PLACE => {
                self.place = now.map(|w| Place { day: w.day, until: w.until, time: w.time, zone: w.zone, ..Place::default() });
                return;
            }
            _ => {}
        }
        let key = format!("{kind} {id}");
        self.words.retain(|(k, _)| *k != key);
        self.tags.remove(&key);
        let Some(w) = now.filter(|w| !w.off) else { return };
        if kind == ITEM {
            (self.kind, self.ink) = (w.kind, w.ink);
        }
        let words = keyed(&format!("{} {}", w.text, w.tags.join(" ")));
        if !words.is_empty() {
            self.words.push((key.clone(), words));
        }
        if !w.tags.is_empty() {
            self.tags.insert(key, w.tags.iter().map(|t| tags::key(t)).collect());
        }
    }

    fn has(&self, starts: &[String]) -> bool {
        self.words.iter().any(|(_, w)| has(w, starts))
    }

    fn tagged(&self, start: &str) -> bool {
        self.tags.values().flatten().any(|t| t.starts_with(start))
    }

    /// С каких дней у серии что-то менялось.
    fn since(&self) -> impl Iterator<Item = Date> + '_ {
        self.words.iter().filter_map(|(key, _)| {
            let (kind, id) = key.split_once(' ')?;
            let of = if kind == SUB { split_sub(id)?.0 } else { id };
            split_since(of).map(|(_, day)| day)
        })
    }
}

/// Слова всех строк.
#[derive(Default)]
pub struct Index {
    lines: HashMap<String, Entry>,
    /// Итоги своими словами: ключи их слов.
    said: BTreeMap<String, String>,
    /// Последний учтённый номер события каждого устройства.
    known: BTreeMap<String, i64>,
    /// Сколько изменений было в базе — здесь и из другого процесса, — когда смотрели в последний раз.
    at: Option<(u64, i64)>,
}

impl Index {
    /// Чья это запись: строка, серия или один день серии.
    fn owner(kind: &str, id: &str) -> Option<String> {
        let of = if kind == SUB { split_sub(id)?.0 } else { id };
        match split_since(of) {
            // Серию удалили с какого-то дня: сама она остаётся.
            Some(_) if kind == GONE => None,
            Some((series, _)) => Some(series.into()),
            None => Some(of.into()),
        }
    }

    fn put(&mut self, kind: &str, id: &str, body: Option<&str>) {
        let words: Option<Words> = body.and_then(|b| serde_json::from_str(b).ok());
        if kind == SAID {
            match words {
                Some(w) => drop(self.said.insert(id.into(), keyed(&w.text))),
                None => drop(self.said.remove(id)),
            }
            return;
        }
        let Some(owner) = Index::owner(kind, id) else { return };
        self.lines.entry(owner).or_default().put(kind, id, words);
    }

    /// Догоняет базу.
    fn catch_up(&mut self, book: &Book) -> Res<()> {
        let st = book.store();
        let now = (st.conn().total_changes(), outside(st)?);
        if self.at == Some(now) {
            return Ok(());
        }
        let versions = st.versions().map_err(text)?;
        let known = |device: &str| self.known.get(device).copied().unwrap_or(0);
        let fresh: i64 = versions.iter().map(|(d, n)| n - known(d)).sum();
        if self.at.is_none() || fresh > MANY {
            self.lines.clear();
            self.said.clear();
            // Подряд, а не по указателю видов: так читается вдвое быстрее.
            let sql = format!("SELECT kind, id, body FROM items NOT INDEXED WHERE deleted = 0 AND kind IN ('{}')", KINDS.join("', '"));
            let mut rows = st.conn().prepare(&sql).map_err(text)?;
            let mut rows = rows.query([]).map_err(text)?;
            while let Some(r) = rows.next().map_err(text)? {
                let (kind, id, body): (String, String, String) = (r.get(0).map_err(text)?, r.get(1).map_err(text)?, r.get(2).map_err(text)?);
                self.put(&kind, &id, Some(&body));
            }
        } else {
            let news: Vec<(String, i64, i64)> = versions.iter().map(|(d, n)| (d.clone(), known(d) + 1, *n)).filter(|(_, a, b)| a <= b).collect();
            let mut changed = BTreeSet::new();
            for (device, from, to) in news {
                for ev in st.events_range(&device, from, to).map_err(text)? {
                    let (crate::EventBody::Put { kind, id, .. } | crate::EventBody::Del { kind, id }) = ev.body;
                    if KINDS.contains(&kind.as_str()) {
                        changed.insert((kind, id));
                    }
                }
            }
            for (kind, id) in changed {
                let body = st.get::<serde_json::Value>(&kind, &id).map_err(text)?.map(|v| v.to_string());
                self.put(&kind, &id, body.as_deref());
            }
        }
        (self.known, self.at) = (versions, Some(now));
        Ok(())
    }

    /// Ищет. Пустой запрос без фильтра — ничего, но слова готовятся заранее: экран поиска зовёт так, пока открывается.
    pub fn find(&mut self, book: &Book, q: &str, filter: &Filter) -> Res<Found> {
        self.catch_up(book)?;
        let found = self.look(book, &Ask::parse(q, filter))?;
        if found.all > 0 {
            return Ok(found);
        }
        // Ничего нет — может, забыли переключить раскладку.
        let Some(other) = other_layout(q) else { return Ok(found) };
        let again = self.look(book, &Ask::parse(&other, filter))?;
        Ok(if again.all > 0 { Found { other: Some(other), ..again } } else { found })
    }

    fn look(&self, book: &Book, ask: &Ask) -> Res<Found> {
        let f = ask.filter;
        if ask.wordless() && !f.is_on() {
            return Ok(Found::default());
        }
        let more = More::of(book, f)?;
        let today = book.clock.today();
        let series: HashMap<String, Series> = book.all_series()?.into_iter().map(|s| (s.id.clone(), s)).collect();
        let mut found: [Vec<(Option<Date>, String)>; 3] = Default::default();
        let mut add = |day: Option<Date>, until: Option<Date>, id: String| {
            let i = day.map_or(2, |d| (until.unwrap_or(d) < today) as usize);
            found[i].push((day, id));
        };
        for (id, e) in self.lines.iter().filter(|(_, e)| !e.gone) {
            let line = match (split_day(id), series.get(id)) {
                (Some(_), _) | (_, Some(_)) if f.hides(Hide::Repeat) => None,
                (Some((s, _)), _) => {
                    let base = self.lines.get(s);
                    let all: Vec<&Entry> = base.into_iter().chain([e]).collect();
                    if ask.touches(e) && ask.fits(&all) { book.line(id)?.filter(|l| ask.fits_line(l)) } else { None }
                }
                (None, Some(s)) if ask.fits(&[e]) => nearest(book, s, e, ask)?,
                (None, None) if ask.fits(&[e]) => {
                    // Таких бывает много: вся строка читается, только если её покажут.
                    if let Some(p) = &e.place {
                        let day = book.here(p).0;
                        if ask.passes(e, id, day, &more) {
                            add(day, p.until, id.clone());
                        }
                    }
                    None
                }
                _ => None,
            };
            if let Some(l) = line {
                add(l.day, l.until, l.id);
            }
        }
        // Главным делают один день повтора, а не всю серию, — такие дни находятся по самой отметке.
        for (_, id) in more.tops.iter().filter(|(_, id)| split_day(id).is_some() && !f.hides(Hide::Repeat)) {
            if let Some(l) = book.line(id)?.filter(|l| ask.fits_line(l)) {
                add(l.day, l.until, l.id);
            }
        }
        for list in &mut found {
            list.sort();
            // Один и тот же день повтора мог подойти и сам, и как ближайший.
            list.dedup();
        }
        found[1].reverse();
        let said: Vec<(Date, Term, &String)> = match f.is_on() || ask.words.is_empty() || !ask.tags.is_empty() {
            true => Vec::new(),
            false => {
                let fits = self.said.iter().filter(|(_, words)| ask.words.iter().all(|w| has(words, w)));
                let mut fits: Vec<_> = fits.filter_map(|(id, _)| split_said(id).map(|(term, from)| (from, term, id))).collect();
                fits.sort_by_key(|(from, _, _)| std::cmp::Reverse(*from));
                fits
            }
        };
        let mut out = Found { all: found.iter().map(Vec::len).sum::<usize>() + said.len(), ..Found::default() };
        for (from, term, id) in said.into_iter().take(SHOW_SAID) {
            let Some(s) = book.get::<Said>(SAID, id)? else { continue };
            let text = ask.cut(&s.text, &|w| ask.words.iter().any(|x| has(&keyed(w), x)));
            out.said.push(SaidHit { term, from, spots: ask.spots(&text), text });
        }
        for (to, (from, n)) in [&mut out.ahead, &mut out.past, &mut out.loose].into_iter().zip(found.iter().zip(SHOW)) {
            for (_, id) in from.iter().take(n) {
                to.extend(book.line(id)?.map(|l| ask.hit(l)));
            }
        }
        out.ahead.sort_by_key(|h| (h.line.day, h.line.time.map_or(u16::MAX, |t| t.minutes())));
        Ok(out)
    }
}

/// Повтор показывается один раз: последний его вид, в котором слова ещё есть, — ближайшим к сегодняшнему днём. «Без
/// сделанного» — ближайшим из тех, что ещё не отмечены.
fn nearest(book: &Book, s: &Series, e: &Entry, ask: &Ask) -> Res<Option<Line>> {
    /// Дальше недели вперёд дела редко отмечают заранее.
    const TRIES: usize = 8;
    let starts: BTreeSet<Date> = e.since().chain([s.start()]).collect();
    let mut end = None;
    for from in starts.into_iter().rev() {
        let mut next = from;
        for _ in 0..if ask.filter.hides(Hide::Done) { TRIES } else { 1 } {
            let Some(day) = book.near(s, next, end)? else { break };
            match book.line(&day_id(&s.id, day))? {
                Some(line) if ask.fits_line(&line) => return Ok(Some(line)),
                Some(line) if line.state.is_some() && day >= book.clock.today() => next = add_days(day, 1),
                _ => break,
            }
        }
        end = Some(from);
    }
    Ok(None)
}
