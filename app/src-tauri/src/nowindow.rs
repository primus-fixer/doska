//! «Доска» без окна на Android: отвечает процессу «:day», который разбудил будильник, кнопка уведомления, виджет или строка
//! быстрого ввода. Показывает всё Kotlin (`plugins/day-bg`), здесь — база и ядро.
//!
//! Окно в это время может быть открыто: база у них общая, а новые записи окно перечитывает, когда ему скажут
//! (`tauri_plugin_doska_day::CHANGED`).
#![cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]

use crate::{err, load_identity, load_key, Res};
use doska_core::book::{Book, Colours};
use doska_core::clock::Clock;
use doska_core::glance::{glance, Glance};
use doska_core::quick::{self, Quick};
use doska_core::remind::{self, Act, Notice, Prefs, Tick, Why};
use doska_core::Store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Оформление, которое собрал экран (`app/src/looks/outside.ts`), — виджетам и строке ввода.
pub const STYLE: &str = "widget.style";
/// Порядок, который сейчас в виджетах: строки «Дня», за ними — привычки.
const ORDER: &str = "widget.order";

/// Что нужно каждому вопросу: пояс телефона и какие виджеты стоят.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Around {
    zone: Option<String>,
    widgets: Vec<String>,
}

/// Всё, что показать после вопроса.
#[derive(Serialize)]
struct Show {
    tick: Tick,
    glance: Glance,
    style: Option<serde_json::Value>,
    /// Короткий ответ на кнопку.
    said: Option<Notice>,
    /// «Записано: завтра, 15:00».
    wrote: Option<String>,
}

#[derive(Deserialize)]
struct Shared {
    subject: String,
    text: String,
}

/// База открыта, пока жив процесс: пока человек пишет в строке ввода, вопросы идут на каждую букву.
struct Base {
    dir: PathBuf,
    st: Store,
    colours: Colours,
}

static BASE: Mutex<Option<Base>> = Mutex::new(None);

/// Открывает готовую базу: новую без окна не заводим — у неё был бы другой ключ.
fn open(dir: &Path) -> Res<Base> {
    let db = dir.join("doska.db");
    if !db.exists() {
        return Err("«Доску» ещё не открывали".into());
    }
    let me = load_identity(dir)?;
    let key = load_key(dir, &db)?;
    Ok(Base { dir: dir.to_path_buf(), st: doska_core::open(&db, &key, &me.id)?, colours: Colours::default() })
}

/// Текст дел скрыт: стоит PIN-код, а показывать его в уведомлениях и виджетах не разрешали.
pub fn hidden(st: &Store) -> bool {
    st.meta(kit_core::pin::META_HASH).ok().flatten().is_some_and(|h| !h.is_empty()) && !Prefs::of(st).open
}

pub fn answer(dir: &Path, what: &str, args: &str) -> Res<String> {
    if what == "share" {
        let s: Shared = serde_json::from_str(args).map_err(err)?;
        return serde_json::to_string(&quick::shared(&s.subject, &s.text)).map_err(err);
    }
    let mut held = BASE.lock().unwrap_or_else(|e| e.into_inner());
    // Не вышло — в следующий раз база откроется заново.
    let mut base = match held.take() {
        Some(b) if b.dir == dir => b,
        _ => open(dir)?,
    };
    let out = respond(&mut base, what, args)?;
    *held = Some(base);
    Ok(out)
}

/// Снимки, присланные вместе со строкой, — уже уменьшенные: этим занят Kotlin.
fn photos(args: &str) -> Res<Vec<doska_core::photos::NewPhoto>> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct With {
        photos: Vec<crate::photos::Sent>,
    }
    let with: With = serde_json::from_str(args).map_err(err)?;
    with.photos.iter().map(crate::photos::Sent::open).collect()
}

