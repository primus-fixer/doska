//! Привычки: когда нужна, сколько за день, счёт и серия.
//!
//! Имя, место в списке и отметки лежат в разных записях: переименовать на компьютере и отметить на телефоне можно
//! одновременно. Счёт и серия не хранятся — их каждый раз считают по отметкам, поэтому поправленный прошлый день сразу
//! меняет и то и другое.
//!
//! **Отметка у каждого устройства своя** ([`HABIT_DAY`]), а за день они складываются: два стакана на телефоне и три на
//! компьютере — это пять, даже если обмена между ними ещё не было. Простая привычка, отмеченная дважды, — всё равно
//! сделана один раз. Точное число устройство записывает так, чтобы вместе с остальными вышло оно.
//!
//! **Цель меняется с сегодняшнего дня**: прошлые дни помнят, сколько было нужно тогда ([`Norm`]). Восемь стаканов — это
//! всё, даже если теперь нужно десять.

use crate::book::Book;
use crate::clock::{add_days, days_between, Hm};
use crate::edit::{tidy, Change, Desk};
use crate::order;
use crate::records::*;
use crate::words::{plural, weekday};
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Больше привычек сразу никто не держит.
const MAX_HABITS: usize = 50;
const MAX_NAME: usize = 200;
const MAX_UNIT: usize = 24;
/// Больше за день не бывает: шаги считают десятками тысяч.
const MOST: i64 = 1_000_000;
/// Сколько прежних целей помнит привычка.
const MAX_NORMS: usize = 60;

/// Новая или поправленная привычка — с экрана.
#[derive(Clone, Debug, Deserialize)]
pub struct NewHabit {
    pub text: String,
    #[serde(default)]
    pub ink: Ink,
    pub often: Often,
    #[serde(default)]
    pub remind: Option<Hm>,
    #[serde(default)]
    pub goal: Option<Goal>,
}

/// Отметка: прибавить столько-то или поставить ровно столько; 0 — не сделано.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Amount {
    By { by: i64 },
    Exact { n: i64 },
}

/// Сколько сделано за день и сколько было нужно тогда.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Count {
    pub day: Date,
    pub n: i64,
    pub of: i64,
}

/// Серия: сколько раз подряд — дней, а у «4 раз в неделю» недель, — сейчас и в лучший раз.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Run {
    pub now: u32,
    pub best: u32,
}

/// Привычка за дни, о которых спросили, — для экрана.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub id: String,
    pub text: String,
    pub ink: Ink,
    pub often: Often,
    pub remind: Option<Hm>,
    pub goal: Option<Goal>,
    /// С какого дня идёт — или первая отметка, если её поставили раньше.
    pub from: Date,
    pub until: Option<Date>,
    /// Дни, которые засчитаны.
    pub done: Vec<Date>,
    /// Сколько сделано по дням — где считают.
    pub counts: Vec<Count>,
    /// Сколько раз она была нужна за эти дни по сегодняшний.
    pub plan: u32,
    pub run: Run,
}

impl View {
    /// Идёт ли она в этот день: её уже завели и ещё не закончили.
    pub fn goes(&self, day: Date) -> bool {
        self.from <= day && self.until.is_none_or(|u| day <= u)
    }

    /// Нужна ли она в этот день; «столько-то раз в неделю» — в любой.
    pub fn wanted(&self, day: Date) -> bool {
        self.goes(day) && self.often.on(day)
    }

    pub fn is_done(&self, day: Date) -> bool {
        self.done.contains(&day)
    }

    /// Сколько сделано за день и сколько нужно; у простой — ноль или один из одного.
    pub fn amount(&self, day: Date) -> (i64, i64) {
        let of = self.goal.as_ref().map_or(1, |g| g.n as i64);
        match self.counts.iter().find(|c| c.day == day) {
            Some(c) => (c.n, c.of),
            None => (if self.is_done(day) { of } else { 0 }, of),
        }
    }

    /// «3 из 8 стаканов»; у простой привычки — `None`.
    pub fn amount_text(&self, day: Date) -> Option<String> {
        let (n, of) = self.amount(day);
        let unit = &self.goal.as_ref()?.unit;
        Some(format!("{n} из {of}{}{unit}", if unit.is_empty() { "" } else { " " }))
    }

