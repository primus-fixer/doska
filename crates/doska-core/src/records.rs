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
//! | [`TRACE`] | строка + `/` + страница | дело ушло с этой страницы: остаётся «→ 26 декабря» |
//! | [`GONE`] | строка | удалено |
//! | [`TOP`] | страница + `/` + 1–3 | какое дело здесь главное |
//! | [`SETTING`] | название | общая настройка |
//!
//! Поля, которых эта версия не знает, сохраняются при правке ([`Rest`]): телефон и компьютер обновляются не в один день.

use crate::clock::Hm;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const ITEM: &str = "item";
pub const PLACE: &str = "place";
pub const MARK: &str = "mark";
pub const NOTE: &str = "note";
pub const TRACE: &str = "trace";
pub const GONE: &str = "gone";
pub const TOP: &str = "top";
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
    }

    #[test]
    fn fields_of_a_newer_version_survive_an_edit() {
        let newer = json!({"kind": "event", "text": "Поезд", "ink": "own", "seat": {"car": 7}});
        let mut item: Item = serde_json::from_value(newer).unwrap();
        item.text = "Поезд 7:10".into();
        assert_eq!(serde_json::to_value(&item).unwrap()["seat"], json!({"car": 7}));
    }
}
