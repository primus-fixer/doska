//! Коннектор Claude: что он видит, как записывает и что из этого можно вернуть.

mod common;
use common::*;
use doska_core::book::{Book, Colours};
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine, SubEdit};
use doska_core::find::Index;
use doska_core::habits::{Amount, NewHabit};
use doska_core::mcp::{self, Reply};
use doska_core::photos::NewPhoto;
use doska_core::records::{Goal, Ink, Kind, Often, State, Term};
use doska_core::repeat::Rule;
use doska_core::stats::Words;
use doska_core::{journal, Store};
use serde_json::{json, Value};

fn see(st: &Store, c: &Clock, tool: &str, args: Value) -> Reply {
    mcp::read(&Book::new(st, c), &mut Index::default(), tool, &args).unwrap()
}

fn try_do(st: &mut Store, c: &Clock, tool: &str, args: Value) -> Result<Reply, String> {
    mcp::write(&mut Desk::new(st, c), &mut Colours::default(), tool, &args)
}

fn go(st: &mut Store, c: &Clock, tool: &str, args: Value) -> Reply {
    try_do(st, c, tool, args).unwrap()
}

/// Слова с обычными пробелами: «25 декабря» пишется с неразрывным.
fn said(r: &Reply) -> String {
    r.said.replace('\u{a0}', " ")
}

#[test]
fn claude_reads_pages() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { dur: Some(90), ink: Ink::Work, tags: vec!["объект".into()], note: "Кабинет 210".into(), remind: Some(vec![60]), ..at(1, "2026-12-24", "15:00", "Сверка") });
    Desk::new(&mut st, &c).sub(&id(1), "a1", &SubEdit::Text("Взять акты".into()), false).unwrap();
    add(&mut st, &c, NewLine { top: true, ..line(2, "2026-12-24", "Отправить смету") });
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-25")), ..line(3, "2026-12-23", "Выставка") });
    add(&mut st, &c, line(4, "2026-12-22", "Заказать картриджи"));
    add(&mut st, &c, line(5, "2026-12-24", "Уехало"));
    send(&mut st, &c, 5, Some("2026-12-28"));
    add(&mut st, &c, NewLine { day: None, ..line(6, "2026-12-24", "Прочитать книгу") });
    add(&mut st, &c, NewLine { repeat: Some(Rule::Week { days: vec![5] }), ..at(7, "2026-12-25", "9:00", "Планёрка") });
    Desk::new(&mut st, &c).mark(&id(2), Some(State::Done)).unwrap();

    let r = see(&st, &c, "day_pages", json!({}));
    assert_eq!((said(&r).as_str(), r.change.is_none()), ("посмотрел 24 декабря", true));
    let v = &r.value;
    assert_eq!((&v["today"], &v["now"], &v["zone"]), (&json!("2026-12-24"), &json!("12:40"), &json!("Europe/Moscow")));
    let p = &v["pages"][0];
    assert_eq!((&p["day"], &p["weekday"], &p["day_off"]), (&json!("2026-12-24"), &json!("четверг"), &Value::Null));
    assert_eq!(
        p["lines"],
        json!([
            {"id": id(3), "kind": "event", "text": "Выставка", "from": "2026-12-23", "until": "2026-12-25", "whose": "own"},
            {"id": id(2), "kind": "task", "text": "Отправить смету", "status": "done", "whose": "own", "main": true},
            {"id": id(1), "kind": "task", "text": "Сверка", "status": "open", "time": "15:00", "minutes": 90, "whose": "work", "tags": ["объект"], "remind": [60],
             "subs": [{"id": "a1", "text": "Взять акты", "done": false}], "note": "Кабинет 210"},
        ])
    );
    assert_eq!(p["moved_away"], json!([{"text": "Уехало", "to": "2026-12-28"}]));
    assert_eq!(v["left"], json!([{"id": id(4), "kind": "task", "text": "Заказать картриджи", "status": "open", "whose": "own", "day": "2026-12-22"}]));

    let r = see(&st, &c, "day_pages", json!({"from": "2026-12-31", "to": "2027-01-01"}));
    assert_eq!(said(&r), "посмотрел 31 декабря – 1 января 2027");
    let p = r.value["pages"].as_array().unwrap();
    assert_eq!((p.len(), &p[1]["day_off"], r.value.get("left")), (2, &json!(true), None));
    assert_eq!((&p[1]["lines"][0]["id"], &p[1]["lines"][0]["repeat"]), (&json!(format!("{}@2027-01-01", id(7))), &json!("каждую пятницу")));

    let r = see(&st, &c, "someday", json!({}));
    assert_eq!((said(&r).as_str(), &r.value["lines"][0]["text"], r.value.get("day")), ("посмотрел «Когда-нибудь»", &json!("Прочитать книгу"), None));

    for (args, why) in [(json!({"from": "2026-12-25", "to": "2026-12-24"}), "от первого"), (json!({"from": "2026-12-01", "to": "2027-01-01"}), "не больше 31"), (json!({"from": "завтра"}), "Непонятные"), (json!({"date": "2026-12-25"}), "date")] {
        let e = mcp::read(&Book::new(&st, &c), &mut Index::default(), "day_pages", &args).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}

