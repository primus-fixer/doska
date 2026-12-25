//! Правки: новая строка, текст, подпункты, отметка, перенос, повтор, главное, удаление — и «Вернуть».
//!
//! Правки повтора — «только это» или «это и следующие» (`next`). «Только это» записывается у одного дня и только то, чем
//! он отличается от серии; «это и следующие» — у серии, начиная с этого дня: прошлые страницы от неё не меняются.
//!
//! Каждое действие меняет одну или несколько записей разом (все или ни одной) и возвращает [`Change`] — что было и что
//! стало. По нему действие отменяется. Запись, которую успели поменять ещё раз (сами или с другого устройства), отмена не
//! трогает.

use crate::book::{own, Book, Colours, Reading, Series, Step};
use crate::clock::{add_days, days_between, Clock, Hm};
use crate::order;
use crate::parse::Read;
use crate::records::*;
use crate::repeat::Rule;
use crate::{tags, text, words, Res};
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
/// Настройка: с какого часа и по какой идёт шкала «По часам».
pub const DAY_HOURS: &str = "day.hours";

/// Сделанное действие. Записывается и целиком: кнопку уведомления возвращают, когда процесс, который её выполнил, мог уже
/// закрыться.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Change {
    steps: Vec<Step>,
    /// Номер строки, если он стал другим: у повтора он свой на каждый день.
    pub line: Option<String>,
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
    /// Повтор; `day` тогда — с какого дня.
    pub repeat: Option<Rule>,
    pub note: String,
    pub tags: Vec<String>,
    /// За сколько минут напомнить; `None` — как в общей настройке.
    pub remind: Option<Vec<u32>>,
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
    #[serde(deserialize_with = "given")]
    pub remind: Option<Option<Vec<u32>>>,
    /// Все метки строки.
    pub tags: Option<Vec<String>>,
}

/// Правка подпункта: новый текст (нового подпункта ещё нет — он появится), отметка, удаление.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubEdit {
    Text(String),
    Done(bool),
    Gone,
}

/// Строка, которую дописали: понятое из неё станет полями дела.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Written {
    pub id: String,
    pub text: String,
    /// Строки ещё нет в базе: с чем её начали.
    pub new: Option<NewLine>,
    /// Правка — у этого дня повтора и у всех следующих.
    pub next: bool,
    pub how: Reading,
}

