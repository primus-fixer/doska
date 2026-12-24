//! Ввод строкой целиком: от написанного до записей. Случай 13 — из таблицы «Трудные случаи» в docs/plan.md.

mod common;
use common::*;
use doska_core::book::{Book, Line, Reading};
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine, Patch, Written, Wrote};
use doska_core::records::{Ink, Kind, State};
use doska_core::Store;

const DAY: &str = "2026-12-24";

fn how() -> Reading {
    Reading { guess: true, ..Reading::default() }
}

fn write(st: &mut Store, c: &Clock, w: Written) -> (doska_core::edit::Change, Wrote) {
    let seen = Book::new(st, c).seen().unwrap();
    Desk::new(st, c).write(w, &seen).unwrap()
}

/// Новая строка на сегодняшней странице.
fn new(st: &mut Store, c: &Clock, n: u32, text: &str) -> Wrote {
    write(st, c, Written { id: id(n), text: text.into(), new: Some(line(n, DAY, "")), how: how() }).1
}

fn said(w: &Wrote) -> String {
    w.went.as_ref().map(|w| w.said.replace('\u{a0}', " ")).unwrap_or_default()
}

fn at_line(st: &Store, c: &Clock, id: &str) -> Line {
    Book::new(st, c).line(id).unwrap().unwrap_or_else(|| panic!("строки {id} нет"))
}

#[test]
fn a_written_line_goes_where_it_says() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let w = new(&mut st, &c, 1, "завтра в 15 встреча на 2 часа");
    assert_eq!((said(&w), w.went.unwrap().day), ("завтра, 15:00".into(), Some(d("2026-12-25"))));
    let l = at_line(&st, &c, &id(1));
    assert_eq!((l.text.as_str(), l.time, l.dur, l.day), ("встреча", Some(hm("15:00")), Some(120), Some(d("2026-12-25"))));
    assert!(words(&page(&st, &c, DAY)).is_empty(), "следа на странице нет: строка новая");
    // Осталась на своей странице — говорить нечего.
    let w = new(&mut st, &c, 2, "в 9 разминка");
    assert_eq!((w.clone(), find(&page(&st, &c, DAY), 2).time), (Wrote::default(), Some(hm("9:00"))));
    // Событие на несколько дней и заметка.
    new(&mut st, &c, 3, "с 28 по 30 декабря поездка");
    assert_eq!((at_line(&st, &c, &id(3)).kind, page(&st, &c, "2026-12-29").spans.len()), (Kind::Event, 1));
    new(&mut st, &c, 4, "- код 45К");
    assert_eq!((at_line(&st, &c, &id(4)).kind, at_line(&st, &c, &id(4)).text.as_str()), (Kind::Note, "код 45К"));
    // Пояс.
    let w = new(&mut st, &c, 5, "25.12 в 10 по Омску разговор");
    assert_eq!((said(&w), at_line(&st, &c, &id(5)).zoned.unwrap().zone.as_str()), ("завтра, 7:00".into(), "Asia/Omsk"));
    // Одни дата и время — это ещё не дело: строка остаётся, как написана.
    let w = new(&mut st, &c, 6, "завтра в 15");
    assert_eq!((w, find(&page(&st, &c, DAY), 6).text.as_str()), (Wrote::default(), "завтра в 15"));
    // Пустая не записывается.
    let n = st.event_count().unwrap();
    assert_eq!((new(&mut st, &c, 7, "  "), st.event_count().unwrap()), (Wrote::default(), n));
}

#[test]
fn a_written_line_repeats() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let (change, w) = write(&mut st, &c, Written { id: id(1), text: "каждый вторник в 9 пробежка".into(), new: Some(line(1, DAY, "")), how: how() });
    assert_eq!((said(&w), change.line), ("каждый вторник, 9:00, с 29 декабря".into(), Some(format!("{}@2026-12-29", id(1)))));
    assert_eq!(words(&page(&st, &c, "2027-01-05")), ["пробежка"]);
    assert_eq!(said(&new(&mut st, &c, 2, "каждый день зарядка")), "каждый день");
    // Строка сохранилась, пока её писали, а потом стала повтором: всё вместе — одно «Вернуть».
    add(&mut st, &c, line(3, DAY, "по средам бассе"));
    let (change, _) = write(&mut st, &c, Written { id: id(3), text: "по средам бассейн".into(), new: None, how: how() });
    assert_eq!((change.line, words(&page(&st, &c, "2026-12-30"))), (Some(format!("{}@2026-12-30", id(3))), vec!["зарядка", "бассейн"]));
    assert_eq!(words(&page(&st, &c, DAY)), ["зарядка"]);
    // В строке повтора написали новое правило: дальше — по нему, а прошлые дни те же.
    let day = format!("{}@2027-01-06", id(3));
    let (change, _) = write(&mut st, &c, Written { id: day, text: "бассейн каждую пятницу".into(), new: None, how: Reading { was: Some("бассейн".into()), pen: Ink::Own, ..Reading::default() } });
    assert_eq!(change.line, Some(format!("{}@2027-01-08", id(3))));
    let on = |day: &str| words(&page(&st, &c, day)).contains(&"бассейн");
    assert_eq!(["2026-12-30", "2027-01-06", "2027-01-08", "2027-01-15"].map(on), [true, false, true, true]);
}

