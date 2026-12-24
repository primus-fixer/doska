//! Повторы целиком: серия в настоящей базе, «только это» и «это и следующие», два устройства. Номера «случай N» — из
//! таблицы «Трудные случаи» в docs/plan.md; случаи 6 и 7 — рядом с правилами, в `src/repeat.rs`.

mod common;
use common::*;
use doska_core::book::{Book, Line};
use doska_core::clock::{add_days, Clock};
use doska_core::edit::{Change, Desk, NewLine, Patch, Spot};
use doska_core::records::{Ink, Kind, State};
use doska_core::repeat::Rule;
use doska_core::Store;

const TUE: &str = "2026-12-29";

fn week(days: &[u8]) -> Rule {
    Rule::Week { days: days.to_vec() }
}

/// Повтор с дня `day`.
fn every(n: u32, day: &str, text: &str, rule: Rule) -> NewLine {
    NewLine { repeat: Some(rule), ..line(n, day, text) }
}

/// Строка повтора за день.
fn of(n: u32, day: &str) -> String {
    format!("{}@{day}", id(n))
}

/// Строки страницы: время, текст, отметка.
fn show(st: &Store, c: &Clock, day: &str) -> Vec<String> {
    let mark = |l: &Line| match (l.state, l.moved) {
        (Some(State::Done), _) => " ✓".to_string(),
        (Some(State::Dropped), _) => " ×".into(),
        (_, Some(m)) => format!(" → {}", m.to.map_or("когда-нибудь".into(), |d| d.to_string())),
        _ => String::new(),
    };
    page(st, c, day).lines().map(|l| format!("{}{}{}", l.time.map_or(String::new(), |t| format!("{t} ")), l.text, mark(l))).collect()
}

/// На каких днях с `from` стоит хоть что-нибудь.
fn days(st: &Store, c: &Clock, from: &str, n: i32) -> Vec<String> {
    let from = d(from);
    let to = doska_core::clock::add_days(from, n - 1);
    Book::new(st, c).days(from, to).unwrap().into_iter().filter(|s| !s.dots.is_empty()).map(|s| s.day.to_string()[5..].to_string()).collect()
}

fn text(t: &str) -> Patch {
    Patch { text: Some(t.into()), ..Patch::default() }
}

fn time(t: &str) -> Patch {
    Patch { time: Some(Some(hm(t))), ..Patch::default() }
}

fn one(st: &mut Store, c: &Clock, id: &str, p: Patch) -> Change {
    Desk::new(st, c).change(id, &p, false).unwrap()
}

fn next(st: &mut Store, c: &Clock, id: &str, p: Patch) -> Change {
    Desk::new(st, c).change(id, &p, true).unwrap()
}

fn done(st: &mut Store, c: &Clock, id: &str) {
    Desk::new(st, c).mark(id, Some(State::Done)).unwrap();
}

#[test]
fn a_series_stands_on_its_days_and_is_marked_day_by_day() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let before = st.event_count().unwrap();
    // Четверг, «каждый вторник»: первый раз — в ближайший вторник.
    let first = Desk::new(&mut st, &c).add(NewLine { time: Some(hm("9:00")), ..every(1, "2026-12-24", "Планёрка", week(&[2])) }).unwrap();
    assert_eq!(st.event_count().unwrap() - before, 2, "повтор не размножается: текст и правило");
    assert_eq!(days(&st, &c, "2026-12-24", 30), ["12-29", "01-05", "01-12", "01-19"]);
    done(&mut st, &c, &of(1, TUE));
    assert_eq!((show(&st, &c, TUE), show(&st, &c, "2027-01-05")), (vec!["09:00 Планёрка ✓".to_string()], vec!["09:00 Планёрка".to_string()]));
    let l = Book::new(&st, &c).line(&of(1, "2027-01-05")).unwrap().unwrap();
    let r = l.repeat.unwrap();
    assert_eq!((r.label.as_str(), r.day, r.rule), ("каждый вторник", d("2027-01-05"), week(&[2])));
    // Такого дня у повтора нет — нет и строки.
    assert_eq!(Book::new(&st, &c).line(&of(1, "2027-01-06")).unwrap(), None);
    assert!(Desk::new(&mut st, &c).mark(&of(1, "2027-01-06"), Some(State::Done)).is_err());
    // Вернули — серии нет, отметка сама по себе ничего не показывает.
    Desk::new(&mut st, &c).undo(&first).unwrap();
    assert!(days(&st, &c, "2026-12-24", 30).is_empty());
}