#[test]
fn claude_searches() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { note: "Позвонить Щукину, секретный код 5512".into(), ..line(1, "2026-12-20", "Склад") });
    for n in 2..6 {
        add(&mut st, &c, line(n, "2026-12-28", "Отчёт за квартал"));
    }
    let r = see(&st, &c, "search", json!({"query": "щукин"}));
    assert_eq!(r.value, json!({"found": 1, "past": [{"id": id(1), "kind": "task", "text": "Склад", "status": "open", "whose": "own", "day": "2026-12-20", "found_in": {"note": "Позвонить Щукину, секретный код 5512"}}]}));
    assert_eq!(said(&r), "искал «щукин»");
    let r = see(&st, &c, "search", json!({"query": "jnxtn", "limit": 2}));
    assert_eq!((&r.value["found"], r.value["ahead"].as_array().unwrap().len(), &r.value["searched_as"]), (&json!(4), 2, &json!("отчет")));
    assert!(mcp::read(&Book::new(&st, &c), &mut Index::default(), "search", &json!({"query": " "})).is_err());
}

#[test]
fn claude_adds_lines() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    // Одной строкой — как на странице.
    let r = go(&mut st, &c, "add_line", json!({"text": "завтра в 15 созвон с Петровым #объект", "note": "Обсудить шкафы", "subs": ["Смета", " ", "Сроки"], "remind": [60, 0]}));
    assert_eq!(said(&r), "записал «созвон с Петровым» — 25 декабря, 15:00");
    let l = &r.value["line"];
    assert_eq!((&l["day"], &l["time"], &l["text"], &l["tags"], &l["note"], &l["remind"]), (&json!("2026-12-25"), &json!("15:00"), &json!("созвон с Петровым"), &json!(["объект"]), &json!("Обсудить шкафы"), &json!([0, 60])));
    assert_eq!(l["subs"].as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap()).collect::<Vec<_>>(), ["Смета", "Сроки"]);
    // Всё это — одно действие.
    Desk::new(&mut st, &c).undo(r.change.as_ref().unwrap()).unwrap();
    assert!(words(&page(&st, &c, "2026-12-25")).is_empty());

    // Полями: слова в тексте остаются словами.
    let r = go(&mut st, &c, "add_line", json!({"text": "сдать отчёт за 25.12 в 9", "day": "2026-12-28", "time": "17:00", "minutes": 30, "whose": "work", "main": true, "tags": ["#Бухгалтерия", "сдать всё"]}));
    let l = &r.value["line"];
    assert_eq!((&l["day"], &l["time"], &l["minutes"], &l["text"], &l["whose"], &l["main"]), (&json!("2026-12-28"), &json!("17:00"), &json!(30), &json!("сдать отчёт за 25.12 в 9"), &json!("work"), &json!(true)));
    assert_eq!(l["tags"], json!(["Бухгалтерия", "сдать_всё"]));
    // День задан, а время — нет: оно понимается из текста.
    let r = go(&mut st, &c, "add_line", json!({"text": "в 10 на 2 часа стенд", "day": "2026-12-28"}));
    assert_eq!((&r.value["line"]["time"], &r.value["line"]["minutes"], &r.value["line"]["text"]), (&json!("10:00"), &json!(120), &json!("стенд")));

    let r = go(&mut st, &c, "add_line", json!({"text": "Командировка в Тюмень", "day": "2026-12-28", "until": "2026-12-30", "whose": "work", "subs": ["Билеты"]}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["kind"]), ("записал «Командировка в Тюмень» — 28–30 декабря", &json!("event")));
    assert!(r.value["but"].as_str().unwrap().contains("подпункты бывают только у дел"));
    let r = go(&mut st, &c, "add_line", json!({"text": "каждый вторник в 9 планёрка"}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["day"]), ("записал «планёрка» — 29 декабря, 9:00, каждый вторник", &json!("2026-12-29")));
    // Повтор — словами, с названного дня.
    let r = go(&mut st, &c, "add_line", json!({"text": "каждый вторник сверка", "day": "2027-01-12", "time": "9:00"}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["text"]), ("записал «сверка» — 12 января 2027, 9:00, каждый вторник", &json!("сверка")));
    let r = go(&mut st, &c, "add_line", json!({"text": "каждый вторник обход", "day": "2027-01-13"}));
    assert_eq!(&r.value["line"]["day"], "2027-01-19", "первый вторник не раньше");
    let r = go(&mut st, &c, "add_line", json!({"text": "Купить лампы", "day": "someday", "main": true}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["day"]), ("записал «Купить лампы» — в «Когда-нибудь»", &json!("someday")));
    assert!(r.value["but"].as_str().unwrap().contains("даты нет"));
    for n in 0..3 {
        let r = go(&mut st, &c, "add_line", json!({"text": format!("Важное {n}"), "day": "2026-12-31", "main": true}));
        assert_eq!((&r.value["line"]["main"], r.value.get("but")), (&json!(true), None));
    }
    let r = go(&mut st, &c, "add_line", json!({"text": "Важное 4", "day": "2026-12-31", "main": true}));
    assert!(r.value["but"].as_str().unwrap().contains("уже три") && r.value["line"].get("main").is_none());
    let r = go(&mut st, &c, "add_line", json!({"text": "Выставка", "kind": "event", "main": true}));
    assert_eq!(r.value["but"], "главным бывает только дело");

    // Личное и рабочее — по словам, если не сказано.
    let r = go(&mut st, &c, "add_line", json!({"text": "Согласовать смету"}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["whose"]), ("записал «Согласовать смету» — 24 декабря", &json!("work")));

    for (args, why) in [
        (json!({"text": "  "}), "Нужен текст"),
        (json!({"text": "x", "day": "someday", "time": "15:00"}), "без даты"),
        (json!({"text": "x", "day": "2026-12-28", "until": "2026-12-20"}), "раньше первого"),
        (json!({"text": "x", "duration": 30}), "duration"),
        (json!({"text": "x", "day": "завтра"}), "не день"),
        (json!({}), "Нужен текст"),
    ] {
        let e = try_do(&mut st, &c, "add_line", args.clone()).unwrap_err();
        assert!(e.contains(why), "{args}: {e}");
    }
    assert!(try_do(&mut st, &c, "remove_line", json!({})).is_err());
}

