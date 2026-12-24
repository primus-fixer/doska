//! Правки: новая строка, текст, отметка, перенос, главное, удаление — и «Вернуть».
//!
//! Каждое действие меняет одну или несколько записей разом (все или ни одной) и возвращает [`Change`] — что было и что
//! стало. По нему действие отменяется. Запись, которую успели поменять ещё раз (сами или с другого устройства), отмена не
//! трогает.

use crate::book::Book;
use crate::clock::{add_days, days_between, Clock, Hm};
use crate::order;
use crate::records::*;
use crate::{text, Res};
use jiff::civil::Date;
use kit_core::store::{EventBody, Store};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

/// Настройка: недоделанное до этого дня уже разобрано.
pub const SETTLED: &str = "left.settled";
/// Настройка: час, с которого начинается новый день (0–5).
pub const DAY_START: &str = "day.start";

/// Что было и что стало с одной записью.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    kind: String,
    id: String,
    before: Option<Value>,
    after: Option<Value>,
}

/// Сделанное действие.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    steps: Vec<Step>,
}

impl Change {
    /// Ничего не изменилось.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Продолжение того же действия: пока пишут одну строку, она сохраняется несколько раз, а возвращается за один.
    fn extend(&mut self, more: Change) {
        for s in more.steps {
            match self.steps.iter_mut().find(|x| x.kind == s.kind && x.id == s.id) {
                Some(x) => x.after = s.after,
                None => self.steps.push(s),
            }
        }
        self.steps.retain(|s| s.before != s.after);
    }
}

/// Новая строка.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewLine {
    /// Номер даёт экран — 16 шестнадцатеричных знаков: строка уже видна, пока её пишут.
    pub id: String,
    pub day: Option<Date>,
    /// После какой строки; нет — в конце страницы.
    pub after: Option<String>,
    pub text: String,
    pub kind: Kind,
    pub ink: Ink,
    pub time: Option<Hm>,
    pub zone: Option<String>,
    pub dur: Option<u32>,
    pub until: Option<Date>,
    pub top: bool,
}

/// Что поменять у строки. Поля, которых нет, остаются как есть; `null` — убрать.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub text: Option<String>,
    pub kind: Option<Kind>,
    pub ink: Option<Ink>,
    #[serde(deserialize_with = "given")]
    pub time: Option<Option<Hm>>,
    #[serde(deserialize_with = "given")]
    pub zone: Option<Option<String>>,
    #[serde(deserialize_with = "given")]
    pub dur: Option<Option<u32>>,
    #[serde(deserialize_with = "given")]
    pub until: Option<Option<Date>>,
    pub note: Option<String>,
}

/// Поле пришло: `null` — `Some(None)`, а не «нет поля».
fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// Куда на странице поставить строку.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Spot {
    /// Не менять место; на новой странице — в конец.
    #[default]
    Keep,
    End,
    /// Перед этой строкой.
    Before(String),
}

/// Самая длинная строка: страница — не документ, а подробности — в заметке.
const MAX_TEXT: usize = 2_000;
const MAX_NOTE: usize = 100_000;
/// Дольше двух суток — это событие на несколько дней.
const MAX_DUR: u32 = 2 * 24 * 60;

/// База и часы: всё, что нужно, чтобы менять записи.
pub struct Desk<'a> {
    st: &'a mut Store,
    clock: &'a Clock,
    /// Ещё не записанное: чтение видит его поверх базы.
    steps: Vec<Step>,
}