#[test]
fn only_this_one_keeps_only_what_is_its_own() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), ..every(1, TUE, "Планёрка", week(&[2])) });
    one(&mut st, &c, &of(1, TUE), text("Планёрка в переговорной"));
    one(&mut st, &c, &of(1, "2027-01-05"), time("11:00"));
    assert_eq!(show(&st, &c, TUE), ["09:00 Планёрка в переговорной"]);
    assert_eq!(show(&st, &c, "2027-01-05"), ["11:00 Планёрка"]);
    assert_eq!(show(&st, &c, "2027-01-12"), ["09:00 Планёрка"]);
    // У дня записано только своё, остальное он берёт у серии — и после её правок тоже.
    assert_eq!(st.get::<serde_json::Value>("item", &of(1, TUE)).unwrap().unwrap(), serde_json::json!({"text": "Планёрка в переговорной"}));
    next(&mut st, &c, &of(1, TUE), time("10:00"));
    next(&mut st, &c, &of(1, "2027-01-05"), text("Летучка"));
    assert_eq!(show(&st, &c, TUE), ["10:00 Планёрка в переговорной"]);
    assert_eq!(show(&st, &c, "2027-01-05"), ["11:00 Летучка"], "время у этого дня своё, а текст — новый");
    assert_eq!(show(&st, &c, "2027-01-12"), ["10:00 Летучка"]);
    // Вернули прежний текст — своего у дня больше нет.
    one(&mut st, &c, &of(1, TUE), text("Планёрка"));
    assert_eq!(st.get::<serde_json::Value>("item", &of(1, TUE)).unwrap(), None);
}

#[test]
fn this_and_following_leaves_past_pages_alone() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2027-01-05T12:00[Europe/Moscow]", 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), ..every(1, "2026-12-22", "Планёрка", week(&[2])) });
    let edit = next(&mut st, &c, &of(1, "2027-01-05"), Patch { text: Some("Летучка".into()), time: Some(Some(hm("10:00"))), ink: Some(Ink::Work), note: Some("Ссылка на звонок".into()), ..Patch::default() });
    assert_eq!((show(&st, &c, TUE), show(&st, &c, "2027-01-05"), show(&st, &c, "2027-01-12")), (vec!["09:00 Планёрка".into()], vec!["10:00 Летучка".to_string()], vec!["10:00 Летучка".to_string()]));
    let l = |st: &Store, day: &str| Book::new(st, &c).line(&of(1, day)).unwrap().unwrap();
    assert_eq!((l(&st, TUE).note.as_str(), l(&st, "2027-01-12").note.as_str(), l(&st, "2027-01-12").ink), ("", "Ссылка на звонок", Ink::Work));
    // Заметку убрали у одного дня — у остальных она есть.
    one(&mut st, &c, &of(1, "2027-01-12"), Patch { note: Some(String::new()), ..Patch::default() });
    assert_eq!((l(&st, "2027-01-12").note.as_str(), l(&st, "2027-01-19").note.as_str()), ("", "Ссылка на звонок"));
    // Правка с более раннего дня доходит и до поздних версий: время у них своё, а текст станет общим.
    next(&mut st, &c, &of(1, TUE), text("Планёрка отдела"));
    assert_eq!((show(&st, &c, "2026-12-22"), show(&st, &c, TUE), show(&st, &c, "2027-01-19")), (vec!["09:00 Планёрка".into()], vec!["09:00 Планёрка отдела".to_string()], vec!["10:00 Планёрка отдела".to_string()]));
    // С самого первого дня — это вся серия: новых записей не нужно.
    let n = st.event_count().unwrap();
    next(&mut st, &c, &of(1, "2026-12-22"), text("Сбор"));
    assert_eq!(st.event_count().unwrap() - n, 3, "общая запись и две поздние");
    assert_eq!(show(&st, &c, "2026-12-22"), ["09:00 Сбор"]);
    // «Вернуть» трогает только то, что с тех пор не меняли: время вернулось, а текст уже новый.
    Desk::new(&mut st, &c).undo(&edit).unwrap();
    assert_eq!(show(&st, &c, "2027-01-19"), ["09:00 Сбор"]);
}

