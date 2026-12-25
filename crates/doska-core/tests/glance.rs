//! Что видно в виджетах. Случаи 17 и 18 — из таблицы «Трудные случаи» в docs/plan.md: полночь и PIN-код.

mod common;
use common::*;
use doska_core::book::Book;
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine};
use doska_core::glance::{glance, Glance};
use doska_core::habits::{Amount, NewHabit};
use doska_core::records::{Goal, Kind, Often, State};
use doska_core::remind::{act, Act};
use doska_core::Store;

const DAY: &str = "2026-12-24";

fn clock(at: &str) -> Clock {
    Clock::at(&format!("2026-12-24T{at}[Europe/Moscow]"), 0)
}

/// Какие виджеты стоят.
fn placed() -> Vec<String> {
    vec!["day".into(), "next".into()]
}

fn see(st: &Store, at: &str) -> Glance {
    glance(&Book::new(st, &clock(at)), false, None, &placed()).unwrap().0
}

fn rows(g: &Glance) -> Vec<&str> {
    g.lines.iter().map(|l| l.text.as_str()).collect()
}

fn mark(st: &mut Store, n: u32) {
    Desk::new(st, &clock("12:00")).mark(&id(n), Some(State::Done)).unwrap();
}

fn day(st: &mut Store) {
    let c = clock("08:00");
    add(st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-26")), ..line(1, "2026-12-23", "Дежурство") });
    add(st, &c, NewLine { top: true, ..line(2, DAY, "Сдать отчёт") });
    add(st, &c, at(3, DAY, "09:30", "Созвон"));
    add(st, &c, NewLine { kind: Kind::Event, dur: Some(90), ..at(4, DAY, "11:00", "Совещание") });
    add(st, &c, NewLine { dur: Some(30), ..at(5, DAY, "16:00", "Забрать посылку") });
    add(st, &c, line(6, "2026-12-25", "Завтрашнее"));
    add(st, &c, line(7, DAY, "Перенесённое"));
    send(st, &c, 7, Some("2026-12-25"));
}

#[test]
fn what_is_ahead_comes_first() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    day(&mut st);
    let g = see(&st, "09:00");
    assert_eq!(rows(&g), ["Дежурство", "Сдать отчёт", "Созвон", "Совещание", "Забрать посылку"]);
    assert_eq!((g.date.replace('\u{a0}', " "), g.sub.as_str(), g.left.as_str()), ("24 декабря".to_string(), "четверг, сделано 0 из 3", "осталось 3"));
    assert_eq!((g.month, g.number, g.weekday, g.cover.as_str()), ("декабрь", 24, "четверг", "Осталось 3 дела"));
    let next = g.next.unwrap();
    assert_eq!((next.time.as_str(), next.text.as_str(), next.wait.replace('\u{a0}', " ")), ("9:30", "Созвон", "через 30 мин".to_string()));
    // Созвон прошёл и не отмечен — часы красные; сделанное и прошедшее событие — внизу.
    mark(&mut st, 2);
    let g = see(&st, "13:00");
    assert_eq!(rows(&g), ["Дежурство", "Созвон", "Забрать посылку", "Сдать отчёт", "Совещание"]);
    assert_eq!(g.lines.iter().filter(|l| l.late).map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Созвон"]);
    assert_eq!(g.lines[1].said, "9:30, Созвон, личное, время прошло");
    assert_eq!((g.lines[3].said.as_str(), g.lines[0].time.clone()), ("Сдать отчёт, личное, главное, сделано", None));
}

/// Отмеченное в виджете стоит, где стояло, пока виджет не обновится сам.
#[test]
fn a_mark_does_not_move_the_line() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    day(&mut st);
    let c = clock("09:00");
    let (_, order) = glance(&Book::new(&st, &c), false, None, &placed()).unwrap();
    mark(&mut st, 2);
    let (g, same) = glance(&Book::new(&st, &c), false, Some(&order), &placed()).unwrap();
    assert_eq!((rows(&g)[1], same == order), ("Сдать отчёт", true));
    // Новое дело — в конце, пока порядок прежний.
    add(&mut st, &c, line(8, DAY, "Новое"));
    assert_eq!(rows(&glance(&Book::new(&st, &c), false, Some(&order), &placed()).unwrap().0).last(), Some(&"Новое"));
}

#[test]
fn it_knows_when_it_gets_old() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    let after = |st: &Store, at: &str| see(st, at).until - clock(at).now.as_second();
    // Пустой день живёт до полуночи.
    assert_eq!(after(&st, "23:00"), 3600);
    assert_eq!((see(&st, "23:00").left.as_str(), see(&st, "23:00").sub.as_str()), ("дел нет", "четверг"));
    add(&mut st, &clock("08:00"), NewLine { dur: Some(30), ..at(1, DAY, "16:00", "Забрать посылку") });
    // «через 37 мин» → «через 35 мин»
    assert_eq!(after(&st, "15:23"), 120);
    assert_eq!(after(&st, "15:23:40"), 80);
    // Идёт: станет красным, когда кончится его полчаса.
    assert_eq!((see(&st, "16:05").next, after(&st, "16:05")), (None, 26 * 60));
    // Без «Дальше» подпись «через …» никому не нужна, а без «Дня» — и красные часы: ждать до полуночи.
    let only = |names: &[&str], at: &str| {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        glance(&Book::new(&st, &clock(at)), false, None, &names).unwrap().0.until - clock(at).now.as_second()
    };
    assert_eq!((only(&["day"], "15:23"), only(&["date"], "15:23")), (68 * 60, 8 * 3600 + 37 * 60));
    // Следующий день: число другое, на странице пусто.
    let next = Clock::at("2026-12-25T00:00:01[Europe/Moscow]", 0);
    let g = glance(&Book::new(&st, &next), false, None, &placed()).unwrap().0;
    assert_eq!((g.number, g.weekday, g.lines.len()), (25, "пятница", 0));
}