fn respond(base: &mut Base, what: &str, args: &str) -> Res<String> {
    let Base { st, colours, .. } = base;
    let around: Around = serde_json::from_str(args).map_err(err)?;
    let clock = Clock::here(around.zone.as_deref(), Book::day_start(st));
    let quick = |st: &Store| -> Res<Quick> {
        let q: Quick = serde_json::from_str(args).map_err(err)?;
        // Подсказка цвета говорит, что рабочим раньше были эти слова: с PIN-кодом — ни слова о прежних делах.
        Ok(Quick { guess: q.guess && !hidden(st), ..q })
    };
    let show = match what {
        "tick" => {
            #[derive(Deserialize)]
            struct Ask {
                why: Why,
            }
            let ask: Ask = serde_json::from_str(args).map_err(err)?;
            shown(st, &clock, &around, ask.why, false)?
        }
        "act" => {
            let act: Act = serde_json::from_str(args).map_err(err)?;
            let said = remind::act(st, &clock, &act)?;
            // Знак в виджете нажали — строка остаётся, где была, пока виджет не обновится сам.
            Show { said, ..shown(st, &clock, &around, Why::Edit, matches!(act, Act::Toggle { .. } | Act::Habit { .. }))? }
        }
        "read" => return serde_json::to_string(&quick::read(st, &clock, colours, &quick(st)?)?).map_err(err),
        "add" => {
            let q = quick(st)?;
            let wrote = quick::add(st, &clock, colours, &q, &photos(args)?)?.said;
            Show { wrote: Some(wrote), ..shown(st, &clock, &around, Why::Edit, false)? }
        }
        _ => return Err(format!("неизвестный вопрос «{what}»")),
    };
    serde_json::to_string(&show).map_err(err)
}