/// Случай 8. Один повтор изменён на телефоне, вся серия — на компьютере: серия новая, тот день — как на телефоне.
#[test]
fn one_day_on_the_phone_and_the_series_on_the_computer() {
    let dir = Tmp::new();
    let (mut phone, mut desk, c) = (dir.store("phone"), dir.store("desk"), Clock::at(NOON, 0));
    add(&mut phone, &c, NewLine { time: Some(hm("9:00")), ..every(1, TUE, "Планёрка", week(&[2])) });
    sync(&mut phone, &mut desk);
    one(&mut phone, &c, &of(1, "2027-01-05"), Patch { text: Some("Планёрка в цехе".into()), time: Some(Some(hm("14:00"))), ..Patch::default() });
    next(&mut desk, &c, &of(1, TUE), Patch { text: Some("Летучка".into()), time: Some(Some(hm("10:00"))), ..Patch::default() });
    sync(&mut phone, &mut desk);
    for st in [&phone, &desk] {
        assert_eq!(show(st, &c, TUE), ["10:00 Летучка"]);
        assert_eq!(show(st, &c, "2027-01-05"), ["14:00 Планёрка в цехе"]);
        assert_eq!(show(st, &c, "2027-01-12"), ["10:00 Летучка"]);
    }
}

/// Случай 9. «Это и следующие» с разных дат на двух устройствах: дела не удвоились, с каждой даты действует своя версия.
#[test]
fn following_from_two_dates_on_two_devices() {
    let dir = Tmp::new();
    let (mut a, mut b, c) = (dir.store("a"), dir.store("b"), Clock::at(NOON, 0));
    add(&mut a, &c, NewLine { time: Some(hm("9:00")), ..every(1, TUE, "Планёрка", week(&[2])) });
    sync(&mut a, &mut b);
    next(&mut a, &c, &of(1, "2027-01-05"), time("10:00"));
    next(&mut b, &c, &of(1, "2027-01-19"), time("16:00"));
    // А третьей правкой повтор на втором устройстве переехал на среду.
    Desk::new(&mut b, &c).repeat(&of(1, "2027-01-26"), Some(week(&[3]))).unwrap();
    sync(&mut a, &mut b);
    for st in [&a, &b] {
        assert_eq!(days(st, &c, TUE, 40), ["12-29", "01-05", "01-12", "01-19", "01-27", "02-03"]);
        let at = |day: &str| show(st, &c, day).join("; ");
        assert_eq!([at(TUE), at("2027-01-05"), at("2027-01-12"), at("2027-01-19"), at("2027-01-27")], ["09:00 Планёрка", "10:00 Планёрка", "10:00 Планёрка", "16:00 Планёрка", "16:00 Планёрка"]);
    }
}

/// Случай 10. Один повтор отмечен на двух устройствах: отметка одна.
#[test]
fn one_mark_from_two_devices() {
    let dir = Tmp::new();
    let (mut a, mut b, c) = (dir.store("a"), dir.store("b"), Clock::at("2026-12-29T20:00[Europe/Moscow]", 0));
    add(&mut a, &c, every(1, "2026-12-24", "Зарядка", Rule::Day));
    sync(&mut a, &mut b);
    done(&mut a, &c, &of(1, TUE));
    done(&mut b, &Clock::at("2026-12-30T00:20[Europe/Moscow]", 0), &of(1, TUE));
    sync(&mut a, &mut b);
    for st in [&a, &b] {
        assert_eq!((show(st, &c, TUE), page(st, &c, TUE).done()), (vec!["Зарядка ✓".to_string()], (1, 1)));
        assert_eq!(show(st, &c, "2026-12-30"), ["Зарядка"]);
    }
}