    /// Осталось ли что-то на этот день. «4 раза в неделю» на этой неделе уже сделаны — больше не ждёт (спрашивать нужно за
    /// всю неделю).
    pub fn waits(&self, day: Date) -> bool {
        self.wanted(day) && !self.is_done(day) && !matches!(self.often, Often::Times { times } if self.done.len() >= times as usize)
    }

    /// Сделана ли хоть отчасти.
    pub fn begun(&self, day: Date) -> bool {
        self.amount(day).0 > 0
    }

    /// Показывать ли её на странице этого дня: нужна — или всё равно что-то отмечено.
    pub fn due(&self, day: Date) -> bool {
        self.wanted(day) || self.begun(day)
    }

    /// «7 дней подряд», «3 недели подряд»; одного раза для серии мало.
    pub fn run_text(&self) -> Option<String> {
        let n = self.run.now;
        let (one, few, many) = match &self.often {
            Often::Times { .. } => ("неделя", "недели", "недель"),
            Often::Days { days } if days.len() == 7 => ("день", "дня", "дней"),
            Often::Days { .. } => ("раз", "раза", "раз"),
        };
        (n > 1).then(|| format!("{n} {} подряд", plural(n, one, few, many)))
    }
}

impl Often {
    /// Нужна ли в этот день недели.
    pub fn on(&self, day: Date) -> bool {
        match self {
            Often::Days { days } => days.contains(&weekday(day)),
            Often::Times { .. } => true,
        }
    }

    fn clean(self) -> Res<Often> {
        Ok(match self {
            Often::Days { mut days } => {
                days.retain(|d| (1..=7).contains(d));
                days.sort_unstable();
                days.dedup();
                if days.is_empty() {
                    return Err("Выберите хотя бы один день недели".into());
                }
                Often::Days { days }
            }
            Often::Times { times } => Often::Times { times: times.clamp(1, 7) },
        })
    }
}

/// Сколько раз привычка была нужна за `days` дней подряд при «столько-то раз в неделю» — с округлением, но хотя бы раз.
fn share(times: u8, days: i32) -> u32 {
    ((2 * times as i32 * days + 7) / 14).max(1) as u32
}

/// Номер записи об отметках привычки за день с этого устройства.
fn mark_id(habit: &str, day: Date, device: &str) -> String {
    format!("{}/{device}", day_id(habit, day))
}

/// Записи одной привычки.
struct Rec {
    id: String,
    habit: Habit,
    place: HabitPlace,
}

impl Rec {
    /// Сколько было нужно в этот день.
    fn norm(&self, day: Date) -> i64 {
        self.habit.before.iter().find(|b| day <= b.until).map_or_else(|| self.habit.goal.as_ref().map_or(1, |g| g.n as i64), |b| b.n.max(1) as i64)
    }
}

/// Сколько отметок складывается по дням; указатель — первичный ключ: вид и номер.
const TOTALS: &str = "SELECT substr(id, length(?1) + 2, 10), sum(json_extract(body, '$.n')) FROM items
    WHERE kind = 'habit_day' AND id >= ?1 || '@' AND id < ?1 || 'A' AND deleted = 0 GROUP BY 1";