impl<'a> Desk<'a> {
    pub fn new(st: &'a mut Store, clock: &'a Clock) -> Desk<'a> {
        Desk { st, clock, steps: Vec::new() }
    }

    fn book(&self) -> Book<'_> {
        Book::new(self.st, self.clock)
    }

    fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Res<Option<T>> {
        match self.steps.iter().find(|s| s.kind == kind && s.id == id) {
            Some(s) => Ok(s.after.clone().and_then(|v| serde_json::from_value(v).ok())),
            None => self.book().get(kind, id),
        }
    }

    fn put(&mut self, kind: &str, id: &str, after: Option<Value>) -> Res<()> {
        if let Some(s) = self.steps.iter_mut().find(|s| s.kind == kind && s.id == id) {
            s.after = after;
        } else {
            let before = self.st.get::<Value>(kind, id).map_err(text)?;
            self.steps.push(Step { kind: kind.into(), id: id.into(), before, after });
        }
        Ok(())
    }

    fn set<T: Serialize>(&mut self, kind: &str, id: &str, value: &T) -> Res<()> {
        let value = serde_json::to_value(value).map_err(text)?;
        self.put(kind, id, Some(value))
    }

    fn unset(&mut self, kind: &str, id: &str) -> Res<()> {
        self.put(kind, id, None)
    }

    /// Записывает всё, что поменялось, — разом.
    fn commit(&mut self) -> Res<Change> {
        let steps: Vec<Step> = std::mem::take(&mut self.steps).into_iter().filter(|s| s.before != s.after).collect();
        self.st.write(steps.iter().map(|s| event(&s.kind, &s.id, s.after.clone())).collect()).map_err(text)?;
        Ok(Change { steps })
    }

    fn item(&self, id: &str) -> Res<Item> {
        self.get(ITEM, id)?.ok_or_else(|| "Этой строки уже нет".to_string())
    }

    fn place(&self, id: &str) -> Res<Place> {
        self.get(PLACE, id)?.ok_or_else(|| "Этой строки уже нет".to_string())
    }

    /// Свободное место среди главных дел дня. Место, чьё дело ушло или удалено, — свободно.
    fn free_slot(&self, day: Date) -> Res<Option<u8>> {
        for n in 1..=TOPS {
            let Some(t) = self.get::<Top>(TOP, &top_id(day, n))? else { return Ok(Some(n)) };
            let here = match self.get::<Place>(PLACE, &t.line)? {
                Some(p) => self.book().here(&p).0 == Some(day) && self.get::<Gone>(GONE, &t.line)?.is_none() && self.get::<Item>(ITEM, &t.line)?.is_some_and(|i| i.kind == Kind::Task),
                None => false,
            };
            if !here {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }

    fn slot_of(&self, day: Date, id: &str) -> Res<Option<u8>> {
        for n in 1..=TOPS {
            if self.get::<Top>(TOP, &top_id(day, n))?.is_some_and(|t| t.line == id) {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }

    fn make_top(&mut self, day: Date, id: &str) -> Res<bool> {
        let Some(n) = self.free_slot(day)? else { return Ok(false) };
        self.set(TOP, &top_id(day, n), &Top { line: id.into(), rest: Rest::new() })?;
        Ok(true)
    }

    fn drop_top(&mut self, day: Date, id: &str) -> Res<bool> {
        let Some(n) = self.slot_of(day, id)? else { return Ok(false) };
        self.unset(TOP, &top_id(day, n))?;
        Ok(true)
    }

    /// Место на странице перед строкой `before` (`None` — в конце). `id` — сама строка: своё место она не занимает.
    ///
    /// Дела со временем стоят по часам, занимая места друг друга, поэтому место считается по счёту строк на экране:
    /// третья строка держит третий по порядку ключ, чья бы она ни была.
    fn order_at(&self, day: Option<Date>, before: Option<&str>, id: &str) -> Res<String> {
        let page = self.book().page(day)?;
        let lines: Vec<_> = page.rest.iter().filter(|l| l.id != id || l.moved.is_some()).collect();
        let mut keys: Vec<&str> = lines.iter().map(|l| l.order.as_str()).collect();
        keys.sort_unstable();
        let at = match before {
            None => keys.len(),
            // Перед главным делом или событием — значит, в самом начале.
            Some(b) => lines.iter().position(|l| l.id == b).unwrap_or(0),
        };
        if at == keys.len() {
            // Конец страницы — после всех, в том числе главных: сняли звёздочку — дело не уедет вниз.
            let last = page.lines().filter(|l| l.id != id).map(|l| l.order.as_str()).max();
            return Ok(order::between(last, None));
        }
        let above = at.checked_sub(1).map(|i| keys[i]);
        // Одинаковые места (выбрали на двух устройствах) раздвигает следующее, непохожее.
        let below = keys[at..].iter().find(|k| above.is_none_or(|a| **k > a)).copied();
        Ok(order::between(above, below))
    }

    /// Новая строка. Пустая не записывается.
    pub fn add(&mut self, new: NewLine) -> Res<Change> {
        let words = tidy(&new.text);
        if words.is_empty() {
            return Ok(Change::default());
        }
        if new.id.len() != 16 || !new.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("неверный номер строки".into());
        }
        if self.get::<Value>(ITEM, &new.id)?.is_some() {
            return Err("строка с таким номером уже есть".into());
        }
        let before = match &new.after {
            Some(a) => {
                let page = self.book().page(new.day)?;
                let at = page.rest.iter().position(|l| l.id == *a);
                at.and_then(|i| page.rest.get(i + 1)).map(|l| l.id.clone())
            }
            None => None,
        };
        let order = self.order_at(new.day, before.as_deref(), &new.id)?;
        self.set(ITEM, &new.id, &Item { kind: new.kind, text: words, ink: new.ink, ..Item::default() })?;
        self.set(PLACE, &new.id, &Place { day: new.day, order, ..Place::default() })?;
        self.patch(&new.id, &Patch { time: Some(new.time), zone: Some(new.zone), dur: Some(new.dur), until: Some(new.until), ..Patch::default() })?;
        if let (true, Some(day), Kind::Task) = (new.top, new.day, new.kind) {
            self.make_top(day, &new.id)?;
        }
        self.commit()
    }

    /// Меняет поля строки.
    pub fn change(&mut self, id: &str, p: &Patch) -> Res<Change> {
        self.patch(id, p)?;
        self.commit()
    }

    fn patch(&mut self, id: &str, p: &Patch) -> Res<()> {
        let mut item = self.item(id)?;
        let mut place = self.place(id)?;
        let page = self.book().here(&place).0;
        if let Some(t) = &p.text {
            let words = tidy(t);
            if !words.is_empty() {
                item.text = words;
            }
        }
        if let Some(ink) = p.ink {
            item.ink = ink;
        }
        if let Some(kind) = p.kind.filter(|k| *k != item.kind) {
            item.kind = kind;
            // Отмечают и выбирают главным только дело, а несколько дней длится только событие.
            if kind != Kind::Task {
                self.unset(MARK, id)?;
                if let Some(day) = page {
                    self.drop_top(day, id)?;
                }
            }
            if kind != Kind::Event {
                place.until = None;
            }
        }
        if let Some(zone) = &p.zone {
            if zone.as_deref().is_some_and(|z| jiff::tz::TimeZone::get(z).is_err()) {
                return Err("Такого часового пояса нет".into());
            }
            place.zone = zone.clone();
        }
        if let Some(time) = p.time {
            // У дела без даты нет и времени.
            place.time = time.filter(|_| place.day.is_some());
        }
        if place.time.is_none() {
            place.zone = None;
        }
        if let Some(dur) = p.dur {
            place.dur = dur.filter(|d| *d > 0).map(|d| d.min(MAX_DUR));
        }
        if let Some(until) = p.until {
            place.until = until.filter(|u| item.kind == Kind::Event && place.day.is_some_and(|d| *u > d && days_between(d, *u) <= 366));
        }
        if let Some(note) = &p.note {
            let note = note.trim_end();
            if note.trim().is_empty() {
                self.unset(NOTE, id)?;
            } else {
                let mut n = self.get::<Note>(NOTE, id)?.unwrap_or(Note { text: String::new(), rest: Rest::new() });
                n.text = note.chars().take(MAX_NOTE).collect();
                self.set(NOTE, id, &n)?;
            }
        }
        // Дело с поясом могло перейти на соседнюю страницу — главным оно остаётся там.
        let now = self.book().here(&place).0;
        self.set(ITEM, id, &item)?;
        self.set(PLACE, id, &place)?;
        if let (Some(a), Some(b)) = (page, now) {
            if a != b && self.drop_top(a, id)? {
                self.make_top(b, id)?;
            }
        }
        Ok(())
    }

    /// Отмечает дело (`None` — снимает отметку).
    pub fn mark(&mut self, id: &str, state: Option<State>) -> Res<Change> {
        if self.item(id)?.kind != Kind::Task {
            return Err("Отмечают только дела".into());
        }
        match state {
            Some(state) => {
                let mark = Mark { state, day: self.clock.today(), at: self.clock.stamp(), rest: Rest::new() };
                self.set(MARK, id, &mark)?;
            }
            None => self.unset(MARK, id)?,
        }
        self.commit()
    }

    /// Делает дело главным или обычным.
    pub fn star(&mut self, id: &str, on: bool) -> Res<Change> {
        let day = self.book().here(&self.place(id)?).0.ok_or_else(|| "Главное выбирают на день, а у этого дела даты нет".to_string())?;
        if !on {
            self.drop_top(day, id)?;
        } else if self.item(id)?.kind != Kind::Task {
            return Err("Главным бывает только дело".into());
        } else if self.slot_of(day, id)?.is_none() && !self.make_top(day, id)? {
            return Err("Главных дел на день — не больше трёх".into());
        }
        self.commit()
    }

    /// Ставит строки на день `day` (`None` — «Когда-нибудь»). С прошлых страниц и с сегодняшней остаётся след. Перед
    /// другой строкой ([`Spot::Before`]) ставят одну.
    pub fn send(&mut self, ids: &[String], day: Option<Date>, spot: &Spot) -> Res<Change> {
        let today = self.clock.today();
        let mut last: Option<String> = None;
        for id in ids {
            let mut place = self.place(id)?;
            let (from, time) = self.book().here(&place);
            let away = from != day;
            let order = match spot {
                Spot::Before(b) => self.order_at(day, Some(b), id)?,
                Spot::Keep if !away => place.order.clone(),
                // Несколько дел разом ложатся друг за другом.
                _ => match &last {
                    Some(l) => order::between(Some(l), None),
                    None => self.order_at(day, None, id)?,
                },
            };
            if away {
                let task = self.item(id)?.kind == Kind::Task;
                if let (Some(from), true, None) = (from.filter(|d| *d <= today), task, self.get::<Mark>(MARK, id)?) {
                    let trace = Trace { line: id.clone(), day: from, to: day, time, order: place.order.clone(), rest: Rest::new() };
                    self.set(TRACE, &trace_id(id, from), &trace)?;
                }
                let was_top = match from {
                    Some(d) => self.drop_top(d, id)?,
                    None => false,
                };
                match (day, place.day, from) {
                    (Some(to), Some(raw), Some(from)) => {
                        // Дело с поясом сдвигается на столько же дней, а часы остаются прежними.
                        let n = days_between(from, to);
                        place.day = Some(add_days(raw, n));
                        place.until = place.until.map(|u| add_days(u, n));
                    }
                    (Some(to), ..) => place.day = Some(to),
                    (None, ..) => {
                        place.day = None;
                        place.until = None;
                        place.time = None;
                        place.zone = None;
                    }
                }
                if let Some(to) = day {
                    // Вернулось на страницу, с которой уходило, — след там больше не нужен.
                    self.unset(TRACE, &trace_id(id, to))?;
                    if was_top {
                        self.make_top(to, id)?;
                    }
                }
            }
            place.order = order.clone();
            self.set(PLACE, id, &place)?;
            last = Some(order);
        }
        self.commit()
    }

    /// Удаляет строку: она исчезает со страниц, 30 дней её можно вернуть.
    pub fn remove(&mut self, id: &str) -> Res<Change> {
        self.item(id)?;
        let gone = Gone { at: self.clock.stamp(), rest: Rest::new() };
        self.set(GONE, id, &gone)?;
        self.commit()
    }

    pub fn restore(&mut self, id: &str) -> Res<Change> {
        self.unset(GONE, id)?;
        self.commit()
    }

    /// Убирает след «→ 26 декабря» со старой страницы.
    pub fn untrace(&mut self, id: &str, day: Date) -> Res<Change> {
        self.unset(TRACE, &trace_id(id, day))?;
        self.commit()
    }

    /// Недоделанное с прошлых страниц оставлено там: больше о нём не спрашиваем.
    pub fn settle(&mut self) -> Res<Change> {
        self.set(SETTING, SETTLED, &self.clock.today())?;
        self.commit()
    }

    /// С какого часа начинается новый день (0–5) — общая настройка всех устройств.
    pub fn set_day_start(&mut self, hour: u8) -> Res<Change> {
        if hour > 5 {
            return Err("День может начинаться с полуночи до 5:00".into());
        }
        self.set(SETTING, DAY_START, &hour)?;
        self.commit()
    }

    /// Отменяет действие: возвращает записи, которые с тех пор никто не менял.
    pub fn undo(&mut self, change: &Change) -> Res<Change> {
        for s in change.steps.iter().rev() {
            if self.st.get::<Value>(&s.kind, &s.id).map_err(text)? == s.after {
                self.put(&s.kind, &s.id, s.before.clone())?;
            }
        }
        self.commit()
    }
}

/// Изменение записи — событием журнала.
fn event(kind: &str, id: &str, after: Option<Value>) -> EventBody {
    match after {
        Some(data) => EventBody::Put { kind: kind.into(), id: id.into(), data },
        None => EventBody::Del { kind: kind.into(), id: id.into() },
    }
}

/// Текст строки: без переводов строки и лишних пробелов по краям.
fn tidy(s: &str) -> String {
    let one: String = s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c }).collect();
    one.trim().chars().take(MAX_TEXT).collect()
}

