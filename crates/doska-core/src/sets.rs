//! Наборы: несколько дел одним нажатием, каждое — со своим сдвигом от первого или последнего дня. Командировка: событие на все
//! дни, за 3 дня — билеты, за день — вещи, на следующий день после возвращения — отчёт.
//!
//! Набор — одна запись. Готовый — «Командировка»: записи о нём нет, пока его не поменяли или не убрали. Поставленные дела —
//! обычные строки: с набором их больше ничего не связывает.

use crate::book::Book;
use crate::clock::{add_days, days_between, Clock, Hm};
use crate::edit::{tidy, Change, Desk, NewLine};
use crate::order;
use crate::parse::{self, Ctx};
use crate::records::{Ink, Kind, Rest, SET};
use crate::{text, Res};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Номер готового набора.
pub const TRIP: &str = "trip";

/// От какого дня считается сдвиг.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    First,
    Last,
}

/// Дело набора. Время, длительность и метки понимаются из текста, как на странице: «в 9 забрать билеты».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SetLine {
    pub text: String,
    #[serde(default)]
    pub from: Edge,
    /// На сколько дней позже этого дня; раньше — меньше нуля.
    #[serde(default)]
    pub shift: i16,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Запись набора.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Set {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ink: Ink,
    /// Событие с первого дня по последний: «Командировка».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    #[serde(default)]
    pub lines: Vec<SetLine>,
    /// Место в списке ([`crate::order`]).
    #[serde(default)]
    pub order: String,
    /// Готовый набор убрали.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(flatten)]
    pub rest: Rest,
}

/// Набор — для экрана.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub ink: Ink,
    pub event: Option<String>,
    pub lines: Vec<SetLine>,
    /// Нужен ли и последний день: есть событие на все дни или дело, которое считается от конца.
    pub long: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Packs {
    pub list: Vec<Pack>,
    /// «Командировку» убрали: её можно вернуть.
    pub trip_off: bool,
}

/// Что поменяли в наборе или из чего он состоит, если его ещё нет.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NewSet {
    pub name: String,
    pub ink: Ink,
    pub event: Option<String>,
    pub lines: Vec<SetLine>,
}

/// Куда и что встанет.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Planned {
    pub day: Date,
    pub until: Option<Date>,
    pub time: Option<Hm>,
    pub kind: Kind,
    pub ink: Ink,
    pub text: String,
    /// День уже прошёл: дело встанет на сегодня.
    pub late: bool,
    /// Ставить ли, пока не сказали иначе: уже уехали — билеты и вещи ни к чему.
    pub on: bool,
}

const MAX_NAME: usize = 60;
const MAX_LINES: usize = 30;
const MAX_SHIFT: i16 = 366;

fn trip() -> Set {
    let line = |text: &str, from, shift| SetLine { text: text.into(), from, shift, ..SetLine::default() };
    Set {
        name: "Командировка".into(),
        ink: Ink::Work,
        event: Some("Командировка".into()),
        lines: vec![line("Купить билеты", Edge::First, -3), line("Собрать вещи", Edge::First, -1), line("Отчёт по командировке", Edge::Last, 1)],
        order: "a0".into(),
        ..Set::default()
    }
}

impl Set {
    fn long(&self) -> bool {
        self.event.is_some() || self.lines.iter().any(|l| l.from == Edge::Last)
    }

    /// Строки, которые встанут на страницы, по порядку дней.
    fn plan(&self, clock: &Clock, first: Date, last: Date, name: Option<&str>) -> Vec<(Planned, NewLine)> {
        let (today, last) = (clock.today(), if self.long() { last.max(first) } else { first });
        let line = |text: &str, kind: Kind, day: Date, until: Option<Date>| {
            let r = parse::read(text, Ctx { today, now: clock.time(), page: Some(day), skip: &[] });
            let plain = NewLine { day: Some(day), until, kind, ink: self.ink, text: tidy(text), ..NewLine::default() };
            // Когда ставить, решает набор: дата или повтор в тексте остаются словами.
            if r.day.is_some() || r.repeat.is_some() || r.text.is_empty() {
                return plain;
            }
            NewLine { text: r.text, time: r.time, zone: r.zone.map(str::to_string), dur: r.dur, ink: r.ink.unwrap_or(self.ink), top: r.top, tags: r.tags, kind: r.kind.filter(|_| kind == Kind::Task).unwrap_or(kind), ..plain }
        };
        let mut out = Vec::new();
        if let Some(event) = &self.event {
            let text = name.map(tidy).filter(|n| !n.is_empty()).unwrap_or_else(|| event.clone());
            out.push((line(&text, Kind::Event, first, Some(last).filter(|l| *l > first)), false, true));
        }
        for l in &self.lines {
            let from = if l.from == Edge::First { first } else { last };
            let day = add_days(from, l.shift as i32);
            let late = day < today;
            let missed = late && l.from == Edge::First && l.shift < 0 && first < today;
            out.push((line(&l.text, Kind::Task, day.max(today), None), late, !missed));
        }
        // Одинаковые дни — как в наборе: сортировка не меняет их местами.
        out.sort_by_key(|(l, ..)| l.day);
        let planned = |(l, late, on): (NewLine, bool, bool)| {
            (Planned { day: l.day.unwrap_or(first), until: l.until, time: l.time, kind: l.kind, ink: l.ink, text: l.text.clone(), late, on }, l)
        };
        out.into_iter().map(planned).collect()
    }
}

