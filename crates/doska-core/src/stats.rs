//! Итоги недели, месяца, года и любых дней: сколько сделано и когда, что именно, что осталось — и что человек написал об этом
//! сам.
//!
//! Счёт не хранится: он каждый раз идёт по страницам — тем же, что на экране, и так же, как «Сделано 3 из 8» на странице дня.
//! Поэтому поправленный прошлый день сразу меняет и неделю, и год. Дело считается там, где стоит теперь: перенесли и сделали
//! в другой неделе — оно сделано там, а здесь — «перенесено». Повтор — каждый день отдельно. События на несколько дней,
//! заметки и следы — не дела.
//!
//! Хранятся только слова ([`SAID`]). Неделя относится к месяцу, где её четверг.

use crate::book::{Book, Line, Page};
use crate::clock::{add_days, days_between};
use crate::edit::{Change, Desk};
use crate::filter::Filter;
use crate::records::*;
use crate::tags;
use crate::words::weekday;
use crate::Res;
use jiff::civil::{date, Date};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Дней больше — перечисляется только главное, остальное видно числами.
const LONG: i32 = 62;
/// Дольше года за раз не считаем.
pub const MAX_DAYS: i32 = 366;
/// Без длительности дело занимает полчаса — как на шкале дня.
const HALF: u32 = 30;
const MAX_WORDS: usize = 10_000;

/// Что посчитать: дни, такие же дни раньше — с чем сравнить — и какие дела.
#[derive(Clone, Debug, Deserialize)]
pub struct Ask {
    pub term: Term,
    pub from: Date,
    pub to: Date,
    pub before: (Date, Date),
    #[serde(default)]
    pub filter: Filter,
}

/// Личное и рабочее порознь.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Both<T> {
    pub own: T,
    pub work: T,
}

impl<T> Both<T> {
    pub fn at(&mut self, ink: Ink) -> &mut T {
        match ink {
            Ink::Own => &mut self.own,
            Ink::Work => &mut self.work,
        }
    }
}

/// Дела за день: сделано, не сделано, ещё впереди, вычеркнуто.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tally {
    pub done: u32,
    pub left: u32,
    pub ahead: u32,
    pub dropped: u32,
}

/// Сделано и всего.
pub type Pair = (u32, u32);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DayTally {
    pub day: Date,
    pub off: bool,
    #[serde(flatten)]
    pub of: Both<Tally>,
}

/// Занято по часам, минут; пересечения считаются один раз, поэтому `all` — не всегда сумма.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Busy {
    pub all: u32,
    #[serde(flatten)]
    pub of: Both<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TagCount {
    pub name: String,
    #[serde(flatten)]
    pub of: Both<Pair>,
}

/// Событие на несколько дней.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Trip {
    pub id: String,
    pub day: Date,
    pub until: Date,
    pub ink: Ink,
    pub text: String,
}

/// Дело в списке: было ли главным, сколько раз его переносили, повтор ли это.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Brief {
    pub id: String,
    pub day: Date,
    pub ink: Ink,
    pub text: String,
    pub main: bool,
    pub moves: u32,
    pub repeat: bool,
}

/// Дело ушло дальше этих дней; `to` — где оно теперь, `None` — «Когда-нибудь».
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Later {
    #[serde(flatten)]
    pub line: Brief,
    pub to: Option<Date>,
}

/// Написанное своими словами; `from` — первый день недели, месяца или года.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Words {
    pub term: Term,
    pub from: Date,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stats {
    pub term: Term,
    pub from: Date,
    pub to: Date,
    /// Самый ранний день, на котором что-то стоит.
    pub first: Option<Date>,
    pub days: Vec<DayTally>,
    pub before: Both<Pair>,
    /// Главные дела.
    pub main: Both<Pair>,
    pub busy: Busy,
    /// Сколько дел ушло на другой день хотя бы раз.
    pub moved: Both<u32>,
    pub tags: Vec<TagCount>,
    pub events: Vec<Trip>,
    /// Сделанное, по порядку страниц; за много дней — только главное.
    pub done: Vec<Brief>,
    /// Не сделанное на прошлых страницах; за много дней не перечисляется.
    pub left: Vec<Brief>,
    pub later: Vec<Later>,
    /// Своими словами: за сам срок и за недели или месяцы внутри него.
    pub words: Vec<Words>,
}

/// Первый и последний день недели, месяца или года, в которых стоит этот день.
pub fn term_of(term: Term, day: Date) -> (Date, Date) {
    match term {
        Term::Week => {
            let from = add_days(day, 1 - weekday(day) as i32);
            (from, add_days(from, 6))
        }
        Term::Month => (day.first_of_month(), day.last_of_month()),
        Term::Year => (day.first_of_year(), day.last_of_year()),
        Term::Days => (day, day),
    }
}