/// Случай 11. «Через 3 дня после выполнения»: пока не сделано, следующего нет; отсчёт — от местного дня отметки, и если
/// отметили после полуночи — от нового дня.
#[test]
fn three_days_after_it_is_done() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, every(1, "2026-12-24", "Полить цветы", Rule::After { n: 3 }));
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24"]);
    let night = Clock::at("2026-12-25T00:10[Europe/Moscow]", 0);
    done(&mut st, &night, &of(1, "2026-12-24"));
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-28"]);
    // День начинается в 3:00 — та же ночь ещё относится к 24-му.
    let mut other = dir.store("b");
    add(&mut other, &c, every(1, "2026-12-24", "Полить цветы", Rule::After { n: 3 }));
    done(&mut other, &Clock::at("2026-12-25T00:10[Europe/Moscow]", 3), &of(1, "2026-12-24"));
    assert_eq!(days(&other, &c, "2026-12-20", 60), ["12-24", "12-27"]);
    // Опоздали на два дня — и следующее позже.
    done(&mut st, &Clock::at("2026-12-30T09:00[Europe/Moscow]", 0), &of(1, "2026-12-28"));
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-28", "01-02"]);
    // Отметку сняли — следующего снова нет.
    Desk::new(&mut st, &c).mark(&of(1, "2026-12-28"), None).unwrap();
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-28"]);
    // Этот раз пропустили — следующий через три дня от него. Сделали заранее — от дня, когда сделали, но не раньше завтра.
    Desk::new(&mut st, &c).remove(&of(1, "2026-12-28"), false).unwrap();
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-31"]);
    done(&mut st, &Clock::at("2026-12-25T09:00[Europe/Moscow]", 0), &of(1, "2026-12-31"));
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-31", "01-01"]);
    // Стало «через неделю»: прошлые страницы те же.
    Desk::new(&mut st, &c).repeat(&of(1, "2027-01-01"), Some(Rule::After { n: 7 })).unwrap();
    done(&mut st, &Clock::at("2027-01-01T09:00[Europe/Moscow]", 0), &of(1, "2027-01-01"));
    assert_eq!(days(&st, &c, "2026-12-20", 60), ["12-24", "12-31", "01-01", "01-08"]);
}

#[test]
fn one_day_moves_and_the_series_goes_on() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2026-12-29T09:30[Europe/Moscow]", 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), top: true, ..every(1, TUE, "Планёрка", week(&[2])) });
    assert_eq!(page(&st, &c, TUE).top.len(), 1);
    let moved = Desk::new(&mut st, &c).send(&[of(1, TUE)], Some(d("2026-12-30")), &Spot::Keep).unwrap();
    assert_eq!((show(&st, &c, TUE), show(&st, &c, "2026-12-30")), (vec!["09:00 Планёрка → 2026-12-30".to_string()], vec!["09:00 Планёрка".to_string()]));
    assert_eq!(page(&st, &c, "2026-12-30").top.len(), 1, "главным осталось и там");
    assert_eq!(days(&st, &c, TUE, 15), ["12-30", "01-05", "01-12"]);
    // Время сменили у всей серии — и у перенесённого, а день у него свой.
    next(&mut st, &c, &of(1, TUE), time("10:00"));
    assert_eq!((show(&st, &c, "2026-12-30"), show(&st, &c, "2027-01-05")), (vec!["10:00 Планёрка".to_string()], vec!["10:00 Планёрка".to_string()]));
    // Перестановка на странице времени не держит.
    add(&mut st, &c, line(2, "2027-01-05", "Отправить акты"));
    Desk::new(&mut st, &c).send(&[of(1, "2027-01-05")], Some(d("2027-01-05")), &Spot::End).unwrap();
    next(&mut st, &c, &of(1, "2027-01-05"), time("8:30"));
    assert_eq!(show(&st, &c, "2027-01-05"), ["Отправить акты", "08:30 Планёрка"]);
    // В «Когда-нибудь» и обратно.
    Desk::new(&mut st, &c).send(&[of(1, "2027-01-12")], None, &Spot::Keep).unwrap();
    let someday = Book::new(&st, &c).page(None).unwrap();
    assert_eq!((words(&someday), someday.rest[0].time), (vec!["Планёрка"], None));
    assert!(show(&st, &c, "2027-01-12").is_empty());
    Desk::new(&mut st, &c).undo(&moved).unwrap();
    assert_eq!(show(&st, &c, TUE), ["10:00 Планёрка"]);
}