#[test]
fn the_week_has_dots_and_lanes() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    day(&mut st);
    mark(&mut st, 2);
    let g = see(&st, "09:00");
    assert_eq!(g.week.iter().map(|c| c.number).collect::<Vec<_>>(), [21, 22, 23, 24, 25, 26, 27]);
    assert_eq!(g.week.iter().map(|c| c.dots.len()).collect::<Vec<_>>(), [0, 0, 0, 4, 2, 0, 0]);
    assert_eq!((g.week[3].today, g.week[3].dots.last().unwrap().done, g.week[5].off), (true, true, true));
    assert_eq!(g.week[4].said.replace('\u{a0}', " "), "25 декабря, 2 дела");
    assert_eq!((g.lanes.len(), g.lanes[0].from, g.lanes[0].to), (1, 2, 5));
}

#[test]
fn a_pin_code_leaves_only_numbers() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    day(&mut st);
    let g = glance(&Book::new(&st, &clock("09:00")), true, None, &placed()).unwrap().0;
    assert_eq!((g.hidden, g.lines.len(), g.cover.as_str(), g.next.as_ref().unwrap().time.as_str()), (true, 0, "Осталось 3 дела", "9:30"));
    let all = serde_json::to_string(&g).unwrap();
    for word in ["Дежурство", "Созвон", "отчёт", "посылку", "Завтрашнее"] {
        assert!(!all.contains(word), "{word} видно");
    }
}

/// Виджет «Привычки»: клетки сегодняшнего дня с одним числом рядом; нажали — отмечена или прибавился шаг.
#[test]
fn habits_have_their_own_widget() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    let mut save = |n: u32, text: &str, often: Often, goal: Option<Goal>| Desk::new(&mut st, &c).habit_save(&id(n), NewHabit { text: text.into(), ink: Default::default(), often, remind: None, goal }).unwrap();
    save(1, "Зарядка", Often::default(), None);
    save(2, "Читать", Often::default(), Some(Goal { n: 20, unit: "страниц".into(), step: 5 }));
    save(3, "Бег", Often::Times { times: 4 }, None);
    save(4, "Английский", Often::Days { days: vec![1, 3, 5] }, None);
    for (n, day) in [(1, "2026-12-22"), (1, "2026-12-23"), (3, "2026-12-21"), (3, "2026-12-22")] {
        Desk::new(&mut st, &c).habit_mark(&id(n), d(day), Amount::Exact { n: 1 }).unwrap();
    }
    let see = |st: &Store, hidden: bool| glance(&Book::new(st, &c), hidden, None, &["habits".into()]).unwrap().0;
    let tiles = |g: &Glance| g.habits.iter().map(|h| (h.text.clone(), h.on, h.part, h.extra.clone(), h.run)).collect::<Vec<_>>();
    let g = see(&st, false);
    assert_eq!(tiles(&g), [("Зарядка".into(), false, 0.0, "2".into(), true), ("Читать".into(), false, 0.0, "0/20".into(), false), ("Бег".to_string(), false, 0.0, "2/4".to_string(), false)]);
    assert_eq!((g.habits_sub.as_str(), g.habits[0].said.as_str(), g.habits[1].said.as_str()), ("отмечено 0 из 3", "Зарядка, не отмечено, 2 дня подряд", "Читать, 0 из 20 страниц"));
    for n in [1, 2, 3] {
        assert_eq!(act(&mut st, &c, &Act::Habit { id: id(n) }).unwrap(), None);
    }
    let g = see(&st, false);
    assert_eq!(tiles(&g), [("Читать".into(), false, 0.25, "5/20".into(), false), ("Зарядка".into(), true, 1.0, "3".into(), true), ("Бег".to_string(), true, 1.0, "3/4".to_string(), false)]);
    assert_eq!(g.habits_sub, "отмечено 2 из 3");
    // Отмеченные уходят вниз, но не из-под пальца: пока виджет не обновился сам, они на месте.
    let (_, order) = glance(&Book::new(&st, &c), false, None, &["habits".into()]).unwrap();
    assert_eq!(order, [id(2), id(1), id(3)]);
    let still = glance(&Book::new(&st, &c), false, Some(&[id(1), id(2), id(3)]), &["habits".into()]).unwrap().0;
    assert_eq!(still.habits.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["Зарядка", "Читать", "Бег"]);
    // Нажали ещё раз — отметка снята.
    act(&mut st, &c, &Act::Habit { id: id(1) }).unwrap();
    assert!(!see(&st, false).habits[0].on);
    // С PIN-кодом — только числа; нет такого виджета — и не читается.
    let g = see(&st, true);
    assert_eq!((g.habits.len(), g.habits_sub.as_str()), (0, "отмечено 1 из 3"));
    assert!(!serde_json::to_string(&g).unwrap().contains("Зарядка"));
    assert_eq!(glance(&Book::new(&st, &c), false, None, &placed()).unwrap().0.habits, []);
}
