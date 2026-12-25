//! Что видно в виджетах на главном экране телефона.
//!
//! Всё, что показывают виджеты, собрано здесь словами и числами: рисует их Kotlin (`plugins/day-bg`), и считать ему нечего.
//! С PIN-кодом текста нет вовсе — только сколько дел и который час.

use crate::book::{Book, Dot, Line};
use crate::clock::{add_days, days_between};
use crate::habits::View;
use crate::records::{Ink, Kind, Often, State};
use crate::words::{clock as hours, day_month, plural, span, weekday, MONTH_NAMES, SHORT, WEEKDAYS};
use crate::Res;
use jiff::civil::Date;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Glance {
    /// Текст скрыт PIN-кодом.
    pub hidden: bool,
    pub day: Date,
    /// «25 декабря»
    pub date: String,
    /// «пятница, сделано 2 из 7»
    pub sub: String,
    /// Отрывной календарь: «декабрь», 25, «пятница».
    pub month: &'static str,
    pub number: i8,
    pub weekday: &'static str,
    /// «осталось 5», «всё сделано», «дел нет»
    pub left: String,
    /// «Осталось 5 дел» — вместо строк, когда текст скрыт.
    pub cover: String,
    pub lines: Vec<Row>,
    pub next: Option<Next>,
    pub week: Vec<Cell>,
    pub lanes: Vec<Lane>,
    pub habits: Vec<Tile>,
    /// «отмечено 3 из 5» — рядом с названием виджета, а с PIN-кодом и вместо клеток.
    pub habits_sub: String,
    /// Когда это устареет, секунды Unix: подойдёт время дела или наступит новый день.
    pub until: i64,
}

/// Строка виджета «День».
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub text: String,
    pub time: Option<String>,
    pub ink: Ink,
    pub kind: Kind,
    pub state: Option<State>,
    pub top: bool,
    /// Время прошло, а дело не отмечено.
    pub late: bool,
    /// Для чтения вслух: «9:30, Созвон, рабочее, сделано».
    pub said: String,
}

/// Ближайшее дело или событие со временем.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Next {
    pub time: String,
    pub text: String,
    pub ink: Ink,
    /// «через 35 мин»
    pub wait: String,
}

/// День в виджете «Неделя».
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub day: Date,
    pub name: &'static str,
    pub number: i8,
    pub off: bool,
    pub today: bool,
    pub dots: Vec<Dot>,
    /// Для чтения вслух: «25 декабря, 3 дела».
    pub said: String,
}

/// Событие на несколько дней: с какого по какой день недели (0–6).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Lane {
    pub text: String,
    pub ink: Ink,
    pub from: u8,
    pub to: u8,
}

/// Клетка виджета «Привычки».
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tile {
    pub id: String,
    pub text: String,
    pub ink: Ink,
    pub on: bool,
    /// Какая часть клетки закрашена, 0–1.
    pub part: f32,
    /// Одно число рядом: «3/8» — сделано за день, «2/4» — раз за неделю, «7» — серия.
    pub extra: String,
    /// Число — серия: перед ним огонёк.
    pub run: bool,
    /// Для чтения вслух: «Вода, 3 из 8 стаканов».
    pub said: String,
}

/// Больше строк на экране телефона не бывает.
const MAX_ROWS: usize = 40;
const MAX_DOTS: usize = 6;