/// Что стало с дописанной строкой.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Wrote {
    /// Ушла на другую страницу или стала повтором: на какой день и что сказать — «завтра, 15:00».
    pub went: Option<Went>,
    /// Просили сделать главным, а главных на этот день уже три.
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Went {
    pub day: Option<Date>,
    pub said: String,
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
const MAX_SUB: usize = 500;
/// Больше подпунктов — уже отдельные дела.
const MAX_SUBS: usize = 50;
/// Напоминают не больше чем за неделю и не больше пяти раз об одном деле.
const MAX_BEFORE: u32 = 7 * 24 * 60;
const MAX_REMIND: usize = 5;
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

    pub(crate) fn clock(&self) -> &'a Clock {
        self.clock
    }

    /// Записи вместе с тем, что уже поменяли, но ещё не записали.
    pub(crate) fn book(&self) -> Book<'_> {
        Book::over(self.st, self.clock, &self.steps)
    }

    pub(crate) fn device(&self) -> &str {
        self.st.device()
    }

    /// Сохраняет вложение; номер — его отпечаток. Пока на него не ссылается запись, оно живёт сутки.
    pub(crate) fn put_blob(&mut self, mime: &str, data: &[u8]) -> Res<String> {
        self.st.put_blob(mime, data).map_err(text)
    }

    fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Res<Option<T>> {
        self.book().get(kind, id)
    }

    pub(crate) fn put(&mut self, kind: &str, id: &str, after: Option<Value>) -> Res<()> {
        if let Some(s) = self.steps.iter_mut().find(|s| s.kind == kind && s.id == id) {
            s.after = after;
        } else {
            let before = self.st.get::<Value>(kind, id).map_err(text)?;
            self.steps.push(Step { kind: kind.into(), id: id.into(), before, after });
        }
        Ok(())
    }

    pub(crate) fn set<T: Serialize>(&mut self, kind: &str, id: &str, value: &T) -> Res<()> {
        let value = serde_json::to_value(value).map_err(text)?;
        self.put(kind, id, Some(value))
    }

    pub(crate) fn unset(&mut self, kind: &str, id: &str) -> Res<()> {
        self.put(kind, id, None)
    }

    /// Записывает строку; у дня повтора — только то, чем он отличается от серии (`base`): остальное он берёт у неё и дальше.
    fn keep<T: Serialize>(&mut self, kind: &str, id: &str, value: &T, base: Option<Value>) -> Res<()> {
        let now = serde_json::to_value(value).map_err(text)?;
        let after = match &base {
            Some(base) => own(base, &now),
            None => Some(now),
        };
        self.put(kind, id, after)
    }

    fn keep_item(&mut self, id: &str, item: &Item) -> Res<()> {
        let base = match split_day(id) {
            Some((series, day)) => self.book().version(ITEM, series, day)?,
            None => None,
        };
        self.keep(ITEM, id, item, base)
    }

    fn keep_place(&mut self, id: &str, place: &Place) -> Res<()> {
        let base = match split_day(id) {
            Some((series, day)) => Some(serde_json::to_value(self.series(series)?.at(day).1.place(day)).map_err(text)?),
            None => None,
        };
        self.keep(PLACE, id, place, base)
    }

    /// Заметка строки. У дня повтора — своя, пока она не такая же, как у серии; убрали заметку серии только у этого дня —
    /// записывается пустая.
    fn keep_note(&mut self, id: &str, words: &str) -> Res<()> {
        let words: String = words.trim_end().chars().take(MAX_NOTE).collect();
        let base: Option<Note> = match split_day(id) {
            Some((series, day)) => self.book().version(NOTE, series, day)?.and_then(|v| serde_json::from_value(v).ok()),
            None => None,
        };
        if words.trim().is_empty() && base.is_none() || base.is_some_and(|b| b.text == words) {
            return self.unset(NOTE, id);
        }
        let rest = self.get::<Note>(NOTE, id)?.map(|n| n.rest).unwrap_or_default();
        self.set(NOTE, id, &Note { text: words, rest })
    }

    /// Когда напомнить. `None` — как в общей настройке; у дня повтора — как у серии.
    fn keep_remind(&mut self, id: &str, before: &Option<Vec<u32>>) -> Res<()> {
        let Some(before) = before else { return self.unset(REMIND, id) };
        let base: Option<Remind> = match split_day(id) {
            Some((series, day)) => self.book().version(REMIND, series, day)?.and_then(|v| serde_json::from_value(v).ok()),
            None => None,
        };
        let before = leads(before);
        if base.is_some_and(|b| b.before == before) {
            return self.unset(REMIND, id);
        }
        let rest = self.get::<Remind>(REMIND, id)?.map(|r| r.rest).unwrap_or_default();
        self.set(REMIND, id, &Remind { before, rest })
    }

    /// Записывает всё, что поменялось, — разом.
    pub(crate) fn commit(&mut self) -> Res<Change> {
        let steps: Vec<Step> = std::mem::take(&mut self.steps).into_iter().filter(|s| s.before != s.after).collect();
        self.st.write(steps.iter().map(|s| event(&s.kind, &s.id, s.after.clone())).collect()).map_err(text)?;
        Ok(Change { steps, line: None })
    }

    fn item(&self, id: &str) -> Res<Item> {
        self.book().item(id)?.ok_or_else(|| "Этой строки уже нет".to_string())
    }

    pub(crate) fn place(&self, id: &str) -> Res<Place> {
        self.book().place(id)?.ok_or_else(|| "Этой строки уже нет".to_string())
    }

    fn series(&self, id: &str) -> Res<Series> {
        self.book().series(id)?.ok_or_else(|| "Этого повтора уже нет".to_string())
    }

    /// Страница, на которой строка стоит здесь.
    fn page_of(&self, id: &str) -> Res<Option<Date>> {
        Ok(self.book().here(&self.place(id)?).0)
    }

    /// Свободное место среди главных дел дня. Место, чьё дело ушло или удалено, — свободно.
    fn free_slot(&self, day: Date) -> Res<Option<u8>> {
        for n in 1..=TOPS {
            let Some(t) = self.get::<Top>(TOP, &top_id(day, n))? else { return Ok(Some(n)) };
            let here = match self.book().place(&t.line)? {
                Some(p) => self.book().here(&p).0 == Some(day) && self.get::<Gone>(GONE, &t.line)?.is_none() && self.book().item(&t.line)?.is_some_and(|i| i.kind == Kind::Task),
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

    pub(crate) fn make_top(&mut self, day: Date, id: &str) -> Res<bool> {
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

    /// Метки в том написании, в каком они уже есть.
    fn tags(&self, names: &[String]) -> Res<Vec<String>> {
        Ok(if names.is_empty() { Vec::new() } else { tags::tidy(names, &self.book().tags()?) })
    }

    /// Новая строка. Пустая не записывается.
    pub fn add(&mut self, new: NewLine) -> Res<Change> {
        let repeats = new.repeat.is_some();
        let line = self.put_new(new)?;
        Ok(Change { line: repeats.then_some(line), ..self.commit()? })
    }

    /// Возвращает номер строки: у повтора он — за первый день.
    pub(crate) fn put_new(&mut self, new: NewLine) -> Res<String> {
        let words = tidy(&new.text);
        if words.is_empty() {
            return Ok(new.id);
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
        let tags = self.tags(&new.tags)?;
        self.set(ITEM, &new.id, &Item { kind: new.kind, text: words, ink: new.ink, tags, ..Item::default() })?;
        self.set(PLACE, &new.id, &Place { day: new.day, order, ..Place::default() })?;
        let note = Some(new.note).filter(|n| !n.trim().is_empty());
        self.patch(&new.id, &Patch { time: Some(new.time), zone: Some(new.zone), dur: Some(new.dur), until: Some(new.until), note, remind: new.remind.map(Some), ..Patch::default() })?;
        if let (true, Some(day), Kind::Task) = (new.top, new.day, new.kind) {
            self.make_top(day, &new.id)?;
        }
        match new.repeat {
            Some(rule) if new.day.is_some() => self.repeats(&new.id, Some(rule)),
            _ => Ok(new.id),
        }
    }

    /// Строку дописали: понятое — дата, время, повтор — становится полями дела. Всё это одно действие.
    pub fn write(&mut self, w: Written, colours: &mut Colours) -> Res<(Change, Wrote)> {
        let was = w.id.clone();
        let (id, wrote) = self.put_written(w, colours)?;
        Ok((Change { line: (id != was).then_some(id), ..self.commit()? }, wrote))
    }

    /// Возвращает номер строки: у повтора он другой.
    pub(crate) fn put_written(&mut self, w: Written, colours: &mut Colours) -> Res<(String, Wrote)> {
        let page = match &w.new {
            Some(n) => n.day,
            None => self.page_of(&w.id)?,
        };
        let book = self.book();
        let mut r = book.read(&w.text, &w.id, page, &w.how, colours.of(&book)?)?;
        if r.text.is_empty() {
            // Одни дата и время, а самого дела нет: строка остаётся, как написана.
            r = Read { text: tidy(&w.text), ..Read::default() };
        }
        let (rule, top, ink) = (r.repeat.clone(), r.top, r.ink.unwrap_or(w.how.pen));
        let zone = r.zone.map(str::to_string);
        let mut id = w.id.clone();
        match w.new {
            Some(n) => {
                let day = r.day.or(n.day);
                self.put_new(NewLine {
                    id: w.id.clone(),
                    // «Сразу после» — только на своей странице.
                    after: n.after.filter(|_| day == page),
                    day,
                    text: r.text,
                    kind: r.kind.unwrap_or(n.kind),
                    ink,
                    zone: if r.time.is_some() { zone } else { n.zone },
                    time: r.time.or(n.time),
                    dur: r.dur.or(n.dur),
                    until: r.until.or(n.until),
                    top: n.top,
                    repeat: None,
                    note: n.note,
                    remind: n.remind,
                    tags: n.tags.into_iter().chain(r.tags).collect(),
                })?;
            }
            None => {
                // День повтора остаётся на месте: новое правило само скажет, какой день первый.
                let to = r.day.filter(|d| Some(*d) != page && (rule.is_none() || split_day(&id).is_none()));
                if let Some(to) = to {
                    if w.next {
                        id = self.take_next(&id, to)?;
                    } else {
                        let order = self.order_at(Some(to), None, &id)?;
                        self.take_to(&id, Some(to), order, w.how.was.is_some() && rule.is_none())?;
                    }
                }
                // Дописанная метка — ещё одна к тем, что уже есть.
                let tags = if r.tags.is_empty() { None } else { Some(self.item(&id)?.tags.into_iter().chain(r.tags).collect()) };
                let p = Patch { text: Some(r.text), ink: Some(ink), kind: r.kind, zone: r.time.map(|_| zone), time: r.time.map(Some), dur: r.dur.map(Some), until: r.until.map(Some), tags, ..Patch::default() };
                if w.next { self.patch_next(&id, &p)? } else { self.patch(&id, &p)? }
            }
        }
        if let Some(rule) = &rule {
            id = self.repeats(&id, Some(rule.clone()))?;
        }
        let mut wrote = Wrote::default();
        // Пустая строка не записывается.
        if let Some(place) = self.book().place(&id)? {
            let (day, time) = self.book().here(&place);
            if let (true, Some(d)) = (top, day) {
                wrote.full = self.slot_of(d, &id)?.is_none() && !self.make_top(d, &id)?;
            }
            if rule.is_some() || day != page {
                let when = words::when(day, self.clock.today());
                let label = rule.as_ref().map(Rule::label);
                let since = day.filter(|_| label.is_some() && day != page).map(|d| format!("с {}", words::day_month(d, self.clock.today())));
                let time = time.map(words::clock);
                let ink = (ink != w.how.pen).then(|| if ink == Ink::Work { "рабочее" } else { "личное" }.to_string());
                let said: Vec<String> = [Some(label.unwrap_or(when)), time, since, ink].into_iter().flatten().collect();
                wrote.went = Some(Went { day, said: said.join(", ") });
            }
        }
        Ok((id, wrote))
    }

    /// Меняет поля строки. `next` — у этого дня повтора и у всех следующих.
    pub fn change(&mut self, id: &str, p: &Patch, next: bool) -> Res<Change> {
        if next { self.patch_next(id, p)? } else { self.patch(id, p)? }
        self.commit()
    }

    pub(crate) fn patch(&mut self, id: &str, p: &Patch) -> Res<()> {
        let p = &self.known(p)?;
        let (mut item, mut place) = (self.item(id)?, self.place(id)?);
        let page = self.book().here(&place).0;
        apply(&mut item, &mut place, p)?;
        if let Some(note) = &p.note {
            self.keep_note(id, note)?;
        }
        if let Some(before) = &p.remind {
            self.keep_remind(id, before)?;
        }
        // Дело с поясом могло перейти на соседнюю страницу — главным оно остаётся там.
        let now = self.book().here(&place).0;
        self.keep_item(id, &item)?;
        self.keep_place(id, &place)?;
        if let (Some(a), Some(b)) = (page, now) {
            if a != b && self.drop_top(a, id)? {
                self.make_top(b, id)?;
            }
        }
        self.only_tasks(id, item.kind, now)
    }

    /// Правка с метками в том написании, в каком они уже есть.
    fn known(&self, p: &Patch) -> Res<Patch> {
        let tags = p.tags.as_ref().map(|names| self.tags(names)).transpose()?;
        Ok(Patch { tags, ..p.clone() })
    }

    /// Отмечают и выбирают главным только дело.
    fn only_tasks(&mut self, id: &str, kind: Kind, page: Option<Date>) -> Res<()> {
        if kind != Kind::Task {
            self.unset(MARK, id)?;
            if let Some(day) = page {
                self.drop_top(day, id)?;
            }
        }
        Ok(())
    }

    /// Меняет этот день повтора и все следующие.
    fn patch_next(&mut self, id: &str, p: &Patch) -> Res<()> {
        let Some((series, day)) = split_day(id) else { return self.patch(id, p) };
        let p = &self.known(p)?;
        let (mut item, mut place) = (self.item(id)?, self.place(id)?);
        let page = self.book().here(&place).0;
        apply(&mut item, &mut place, p)?;
        if p.text.is_some() || p.kind.is_some() || p.ink.is_some() || p.tags.is_some() {
            for key in self.since(ITEM, series, day)? {
                if let Some(mut item) = self.get::<Item>(ITEM, &key)? {
                    apply(&mut item, &mut Place::default(), p)?;
                    self.set(ITEM, &key, &item)?;
                }
            }
            self.follow(ITEM, id, &["text", "kind", "ink", "tags"], &[p.text.is_some(), p.kind.is_some(), p.ink.is_some(), p.tags.is_some()])?;
        }
        if p.kind.is_some() || p.time.is_some() || p.zone.is_some() || p.dur.is_some() || p.until.is_some() {
            // Конец события у каждого дня свой, а длится оно одинаково.
            let long = place.day.zip(p.until.flatten()).map(|(a, b)| days_between(a, b));
            for key in self.since(REPEAT, series, day)? {
                let (Some(r), Some((_, from))) = (self.get::<Repeat>(REPEAT, &key)?, split_since(&key)) else { continue };
                let mut place = r.place(from);
                let p = Patch { text: None, until: p.until.map(|_| long.map(|n| add_days(from, n))), ..p.clone() };
                apply(&mut item.clone(), &mut place, &p)?;
                self.set(REPEAT, &key, &Repeat { rest: r.rest, ..Repeat::of(r.rule, &place) })?;
            }
            let hours = p.time.is_some() || p.zone.is_some();
            self.follow(PLACE, id, &["time", "zone", "dur", "until"], &[hours, hours, p.dur.is_some(), p.until.is_some() || p.kind.is_some()])?;
        }
        if let Some(words) = &p.note {
            for key in self.since(NOTE, series, day)? {
                // Общая запись без заметки не нужна, а у поздних пустая значит «с этого дня заметки нет».
                if words.trim().is_empty() && split_since(&key).is_none() {
                    self.unset(NOTE, &key)?;
                } else {
                    self.set(NOTE, &key, &Note { text: words.trim_end().chars().take(MAX_NOTE).collect(), rest: Rest::new() })?;
                }
            }
            self.unset(NOTE, id)?;
        }
        if let Some(before) = &p.remind {
            for key in self.since(REMIND, series, day)? {
                self.put(REMIND, &key, before.as_ref().map(|b| serde_json::json!({ "before": leads(b) })))?;
            }
            self.unset(REMIND, id)?;
        }
        self.only_tasks(id, item.kind, page)
    }

    /// Записи серии, которые действуют с этого дня. Своей у него ещё нет — появляется такая же, как действовала; до первого
    /// дня серии действует общая.
    fn since(&mut self, kind: &str, series: &str, day: Date) -> Res<Vec<String>> {
        let here = since_id(series, day);
        let mut keys: Vec<String> = self.book().range(kind, &here, &format!("{series}0"))?.into_iter().map(|(id, _)| id).collect();
        if keys.first() != Some(&here) {
            if kind != REPEAT && day <= self.series(series)?.start() {
                keys.insert(0, series.into());
            } else {
                if let Some(v) = self.book().version(kind, series, day)? {
                    self.put(kind, &here, Some(v))?;
                }
                keys.insert(0, here);
            }
        }
        Ok(keys)
    }

    /// Своих значений у этого дня больше нет: эти поля поменяли сразу у всей серии.
    fn follow(&mut self, kind: &str, id: &str, keys: &[&str], changed: &[bool]) -> Res<()> {
        if let Some(Value::Object(mut own)) = self.get::<Value>(kind, id)? {
            for (key, _) in keys.iter().zip(changed).filter(|(_, on)| **on) {
                own.remove(*key);
            }
            self.put(kind, id, (!own.is_empty()).then_some(Value::Object(own)))?;
        }
        Ok(())
    }

    /// Задаёт повтор: у обычного дела он появляется, у повтора меняется с этого дня. `None` — больше не повторять, дело этого
    /// дня остаётся.
    pub fn repeat(&mut self, id: &str, rule: Option<Rule>) -> Res<Change> {
        let line = self.repeats(id, rule)?;
        Ok(Change { line: Some(line), ..self.commit()? })
    }

    /// Возвращает номер строки: у повтора он свой на каждый день.
    fn repeats(&mut self, id: &str, rule: Option<Rule>) -> Res<String> {
        let rule = match rule {
            Some(r) => r.clean().ok_or_else(|| "Такого повтора не бывает".to_string())?,
            None => Rule::Once,
        };
        let marked = self.get::<Mark>(MARK, id)?.is_some();
        let Some((series, day)) = split_day(id) else {
            if rule == Rule::Once {
                return Ok(id.into());
            }
            let place = self.place(id)?;
            let day = place.day.ok_or_else(|| "Повторяется только дело с датой".to_string())?;
            let first = rule.first(day).ok_or_else(|| "Такого повтора не бывает".to_string())?;
            let page = self.book().here(&place).0;
            let was_top = match page {
                Some(d) => self.drop_top(d, id)?,
                None => false,
            };
            self.set(REPEAT, &since_id(id, first), &Repeat::of(rule, &place))?;
            self.unset(PLACE, id)?;
            // Сделанное остаётся на своей странице, даже если повтор начинается позже.
            let line = day_id(id, if marked { day } else { first });
            self.carry(id, &line, &[MARK])?;
            // Подпункты остались под номером серии — они теперь её, а отметки на них и фото — этого дня.
            self.carry_under(id, &line, &[TICK, PHOTO])?;
            for (key, v) in self.book().range(TRACE, &format!("{id}/"), &format!("{id}0"))? {
                let Ok(trace) = serde_json::from_value::<Trace>(v) else { continue };
                self.unset(TRACE, &key)?;
                self.set(TRACE, &trace_id(&line, trace.day), &Trace { line: line.clone(), ..trace })?;
            }
            if let (true, Some(d)) = (was_top, self.page_of(&line)?) {
                self.make_top(d, &line)?;
            }
            return Ok(line);
        };
        let s = self.series(series)?;
        let was = s.at(day).1.clone();
        for (from, _) in s.rules.iter().filter(|(from, _)| *from >= day) {
            self.unset(REPEAT, &since_id(series, *from))?;
        }
        self.set(REPEAT, &since_id(series, day), &Repeat { rule: rule.clone(), ..was })?;
        if marked || rule.hits(day, day) {
            return Ok(id.into());
        }
        // Был вторник, стала среда: строка переходит на первый день нового повтора.
        let first = rule.first(day).ok_or_else(|| "Такого повтора не бывает".to_string())?;
        self.shift(id, &day_id(series, first))
    }

    /// Строка дня повтора стала строкой другого дня: её текст, заметка, отметка и звёздочка — вместе с ней.
    fn shift(&mut self, id: &str, to: &str) -> Res<String> {
        let mut tops = Vec::new();
        for (key, v) in self.book().range(TOP, "", "~")? {
            if serde_json::from_value::<Top>(v).is_ok_and(|t| t.line == id) {
                tops.push(key);
            }
        }
        self.carry(id, to, &[ITEM, NOTE, REMIND, MARK])?;
        self.carry_under(id, to, &[SUB, TICK, PHOTO])?;
        self.unset(PLACE, id)?;
        for key in &tops {
            self.unset(TOP, key)?;
        }
        if let (false, Some(d)) = (tops.is_empty(), self.page_of(to)?) {
            self.make_top(d, to)?;
        }
        Ok(to.into())
    }

    fn carry(&mut self, from: &str, to: &str, kinds: &[&str]) -> Res<()> {
        for kind in kinds {
            if let Some(v) = self.get::<Value>(kind, from)? {
                self.unset(kind, from)?;
                self.put(kind, to, Some(v))?;
            }
        }
        Ok(())
    }

    /// То же с записями подпунктов и фото: `from/…` → `to/…`.
    fn carry_under(&mut self, from: &str, to: &str, kinds: &[&str]) -> Res<()> {
        for kind in kinds {
            for (key, v) in self.book().under(kind, from)? {
                let Some((of, n)) = split_sub(&key) else { continue };
                if of == from {
                    self.unset(kind, &key)?;
                    self.put(kind, &sub_id(to, n), Some(v))?;
                }
            }
        }
        Ok(())
    }

    /// Серия стала начинаться раньше — с `first`: текст, заметка, напоминания и подпункты, какими они были с `day`, действуют
    /// теперь с него.
    fn sooner(&mut self, series: &str, first: Date, day: Date) -> Res<()> {
        let between = |of: &str| split_since(of).is_some_and(|(_, d)| first < d && d <= day);
        for kind in [ITEM, NOTE, REMIND] {
            let now = self.book().version(kind, series, day)?;
            for (key, _) in self.book().under(kind, series)?.into_iter().filter(|(key, _)| between(key)) {
                self.unset(kind, &key)?;
            }
            if now != self.book().version(kind, series, first)? {
                self.put(kind, &since_id(series, first), now)?;
            }
        }
        let now = self.book().subs_since(series, Some(day))?;
        for (key, _) in self.book().under(SUB, series)?.into_iter().filter(|(key, _)| split_sub(key).is_some_and(|(of, _)| between(of))) {
            self.unset(SUB, &key)?;
        }
        let was = self.book().subs_since(series, Some(first))?;
        for n in now.keys().chain(was.keys()).filter(|n| now.get(*n) != was.get(*n)) {
            let sub = now.get(n).cloned().unwrap_or(Sub { off: true, ..Sub::default() });
            self.set(SUB, &sub_id(&since_id(series, first), n), &sub)?;
        }
        Ok(())
    }

    /// Меняет подпункт `n`. `next` — у этого дня повтора и у всех следующих; отметка — всегда у одного дня.
    pub fn sub(&mut self, id: &str, n: &str, edit: &SubEdit, next: bool) -> Res<Change> {
        self.put_sub(id, n, edit, next)?;
        self.commit()
    }

    pub(crate) fn put_sub(&mut self, id: &str, n: &str, edit: &SubEdit, next: bool) -> Res<()> {
        self.place(id)?;
        if n.is_empty() || n.len() > 16 || !n.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("неверный номер подпункта".into());
        }
        let words = match edit {
            SubEdit::Text(words) => tidy(words).chars().take(MAX_SUB).collect(),
            _ => String::new(),
        };
        match edit {
            SubEdit::Done(true) => self.set(TICK, &sub_id(id, n), &Tick { day: self.clock.today(), at: self.clock.stamp(), rest: Rest::new() }),
            SubEdit::Done(false) => self.unset(TICK, &sub_id(id, n)),
            SubEdit::Text(_) if !words.is_empty() => self.write_sub(id, n, words, next),
            // Стёрли весь текст — подпункта больше нет.
            _ => self.drop_sub(id, n, next),
        }
    }

    fn write_sub(&mut self, id: &str, n: &str, words: String, next: bool) -> Res<()> {
        let all = self.book().subs(id)?;
        let Some(now) = all.get(n) else {
            if all.len() >= MAX_SUBS {
                return Err(format!("Подпунктов у одного дела — не больше {MAX_SUBS}"));
            }
            let order = order::between(all.values().filter_map(|s| s.order.as_deref()).max(), None);
            let key = match split_day(id).filter(|_| next) {
                Some((series, day)) => self.sub_from(series, day, n)?,
                None => sub_id(id, n),
            };
            return self.set(SUB, &key, &Sub { text: Some(words), order: Some(order), ..Sub::default() });
        };
        let mine = sub_id(id, n);
        let Some((base, (series, day))) = self.sub_of_series(id, n)? else {
            return self.set(SUB, &mine, &Sub { text: Some(words), ..now.clone() });
        };
        if next {
            for key in self.subs_from(series, day, n)? {
                let sub = self.get::<Sub>(SUB, &key)?.unwrap_or_else(|| base.clone());
                self.set(SUB, &key, &Sub { text: Some(words.clone()), ..sub })?;
            }
        }
        // Своё у этого дня — только если отличается от серии.
        let own = Sub { text: Some(words).filter(|w| !next && base.text.as_ref() != Some(w)), ..self.get::<Sub>(SUB, &mine)?.unwrap_or_default() };
        if own == Sub::default() { self.unset(SUB, &mine) } else { self.set(SUB, &mine, &own) }
    }

    fn drop_sub(&mut self, id: &str, n: &str, next: bool) -> Res<()> {
        let mine = sub_id(id, n);
        self.unset(TICK, &mine)?;
        let Some((_, (series, day))) = self.sub_of_series(id, n)? else { return self.unset(SUB, &mine) };
        let off = Sub { off: true, ..Sub::default() };
        if !next {
            return self.set(SUB, &mine, &off);
        }
        self.unset(SUB, &mine)?;
        for key in self.subs_from(series, day, n)? {
            self.unset(SUB, &key)?;
        }
        // Подпункт был и раньше — с этого дня его нет.
        if self.book().sub_since(series, day, n)?.is_some() {
            self.set(SUB, &self.sub_from(series, day, n)?, &off)?;
        }
        Ok(())
    }

    /// Подпункт строки, который есть у всей серии, и сама серия с днём; `None` — он только у этой строки.
    fn sub_of_series<'b>(&self, id: &'b str, n: &str) -> Res<Option<(Sub, (&'b str, Date))>> {
        let Some((series, day)) = split_day(id) else { return Ok(None) };
        Ok(self.book().sub_since(series, day, n)?.map(|sub| (sub, (series, day))))
    }

    /// Номер записи подпункта, которая действует с этого дня; с первого дня серии — общая.
    fn sub_from(&self, series: &str, day: Date, n: &str) -> Res<String> {
        Ok(if day <= self.series(series)?.start() { sub_id(series, n) } else { sub_id(&since_id(series, day), n) })
    }

    /// Она и все более поздние записи этого подпункта.
    fn subs_from(&self, series: &str, day: Date, n: &str) -> Res<Vec<String>> {
        let here = self.sub_from(series, day, n)?;
        let later = |key: &str| split_sub(key).is_some_and(|(of, x)| x == n && split_since(of).is_some_and(|(_, d)| d >= day));
        let mut out: Vec<String> = self.book().under(SUB, series)?.into_iter().map(|(key, _)| key).filter(|key| *key != here && later(key)).collect();
        out.insert(0, here);
        Ok(out)
    }

    /// Отмечает дело (`None` — снимает отметку).
    pub fn mark(&mut self, id: &str, state: Option<State>) -> Res<Change> {
        self.put_mark(id, state)?;
        self.commit()
    }

    pub(crate) fn put_mark(&mut self, id: &str, state: Option<State>) -> Res<()> {
        self.place(id)?;
        if self.item(id)?.kind != Kind::Task {
            return Err("Отмечают только дела".into());
        }
        match state {
            Some(state) => {
                let mark = Mark { state, day: self.clock.today(), at: self.clock.stamp(), rest: Rest::new() };
                self.set(MARK, id, &mark)
            }
            None => self.unset(MARK, id),
        }
    }

    /// Делает дело главным или обычным.
    pub fn star(&mut self, id: &str, on: bool) -> Res<Change> {
        let day = self.page_of(id)?.ok_or_else(|| "Главное выбирают на день, а у этого дела даты нет".to_string())?;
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
        self.put_sent(ids, day, spot)?;
        self.commit()
    }

    pub(crate) fn put_sent(&mut self, ids: &[String], day: Option<Date>, spot: &Spot) -> Res<()> {
        let mut last: Option<String> = None;
        for id in ids {
            let place = self.place(id)?;
            let order = match spot {
                Spot::Before(b) => self.order_at(day, Some(b), id)?,
                Spot::Keep if self.book().here(&place).0 == day => place.order,
                // Несколько дел разом ложатся друг за другом.
                _ => match &last {
                    Some(l) => order::between(Some(l), None),
                    None => self.order_at(day, None, id)?,
                },
            };
            self.take_to(id, day, order.clone(), true)?;
            last = Some(order);
        }
        Ok(())
    }

    /// Переносит одну строку; `trace` — оставить ли след на старой странице.
    fn take_to(&mut self, id: &str, day: Option<Date>, order: String, trace: bool) -> Res<()> {
        let mut place = self.place(id)?;
        let (from, time) = self.book().here(&place);
        if from != day {
            if let Some(from) = from.filter(|_| trace) {
                self.leave(id, from, day, time, &place.order)?;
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
        place.order = order;
        self.keep_place(id, &place)
    }

    /// След «→ 26 декабря» на прошлой или сегодняшней странице: дело с неё ушло недоделанным.
    fn leave(&mut self, id: &str, from: Date, to: Option<Date>, time: Option<Hm>, order: &str) -> Res<()> {
        if from <= self.clock.today() && self.item(id)?.kind == Kind::Task && self.get::<Mark>(MARK, id)?.is_none() {
            let trace = Trace { line: id.into(), day: from, to, time, order: order.into(), rest: Rest::new() };
            self.set(TRACE, &trace_id(id, from), &trace)?;
        }
        Ok(())
    }

    /// Переносит этот день повтора со всеми следующими: каждый вторник → каждую среду, каждый день → с другого дня.
    pub fn send_next(&mut self, id: &str, to: Date) -> Res<Change> {
        let line = self.take_next(id, to)?;
        Ok(Change { line: (line != id).then_some(line), ..self.commit()? })
    }

    /// Возвращает номер строки на новом дне.
    fn take_next(&mut self, id: &str, to: Date) -> Res<String> {
        let place = self.place(id)?;
        let Some((series, day)) = split_day(id) else {
            let order = self.order_at(Some(to), None, id)?;
            self.take_to(id, Some(to), order, true)?;
            return Ok(id.into());
        };
        let (page, time) = self.book().here(&place);
        let s = self.series(series)?;
        let was = s.at(day).1.clone();
        let shifted = add_days(day, page.map_or(0, |p| days_between(p, to)));
        let rule = was.rule.moved(day, shifted);
        let first = if rule == Rule::Once { None } else { rule.first(shifted) };
        let Some(first) = first.filter(|f| *f != day) else {
            let order = self.order_at(Some(to), None, id)?;
            self.take_to(id, Some(to), order, true)?;
            return Ok(id.into());
        };
        for (from, _) in s.rules.iter().filter(|(from, _)| *from >= day.min(first)) {
            self.unset(REPEAT, &since_id(series, *from))?;
        }
        if first > day {
            // До нового первого дня серия не стоит.
            self.set(REPEAT, &since_id(series, day), &Repeat { rule: Rule::Never, ..was.clone() })?;
        }
        self.set(REPEAT, &since_id(series, first), &Repeat { rule, ..was })?;
        if first < day {
            self.sooner(series, first, day)?;
        }
        let line = day_id(series, first);
        let trace = page.filter(|_| self.get::<Mark>(MARK, id).is_ok_and(|m| m.is_none()));
        self.shift(id, &line)?;
        if let Some(from) = trace {
            let to = self.page_of(&line)?;
            self.leave(&line, from, to, time, &place.order)?;
        }
        Ok(line)
    }

    /// Удаляет строку: она исчезает со страниц, 30 дней её можно вернуть. `next` — этот день повтора и все следующие.
    pub fn remove(&mut self, id: &str, next: bool) -> Res<Change> {
        self.place(id)?;
        let key = match split_day(id).filter(|_| next) {
            Some((series, day)) => since_id(series, day),
            None => id.into(),
        };
        self.set(GONE, &key, &Gone { at: self.clock.stamp(), rest: Rest::new() })?;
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

    /// С какого часа и по какой идёт шкала «По часам»: 8–22, если не выбирали. Ранние и поздние дела её раздвигают.
    pub fn set_hours(&mut self, from: u8, to: u8) -> Res<Change> {
        if to > 24 || from + 4 > to {
            return Err("На шкале должно быть хотя бы четыре часа".into());
        }
        self.set(SETTING, DAY_HOURS, &[from, to])?;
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

/// Меняет поля строки: что бывает только у события, а что — только с датой.
fn apply(item: &mut Item, place: &mut Place, p: &Patch) -> Res<()> {
    if let Some(words) = p.text.as_deref().map(tidy).filter(|w| !w.is_empty()) {
        item.text = words;
    }
    item.ink = p.ink.unwrap_or(item.ink);
    item.kind = p.kind.unwrap_or(item.kind);
    if let Some(tags) = &p.tags {
        item.tags = tags.clone();
    }
    if item.kind != Kind::Event {
        place.until = None;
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
    Ok(())
}

/// За сколько минут напомнить — по порядку и без лишнего.
pub(crate) fn leads(before: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = before.iter().copied().filter(|m| *m <= MAX_BEFORE).collect();
    out.sort_unstable();
    out.dedup();
    out.truncate(MAX_REMIND);
    out
}

/// Изменение записи — событием журнала.
fn event(kind: &str, id: &str, after: Option<Value>) -> EventBody {
    match after {
        Some(data) => EventBody::Put { kind: kind.into(), id: id.into(), data },
        None => EventBody::Del { kind: kind.into(), id: id.into() },
    }
}

/// Текст строки: без переводов строки и лишних пробелов по краям.
pub(crate) fn tidy(s: &str) -> String {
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
