//! Записи «Доски» в журнале kit.
//!
//! При споре двух устройств kit берёт более позднюю запись целиком, поэтому всё, что меняют порознь, лежит в разных
//! записях: текст правили на телефоне, отметили и переставили на компьютере — сохранятся все три правки.
//!
//! | Вид | Номер | Что внутри |
//! |---|---|---|
//! | [`ITEM`] | строка | вид, текст, личное или рабочее, метки |
//! | [`PLACE`] | строка | день, последний день события, время и пояс, длительность, место на странице |
//! | [`MARK`] | строка | сделано или вычеркнуто, день и точное время отметки |
//! | [`NOTE`] | строка | заметка к делу |
//! | [`REMIND`] | строка | за сколько минут напомнить |
//! | [`SUB`] | строка + `/` + свой номер | подпункт: текст и место |
//! | [`TICK`] | строка + `/` + номер подпункта | подпункт сделан |
//! | [`TRACE`] | строка + `/` + страница | дело ушло с этой страницы: остаётся «→ 26 декабря» |
//! | [`GONE`] | строка | удалено |
//! | [`TOP`] | страница + `/` + 1–3 | какое дело здесь главное |
//! | [`REPEAT`] | серия + `/` + день | правило повтора с этого дня: по каким дням, время, длительность, место |
//! | [`SET`] | свой номер | набор: название, чьё, событие и дела со сдвигом от первого или последнего дня |
//! | [`HABIT`] | свой номер | привычка: имя, чья, когда нужна, сколько за день, когда напомнить |
//! | [`HABIT_PLACE`] | привычка | место в списке, с какого дня идёт и по какой |
//! | [`HABIT_DAY`] | привычка + `@` + день + `/` + устройство | сколько сделано с этого устройства |
//! | [`PHOTO`] | строка + `/` + свой номер | фото: номера двух вложений, размеры и место; у повтора — только у этого дня |
//! | [`SAID`] | срок + `/` + его первый день | итоги своими словами: `week/2026-12-21`, `month/2026-12-01`, `year/2026-01-01` |
//! | [`SETTING`] | название | общая настройка |
//!
//! **Повтор** — одна серия, а не много дел. У строки каждого дня свой постоянный номер — `серия@день`: отмеченная на двух
//! устройствах, она не двоится. Поля, которые поменяли «только у этого», лежат в записях с её номером, и только они: всё
//! остальное день берёт у серии. «Это и следующие» — запись с номером `серия/день`: у каждого дня действует та, что
//! началась последней. Самые первые текст, заметка и напоминания серии лежат под её номером без дня. Подпункты — так же:
//! `серия/номер`, `серия/день/номер`, `серия@день/номер`; отмечают их у каждого дня отдельно.
//!
//! Поля, которых эта версия не знает, сохраняются при правке ([`Rest`]): телефон и компьютер обновляются не в один день.

use crate::clock::{add_days, days_between, Hm};
use crate::repeat::Rule;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const ITEM: &str = "item";
pub const PLACE: &str = "place";
pub const MARK: &str = "mark";
pub const NOTE: &str = "note";
pub const REMIND: &str = "remind";
pub const SUB: &str = "sub";
pub const TICK: &str = "tick";
pub const TRACE: &str = "trace";
pub const GONE: &str = "gone";
pub const TOP: &str = "top";
pub const REPEAT: &str = "repeat";
pub const SET: &str = "set";
pub const HABIT: &str = "habit";
pub const HABIT_PLACE: &str = "habit_place";
pub const HABIT_DAY: &str = "habit_day";
pub const PHOTO: &str = "photo";
pub const SAID: &str = "words";
pub const SETTING: &str = "setting";

/// Поля записи из более новой версии.
pub type Rest = Map<String, Value>;

/// Вид строки: дело отмечают, событие — нет (оно может длиться несколько дней), заметка просто записана.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Task,
    Event,
    Note,
}