/// Собирает всё для виджетов. `keep` — порядок строк и привычек, который уже на экране: отмеченное в виджете стоит, где стояло, пока
/// виджет не обновится сам. `placed` — какие виджеты стоят (`day`, `next`, `habits` и другие): по ним считается, когда
/// обновить, а привычки без своего виджета и не читаются.
/// Возвращает и порядок — его помнят до следующей отметки.
pub fn glance(book: &Book, hidden: bool, keep: Option<&[String]>, placed: &[String]) -> Res<(Glance, Vec<String>)> {
    let c = book.clock;
    let (today, time) = (c.today(), c.time());
    let now = c.rank(time);
    let monday = add_days(today, 1 - weekday(today) as i32);
    let days: Vec<Option<Date>> = (0..7).map(|n| Some(add_days(monday, n))).collect();
    let pages = book.pages(&days)?;
    let page = &pages[days_between(monday, today) as usize];
    let (done, all) = page.done();
    let left = page.lines().filter(|l| l.kind == Kind::Task && l.moved.is_none() && l.state.is_none()).count() as u32;

    // Когда у строки время, она занимает его до `end`.
    let starts = |l: &Line| l.time.filter(|_| l.day == Some(today)).map(|t| c.rank(t));
    let ends = |l: &Line| starts(l).map(|r| r as u32 + l.dur.unwrap_or(0));
    let past = |l: &Line| ends(l).is_some_and(|e| e < now as u32);
    // Сначала то, что впереди; сделанное и прошедшие события уступают место.
    let over = |l: &Line| l.state.is_some() || l.kind == Kind::Event && past(l);
    let mut lines: Vec<&Line> = page.lines().filter(|l| l.moved.is_none()).collect();
    let spot = |l: &Line| keep.and_then(|k| k.iter().position(|id| *id == l.id));
    match keep {
        Some(_) => lines.sort_by_key(|l| spot(l).unwrap_or(usize::MAX)),
        None => lines.sort_by_key(|l| over(l)),
    }
    let mut order: Vec<String> = lines.iter().map(|l| l.id.clone()).collect();
    let rows = lines.iter().take(if hidden { 0 } else { MAX_ROWS }).map(|l| row(l, l.kind == Kind::Task && l.state.is_none() && past(l), today)).collect();

    let ahead = page.lines().filter(|l| l.moved.is_none() && l.state.is_none() && l.kind != Kind::Note);
    let next = ahead.filter(|l| starts(l).is_some_and(|r| r >= now)).min_by_key(|l| starts(l));
    let wait = next.and_then(starts).map(|r| (r - now) as u32);

    // Следующее обновление: новый день, конец строки, у которой он впереди, и новая подпись «через …».
    let mut soon = c.till_next_day();
    let minute = |m: u32| (m * 60) as i64 - c.now.as_second().rem_euclid(60);
    let stands = |name: &str| placed.iter().any(|p| p == name);
    for l in page.lines().filter(|l| l.moved.is_none() && l.state.is_none() && (stands("day") || stands("next"))) {
        if let Some(e) = ends(l).filter(|e| *e >= now as u32) {
            soon = soon.min(minute(e - now as u32 + 1));
        }
    }
    if let Some(w) = wait.filter(|_| stands("next")) {
        soon = soon.min(minute(fresh_for(w)));
    }

    let mut lanes: Vec<Lane> = Vec::new();
    let mut seen = HashSet::new();
    for l in pages.iter().flat_map(|p| &p.spans).filter(|l| seen.insert(&l.id)) {
        let (Some(a), Some(b)) = (l.day, l.until) else { continue };
        let col = |d: Date| days_between(monday, d).clamp(0, 6) as u8;
        lanes.push(Lane { text: if hidden { String::new() } else { l.text.clone() }, ink: l.ink, from: col(a), to: col(b) });
    }
    let week = pages
        .iter()
        .zip(days.iter().flatten())
        .map(|(p, day)| {
            // У событий на несколько дней своя полоса.
            let mut dots: Vec<Dot> = p.top.iter().chain(&p.rest).filter(|l| l.moved.is_none() && l.kind != Kind::Note).map(|l| Dot { ink: l.ink, done: l.state.is_some() }).collect();
            let n = dots.len() as u32;
            dots.sort_by_key(|x| x.done);
            dots.truncate(MAX_DOTS);
            let said = format!("{}, {n} {}", day_month(*day, today), plural(n, "дело", "дела", "дел"));
            Cell { day: *day, name: SHORT[weekday(*day) as usize - 1], number: day.day(), off: p.off, today: *day == today, dots, said }
        })
        .collect();

    let mut habits: Vec<View> = if stands("habits") { book.habits_of(today)?.into_iter().filter(|h| h.due(today)).collect() } else { Vec::new() };
    let marked = habits.iter().filter(|h| h.is_done(today)).count();
    // Все не помещаются — первыми те, что ещё не отмечены.
    match keep {
        Some(k) => habits.sort_by_key(|h| k.iter().position(|id| *id == h.id).unwrap_or(usize::MAX)),
        None => habits.sort_by_key(|h| h.is_done(today)),
    }
    order.extend(habits.iter().map(|h| h.id.clone()));

    let name = WEEKDAYS[weekday(today) as usize - 1];
    let out = Glance {
        hidden,
        day: today,
        date: day_month(today, today),
        sub: if all == 0 { name.into() } else { format!("{name}, сделано {done} из {all}") },
        month: MONTH_NAMES[today.month() as usize - 1],
        number: today.day(),
        weekday: name,
        left: match (all, left) {
            (0, _) => "дел нет".into(),
            (_, 0) => "всё сделано".into(),
            _ => format!("осталось {left}"),
        },
        cover: match (all, left) {
            (0, _) => "Дел нет".into(),
            (_, 0) => "Всё сделано".into(),
            _ => format!("Осталось {left} {}", plural(left, "дело", "дела", "дел")),
        },
        lines: rows,
        next: next.zip(wait).map(|(l, w)| Next { time: l.time.map(hours).unwrap_or_default(), text: if hidden { String::new() } else { l.text.clone() }, ink: l.ink, wait: wait_for(w) }),
        week,
        lanes,
        habits_sub: if habits.is_empty() { "привычек на сегодня нет".into() } else { format!("отмечено {marked} из {}", habits.len()) },
        habits: habits.iter().filter(|_| !hidden).map(|h| tile(h, today)).collect(),
        until: c.now.as_second() + soon.max(1),
    };
    Ok((out, order))
}