impl Book<'_> {
    /// Живые привычки по порядку.
    fn habit_recs(&self) -> Res<Vec<Rec>> {
        let mut out = Vec::new();
        for (id, v) in self.range(HABIT, "", "~")? {
            let Ok(habit) = serde_json::from_value::<Habit>(v) else { continue };
            if self.get::<Gone>(GONE, &id)?.is_none() {
                let place = self.habit_place(&id)?;
                out.push(Rec { id, habit, place });
            }
        }
        out.sort_by(|a, b| (&a.place.order, &a.id).cmp(&(&b.place.order, &b.id)));
        Ok(out)
    }

    fn habit_place(&self, id: &str) -> Res<HabitPlace> {
        // Запись о месте ещё не пришла — привычка идёт с сегодняшнего дня.
        Ok(self.get(HABIT_PLACE, id)?.unwrap_or_else(|| HabitPlace { order: String::new(), from: self.clock.today(), until: None, rest: Rest::new() }))
    }

    fn habit_rec(&self, id: &str) -> Res<Rec> {
        match self.get::<Habit>(HABIT, id)? {
            Some(habit) if self.get::<Gone>(GONE, id)?.is_none() => Ok(Rec { id: id.into(), habit, place: self.habit_place(id)? }),
            _ => Err("Этой привычки уже нет".into()),
        }
    }

    /// Сколько сделано по дням — со всех устройств; дни, где вышел ноль, не попадают.
    fn totals(&self, id: &str) -> Res<BTreeMap<Date, i64>> {
        let mut st = self.store().conn().prepare_cached(TOTALS).map_err(text)?;
        let rows = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))).map_err(text)?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (day, n) = row.map_err(text)?;
            if let Ok(day) = day.parse::<Date>() {
                out.insert(day, n.unwrap_or(0));
            }
        }
        // Ещё не записанное.
        for (day, by) in self.habit_steps(id) {
            *out.entry(day).or_default() += by;
        }
        out.retain(|_, n| *n > 0);
        Ok(out)
    }

    /// Привычки, какими они были с `from` по `to`: и те, что закончились, — если тогда ещё шли или отмечались.
    pub fn habits(&self, from: Date, to: Date) -> Res<Vec<View>> {
        let mut out = Vec::new();
        for r in self.habit_recs()? {
            let all = self.totals(&r.id)?;
            let start = start_of(&r, &all);
            if start <= to && r.place.until.is_none_or(|u| u >= from) || all.range(from..=to).next().is_some() {
                out.push(self.shown(r, &all, from, to));
            }
        }
        Ok(out)
    }

    /// Просили ли напоминать хоть об одной.
    pub(crate) fn habits_ring(&self) -> Res<bool> {
        Ok(self.habit_recs()?.iter().any(|r| r.habit.remind.is_some() && r.place.until.is_none()))
    }

    /// Привычки недели, на которой стоит этот день: по ней видно и «2 раза из 4».
    pub fn habits_of(&self, day: Date) -> Res<Vec<View>> {
        let monday = add_days(day, 1 - weekday(day) as i32);
        self.habits(monday, add_days(monday, 6))
    }

    fn shown(&self, r: Rec, all: &BTreeMap<Date, i64>, from: Date, to: Date) -> View {
        let today = self.clock.today();
        let start = start_of(&r, all);
        let until = r.place.until;
        let end = until.map_or(today, |u| u.min(today));
        let done = |d: Date| all.get(&d).is_some_and(|n| *n >= r.norm(d));
        let now = r.habit.goal.as_ref().map_or(1, |g| g.n as i64);
        let (a, b) = (from.max(start), to.min(end));
        let span = days_between(a, b) + 1;
        let plan = match &r.habit.often {
            _ if span < 1 => 0,
            Often::Times { times } => share(*times, span),
            often => (0..span).filter(|n| often.on(add_days(a, *n))).count() as u32,
        };
        let run = run_of(&r.habit.often, start, end, today, &done);
        View {
            done: all.range(from..=to).map(|(d, _)| *d).filter(|d| done(*d)).collect(),
            // Где считают или считали, и прошлые дни с другой целью — даже пустые: «0 из 8», а не «0 из 10».
            counts: (0..=days_between(from, to).clamp(0, 400))
                .map(|n| add_days(from, n))
                .map(|day| Count { day, n: all.get(&day).copied().unwrap_or(0), of: r.norm(day) })
                .filter(|c| (c.of > 1 || now > 1) && (c.n > 0 || c.of != now && (start..=end).contains(&c.day)))
                .collect(),
            run: if until.is_some_and(|u| u < today) { Run { now: 0, ..run } } else { run },
            plan,
            id: r.id,
            text: r.habit.text,
            ink: r.habit.ink,
            often: r.habit.often,
            remind: r.habit.remind,
            goal: r.habit.goal,
            from: start,
            until,
        }
    }
}

/// Сколько привычек — для сведений о резервной копии.
pub fn count(st: &Store) -> Res<u64> {
    let sql = "SELECT count(*) FROM items h WHERE h.kind = 'habit' AND h.deleted = 0 AND NOT EXISTS(SELECT 1 FROM items g WHERE g.kind = 'gone' AND g.id = h.id AND g.deleted = 0)";
    st.conn().query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n.max(0) as u64).map_err(text)
}