#[test]
fn claude_moves_and_marks() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    add(&mut st, &c, line(1, "2026-12-22", "Заказать картриджи"));
    add(&mut st, &c, at(2, "2026-12-24", "15:00", "Сверка"));
    add(&mut st, &c, NewLine { repeat: Some(Rule::Day), ..line(3, "2026-12-24", "Обход") });
    let day = |s: &str| format!("{}@{s}", id(3));

    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(1), id(2)], "day": "2026-12-28"}));
    assert_eq!((said(&r).as_str(), r.value.get("line")), ("перенёс 2 строки на 28 декабря", None));
    assert_eq!(words(&page(&st, &c, "2026-12-28")), ["Обход", "Заказать картриджи", "Сверка"]);
    assert_eq!(page(&st, &c, "2026-12-24").lines().filter(|l| l.moved.is_some()).count(), 1, "след остался");
    Desk::new(&mut st, &c).undo(r.change.as_ref().unwrap()).unwrap();
    assert_eq!(words(&page(&st, &c, "2026-12-28")), ["Обход"]);

    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(2)], "day": "2026-12-25", "time": "9:30"}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["time"]), ("перенёс «Сверка» на 25 декабря, 9:30", &json!("09:30")));
    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(2)], "time": "none"}));
    assert_eq!((said(&r).as_str(), r.value["line"].get("time")), ("перенёс «Сверка» — теперь без времени", None));
    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(2)], "day": "2026-12-25"}));
    assert_eq!((said(&r).as_str(), r.change.is_none()), ("перенёс «Сверка» на 25 декабря — так уже и было", true));
    // У повтора переносится только этот день.
    let r = go(&mut st, &c, "move_lines", json!({"ids": [day("2026-12-26")], "day": "2026-12-27", "time": "12:00"}));
    assert_eq!(said(&r), "перенёс «Обход» на 27 декабря, 12:00");
    assert_eq!((words(&page(&st, &c, "2026-12-26")).len(), words(&page(&st, &c, "2026-12-27")), words(&page(&st, &c, "2026-12-28")).len()), (0, vec!["Обход", "Обход"], 1));
    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(1)], "day": "someday"}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["day"]), ("перенёс «Заказать картриджи» в «Когда-нибудь»", &json!("someday")));

    let r = go(&mut st, &c, "add_subs", json!({"id": id(2), "subs": ["Акты", "Счета"]}));
    assert_eq!(said(&r), "добавил 2 подпункта к «Сверка»");
    let sub = r.value["line"]["subs"][1]["id"].as_str().unwrap().to_string();
    let r = go(&mut st, &c, "mark_line", json!({"id": id(2), "status": "done", "sub": sub}));
    assert_eq!((said(&r).as_str(), &r.value["line"]["subs"][1]["done"], &r.value["line"]["status"]), ("отметил подпункт «Счета» у «Сверка»", &json!(true), &json!("open")));
    let r = go(&mut st, &c, "mark_line", json!({"id": id(2), "status": "done", "sub": sub}));
    assert_eq!((said(&r).as_str(), r.change.is_none()), ("отметил подпункт «Счета» у «Сверка» — так уже и было", true));
    let r = go(&mut st, &c, "mark_line", json!({"id": id(2), "status": "open", "sub": sub}));
    assert_eq!(said(&r), "снял отметку с подпункта «Счета» у «Сверка»");

    for (status, words, now) in [("done", "отметил «Обход»", "done"), ("dropped", "вычеркнул «Обход»", "dropped"), ("open", "снял отметку с «Обход»", "open")] {
        let r = go(&mut st, &c, "mark_line", json!({"id": day("2026-12-24"), "status": status}));
        assert_eq!((said(&r).as_str(), &r.value["line"]["status"]), (words, &json!(now)));
        assert!(go(&mut st, &c, "mark_line", json!({"id": day("2026-12-24"), "status": status})).change.is_none(), "повтор ничего не меняет");
    }

    // Время — местное: «10:00 по Москве», поставленное на 11:00, — уже одиннадцать здесь.
    add(&mut st, &c, NewLine { zone: Some("Asia/Yekaterinburg".into()), ..at(5, "2026-12-24", "10:00", "Созвон") });
    let r = see(&st, &c, "day_pages", json!({}));
    let l = r.value["pages"][0]["lines"].as_array().unwrap().iter().find(|l| l["text"] == "Созвон").unwrap().clone();
    assert_eq!((&l["time"], &l["fixed_time"]), (&json!("08:00"), &json!("10:00 Asia/Yekaterinburg")));
    let r = go(&mut st, &c, "move_lines", json!({"ids": [id(5)], "time": "11:00"}));
    assert_eq!((&r.value["line"]["time"], r.value["line"].get("fixed_time")), (&json!("11:00"), None));

    add(&mut st, &c, NewLine { kind: Kind::Event, ..line(4, "2026-12-24", "Выставка") });
    for (tool, args, why) in [
        ("mark_line", json!({"id": id(4), "status": "done"}), "только дела"),
        ("mark_line", json!({"id": id(9), "status": "done"}), "day_pages или search"),
        ("mark_line", json!({"id": id(2), "status": "dropped", "sub": sub}), "сделан или нет"),
        ("mark_line", json!({"id": id(2), "status": "готово"}), "Непонятные"),
        ("add_subs", json!({"id": id(4), "subs": ["x"]}), "только у дел"),
        ("add_subs", json!({"id": id(2), "subs": [" "]}), "сами подпункты"),
        ("move_lines", json!({"ids": [], "day": "2026-12-25"}), "от одной строки"),
        ("move_lines", json!({"ids": [id(2)]}), "Куда"),
        ("move_lines", json!({"ids": [id(1)], "time": "15:00"}), "без даты"),
        ("move_lines", json!({"ids": [id(2)], "time": "вечером"}), "не время"),
        ("move_lines", json!({"ids": [id(2), id(9)], "day": "2026-12-31"}), "day_pages или search"),
    ] {
        let e = try_do(&mut st, &c, tool, args.clone()).unwrap_err();
        assert!(e.contains(why), "{tool} {args}: {e}");
    }
    assert!(!words(&page(&st, &c, "2026-12-31")).contains(&"Сверка"), "не вышло с одной — не перенеслась ни одна");
}

