//! Наборы: что куда встаёт, одним ли действием и как набор меняют.

mod common;
use common::*;
use doska_core::book::Book;
use doska_core::clock::Clock;
use doska_core::edit::Desk;
use doska_core::records::{Ink, Kind};
use doska_core::sets::{Edge, NewSet, SetLine, TRIP};
use doska_core::Store;

fn step(text: &str, from: Edge, shift: i16) -> SetLine {
    SetLine { text: text.into(), from, shift, ..SetLine::default() }
}

/// План словами: «25.12 Купить билеты»; `<` — день прошёл, `-` — не предлагаем.
fn plan(st: &Store, c: &Clock, set: &str, first: &str, last: &str) -> Vec<String> {
    let day = |d: doska_core::Date| d.strftime("%d.%m").to_string();
    let one = |p: doska_core::sets::Planned| {
        let until = p.until.map_or(String::new(), |u| format!("–{}", day(u)));
        let time = p.time.map_or(String::new(), |t| format!(" {t}"));
        format!("{}{}{}{until}{time} {}", if p.on { "" } else { "-" }, if p.late { "<" } else { "" }, day(p.day), p.text)
    };
    Book::new(st, c).plan(set, d(first), d(last)).unwrap().into_iter().map(one).collect()
}

fn names(st: &Store, c: &Clock) -> Vec<String> {
    Book::new(st, c).sets().unwrap().list.into_iter().map(|s| s.name).collect()
}

#[test]
fn a_trip_is_put_on_its_days() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    assert_eq!(names(&st, &c), ["Командировка"]);
    assert_eq!(plan(&st, &c, TRIP, "2026-12-28", "2026-12-30"), ["25.12 Купить билеты", "27.12 Собрать вещи", "28.12–30.12 Командировка", "31.12 Отчёт по командировке"]);

    add(&mut st, &c, line(1, "2026-12-25", "Кино"));
    let (change, n) = Desk::new(&mut st, &c).place_set(TRIP, d("2026-12-28"), d("2026-12-30"), Some("Командировка в Тюмень"), &[]).unwrap();
    assert_eq!(n, 4);
    assert_eq!(words(&page(&st, &c, "2026-12-25")), ["Кино", "Купить билеты"]);
    let span = page(&st, &c, "2026-12-29").spans.remove(0);
    assert_eq!((span.text.as_str(), span.kind, span.ink, span.day, span.until), ("Командировка в Тюмень", Kind::Event, Ink::Work, Some(d("2026-12-28")), Some(d("2026-12-30"))));
    assert_eq!(words(&page(&st, &c, "2026-12-31")), ["Отчёт по командировке"]);
    // «Вернуть» — всё разом.
    Desk::new(&mut st, &c).undo(&change).unwrap();
    assert_eq!(words(&page(&st, &c, "2026-12-25")), ["Кино"]);
    assert!(words(&page(&st, &c, "2026-12-29")).is_empty() && words(&page(&st, &c, "2026-12-31")).is_empty());

    // На один день: событие без последнего дня; лишнее не ставится.
    let (_, n) = Desk::new(&mut st, &c).place_set(TRIP, d("2027-01-12"), d("2027-01-12"), None, &[1]).unwrap();
    assert_eq!(n, 3);
    let trip = page(&st, &c, "2027-01-12").rest.remove(0);
    assert_eq!((trip.text.as_str(), trip.until), ("Командировка", None));
    assert!(words(&page(&st, &c, "2027-01-11")).is_empty(), "вещи сказали не ставить");
    assert!(Desk::new(&mut st, &c).place_set(TRIP, d("2026-12-28"), d("2028-12-28"), None, &[]).is_err());
}