/// С какого дня привычка идёт: когда завели — или первая отметка, если её поставили раньше.
fn start_of(r: &Rec, all: &BTreeMap<Date, i64>) -> Date {
    all.keys().next().map_or(r.place.from, |d| (*d).min(r.place.from))
}

/// Серия. Сегодня ещё не кончилось и её не прерывает; пропущенный день закрывает лишняя отметка той же недели: тренировку
/// перенесли. У «4 раз в неделю» считаются недели.
fn run_of(often: &Often, start: Date, end: Date, today: Date, done: &dyn Fn(Date) -> bool) -> Run {
    let mut run = Run::default();
    let mut hit = |ok: bool, over: bool| {
        if ok {
            run.now += 1;
            run.best = run.best.max(run.now);
        } else if over {
            run.now = 0;
        }
    };
    let mut monday = add_days(start, 1 - weekday(start) as i32);
    while monday <= end {
        let week: Vec<Date> = (0..7).map(|n| add_days(monday, n)).filter(|d| (start..=end).contains(d)).collect();
        match often {
            Often::Times { times } => hit(week.iter().filter(|d| done(**d)).count() >= *times as usize, add_days(monday, 6) < today),
            Often::Days { .. } => {
                let mut extra = week.iter().filter(|d| !often.on(**d) && done(**d)).count();
                for d in week.into_iter().filter(|d| often.on(*d)) {
                    let ok = done(d) || d < today && extra > 0 && {
                        extra -= 1;
                        true
                    };
                    hit(ok, d < today);
                }
            }
        }
        let next = add_days(monday, 7);
        if next <= monday {
            break;
        }
        monday = next;
    }
    run
}