/// Записанное возвращается из журнала — и после перезапуска, но не поверх того, что человек поменял потом.
#[test]
fn what_claude_wrote_can_be_returned() {
    let tmp = Tmp::new();
    let c = Clock::at(NOON, 0);
    let entry = {
        let mut st = tmp.store("aaaa");
        let r = go(&mut st, &c, "add_line", json!({"text": "завтра созвон", "subs": ["Смета"]}));
        journal::add(st.conn(), 1_798_100_000, &r.said, r.change.as_ref()).unwrap()
    };
    let mut st = tmp.store("aaaa");
    assert_eq!(journal::recent(st.conn(), None, 10).unwrap(), std::slice::from_ref(&entry));
    assert!(entry.wrote && !entry.undone);
    let change = journal::change(st.conn(), entry.id).unwrap().unwrap();
    assert!(!Desk::new(&mut st, &c).undo(&change).unwrap().is_empty());
    journal::returned(st.conn(), &change).unwrap();
    assert!(journal::recent(st.conn(), None, 10).unwrap()[0].undone);
    assert!(words(&page(&st, &c, "2026-12-25")).is_empty());
    assert!(Desk::new(&mut st, &c).undo(&change).unwrap().is_empty(), "второй раз возвращать нечего");
}

/// Привычки: на страницах — что отмечено, отдельно — счёт и серии; отмечает только за прошедшие дни.
#[test]
fn claude_sees_and_marks_habits() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let save = |st: &mut Store, n: u32, text: &str, often: Often, goal: Option<Goal>| Desk::new(st, &c).habit_save(&id(n), NewHabit { text: text.into(), ink: Ink::Own, often, remind: None, goal }).unwrap();
    save(&mut st, 1, "Зарядка", Often::default(), None);
    save(&mut st, 2, "Вода", Often::default(), Some(Goal { n: 8, unit: "стаканов".into(), step: 1 }));
    save(&mut st, 3, "Бег", Often::Days { days: vec![2, 5] }, None);
    for (n, day, amount) in [(1, "2026-12-22", 1), (1, "2026-12-23", 1), (2, "2026-12-23", 8), (2, "2026-12-24", 3)] {
        Desk::new(&mut st, &c).habit_mark(&id(n), d(day), Amount::Exact { n: amount }).unwrap();
    }
    let v = see(&st, &c, "day_pages", json!({"from": "2026-12-23", "to": "2026-12-25"})).value;
    assert_eq!(
        v["pages"][1]["habits"],
        json!([{"id": id(1), "text": "Зарядка", "status": "open"}, {"id": id(2), "text": "Вода", "status": "open", "amount": "3 из 8 стаканов"}])
    );
    assert_eq!((&v["pages"][0]["habits"][1]["status"], v["pages"][2].get("habits")), (&json!("done"), None), "будущий день не отмечают");
    // Месяц страниц — без привычек: для них свой инструмент.
    assert!(see(&st, &c, "day_pages", json!({"from": "2026-12-01", "to": "2026-12-24"})).value["pages"][23].get("habits").is_none());
    let r = see(&st, &c, "habits", json!({}));
    assert_eq!(said(&r), "посмотрел привычки за 1–24 декабря");
    let h = &r.value["habits"];
    assert_eq!(h[0], json!({"id": id(1), "text": "Зарядка", "whose": "own", "when": "каждый день", "from": "2026-12-22", "wanted": 3, "done": 2, "done_days": ["2026-12-22", "2026-12-23"], "streak": "2 дня подряд", "best_streak": 2}));
    assert_eq!((&h[1]["per_day"], &h[1]["partly"], &h[2]["when"]), (&json!("8 стаканов"), &json!({"2026-12-24": "3 из 8"}), &json!("вт, пт")));
    assert!(mcp::read(&Book::new(&st, &c), &mut Index::default(), "habits", &json!({"from": "2026-01-01"})).unwrap_err().contains("не больше 92"));

    let r = go(&mut st, &c, "mark_habit", json!({"id": id(1), "status": "done"}));
    assert_eq!((said(&r).as_str(), &r.value["habit"]), ("отметил привычку «Зарядка» — 24 декабря", &json!({"id": id(1), "text": "Зарядка", "status": "done", "day": "2026-12-24", "streak": "3 дня подряд"})));
    // Это действие, и оно возвращается.
    Desk::new(&mut st, &c).undo(r.change.as_ref().unwrap()).unwrap();
    let r = go(&mut st, &c, "mark_habit", json!({"id": id(2), "add": 2}));
    assert_eq!((said(&r).as_str(), &r.value["habit"]["amount"]), ("записал привычку «Вода» — 5 из 8 стаканов, 24 декабря", &json!("5 из 8 стаканов")));
    let r = go(&mut st, &c, "mark_habit", json!({"id": id(2), "amount": 5}));
    assert!(said(&r).ends_with("так уже и было") && r.change.is_none());
    assert_eq!(said(&go(&mut st, &c, "mark_habit", json!({"id": id(1), "day": "2026-12-23", "status": "open"}))), "снял отметку с привычки «Зарядка» — 23 декабря");
    for (args, why) in [
        (json!({"id": id(1), "day": "2026-12-25", "status": "done"}), "Будущий"),
        (json!({"id": id(1), "amount": 3}), "нет количества"),
        (json!({"id": id(2)}), "одно из трёх"),
        (json!({"id": id(2), "amount": 1, "add": 1}), "одно из трёх"),
        (json!({"id": id(9), "status": "done"}), "Такой привычки нет"),
    ] {
        let e = try_do(&mut st, &c, "mark_habit", args).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    // Фото: только сколько их.
    add(&mut st, &c, line(5, "2026-12-24", "Щит в подвале"));
    Desk::new(&mut st, &c).photo_add(&id(5), &NewPhoto { id: "a1".into(), full: vec![0xFF, 0xD8, 0xFF, 1], small: vec![0xFF, 0xD8, 0xFF, 2], w: 4, h: 3 }).unwrap();
    let v = see(&st, &c, "day_pages", json!({})).value;
    assert_eq!(v["pages"][0]["lines"][0]["photos"], 1);
}