/// День дела уже прошёл — оно встаёт на сегодня; если уже уехали, билеты и вещи не предлагаются.
#[test]
fn what_is_late_goes_to_today() {
    let tmp = Tmp::new();
    let (st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    assert_eq!(plan(&st, &c, TRIP, "2026-12-25", "2026-12-26"), ["<24.12 Купить билеты", "24.12 Собрать вещи", "25.12–26.12 Командировка", "27.12 Отчёт по командировке"]);
    assert_eq!(plan(&st, &c, TRIP, "2026-12-22", "2026-12-28"), ["22.12–28.12 Командировка", "-<24.12 Купить билеты", "-<24.12 Собрать вещи", "29.12 Отчёт по командировке"]);
    assert_eq!(plan(&st, &c, TRIP, "2026-12-14", "2026-12-16")[1..], ["-<24.12 Купить билеты", "-<24.12 Собрать вещи", "<24.12 Отчёт по командировке"]);
}

#[test]
fn own_sets_are_written_changed_and_removed() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let guests = NewSet { name: " Гости ".into(), lines: vec![step("в 18:00 продукты на час #дом", Edge::First, -1), step("  ", Edge::First, 0), step("встретить 25.12", Edge::First, 0)], ..NewSet::default() };
    Desk::new(&mut st, &c).save_set(&id(1), guests.clone()).unwrap();
    assert_eq!(names(&st, &c), ["Командировка", "Гости"]);
    let sets = Book::new(&st, &c).sets().unwrap();
    assert_eq!((sets.list[1].long, sets.list[1].lines.len()), (false, 2), "последний день не нужен, пустая строка не записалась");
    // Время и метки понимаются из текста, а чужая дата остаётся словами. Последнего дня у набора нет.
    assert_eq!(plan(&st, &c, &id(1), "2026-12-31", "2027-01-08"), ["30.12 18:00 продукты", "31.12 встретить 25.12"]);
    Desk::new(&mut st, &c).place_set(&id(1), d("2026-12-31"), d("2026-12-31"), None, &[]).unwrap();
    let shop = page(&st, &c, "2026-12-30").rest.remove(0);
    assert_eq!((shop.dur, shop.tags.join(" "), shop.ink), (Some(60), "дом".into(), Ink::Own));

    // Правка остаётся на своём месте в списке.
    Desk::new(&mut st, &c).save_set(&id(2), NewSet { name: "Отпуск".into(), event: Some("Отпуск".into()), ..NewSet::default() }).unwrap();
    Desk::new(&mut st, &c).save_set(&id(1), NewSet { name: "Гости дома".into(), ..guests.clone() }).unwrap();
    assert_eq!(names(&st, &c), ["Командировка", "Гости дома", "Отпуск"]);
    let gone = Desk::new(&mut st, &c).remove_set(&id(1)).unwrap();
    assert_eq!(names(&st, &c), ["Командировка", "Отпуск"]);
    assert_eq!(words(&page(&st, &c, "2026-12-30")), ["продукты"], "поставленное остаётся");
    Desk::new(&mut st, &c).undo(&gone).unwrap();
    assert_eq!(names(&st, &c), ["Командировка", "Гости дома", "Отпуск"]);

    let mut bad = |id: &str, new: NewSet| Desk::new(&mut st, &c).save_set(id, new).unwrap_err();
    assert_eq!(bad(&id(3), NewSet { name: " ".into(), ..guests.clone() }), "Назовите набор");
    assert_eq!(bad(&id(3), NewSet { name: "Пустой".into(), ..NewSet::default() }), "В наборе пока нет ни одного дела");
    assert_eq!(bad("моё", guests), "неверный номер набора");
}

/// Готовый набор меняют и убирают, как свой, — на обоих устройствах.
#[test]
fn the_ready_set_can_be_changed_and_removed() {
    let tmp = Tmp::new();
    let (mut a, mut b, c) = (tmp.store("aaaa"), tmp.store("bbbb"), Clock::at(NOON, 0));
    let trip = NewSet { name: "Командировка".into(), ink: Ink::Work, event: Some("В пути".into()), lines: vec![step("Билеты", Edge::First, -7)] };
    Desk::new(&mut a, &c).save_set(TRIP, trip).unwrap();
    sync(&mut a, &mut b);
    assert_eq!(plan(&b, &c, TRIP, "2027-01-12", "2027-01-14"), ["05.01 Билеты", "12.01–14.01 В пути"]);
    Desk::new(&mut b, &c).remove_set(TRIP).unwrap();
    sync(&mut a, &mut b);
    let sets = Book::new(&a, &c).sets().unwrap();
    assert!(sets.list.is_empty() && sets.trip_off);
    assert!(Desk::new(&mut a, &c).place_set(TRIP, d("2027-01-12"), d("2027-01-14"), None, &[]).is_err());
    Desk::new(&mut a, &c).restore_trip().unwrap();
    assert_eq!(plan(&a, &c, TRIP, "2027-01-12", "2027-01-14").len(), 4, "вернулась такой, какой была сначала");
}