impl Desk<'_> {
    /// Новая привычка или правка прежней. Номер новой даёт экран — 16 шестнадцатеричных знаков.
    pub fn habit_save(&mut self, id: &str, new: NewHabit) -> Res<Change> {
        let name: String = tidy(&new.text).chars().take(MAX_NAME).collect();
        if name.is_empty() {
            return Err("Назовите привычку".into());
        }
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("неверный номер привычки".into());
        }
        let often = new.often.clean()?;
        let goal = new.goal.map(|g| {
            let n = g.n.clamp(1, MOST as u32);
            Goal { n, unit: tidy(&g.unit).chars().take(MAX_UNIT).collect(), step: g.step.clamp(1, n) }
        });
        let today = self.clock().today();
        let mut habit = match self.book().get::<Habit>(HABIT, id)? {
            Some(was) => {
                let r = self.book().habit_rec(id)?;
                Habit { before: norms(&r, start_of(&r, &self.book().totals(id)?), goal.as_ref(), today), ..was }
            }
            None => {
                let all = self.book().habit_recs()?;
                if all.len() >= MAX_HABITS {
                    return Err(format!("Привычек — не больше {MAX_HABITS}"));
                }
                let order = order::between(all.iter().map(|r| r.place.order.as_str()).max(), None);
                self.set(HABIT_PLACE, id, &HabitPlace { order, from: today, until: None, rest: Rest::new() })?;
                Habit::default()
            }
        };
        habit = Habit { text: name, ink: new.ink, often, remind: new.remind, goal, ..habit };
        self.set(HABIT, id, &habit)?;
        self.commit()
    }

    /// Отмечает день: прошлый можно, будущий — нет.
    pub fn habit_mark(&mut self, id: &str, day: Date, amount: Amount) -> Res<Change> {
        self.put_habit(id, day, amount)?;
        self.commit()
    }

    pub(crate) fn put_habit(&mut self, id: &str, day: Date, amount: Amount) -> Res<()> {
        let r = self.book().habit_rec(id)?;
        if day > self.clock().today() {
            return Err("Будущий день не отмечают".into());
        }
        if r.place.until.is_some_and(|u| day > u) {
            return Err("Эта привычка уже закончена".into());
        }
        let key = mark_id(id, day, self.device());
        let mut mine = HabitDay::default();
        let mut others = 0;
        for (k, v) in self.book().under(HABIT_DAY, &day_id(id, day))? {
            let Ok(m) = serde_json::from_value::<HabitDay>(v) else { continue };
            if k == key {
                mine = m;
            } else {
                others += m.n;
            }
        }
        // Сняли отметку на двух устройствах сразу — вышло меньше нуля; дальше считаем с нуля.
        let now = match amount {
            Amount::By { by } => (mine.n + others).max(0) + by,
            Amount::Exact { n } => n,
        };
        mine.n = now.clamp(0, MOST) - others;
        if mine.n == 0 {
            self.unset(HABIT_DAY, &key)
        } else {
            self.set(HABIT_DAY, &key, &mine)
        }
    }

    /// Нажали на клетку: простая привычка отмечена или нет, а где считают — стало больше на шаг.
    pub(crate) fn tap_habit(&mut self, id: &str, day: Date) -> Res<()> {
        let r = self.book().habit_rec(id)?;
        let amount = match &r.habit.goal {
            Some(g) => Amount::By { by: g.step as i64 },
            None => {
                let done = self.book().totals(id)?.get(&day).is_some_and(|n| *n >= r.norm(day));
                Amount::Exact { n: if done { 0 } else { r.norm(day) } }
            }
        };
        self.put_habit(id, day, amount)
    }

    /// На место выше (-1) или ниже (1) — среди тех, что идут сейчас.
    pub fn habit_move(&mut self, id: &str, by: i32) -> Res<Change> {
        let today = self.clock().today();
        let mine = self.book().habit_rec(id)?;
        let list: Vec<Rec> = self.book().habit_recs()?.into_iter().filter(|r| r.id == id || r.place.until.is_none_or(|u| u >= today)).collect();
        let at = list.iter().position(|r| r.id == id).unwrap_or(0) as i32;
        let to = at + by.signum();
        if by == 0 || to < 0 || to >= list.len() as i32 {
            return Ok(Change::default());
        }
        let keys: Vec<&str> = list.iter().map(|r| r.place.order.as_str()).collect();
        // Между той, через которую шагнули, и следующей за ней; одинаковые места раздвигает следующее, непохожее.
        let above = if by < 0 { to.checked_sub(1).filter(|i| *i >= 0) } else { Some(to) }.map(|i| keys[i as usize]);
        let below = keys.iter().skip(if by < 0 { to } else { to + 1 } as usize).find(|k| above.is_none_or(|a| **k > a)).copied();
        let order = order::between(above, below);
        self.set(HABIT_PLACE, id, &HabitPlace { order, ..mine.place })?;
        self.commit()
    }

    /// Последний день привычки; `None` — идёт дальше. В прошлых месяцах она остаётся.
    pub fn habit_end(&mut self, id: &str, until: Option<Date>) -> Res<Change> {
        let place = self.book().habit_rec(id)?.place;
        self.set(HABIT_PLACE, id, &HabitPlace { until: until.map(|u| u.min(self.clock().today())), ..place })?;
        self.commit()
    }

    /// Удаляет привычку вместе с отметками; 30 дней её можно вернуть.
    pub fn habit_remove(&mut self, id: &str) -> Res<Change> {
        self.book().habit_rec(id)?;
        let at = self.clock().stamp();
        self.set(GONE, id, &Gone { at, rest: Rest::new() })?;
        self.commit()
    }
}

/// Прежние цели, если цель меняется сегодня: до вчерашнего дня действовала та, что была.
fn norms(r: &Rec, start: Date, goal: Option<&Goal>, today: Date) -> Vec<Norm> {
    let mut out = r.habit.before.clone();
    let (was, now) = (r.habit.goal.as_ref().map_or(1, |g| g.n), goal.map_or(1, |g| g.n));
    let yesterday = add_days(today, -1);
    if was != now && start <= yesterday && out.last().is_none_or(|b| b.until < yesterday) {
        out.push(Norm { until: yesterday, n: was });
    }
    // Передумали в тот же день — цель та же, что и вчера.
    if out.last().is_some_and(|b| b.until == yesterday && b.n == now) {
        out.pop();
    }
    let extra = out.len().saturating_sub(MAX_NORMS);
    out.drain(..extra);
    out
}

/// Отметка в записи, которой ещё нет в базе: насколько она меняет день.
pub(crate) fn step_of(id: &str, before: Option<&Value>, after: Option<&Value>) -> Option<(Date, i64)> {
    let n = |v: Option<&Value>| v.and_then(|v| v.get("n")).and_then(Value::as_i64).unwrap_or(0);
    let (of, _) = split_sub(id)?;
    Some((split_day(of)?.1, n(after) - n(before)))
}