#[test]
fn claude_sums_up() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let tags = |t: &str| vec![t.to_string()];
    add(&mut st, &c, NewLine { ink: Ink::Work, tags: tags("Объект"), dur: Some(60), ..at(1, "2026-12-21", "10:00", "Монтаж") });
    add(&mut st, &c, NewLine { top: true, tags: tags("дом"), ..line(2, "2026-12-22", "Лампа") });
    add(&mut st, &c, NewLine { ink: Ink::Work, ..line(3, "2026-12-23", "Отчёт") });
    add(&mut st, &c, line(4, "2026-12-26", "Каток"));
    add(&mut st, &c, line(5, "2026-12-14", "Прошлая неделя"));
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-23")), ink: Ink::Work, ..line(6, "2026-12-22", "Выставка") });
    send(&mut st, &c, 3, Some("2026-12-29"));
    for n in [1, 2, 5] {
        Desk::new(&mut st, &c).mark(&id(n), Some(State::Done)).unwrap();
    }
    Desk::new(&mut st, &c).say(&Words { term: Term::Week, from: d("2026-12-21"), text: "Смонтировали за день".into() }).unwrap();

    // Без дат — эта неделя.
    let r = see(&st, &c, "summary", json!({}));
    assert_eq!((said(&r).as_str(), r.change.is_none()), ("посмотрел итоги за 21–27 декабря", true));
    let v = &r.value;
    assert_eq!((&v["today"], &v["from"], &v["to"]), (&json!("2026-12-24"), &json!("2026-12-21"), &json!("2026-12-27")));
    assert_eq!((&v["done"], &v["of"], &v["still_ahead"], &v["moved_away"], &v["busy_minutes"]), (&json!(2), &json!(3), &json!(1), &json!(1), &json!(60)));
    assert_eq!((v.get("not_done"), v.get("dropped")), (None, None), "чего нет — того и не называем");
    assert_eq!((&v["own"], &v["work"], &v["main"]), (&json!({"done": 1, "of": 2}), &json!({"done": 1, "of": 1}), &json!({"done": 1, "of": 1})));
    assert_eq!(v["before"], json!({"from": "2026-12-14", "to": "2026-12-17", "done": 1, "of": 1}));
    assert_eq!(v["by_day"], json!([{"day": "2026-12-21", "done": 1, "of": 1}, {"day": "2026-12-22", "done": 1, "of": 1}, {"day": "2026-12-26", "done": 0, "of": 1}]));
    assert_eq!(v["tags"], json!([{"tag": "дом", "done": 1, "of": 1}, {"tag": "Объект", "done": 1, "of": 1}]));
    assert_eq!(v["events"], json!([{"id": id(6), "text": "Выставка", "from": "2026-12-22", "until": "2026-12-23", "whose": "work"}]));
    assert_eq!(v["done_lines"], json!([{"id": id(1), "day": "2026-12-21", "text": "Монтаж", "whose": "work"}, {"id": id(2), "day": "2026-12-22", "text": "Лампа", "whose": "own", "main": true}]));
    assert_eq!(v["left_lines"], json!([{"id": id(3), "day": "2026-12-23", "text": "Отчёт", "whose": "work", "moved_times": 1, "now_on": "2026-12-29"}]));
    assert_eq!(v["words"], json!([{"for": "week", "from": "2026-12-21", "text": "Смонтировали за день"}]));

    // Только рабочее, только метка; за год — по месяцам; сравнивать не с чем — не сравниваем.
    let v = see(&st, &c, "summary", json!({"from": "2026-12-01", "to": "2026-12-31", "whose": "work"})).value;
    assert_eq!((&v["done"], &v["of"], v.get("own"), v.get("before")), (&json!(1), &json!(2), None, None));
    let v = see(&st, &c, "summary", json!({"from": "2026-12-21", "tag": "#объект"})).value;
    assert_eq!((&v["done"], &v["of"], &v["to"]), (&json!(1), &json!(1), &json!("2026-12-24")), "с понедельника по сегодня");
    let v = see(&st, &c, "summary", json!({"from": "2026-01-01", "to": "2026-12-31"})).value;
    assert_eq!((&v["by_month"], v.get("by_day"), v.get("left_lines")), (&json!([{"month": "2026-12", "done": 3, "of": 5}]), None, None));
    assert!(mcp::read(&Book::new(&st, &c), &mut Index::default(), "summary", &json!({"from": "2025-01-01", "to": "2026-12-31"})).unwrap_err().contains("не больше 366"));
    // Слова из итогов находятся поиском.
    let v = see(&st, &c, "search", json!({"query": "смонтировать"})).value;
    assert_eq!((&v["found"], &v["words"][0]["from"]), (&json!(1), &json!("2026-12-21")));
}