/// Дело ли это: его отмечают, и оно стоит на этой странице.
fn is_task(l: &Line) -> bool {
    l.kind == Kind::Task && l.moved.is_none()
}

fn count<'a>(lines: impl Iterator<Item = &'a Line>) -> Both<Pair> {
    let mut out = Both::<Pair>::default();
    for l in lines {
        let (done, all) = out.at(l.ink);
        *done += (l.state == Some(State::Done)) as u32;
        *all += 1;
    }
    out
}

impl Book<'_> {
    /// Страницы, на которых только подходящее под фильтр.
    fn sifted(&self, from: Date, to: Date, f: &Filter) -> Res<Vec<Page>> {
        if !(1..=MAX_DAYS).contains(&(days_between(from, to) + 1)) {
            return Err("Итоги считаются не больше чем за год".into());
        }
        let mut pages = self.outlines(from, to)?;
        if f.is_on() {
            for p in &mut pages {
                for list in [&mut p.spans, &mut p.top, &mut p.rest] {
                    list.retain(|l| f.fits(l));
                }
            }
        }
        Ok(pages)
    }

    /// Сколько дел сделано за эти дни и сколько их всего.
    pub fn done_in(&self, from: Date, to: Date) -> Res<(usize, usize)> {
        Ok(self.outlines(from, to)?.iter().map(Page::done).fold((0, 0), |(a, b), (c, d)| (a + c, b + d)))
    }

    /// Занятое время этих строк за один день, минут.
    fn busy<'b>(&self, lines: impl Iterator<Item = &'b Line>) -> u32 {
        let mut spans: Vec<(u32, u32)> = lines
            .filter(|l| l.kind != Kind::Note && l.moved.is_none())
            .filter_map(|l| {
                let from = self.clock.rank(l.time?) as u32;
                Some((from, from + l.dur.unwrap_or(HALF)))
            })
            .collect();
        spans.sort_unstable();
        let (mut sum, mut end) = (0, 0);
        for (a, b) in spans {
            sum += b.saturating_sub(a.max(end));
            end = end.max(b);
        }
        sum
    }

    fn brief(&self, l: &Line, day: Date) -> Res<Brief> {
        let moves = self.under(TRACE, &l.id)?.len() as u32;
        Ok(Brief { id: l.id.clone(), day, ink: l.ink, text: l.text.clone(), main: l.top > 0, moves, repeat: l.repeat.is_some() || split_day(&l.id).is_some() })
    }

    pub fn stats(&self, ask: &Ask) -> Res<Stats> {
        let today = self.clock.today();
        let Ask { term, from, to, filter: f, .. } = ask;
        let (from, to) = (*from, *to);
        let long = days_between(from, to) + 1 > LONG;
        let pages = self.sifted(from, to, f)?;
        let before = self.sifted(ask.before.0, ask.before.1, f)?;

        let mut out = Stats {
            term: *term,
            from,
            to,
            first: self.first()?,
            days: Vec::with_capacity(pages.len()),
            before: count(before.iter().flat_map(Page::lines).filter(|l| is_task(l))),
            main: Both::default(),
            busy: Busy::default(),
            moved: Both::default(),
            tags: Vec::new(),
            events: Vec::new(),
            done: Vec::new(),
            left: Vec::new(),
            later: Vec::new(),
            words: self.said(*term, from, to)?,
        };
        // Метку пишут по-разному, а она одна: имя — то, что встретилось чаще.
        let mut names: Vec<String> = Vec::new();
        let mut by_tag: BTreeMap<String, Both<Pair>> = BTreeMap::new();
        let (mut gone, mut trips) = (HashSet::new(), HashSet::new());
        for p in &pages {
            let Some(day) = p.day else { continue };
            for l in &p.spans {
                if let (Some(day), Some(until), true) = (l.day, l.until, trips.insert(l.id.as_str())) {
                    out.events.push(Trip { id: l.id.clone(), day, until, ink: l.ink, text: l.text.clone() });
                }
            }
            let lines = || p.top.iter().chain(&p.rest);
            out.busy.all += self.busy(lines());
            for ink in [Ink::Own, Ink::Work] {
                *out.busy.of.at(ink) += self.busy(lines().filter(|l| l.ink == ink));
            }
            let mut of = Both::<Tally>::default();
            for l in lines() {
                if let Some(m) = l.moved {
                    if gone.insert(l.id.as_str()) {
                        *out.moved.at(l.ink) += 1;
                        // Ушло дальше этих дней и всё ещё ждёт.
                        if !long && m.to.is_none_or(|d| d > to) && self.get::<Mark>(MARK, &l.id)?.is_none() {
                            out.later.push(Later { line: self.brief(l, day)?, to: m.to });
                        }
                    }
                    continue;
                }
                if l.kind != Kind::Task {
                    continue;
                }
                let t = of.at(l.ink);
                match l.state {
                    Some(State::Done) => t.done += 1,
                    Some(State::Dropped) => t.dropped += 1,
                    None if day < today => t.left += 1,
                    None => t.ahead += 1,
                }
                let done = l.state == Some(State::Done);
                let add = |to: &mut Both<Pair>| {
                    let (n, all) = to.at(l.ink);
                    *n += done as u32;
                    *all += 1;
                };
                if l.top > 0 {
                    add(&mut out.main);
                }
                for name in &l.tags {
                    add(by_tag.entry(tags::key(name)).or_default());
                    names.push(name.clone());
                }
                if done && (!long || l.top > 0) {
                    out.done.push(self.brief(l, day)?);
                } else if !long && l.state.is_none() && day < today {
                    out.left.push(self.brief(l, day)?);
                }
            }
            out.days.push(DayTally { day, off: p.off, of });
        }
        out.events.sort_by(|a, b| (a.day, &a.id).cmp(&(b.day, &b.id)));
        // Частые — первыми: порядок `tags::count` и есть «сколько дел с меткой».
        out.tags = tags::count(names).into_iter().filter_map(|t| Some(TagCount { of: by_tag.remove(&tags::key(&t.name))?, name: t.name })).collect();
        Ok(out)
    }

    /// Написанное своими словами: за сам срок и за те, из которых он состоит, — недели месяца, месяцы года.
    fn said(&self, term: Term, from: Date, to: Date) -> Res<Vec<Words>> {
        let words = |id: &str, v| -> Option<Words> {
            let (term, from) = split_said(id)?;
            Some(Words { term, from, text: serde_json::from_value::<Said>(v).ok()?.text })
        };
        let mut out = Vec::new();
        if term != Term::Days {
            let id = said_id(term, from);
            out.extend(self.get(SAID, &id)?.and_then(|v| words(&id, v)));
        }
        let part = match term {
            Term::Week => return Ok(out),
            Term::Month => Term::Week,
            Term::Year => Term::Month,
            Term::Days if days_between(from, to) + 1 > LONG => Term::Month,
            Term::Days => Term::Week,
        };
        // Неделя — там, где её четверг.
        let shift = if part == Term::Week { 3 } else { 0 };
        let (a, b) = (said_id(part, add_days(from, -shift)), said_id(part, add_days(to, 1 - shift)));
        out.extend(self.range(SAID, &a, &b)?.into_iter().filter_map(|(id, v)| words(&id, v)));
        Ok(out)
    }
}