impl Book<'_> {
    fn set(&self, id: &str) -> Res<Option<Set>> {
        Ok(self.get::<Set>(SET, id)?.or_else(|| (id == TRIP).then(trip)).filter(|s| !s.off))
    }

    /// Наборы по порядку: готовый, если его не трогали, — первым.
    pub fn sets(&self) -> Res<Packs> {
        let mut all: Vec<(String, Set)> = self.range(SET, "", "~")?.into_iter().filter_map(|(id, v)| Some((id, serde_json::from_value(v).ok()?))).collect();
        if !all.iter().any(|(id, _)| id == TRIP) {
            all.push((TRIP.into(), trip()));
        }
        let trip_off = all.iter().any(|(id, s)| id == TRIP && s.off);
        all.retain(|(_, s)| !s.off);
        all.sort_by(|a, b| (&a.1.order, &a.0).cmp(&(&b.1.order, &b.0)));
        let list = all.into_iter().map(|(id, s)| Pack { id, long: s.long(), name: s.name, ink: s.ink, event: s.event, lines: s.lines }).collect();
        Ok(Packs { list, trip_off })
    }

    /// Куда встанут дела набора, если первый день — `first`, а последний — `last`.
    pub fn plan(&self, id: &str, first: Date, last: Date) -> Res<Vec<Planned>> {
        let set = self.set(id)?.ok_or("Этого набора уже нет")?;
        Ok(set.plan(self.clock, first, last, None).into_iter().map(|(p, _)| p).collect())
    }
}

impl Desk<'_> {
    /// Ставит набор: всё сразу и одним действием. `name` — как назвать событие, `skip` — какие строки плана не ставить.
    /// Возвращает и сколько строк встало.
    pub fn place_set(&mut self, id: &str, first: Date, last: Date, name: Option<&str>, skip: &[usize]) -> Res<(Change, usize)> {
        let set = self.book().set(id)?.ok_or("Этого набора уже нет")?;
        if days_between(first, last) > 366 {
            return Err("Событие длится не больше года".into());
        }
        let plan = set.plan(self.clock(), first, last, name);
        let mut n = 0;
        for (_, new) in plan.into_iter().enumerate().filter(|(i, _)| !skip.contains(i)).map(|(_, p)| p) {
            self.put_new(NewLine { id: crate::new_id()?, ..new })?;
            n += 1;
        }
        Ok((self.commit()?, n))
    }

    /// Новый набор или правка прежнего.
    pub fn save_set(&mut self, id: &str, new: NewSet) -> Res<Change> {
        if id != TRIP && (id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err("неверный номер набора".into());
        }
        let short = |s: &str| -> String { tidy(s).chars().take(MAX_NAME).collect() };
        let name = short(&new.name);
        if name.is_empty() {
            return Err("Назовите набор".into());
        }
        let line = |l: SetLine| SetLine { text: tidy(&l.text), shift: l.shift.clamp(-MAX_SHIFT, MAX_SHIFT), ..l };
        let lines: Vec<SetLine> = new.lines.into_iter().map(line).filter(|l| !l.text.is_empty()).take(MAX_LINES).collect();
        let event = new.event.map(|e| short(&e)).filter(|e| !e.is_empty());
        if lines.is_empty() && event.is_none() {
            return Err("В наборе пока нет ни одного дела".into());
        }
        let was = self.book().set(id)?;
        let order = match &was {
            Some(s) => s.order.clone(),
            None => {
                let all = self.book().range(SET, "", "~")?;
                let last = all.iter().filter_map(|(_, v)| v.get("order").and_then(Value::as_str)).chain(["a0"]).max();
                order::between(last, None)
            }
        };
        let rest = was.map(|s| s.rest).unwrap_or_default();
        self.keep_set(id, Some(&Set { name, ink: new.ink, event, lines, order, off: false, rest }))
    }

    /// Убирает набор; дела, которые им поставили, остаются.
    pub fn remove_set(&mut self, id: &str) -> Res<Change> {
        // У готового набора записи может и не быть — без неё он появился бы снова.
        self.keep_set(id, (id == TRIP).then(|| Set { off: true, ..Set::default() }).as_ref())
    }

    /// Возвращает готовую «Командировку» — такой, какой она была сначала.
    pub fn restore_trip(&mut self) -> Res<Change> {
        self.keep_set(TRIP, None)
    }

    fn keep_set(&mut self, id: &str, set: Option<&Set>) -> Res<Change> {
        let value = set.map(serde_json::to_value).transpose().map_err(text)?;
        self.put(SET, id, value)?;
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Запись ходит между устройствами: её вид не меняется.
    #[test]
    fn a_set_keeps_its_shape() {
        let set = json!({"name": "Гости", "ink": "own", "lines": [{"text": "Продукты", "from": "first", "shift": -1}], "order": "a1"});
        let back: Set = serde_json::from_value(set.clone()).unwrap();
        assert_eq!((back.long(), serde_json::to_value(&back).unwrap()), (false, set));
        assert_eq!(serde_json::to_value(trip()).unwrap()["lines"][2], json!({"text": "Отчёт по командировке", "from": "last", "shift": 1}));
        assert!(trip().long());
        // Набор из более новой версии: незнакомое поле остаётся.
        let newer: Set = serde_json::from_value(json!({"name": "Гости", "icon": "cake", "lines": [{"text": "Торт", "who": "я"}]})).unwrap();
        let back = serde_json::to_value(&newer).unwrap();
        assert_eq!((&back["icon"], &back["lines"][0]["who"]), (&json!("cake"), &json!("я")));
    }
}