/// Чем написано: личное или рабочее.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    #[default]
    Own,
    Work,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Сделано: зачёркнуто и остаётся на месте.
    Done,
    /// Вычеркнуто: делать не будем.
    Dropped,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    #[serde(default)]
    pub kind: Kind,
    pub text: String,
    #[serde(default)]
    pub ink: Ink,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Страница; `None` — «Когда-нибудь». У дела с поясом — день по часам этого пояса.
    pub day: Option<Date>,
    /// Последний день события, если оно длится несколько дней.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<Hm>,
    /// Дело закреплено за поясом: «10:00 по Москве» — `Europe/Moscow`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    /// Длительность, минут.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<u32>,
    /// Место на странице ([`crate::order`]).
    #[serde(default)]
    pub order: String,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub state: State,
    /// Какой день был на странице, когда отметили.
    pub day: Date,
    /// Точное время с поясом.
    pub at: String,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Когда напомнить. Записи нет — как в общей настройке ([`crate::remind`]); пустой список — не напоминать.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Remind {
    /// За сколько минут: 0 — в срок. У дела без времени — считая от утра этого дня.
    pub before: Vec<u32>,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Подпункт дела. У одного дня повтора — только то, чем он отличается от серии: другой текст или `off` — здесь его нет.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sub {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Место в списке ([`crate::order`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Подпункт сделан: когда — как у отметки дела.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tick {
    pub day: Date,
    pub at: String,
    #[serde(flatten)]
    pub rest: Rest,
}

/// След: дело ушло с этой страницы. Куда — видно по самому делу ([`Place::day`]): перенесли ещё раз — след ведёт туда,
/// где оно теперь. `to` — куда ушло тогда.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub line: String,
    pub day: Date,
    pub to: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<Hm>,
    #[serde(default)]
    pub order: String,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    /// Когда удалили — точное время с поясом.
    pub at: String,
    #[serde(flatten)]
    pub rest: Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Top {
    pub line: String,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Повтор: по каким дням, в котором часу и на каком месте страницы. Действует с дня, который стоит в номере записи, и до
/// следующей такой записи этой серии.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repeat {
    pub rule: Rule,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<Hm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<u32>,
    /// На сколько дней после первого длится событие.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long: Option<u16>,
    #[serde(default)]
    pub order: String,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Когда привычка нужна: в какие дни недели (1 — понедельник; все семь — каждый день) или сколько раз в неделю.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Often {
    Days { days: Vec<u8> },
    Times { times: u8 },
}

impl Default for Often {
    fn default() -> Often {
        Often::Days { days: (1..=7).collect() }
    }
}

/// Сколько нужно за день: «8 стаканов». Одно нажатие прибавляет `step`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub n: u32,
    #[serde(default)]
    pub unit: String,
    #[serde(default = "one")]
    pub step: u32,
}

fn one() -> u32 {
    1
}

/// Прежняя цель: сколько было нужно по этот день; 1 — просто сделать.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Norm {
    pub until: Date,
    pub n: u32,
}

/// Привычка ([`crate::habits`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    pub text: String,
    #[serde(default)]
    pub ink: Ink,
    #[serde(default)]
    pub often: Often,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<Hm>,
    /// Сколько за день; нет — просто сделана или нет.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
    /// Прежние цели по порядку дней: прошлые дни считаются по ним.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<Norm>,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Место привычки в списке ([`crate::order`]) и сколько она идёт.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HabitPlace {
    #[serde(default)]
    pub order: String,
    pub from: Date,
    /// Последний день; нет — идёт дальше.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Сколько сделано за день с одного устройства; складывается с остальными, поэтому бывает и меньше нуля.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HabitDay {
    pub n: i64,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Фото к строке: снимок целиком и маленький — для страницы. Сами они — вложения хранилища, здесь их номера.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub photo: String,
    pub small: String,
    /// Размеры снимка, точек, и сколько он весит, байт.
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub order: String,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Срок, за который подводят итоги; `Days` — любые дни, своих слов у них нет.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Term {
    #[default]
    Week,
    Month,
    Year,
    Days,
}

/// Итоги своими словами ([`crate::stats`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub text: String,
    #[serde(flatten)]
    pub rest: Rest,
}

impl Repeat {
    /// Повтор с временем и местом обычной строки.
    pub fn of(rule: Rule, p: &Place) -> Repeat {
        let long = match (p.day, p.until) {
            (Some(a), Some(b)) if b > a => u16::try_from(days_between(a, b)).ok(),
            _ => None,
        };
        Repeat { rule, time: p.time, zone: p.zone.clone(), dur: p.dur, long, order: p.order.clone(), rest: Rest::new() }
    }

    /// Где стоит строка этого повтора за день `day`.
    pub fn place(&self, day: Date) -> Place {
        let until = self.long.map(|n| add_days(day, n as i32));
        Place { day: Some(day), until, time: self.time, zone: self.zone.clone(), dur: self.dur, order: self.order.clone(), rest: Rest::new() }
    }
}

/// Номер строки повтора за день.
pub fn day_id(series: &str, day: Date) -> String {
    format!("{series}@{day}")
}

/// Серия и день строки повтора; у обычной строки — `None`.
pub fn split_day(id: &str) -> Option<(&str, Date)> {
    let (series, day) = id.split_once('@')?;
    Some((series, day.parse().ok()?))
}

/// Номер записи серии, которая действует с этого дня.
pub fn since_id(series: &str, day: Date) -> String {
    format!("{series}/{day}")
}

pub fn split_since(id: &str) -> Option<(&str, Date)> {
    let (series, day) = id.split_once('/')?;
    Some((series, day.parse().ok()?))
}

/// Номер записи подпункта `n`: у строки, у серии с какого-то дня ([`since_id`]) или у одного дня повтора ([`day_id`]).
pub fn sub_id(of: &str, n: &str) -> String {
    format!("{of}/{n}")
}

pub fn split_sub(id: &str) -> Option<(&str, &str)> {
    id.rsplit_once('/')
}

/// Номер записи об итогах срока, который начинается с этого дня.
pub fn said_id(term: Term, from: Date) -> String {
    let term = match term {
        Term::Week => "week",
        Term::Month => "month",
        Term::Year => "year",
        Term::Days => "days",
    };
    format!("{term}/{from}")
}

pub fn split_said(id: &str) -> Option<(Term, Date)> {
    let (term, from) = id.split_once('/')?;
    let term = match term {
        "week" => Term::Week,
        "month" => Term::Month,
        "year" => Term::Year,
        _ => return None,
    };
    Some((term, from.parse().ok()?))
}

/// Сколько дел на день можно сделать главными.
pub const TOPS: u8 = 3;

pub fn top_id(day: Date, slot: u8) -> String {
    format!("{day}/{slot}")
}

pub fn trace_id(line: &str, day: Date) -> String {
    format!("{line}/{day}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Записи лежат на устройствах и ходят между ними: их вид не меняется.
    #[test]
    fn records_keep_their_shape() {
        let item = json!({"kind": "task", "text": "Сдать отчёт", "ink": "work"});
        let back: Item = serde_json::from_value(item.clone()).unwrap();
        assert_eq!((back.kind, back.ink, back.text.as_str()), (Kind::Task, Ink::Work, "Сдать отчёт"));
        assert_eq!(serde_json::to_value(&back).unwrap(), item);
        let place = json!({"day": "2026-12-29", "time": "10:00", "zone": "Europe/Moscow", "dur": 60, "order": "a5"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Place>(place.clone()).unwrap()).unwrap(), place);
        assert_eq!(serde_json::to_value(Place { order: "a0".into(), ..Default::default() }).unwrap(), json!({"day": null, "order": "a0"}));
        let mark = json!({"state": "done", "day": "2026-12-24", "at": "2026-12-24T12:40:05+03:00[Europe/Moscow]"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Mark>(mark.clone()).unwrap()).unwrap(), mark);
        let trace = json!({"line": "7f3a", "day": "2026-12-21", "to": "2026-12-23", "order": "a2"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Trace>(trace.clone()).unwrap()).unwrap(), trace);
        let day: Date = "2026-12-24".parse().unwrap();
        assert_eq!((top_id(day, 2), trace_id("7f3a", day)), ("2026-12-24/2".into(), "7f3a/2026-12-24".into()));
        let remind = json!({"before": [0, 60]});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Remind>(remind.clone()).unwrap()).unwrap(), remind);
        let repeat = json!({"rule": {"every": "week", "days": [2]}, "time": "09:00", "dur": 30, "order": "a3"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Repeat>(repeat.clone()).unwrap()).unwrap(), repeat);
        assert_eq!((day_id("7f3a", day), since_id("7f3a", day)), ("7f3a@2026-12-24".into(), "7f3a/2026-12-24".into()));
        assert_eq!((split_day("7f3a@2026-12-24"), split_since("7f3a/2026-12-24")), (Some(("7f3a", day)), Some(("7f3a", day))));
        assert_eq!((split_day("7f3a"), split_day("7f3a@завтра")), (None, None));
        let sub = json!({"text": "Подписать", "order": "a0"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Sub>(sub.clone()).unwrap()).unwrap(), sub);
        assert_eq!(serde_json::to_value(Sub { off: true, ..Sub::default() }).unwrap(), json!({"off": true}));
        let tick = json!({"day": "2026-12-24", "at": "2026-12-24T12:40:05+03:00[Europe/Moscow]"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Tick>(tick.clone()).unwrap()).unwrap(), tick);
        let habit = json!({"text": "Вода", "ink": "own", "often": {"days": [1, 2, 3]}, "remind": "21:00", "goal": {"n": 8, "unit": "стаканов", "step": 1}, "before": [{"until": "2026-12-20", "n": 6}]});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Habit>(habit.clone()).unwrap()).unwrap(), habit);
        let habit: Habit = serde_json::from_value(json!({"text": "Бег", "often": {"times": 3}})).unwrap();
        assert_eq!((habit.often, habit.goal, habit.before.len()), (Often::Times { times: 3 }, None, 0));
        let place = json!({"order": "a1", "from": "2026-12-01", "until": "2026-12-24"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<HabitPlace>(place.clone()).unwrap()).unwrap(), place);
        assert_eq!(serde_json::to_value(HabitDay { n: -1, ..HabitDay::default() }).unwrap(), json!({"n": -1}));
        let photo = json!({"photo": "aa", "small": "bb", "w": 1600, "h": 1200, "size": 300000, "order": "a0"});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Photo>(photo.clone()).unwrap()).unwrap(), photo);
        let said = json!({"text": "Смету доделал, акты ушли."});
        assert_eq!(serde_json::to_value(serde_json::from_value::<Said>(said.clone()).unwrap()).unwrap(), said);
        assert_eq!([Term::Week, Term::Month, Term::Year].map(|t| said_id(t, day)), ["week/2026-12-24", "month/2026-12-24", "year/2026-12-24"]);
        assert_eq!((split_said("month/2026-12-01"), split_said("days/2026-12-01"), split_said("week/когда-то")), (Some((Term::Month, "2026-12-01".parse().unwrap())), None, None));
        for of in ["7f3a".into(), day_id("7f3a", day), since_id("7f3a", day)] {
            assert_eq!(split_sub(&sub_id(&of, "b1")), Some((of.as_str(), "b1")));
        }
    }

    /// Событие на три дня и повтор из него: длительность в днях — у серии, даты — у каждого дня свои.
    #[test]
    fn a_long_event_repeats_with_its_length() {
        let day = |s: &str| s.parse::<Date>().unwrap();
        let place = Place { day: Some(day("2026-12-28")), until: Some(day("2026-12-30")), order: "a1".into(), ..Default::default() };
        let r = Repeat::of(Rule::Days { n: 28 }, &place);
        assert_eq!(r.long, Some(2));
        assert_eq!(r.place(day("2027-01-25")).until, Some(day("2027-01-27")));
        assert_eq!(r.place(day("2026-12-28")), place);
    }

    #[test]
    fn fields_of_a_newer_version_survive_an_edit() {
        let newer = json!({"kind": "event", "text": "Поезд", "ink": "own", "seat": {"car": 7}});
        let mut item: Item = serde_json::from_value(newer).unwrap();
        item.text = "Поезд 7:10".into();
        assert_eq!(serde_json::to_value(&item).unwrap()["seat"], json!({"car": 7}));
    }
}