#[test]
fn a_plain_line_becomes_a_series_with_all_it_has() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { top: true, ..at(1, "2026-12-23", "10:00", "Позвонить на склад") });
    one(&mut st, &c, &id(1), Patch { note: Some("Спросить Ольгу".into()), ..Patch::default() });
    send(&mut st, &c, 1, Some("2026-12-24"));
    let change = Desk::new(&mut st, &c).repeat(&id(1), Some(week(&[4]))).unwrap();
    assert_eq!(change.line, Some(of(1, "2026-12-24")));
    let l = Book::new(&st, &c).line(&of(1, "2026-12-24")).unwrap().unwrap();
    assert_eq!((l.top, l.note.as_str(), l.time), (1, "Спросить Ольгу", Some(hm("10:00"))));
    assert_eq!(show(&st, &c, "2026-12-23"), ["10:00 Позвонить на склад → 2026-12-24"], "след ведёт на первый день");
    assert_eq!(days(&st, &c, "2026-12-24", 15), ["12-24", "12-31", "01-07"]);
    assert_eq!(Book::new(&st, &c).line(&id(1)).unwrap(), None, "прежней строки нет");
    Desk::new(&mut st, &c).undo(&change).unwrap();
    assert_eq!((show(&st, &c, "2026-12-24"), days(&st, &c, "2026-12-25", 20).len()), (vec!["10:00 Позвонить на склад".to_string()], 0));
    // Сделанное остаётся на своей странице, а повтор начинается с ближайшего своего дня.
    done(&mut st, &c, &id(1));
    Desk::new(&mut st, &c).repeat(&id(1), Some(week(&[1]))).unwrap();
    assert_eq!((show(&st, &c, "2026-12-24"), days(&st, &c, "2026-12-24", 12)), (vec!["10:00 Позвонить на склад ✓".to_string()], vec!["12-24".to_string(), "12-28".into(), "01-04".into()]));
    // Без даты повторять нечего.
    add(&mut st, &c, NewLine { day: None, ..line(2, "2026-12-24", "Починить велосипед") });
    assert!(Desk::new(&mut st, &c).repeat(&id(2), Some(Rule::Day)).unwrap_err().contains("с датой"));
    assert!(Desk::new(&mut st, &c).repeat(&of(1, "2026-12-28"), Some(week(&[]))).is_err());
}

#[test]
fn another_rule_from_this_day_on() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), ..every(1, "2026-12-22", "Планёрка", week(&[2])) });
    Desk::new(&mut st, &c).star(&of(1, TUE), true).unwrap();
    // Был вторник, стали среда и пятница: строка перешла на среду вместе со звёздочкой.
    let change = Desk::new(&mut st, &c).repeat(&of(1, TUE), Some(week(&[3, 5]))).unwrap();
    assert_eq!(change.line, Some(of(1, "2026-12-30")));
    assert_eq!(days(&st, &c, "2026-12-20", 18), ["12-22", "12-30", "01-01", "01-06"]);
    assert_eq!((page(&st, &c, "2026-12-30").top.len(), page(&st, &c, TUE).lines().count()), (1, 0));
    // Повтор убрали: дело этого дня осталось обычным, следующих нет.
    Desk::new(&mut st, &c).repeat(&of(1, "2026-12-30"), None).unwrap();
    assert_eq!(days(&st, &c, "2026-12-20", 40), ["12-22", "12-30"]);
    assert_eq!(Book::new(&st, &c).line(&of(1, "2026-12-30")).unwrap().unwrap().repeat, None);
    // Его правят и переносят, как обычное.
    next(&mut st, &c, &of(1, "2026-12-30"), text("Разовая планёрка"));
    Desk::new(&mut st, &c).send_next(&of(1, "2026-12-30"), d("2026-12-31")).unwrap();
    assert_eq!((show(&st, &c, "2026-12-31"), show(&st, &c, "2026-12-22")), (vec!["09:00 Разовая планёрка".to_string()], vec!["09:00 Планёрка".to_string()]));
}