impl Desk<'_> {
    /// Итоги своими словами; пусто — убрать.
    pub fn say(&mut self, w: &Words) -> Res<Change> {
        if w.term == Term::Days {
            return Err("Своими словами — за неделю, месяц или год".into());
        }
        let id = said_id(w.term, term_of(w.term, w.from).0);
        let words: String = w.text.trim().chars().take(MAX_WORDS).collect();
        if words.is_empty() {
            self.unset(SAID, &id)?;
        } else {
            let rest = self.book().get::<Said>(SAID, &id)?.map(|s| s.rest).unwrap_or_default();
            self.set(SAID, &id, &Said { text: words, rest })?;
        }
        self.commit()
    }
}

/// Такой же срок раньше — для сравнения; этот ещё идёт — за столько же его дней: по тот же день недели, месяца или года.
pub fn before(term: Term, from: Date, to: Date, today: Date) -> (Date, Date) {
    let ongoing = (from..=to).contains(&today);
    let back = |day: Date| match term {
        Term::Week => add_days(day, -7),
        Term::Month => {
            let first = add_days(day.first_of_month(), -1).first_of_month();
            date(first.year(), first.month(), day.day().min(first.last_of_month().day()))
        }
        Term::Year => {
            let first = date(day.year() - 1, day.month(), 1);
            date(first.year(), first.month(), day.day().min(first.last_of_month().day()))
        }
        Term::Days => day,
    };
    if term == Term::Days {
        let n = days_between(from, if ongoing { today } else { to }) + 1;
        return (add_days(from, -n), add_days(from, -1));
    }
    let (a, b) = term_of(term, back(from));
    (a, if ongoing { back(today) } else { b })
}