/// Напоминания и виджеты. `still` — строки «Дня» и привычки остаются на своих местах.
fn shown(st: &mut Store, clock: &Clock, around: &Around, why: Why, still: bool) -> Res<Show> {
    let hidden = hidden(st);
    let tick = remind::tick(st, clock, why, hidden)?;
    let json = |key: &str| st.meta(key).ok().flatten().and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok());
    let order: Option<Vec<String>> = json(ORDER).filter(|_| still).and_then(|v| serde_json::from_value(v).ok());
    let (glance, now) = glance(&Book::new(st, clock), hidden, order.as_deref(), &around.widgets)?;
    let now = serde_json::to_string(&now).map_err(err)?;
    if around.widgets.iter().any(|w| w == "day" || w == "habits") && st.meta(ORDER).map_err(err)?.as_deref() != Some(now.as_str()) {
        st.set_meta(ORDER, &now).map_err(err)?;
    }
    let style = json(STYLE);
    Ok(Show { tick, glance, style, said: None, wrote: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use doska_core::edit::{Desk, NewLine};
    use serde_json::{json, Value};

    /// Папка с базой, как её оставляет окно.
    struct Phone(PathBuf);

    impl Phone {
        fn new() -> Phone {
            let dir = std::env::temp_dir().join(format!("doska-nowindow-{}", doska_core::new_id().unwrap()));
            std::fs::create_dir_all(&dir).unwrap();
            Phone(dir)
        }

        fn window(&self) -> Store {
            let db = self.0.join("doska.db");
            let me = load_identity(&self.0).unwrap();
            doska_core::open(&db, &load_key(&self.0, &db).unwrap(), &me.id).unwrap()
        }

        fn ask(&self, what: &str, args: Value) -> Res<Value> {
            answer(&self.0, what, &args.to_string()).map(|s| serde_json::from_str(&s).unwrap())
        }
    }

    impl Drop for Phone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Проверки по очереди: процесс без окна держит одну базу.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn answers_like_the_phone_asks() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let phone = Phone::new();
        let all = json!(["day", "next"]);
        // Окно ещё не открывали — и базу за него не создают.
        assert!(phone.ask("tick", json!({ "why": "clock" })).is_err());
        assert!(!phone.0.join("doska.db").exists());

        let mut st = phone.window();
        st.set_meta(STYLE, r#"{"mode":"system"}"#).unwrap();
        let wrote = phone.ask("add", json!({ "text": "купить ёлку", "pen": "own", "guess": true, "skip": [], "typing": false, "note": "", "zone": "Europe/Moscow", "widgets": all })).unwrap();
        assert_eq!((&wrote["wrote"], &wrote["style"]["mode"]), (&json!("Записано: сегодня"), &json!("system")));
        assert_eq!(wrote["glance"]["lines"][0]["text"], "купить ёлку");

        // То, что написало окно, видно сразу; отметка из виджета строку не двигает.
        let clock = Clock::here(Some("Europe/Moscow"), 0);
        let id = doska_core::new_id().unwrap();
        Desk::new(&mut st, &clock).add(NewLine { id: id.clone(), day: Some(clock.today()), text: "вынести мусор".into(), ..NewLine::default() }).unwrap();
        let first = wrote["glance"]["lines"][0]["id"].clone();
        let ids = |v: &Value| v["glance"]["lines"].as_array().unwrap().iter().map(|l| l["id"].clone()).collect::<Vec<_>>();
        let was = phone.ask("tick", json!({ "why": "edit", "zone": "Europe/Moscow", "widgets": all })).unwrap();
        assert_eq!(ids(&was), [first.clone(), json!(id)]);
        let now = phone.ask("act", json!({ "act": "toggle", "id": first, "zone": "Europe/Moscow", "widgets": all })).unwrap();
        assert_eq!((ids(&now), &now["glance"]["lines"][0]["state"], &now["said"]), (ids(&was), &json!("done"), &Value::Null));
        // Обновился сам — сделанное ушло вниз.
        let later = phone.ask("tick", json!({ "why": "time", "zone": "Europe/Moscow", "widgets": all })).unwrap();
        assert_eq!(ids(&later), [json!(id), first]);

        // Кнопка, у которой нет дела, — ответ с «Вернуть».
        let all_moved = phone.ask("act", json!({ "act": "tomorrow_all", "id": "evening", "zone": "Europe/Moscow", "widgets": [] })).unwrap();
        assert_eq!((&all_moved["said"]["title"], &all_moved["said"]["buttons"][0]["act"]), (&json!("На завтра перенесено 1 дело"), &json!("undo")));
        phone.ask("act", json!({ "act": "undo", "id": "said", "zone": "Europe/Moscow", "widgets": [] })).unwrap();
        assert!(phone.ask("act", json!({ "act": "нет такой", "id": "" })).is_err());
        assert!(phone.ask("что", json!({})).is_err());
        // Ошибка базу не испортила.
        assert!(phone.ask("tick", json!({ "why": "edit" })).is_ok());

        // «Поделиться» снимком: без слов — заметка с фото.
        let photo = json!({ "id": "a1", "data": "/9j/4AA=", "small": "/9j/4AE=", "w": 40, "h": 30 });
        let wrote = phone.ask("add", json!({ "text": "", "pen": "own", "guess": true, "photos": [photo], "zone": "Europe/Moscow", "widgets": all })).unwrap();
        assert_eq!(wrote["wrote"], "Записано: сегодня");
        let page = doska_core::book::Book::new(&phone.window(), &clock).page(Some(clock.today())).unwrap();
        assert_eq!(page.lines().filter(|l| l.photos.len() == 1).map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Фото"]);
        assert!(phone.ask("add", json!({ "text": "", "pen": "own", "photos": [{ "id": "a2", "data": "?", "small": "", "w": 1, "h": 1 }], "widgets": [] })).is_err());

        let shared = phone.ask("share", json!({ "subject": "", "text": "https://example.com/1" })).unwrap();
        assert_eq!(shared, json!({ "text": "Посмотреть example.com", "note": "https://example.com/1" }));
    }

    #[test]
    fn a_pin_hides_the_words() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let phone = Phone::new();
        let st = phone.window();
        for text in ["смету отправить", "смету проверить"] {
            phone.ask("add", json!({ "text": text, "pen": "work", "widgets": [] })).unwrap();
        }
        let read = |guess: bool| phone.ask("read", json!({ "text": "смету подписать", "pen": "own", "guess": guess, "typing": false })).unwrap()["ink"].clone();
        assert_eq!(read(true), "work");
        let tick = || phone.ask("tick", json!({ "why": "edit", "widgets": ["day", "week"] })).unwrap().to_string();
        assert!(tick().contains("смету"));
        // Поставили PIN-код — текста нет нигде, и цвет по прежним делам не подсказывается.
        st.set_meta(kit_core::pin::META_HASH, "хеш").unwrap();
        assert!(!tick().contains("смету") && tick().contains("Осталось 2 дела"));
        assert_eq!(read(true), Value::Null);
        // Разрешили показывать; убрали PIN-код.
        Prefs { open: true, ..Prefs::default() }.keep(&st).unwrap();
        assert!(tick().contains("смету"));
        Prefs::default().keep(&st).unwrap();
        st.set_meta(kit_core::pin::META_HASH, "").unwrap();
        assert!(tick().contains("смету"));
    }
}