#[test]
fn this_and_following_move_to_another_day() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2026-12-29T09:30[Europe/Moscow]", 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), ..every(1, "2026-12-22", "Планёрка", week(&[2])) });
    one(&mut st, &c, &of(1, TUE), text("Планёрка с заказчиком"));
    let change = Desk::new(&mut st, &c).send_next(&of(1, TUE), d("2026-12-30")).unwrap();
    assert_eq!(change.line, Some(of(1, "2026-12-30")));
    // На сегодняшней странице остался след, дальше — среды; своё у этого дня — при нём.
    assert_eq!(show(&st, &c, TUE), ["09:00 Планёрка с заказчиком → 2026-12-30"]);
    assert_eq!((show(&st, &c, "2026-12-30"), show(&st, &c, "2027-01-06")), (vec!["09:00 Планёрка с заказчиком".to_string()], vec!["09:00 Планёрка".to_string()]));
    assert_eq!(days(&st, &c, "2026-12-20", 25), ["12-22", "12-30", "01-06", "01-13"]);
    Desk::new(&mut st, &c).undo(&change).unwrap();
    assert_eq!(days(&st, &c, "2026-12-20", 25), ["12-22", "12-29", "01-05", "01-12"]);
    // Раньше на день — и дальше понедельники.
    Desk::new(&mut st, &c).send_next(&of(1, "2027-01-05"), d("2027-01-04")).unwrap();
    assert_eq!(days(&st, &c, "2026-12-20", 25), ["12-22", "12-29", "01-04", "01-11"]);
    // Каждый день: до нового дня — перерыв.
    add(&mut st, &c, every(2, "2027-02-01", "Зарядка", Rule::Day));
    Desk::new(&mut st, &c).send_next(&of(2, "2027-02-03"), d("2027-02-06")).unwrap();
    let on = |day: &str| show(&st, &c, day).contains(&"Зарядка".to_string());
    assert_eq!(["2027-02-02", "2027-02-03", "2027-02-05", "2027-02-06", "2027-02-07"].map(on), [true, false, false, true, true]);
}

#[test]
fn deleting_one_day_or_all_that_follow() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2026-12-29T12:00[Europe/Moscow]", 0));
    add(&mut st, &c, every(1, "2026-12-25", "Зарядка", Rule::Day));
    done(&mut st, &c, &of(1, "2026-12-26"));
    done(&mut st, &c, &of(1, "2026-12-28"));
    Desk::new(&mut st, &c).remove(&of(1, "2026-12-27"), false).unwrap();
    assert_eq!(days(&st, &c, "2026-12-24", 8), ["12-25", "12-26", "12-28", "12-29", "12-30", "12-31"]);
    // Удалили с 26-го: оно исчезло само, а сделанное 28-го осталось.
    let gone = Desk::new(&mut st, &c).remove(&of(1, "2026-12-26"), true).unwrap();
    assert_eq!(days(&st, &c, "2026-12-24", 20), ["12-25", "12-28"]);
    let list = Book::new(&st, &c).deleted().unwrap();
    let list: Vec<_> = list.iter().map(|x| (x.text.as_str(), x.day.unwrap().to_string(), x.repeat.as_deref())).collect();
    assert_eq!(list.len(), 2);
    assert!(list.contains(&("Зарядка", "2026-12-26".into(), Some("каждый день"))) && list.contains(&("Зарядка", "2026-12-27".into(), None)), "{list:?}");
    // Правка с другого устройства удалённое не оживляет.
    let mut b = dir.store("b");
    sync(&mut st, &mut b);
    Desk::new(&mut st, &c).undo(&gone).unwrap();
    next(&mut st, &c, &of(1, "2026-12-30"), text("Разминка"));
    Desk::new(&mut b, &c).restore(&format!("{}/2026-12-26", id(1))).unwrap();
    Desk::new(&mut b, &c).remove(&of(1, "2026-12-29"), true).unwrap();
    sync(&mut st, &mut b);
    for st in [&st, &b] {
        assert_eq!(days(st, &c, "2026-12-24", 20), ["12-25", "12-26", "12-28"]);
    }
}