fn tile(h: &View, today: Date) -> Tile {
    let (n, of) = h.amount(today);
    let on = h.is_done(today);
    let run = h.goal.is_none() && !matches!(h.often, Often::Times { .. }) && h.run.now > 1;
    let extra = match &h.often {
        _ if h.goal.is_some() => format!("{n}/{of}"),
        Often::Times { times } => format!("{}/{times}", h.done.len()),
        _ if run => h.run.now.to_string(),
        _ => String::new(),
    };
    let state = h.amount_text(today).unwrap_or_else(|| if on { "сделано" } else { "не отмечено" }.into());
    let said = [Some(h.text.clone()), Some(state), h.run_text()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    Tile { id: h.id.clone(), text: h.text.clone(), ink: h.ink, on, part: if on { 1.0 } else { (n as f32 / of as f32).clamp(0.0, 1.0) }, extra, run, said }
}

fn row(l: &Line, late: bool, today: Date) -> Row {
    let time = l.time.filter(|_| l.day == Some(today)).map(hours);
    let state = match l.state {
        Some(State::Done) => Some("сделано"),
        Some(State::Dropped) => Some("вычеркнуто"),
        None if late => Some("время прошло"),
        None => None,
    };
    let what = match (l.kind, l.ink) {
        (Kind::Event, _) => "событие",
        (Kind::Note, _) => "заметка",
        (_, Ink::Work) => "рабочее",
        (_, Ink::Own) => "личное",
    };
    let said = [time.as_deref(), Some(l.text.as_str()), Some(what), (l.top > 0).then_some("главное"), state].into_iter().flatten().collect::<Vec<_>>().join(", ");
    Row { id: l.id.clone(), text: l.text.clone(), time, ink: l.ink, kind: l.kind, state: l.state, top: l.top > 0, late, said }
}

/// «через 35 мин»; дальше трёх часов минуты не важны.
fn wait_for(minutes: u32) -> String {
    match minutes {
        0 => "сейчас".into(),
        m if m < 180 => format!("через {}", span(m)),
        m => format!("через {}", span(m / 60 * 60)),
    }
}

/// Сколько минут подпись остаётся верной: чем ближе дело, тем чаще она меняется. Минуты доходят до круглых — пяти или
/// десяти, и дальше виджет обновляется реже.
fn fresh_for(minutes: u32) -> u32 {
    let step = match minutes {
        0 => return 1,
        m if m <= 60 => 5,
        m if m <= 180 => 10,
        _ => 60,
    };
    match minutes % step {
        0 => step.min(minutes),
        rest => rest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_is_said_and_refreshed_by_steps() {
        let said = |m| wait_for(m).replace('\u{a0}', " ");
        assert_eq!([0, 7, 35, 60, 100, 179, 185, 300].map(said), ["сейчас", "через 7 мин", "через 35 мин", "через 1 ч", "через 1 ч 40 мин", "через 2 ч 59 мин", "через 3 ч", "через 5 ч"]);
        // Следующая подпись — когда останется круглое число минут.
        assert_eq!([0, 1, 5, 37, 35, 60, 64, 100, 180, 185, 240].map(fresh_for), [1, 1, 5, 2, 5, 5, 4, 10, 10, 5, 60]);
    }
}