/// Готовую строку правят: понимаются только новые слова, а перенос оставляет след.
#[test]
fn an_old_line_is_read_only_where_it_is_new() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, at(1, DAY, "16:00", "Ответ на письмо 25.12"));
    let edit = |st: &mut Store, was: &str, text: &str| write(st, &c, Written { id: id(1), text: text.into(), new: None, how: Reading { was: Some(was.into()), pen: Ink::Own, guess: false, ..Reading::default() } }).1;
    // Поправили опечатку — дата в тексте как была, так и осталась.
    assert_eq!(edit(&mut st, "Ответ на письмо 25.12", "Ответы на письмо 25.12"), Wrote::default());
    assert_eq!((at_line(&st, &c, &id(1)).text.as_str(), at_line(&st, &c, &id(1)).time), ("Ответы на письмо 25.12", Some(hm("16:00"))));
    // Дописали время и день — строка переехала, на сегодняшней странице след.
    let w = edit(&mut st, "Ответы на письмо 25.12", "Ответы на письмо 25.12 в понедельник в 11");
    assert_eq!(said(&w), "28 декабря, 11:00");
    assert_eq!(find(&page(&st, &c, DAY), 1).moved.unwrap().to, Some(d("2026-12-28")));
    assert_eq!(at_line(&st, &c, &id(1)).text, "Ответы на письмо 25.12");
}

/// Случай 13. «Рабочее место убрать», «созвон с мамой»: слова остались в тексте, спорный цвет не угадан.
#[test]
fn words_that_only_look_like_commands() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    new(&mut st, &c, 1, "Рабочее место убрать");
    new(&mut st, &c, 2, "созвон с мамой");
    new(&mut st, &c, 3, "рабочее созвон с мамой");
    let line = |n| at_line(&st, &c, &id(n));
    assert_eq!((line(1).text.as_str(), line(1).ink), ("Рабочее место убрать", Ink::Work), "цвет подсказан, слова на месте");
    assert_eq!((line(2).text.as_str(), line(2).ink), ("созвон с мамой", Ink::Own));
    assert_eq!((line(3).text.as_str(), line(3).ink), ("созвон с мамой", Ink::Work), "сказали прямо");
}

#[test]
fn the_colour_is_a_hint() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let read = |st: &Store, text: &str, how: Reading| {
        let b = Book::new(st, &c);
        let r = b.read(text, &id(9), Some(d(DAY)), &how, &b.seen().unwrap()).unwrap();
        (r.ink, r.parts.into_iter().map(|p| (p.label, p.why.unwrap_or_default())).collect::<Vec<_>>())
    };
    assert_eq!(read(&st, "отправить смету", how()), (Some(Ink::Work), vec![("рабочее".into(), "смету".into())]));
    // Рабочей ручкой рабочее и пишут — подсказывать нечего; выключено или отказались — тоже.
    assert_eq!(read(&st, "отправить смету", Reading { pen: Ink::Work, ..how() }), (None, vec![]));
    assert_eq!(read(&st, "отправить смету", Reading { guess: false, ..how() }), (None, vec![]));
    assert_eq!(read(&st, "отправить смету", Reading { skip: vec!["цвет рабочее".into()], ..how() }), (None, vec![]));
    // Пока слово не дописано, оно молчит: «акт» ещё может стать «актёром».
    assert_eq!(read(&st, "позвонить акт", Reading { typing: true, ..how() }).0, None);
    assert_eq!(read(&st, "позвонить акт ", Reading { typing: true, ..how() }).0, None, "пробел в конце — слово дописано");
    // Два раза написали «замеры» рабочим — третий раз подскажет.
    for n in 1..=2 {
        add(&mut st, &c, NewLine { ink: Ink::Work, ..line(n, DAY, "Замеры на вводе") });
    }
    assert_eq!(read(&st, "замеры в щите", how()).0, Some(Ink::Work));
}

#[test]
fn an_exclamation_makes_it_main() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    for n in 1..=3 {
        assert_eq!(new(&mut st, &c, n, "! важное дело"), Wrote::default());
    }
    assert_eq!(page(&st, &c, DAY).top.len(), 3);
    assert!(new(&mut st, &c, 4, "ещё одно !").full, "главных уже три");
    assert_eq!(find(&page(&st, &c, DAY), 4).text, "ещё одно");
    assert_eq!((said(&new(&mut st, &c, 5, "!завтра отчёт")), at_line(&st, &c, &id(5)).top), ("завтра, рабочее".into(), 1));
    // Отмеченное дело, которому дописали день, уходит сделанным и без следа.
    Desk::new(&mut st, &c).mark(&id(4), Some(State::Done)).unwrap();
    Desk::new(&mut st, &c).change(&id(4), &Patch::default(), false).unwrap();
    write(&mut st, &c, Written { id: id(4), text: "ещё одно завтра".into(), new: None, how: Reading { was: Some("ещё одно".into()), ..Reading::default() } });
    assert!(!words(&page(&st, &c, DAY)).contains(&"ещё одно"));
}