/// Сделанное с запуска программы — для «Вернуть» и Ctrl+Z.
#[derive(Default)]
pub struct History {
    last: u64,
    list: VecDeque<(u64, Option<String>, Change)>,
}

const MAX_HISTORY: usize = 100;

impl History {
    /// Запоминает действие и даёт ему номер; пустое — `None`. `session` — строка, которую сейчас пишут: её сохранения подряд
    /// складываются в одно действие.
    pub fn push(&mut self, change: Change, session: Option<&str>) -> Option<u64> {
        if let (Some(s), Some((n, Some(was), all))) = (session, self.list.back_mut()) {
            if s == was {
                let n = *n;
                all.extend(change);
                if all.is_empty() {
                    self.list.pop_back();
                    return None;
                }
                return Some(n);
            }
        }
        if change.is_empty() {
            return None;
        }
        self.last += 1;
        self.list.push_back((self.last, session.map(str::to_string), change));
        if self.list.len() > MAX_HISTORY {
            self.list.pop_front();
        }
        Some(self.last)
    }

    /// Забирает действие, чтобы отменить: по номеру или последнее.
    pub fn take(&mut self, number: Option<u64>) -> Option<Change> {
        let at = match number {
            Some(n) => self.list.iter().position(|(x, ..)| *x == n)?,
            None => self.list.len().checked_sub(1)?,
        };
        self.list.remove(at).map(|(.., c)| c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Правки приходят от экрана: «поля нет» — не трогать, `null` — убрать.
    #[test]
    fn a_missing_field_is_not_the_same_as_null() {
        let p: Patch = serde_json::from_value(json!({"time": null, "dur": 30, "ink": "work"})).unwrap();
        assert_eq!((p.time, p.dur, p.ink), (Some(None), Some(Some(30)), Some(Ink::Work)));
        assert_eq!((p.zone, p.until, p.text, p.note), (None, None, None, None));
        let p: Patch = serde_json::from_value(json!({"time": "9:05", "until": "2026-12-30", "zone": null})).unwrap();
        assert_eq!((p.time, p.until, p.zone), (Some(Hm::parse("9:05")), Some("2026-12-30".parse().ok()), Some(None)));
        assert!(serde_json::from_value::<Patch>(json!({"time": "25:00"})).is_err());
    }

    #[test]
    fn a_spot_is_a_word_or_a_line() {
        let spot = |v| serde_json::from_value::<Spot>(v).unwrap();
        assert_eq!((spot(json!("keep")), spot(json!("end")), spot(json!({"before": "7f3a"}))), (Spot::Keep, Spot::End, Spot::Before("7f3a".into())));
    }

    #[test]
    fn a_new_line_needs_only_a_day_and_a_text() {
        let l: NewLine = serde_json::from_value(json!({"id": "00000000000000aa", "day": "2026-12-24", "after": null, "text": "Созвон", "kind": "task", "ink": "own", "time": "15:00", "zone": null, "dur": null, "until": null, "top": false})).unwrap();
        assert_eq!((l.day, l.time, l.after, l.top), ("2026-12-24".parse().ok(), Hm::parse("15:00"), None, false));
        let l: NewLine = serde_json::from_value(json!({"id": "00000000000000aa", "day": null, "text": "Когда-нибудь"})).unwrap();
        assert_eq!((l.day, l.kind, l.ink), (None, Kind::Task, Ink::Own));
    }
}