/// Недоделанное из повтора: раз сегодня он стоит снова, полоска о вчерашнем не спрашивает; накопившееся — одна строка.
#[test]
fn leftovers_of_a_series() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2026-12-30T09:00[Europe/Moscow]", 0));
    add(&mut st, &c, every(1, "2026-12-01", "Зарядка", Rule::Day));
    add(&mut st, &c, every(2, "2026-12-01", "Планёрка", week(&[2])));
    add(&mut st, &c, every(3, "2026-12-20", "Полить цветы", Rule::After { n: 5 }));
    add(&mut st, &c, NewLine { kind: Kind::Event, ..every(4, "2026-12-01", "Совещание", week(&[1])) });
    let left = |st: &Store, c: &Clock| Book::new(st, c).leftovers().unwrap().into_iter().map(|l| l.id).collect::<Vec<_>>();
    assert_eq!(left(&st, &c), [of(3, "2026-12-20"), of(2, TUE)], "вторников прошло пять, а строка одна");
    // Последний вторник сделан — о прежних не спрашиваем.
    let mark = Desk::new(&mut st, &c).mark(&of(2, TUE), Some(State::Done)).unwrap();
    assert_eq!(left(&st, &c), [of(3, "2026-12-20")]);
    Desk::new(&mut st, &c).undo(&mark).unwrap();
    // Все — на сегодня.
    let ids = left(&st, &c);
    Desk::new(&mut st, &c).send(&ids, Some(d("2026-12-30")), &Spot::End).unwrap();
    assert!(left(&st, &c).is_empty());
    assert_eq!(show(&st, &c, "2026-12-30"), ["Зарядка", "Полить цветы", "Планёрка"]);
    assert_eq!(show(&st, &c, TUE), ["Зарядка", "Планёрка → 2026-12-30"]);
    // Перенесли и снова не сделали: спросит завтра. «Оставить» — больше не спросит.
    let tomorrow = Clock::at("2026-12-31T09:00[Europe/Moscow]", 0);
    assert_eq!(left(&st, &tomorrow), [of(3, "2026-12-20"), of(2, TUE)]);
    Desk::new(&mut st, &tomorrow).settle().unwrap();
    assert!(left(&st, &tomorrow).is_empty());
    // Перенесли заранее, с пятницы на среду, и не сделали — тоже недоделанное.
    add(&mut st, &c, every(5, "2027-01-08", "Отчёт", week(&[5])));
    Desk::new(&mut st, &c).send(&[of(5, "2027-01-08")], Some(d("2027-01-06")), &Spot::Keep).unwrap();
    assert!(left(&st, &Clock::at("2027-01-07T09:00[Europe/Moscow]", 0)).contains(&of(5, "2027-01-08")));
}

/// Дежурство на неделю каждые четыре недели стоит на каждой своей странице.
#[test]
fn a_long_event_repeats() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2027-01-03")), ..every(1, "2026-12-28", "Дежурство", Rule::Days { n: 28 }) });
    assert_eq!(days(&st, &c, "2026-12-26", 40), ["12-28", "12-29", "12-30", "12-31", "01-01", "01-02", "01-03", "01-25", "01-26", "01-27", "01-28", "01-29", "01-30", "01-31"]);
    assert_eq!(page(&st, &c, "2027-01-28").spans[0].until, Some(d("2027-01-31")));
    // Следующее — на день короче, и все дальше.
    next(&mut st, &c, &of(1, "2027-01-25"), Patch { until: Some(Some(d("2027-01-30"))), ..Patch::default() });
    assert_eq!((page(&st, &c, "2027-01-31").spans.len(), page(&st, &c, "2027-02-27").spans.len(), page(&st, &c, "2027-02-28").spans.len()), (0, 1, 0));
    // Это одно — перенесли: конец сдвинулся вместе с началом.
    Desk::new(&mut st, &c).send(&[of(1, "2027-01-25")], Some(d("2027-01-27")), &Spot::Keep).unwrap();
    let there = ["2027-01-26", "2027-01-27", "2027-01-30", "2027-02-01", "2027-02-02"].map(|day| page(&st, &c, day).spans.len());
    assert_eq!(there, [0, 1, 1, 1, 0]);
    // Стало делом — на один день.
    next(&mut st, &c, &of(1, "2026-12-28"), Patch { kind: Some(Kind::Task), ..Patch::default() });
    assert_eq!(days(&st, &c, "2026-12-26", 40), ["12-28", "01-27"]);
}