/// Весь путь: приложение Claude → посредник (stdio) → запущенная «Доска» на 127.0.0.1 → инструмент.
#[test]
fn claude_talks_to_doska_through_the_relay() {
    let tmp = Tmp::new();
    let c = Clock::at(NOON, 0);
    let mut st = tmp.store("aaaa");
    add(&mut st, &c, line(1, "2026-12-24", "Забрать посылку"));
    let connector = kit_core::link::Connector { server: mcp::SERVER, extension: mcp::EXTENSION, names: doska_core::NAMES, identifier: "test.doska" };
    let dir = std::env::temp_dir().join(format!("doska-link-{}", doska_core::new_id().unwrap()));
    std::fs::create_dir_all(&dir).unwrap();
    let st = std::sync::Mutex::new(st);
    kit_core::link::listen(&connector, &dir, "test", move |tool, args| {
        let c = Clock::at(NOON, 0);
        let st = st.lock().unwrap();
        mcp::read(&Book::new(&st, &c), &mut Index::default(), tool, args).map(|r| r.value)
    })
    .unwrap();
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"посылка"}}}"#,
    ]
    .join("\n");
    let mut out = Vec::new();
    kit_core::link::relay_io(&connector, &dir, &mcp::tools(), "test", std::io::Cursor::new(input), &mut out);
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "doska");
    let list = lines[1]["result"]["tools"].as_array().unwrap();
    let writes: Vec<&str> = list.iter().filter(|t| t["annotations"]["readOnlyHint"] == false).map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!((list.len(), writes), (10, vec!["add_line", "add_subs", "move_lines", "mark_line", "mark_habit"]));
    assert!(list.iter().all(|t| t["annotations"]["destructiveHint"] == false), "удалять нечем");
    assert!(lines[2]["result"]["content"][0]["text"].as_str().unwrap().contains("Забрать посылку"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Строки связи у выпущенной «Доски» не меняются: посредник прежней версии не узнает её.
#[test]
fn link_strings_are_kept() {
    assert_eq!((mcp::SERVER.name, mcp::SERVER.link_personal, mcp::EXTENSION.dir_env), ("doska", &b"doska-link"[..], "DOSKA_DIR"));
}