/// Каждый вторник в 23:00 по Москве: во Владивостоке это среда, шесть утра.
#[test]
fn a_series_tied_to_a_zone() {
    let dir = Tmp::new();
    let (mut st, home) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &home, NewLine { time: Some(hm("23:00")), zone: Some("Europe/Moscow".into()), ..every(1, TUE, "Созвон", week(&[2])) });
    let east = Clock::at("2026-12-28T12:00[Asia/Vladivostok]", 0);
    assert_eq!((days(&st, &home, "2026-12-28", 9), days(&st, &east, "2026-12-28", 10)), (vec!["12-29".to_string(), "01-05".into()], vec!["12-30".to_string(), "01-06".into()]));
    assert_eq!(show(&st, &east, "2026-12-30"), ["06:00 Созвон"]);
    // Там его передвинули на день — дома он тоже на день позже, а часы те же.
    Desk::new(&mut st, &east).send(&[of(1, TUE)], Some(d("2026-12-31")), &Spot::Keep).unwrap();
    assert_eq!((show(&st, &east, "2026-12-31"), show(&st, &home, "2026-12-30")), (vec!["06:00 Созвон".to_string()], vec!["23:00 Созвон".to_string()]));
    // Со всеми следующими — по дням пояса: у московского вторника стала среда.
    Desk::new(&mut st, &east).send_next(&of(1, "2027-01-05"), d("2027-01-07")).unwrap();
    assert_eq!(days(&st, &home, "2027-01-01", 20), ["01-06", "01-13", "01-20"]);
}

/// Повтор — одна строка, сколько бы раз он ни стоял и ни менялся; журнал тоже растёт только от правок.
#[test]
fn a_series_is_one_line() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, every(1, "2026-12-24", "Зарядка", Rule::Day));
    add(&mut st, &c, line(2, "2026-12-24", "Каток"));
    next(&mut st, &c, &of(1, "2026-12-26"), text("Разминка"));
    one(&mut st, &c, &of(1, "2026-12-27"), text("Лыжи"));
    assert_eq!(Book::count(&st).unwrap().0, 2);
    let n = st.event_count().unwrap();
    assert_eq!(days(&st, &c, "2026-12-24", 365).len(), 365);
    assert_eq!(st.event_count().unwrap(), n);
    // Новая строка ложится под повтором, а не над ним.
    add(&mut st, &c, line(3, "2026-12-28", "Собрать вещи"));
    assert_eq!(show(&st, &c, "2026-12-28"), ["Разминка", "Собрать вещи"]);
}

/// Месяц читается одним отрезком, а страницы те же, что по одной: с повторами, долгими событиями и переносами.
#[test]
fn a_month_is_the_same_as_its_pages_one_by_one() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, NewLine { time: Some(hm("9:00")), ..every(1, "2026-12-01", "Планёрка", week(&[2, 4])) });
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-13")), ..every(2, "2026-12-10", "Вахта", Rule::Days { n: 14 }) });
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2027-02-02")), ..line(3, "2026-12-20", "Стройка") });
    add(&mut st, &c, NewLine { time: Some(hm("1:00")), zone: Some("Asia/Vladivostok".into()), ..line(4, "2026-12-24", "Созвон") });
    for n in 5..9 {
        add(&mut st, &c, NewLine { top: n == 5, ..line(n, "2026-12-24", "Дело") });
    }
    Desk::new(&mut st, &c).send(&[id(6), of(1, "2026-12-24")], Some(d("2026-12-26")), &Spot::End).unwrap();
    let b = Book::new(&st, &c);
    let days: Vec<_> = (0..50).map(|n| Some(add_days(d("2026-12-01"), n))).chain([None, Some(d("2027-02-01")), Some(d("2026-12-24"))]).collect();
    let all = b.pages(&days).unwrap();
    assert!(all.iter().map(|p| p.lines().count()).sum::<usize>() > 60);
    for (day, page) in days.iter().zip(all) {
        assert_eq!(page, b.page(*day).unwrap());
    }
}
