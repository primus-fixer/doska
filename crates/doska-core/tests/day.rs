//! Страница дня целиком: записи в настоящей базе, два устройства, часы в разных городах. Номера «случай N» — из таблицы
//! «Трудные случаи» в docs/plan.md.

use doska_core::book::{Book, Line, Page, LONG};
use doska_core::clock::{Clock, Hm};
use doska_core::edit::{Change, Desk, History, NewLine, Patch, Spot};
use doska_core::records::{Ink, Kind, State};
use doska_core::Store;
use jiff::civil::Date;
use std::path::PathBuf;

const NOON: &str = "2026-12-24T12:40[Europe/Moscow]";

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        let d = std::env::temp_dir().join(format!("doska-day-{}", doska_core::new_id().unwrap()));
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    fn store(&self, device: &str) -> Store {
        doska_core::open(&self.0.join(format!("{device}.db")), &[9u8; 32], device).unwrap()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn d(s: &str) -> Date {
    s.parse().unwrap()
}

fn hm(s: &str) -> Hm {
    Hm::parse(s).unwrap()
}

/// Номер строки для проверок: 1 → «0000000000000001».
fn id(n: u32) -> String {
    format!("{n:016x}")
}

fn line(n: u32, day: &str, text: &str) -> NewLine {
    NewLine { id: id(n), day: Some(d(day)), text: text.into(), ..NewLine::default() }
}

fn at(n: u32, day: &str, time: &str, text: &str) -> NewLine {
    NewLine { time: Some(hm(time)), ..line(n, day, text) }
}

fn add(st: &mut Store, c: &Clock, new: NewLine) -> Change {
    Desk::new(st, c).add(new).unwrap()
}

fn page(st: &Store, c: &Clock, day: &str) -> Page {
    Book::new(st, c).page(Some(d(day))).unwrap()
}

fn words(p: &Page) -> Vec<&str> {
    p.lines().map(|l| l.text.as_str()).collect()
}

fn find(p: &Page, n: u32) -> &Line {
    p.lines().find(|l| l.id == id(n)).unwrap_or_else(|| panic!("строки {n} на странице нет"))
}

fn send(st: &mut Store, c: &Clock, n: u32, day: Option<&str>) -> Change {
    Desk::new(st, c).send(&[id(n)], day.map(d), &Spot::Keep).unwrap()
}

/// Обмен в обе стороны.
fn sync(a: &mut Store, b: &mut Store) {
    let to_b = a.events_missing(&b.versions().unwrap()).unwrap();
    let to_a = b.events_missing(&a.versions().unwrap()).unwrap();
    b.apply_remote(&to_b).unwrap();
    a.apply_remote(&to_a).unwrap();
}

#[test]
fn a_page_keeps_the_order_and_the_clock() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    add(&mut st, &c, line(1, day, "Согласовать спецификацию"));
    add(&mut st, &c, at(2, day, "16:00", "Забрать посылку"));
    add(&mut st, &c, line(3, day, "Ответить про кабель"));
    add(&mut st, &c, at(4, day, "9:30", "Созвон"));
    // Дела со временем стоят по часам на своих двух местах, остальные — где написаны.
    assert_eq!(words(&page(&st, &c, day)), ["Согласовать спецификацию", "Созвон", "Ответить про кабель", "Забрать посылку"]);
    // Enter после первой строки — новая сразу за ней.
    add(&mut st, &c, NewLine { after: Some(id(1)), ..line(5, day, "Позвонить монтажникам") });
    assert_eq!(words(&page(&st, &c, day)), ["Согласовать спецификацию", "Позвонить монтажникам", "Созвон", "Ответить про кабель", "Забрать посылку"]);
    // Перестановка меняет одну запись.
    let before = st.event_count().unwrap();
    Desk::new(&mut st, &c).send(&[id(3)], Some(d(day)), &Spot::Before(id(1))).unwrap();
    assert_eq!(st.event_count().unwrap() - before, 1);
    assert_eq!(words(&page(&st, &c, day))[0], "Ответить про кабель");
    // Пустая строка не записывается, лишние пробелы и переводы строки — тоже.
    assert!(add(&mut st, &c, line(6, day, "  \n ")).is_empty());
    add(&mut st, &c, line(7, day, " Купить\nхлеб "));
    assert_eq!(find(&page(&st, &c, day), 7).text, "Купить хлеб");
    // Соседние страницы — чистые.
    assert!(words(&page(&st, &c, "2026-12-25")).is_empty());
}

#[test]
fn events_for_several_days_stand_on_every_page() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let trip = NewLine { kind: Kind::Event, ink: Ink::Work, until: Some(d("2026-12-30")), ..line(1, "2026-12-28", "Командировка") };
    add(&mut st, &c, trip);
    for (day, there) in [("2026-12-27", false), ("2026-12-28", true), ("2026-12-29", true), ("2026-12-30", true), ("2026-12-31", false)] {
        assert_eq!(!page(&st, &c, day).spans.is_empty(), there, "{day}");
    }
    // Перенесли начало — конец сдвинулся вместе с ним.
    send(&mut st, &c, 1, Some("2027-01-11"));
    let p = page(&st, &c, "2027-01-13");
    assert_eq!((p.spans[0].day, p.spans[0].until), (Some(d("2027-01-11")), Some(d("2027-01-13"))));
    // Стало делом — на один день.
    Desk::new(&mut st, &c).change(&id(1), &Patch { kind: Some(Kind::Task), ..Patch::default() }).unwrap();
    assert!(words(&page(&st, &c, "2027-01-13")).is_empty());
    assert_eq!(words(&page(&st, &c, "2027-01-11")), ["Командировка"]);
    let days = Book::new(&st, &c).days(d("2027-01-11"), d("2027-01-12")).unwrap();
    assert_eq!(days.iter().map(|s| s.dots.len()).collect::<Vec<_>>(), [1, 0]);
}

/// Случай 1. Полночь прошла, страница открыта: отметка ложится на ту страницу, где строка.
#[test]
fn a_mark_after_midnight_stays_on_its_page() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    add(&mut st, &Clock::at(NOON, 0), line(1, "2026-12-24", "Собрать вещи"));
    let night = Clock::at("2026-12-25T00:10[Europe/Moscow]", 0);
    assert_eq!(night.today(), d("2026-12-25"));
    Desk::new(&mut st, &night).mark(&id(1), Some(State::Done)).unwrap();
    assert_eq!(find(&page(&st, &night, "2026-12-24"), 1).state, Some(State::Done));
    assert!(words(&page(&st, &night, "2026-12-25")).is_empty());
    let mark: serde_json::Value = st.get("mark", &id(1)).unwrap().unwrap();
    assert_eq!((mark["day"].as_str(), mark["at"].as_str()), (Some("2026-12-25"), Some("2026-12-25T00:10:00+03:00[Europe/Moscow]")));
    // Ещё раз — отметки нет.
    Desk::new(&mut st, &night).mark(&id(1), None).unwrap();
    assert_eq!(find(&page(&st, &night, "2026-12-24"), 1).state, None);
}

/// Случай 2. Другой город: «в 15:00» осталось 15:00, «10:00 по Москве» пересчитано.
#[test]
fn another_city_moves_only_calls_tied_to_a_zone() {
    let dir = Tmp::new();
    let (mut st, home) = (dir.store("a"), Clock::at(NOON, 0));
    let msk = |n, time| NewLine { zone: Some("Europe/Moscow".into()), ..at(n, "2026-12-29", time, "Созвон") };
    add(&mut st, &home, at(1, "2026-12-29", "15:00", "Обед с заказчиком"));
    add(&mut st, &home, msk(2, "10:00"));
    add(&mut st, &home, msk(3, "23:00"));
    let ekb = Clock::at("2026-12-28T20:00[Asia/Yekaterinburg]", 0);
    let p = page(&st, &ekb, "2026-12-29");
    assert_eq!(find(&p, 1).time, Some(hm("15:00")));
    assert_eq!((find(&p, 2).time, find(&p, 2).zoned.as_ref().unwrap().time), (Some(hm("12:00")), hm("10:00")));
    // 23:00 по Москве в Екатеринбурге — час ночи, это уже следующая страница.
    assert!(p.lines().all(|l| l.id != id(3)));
    let next = page(&st, &ekb, "2026-12-30");
    assert_eq!((find(&next, 3).day, find(&next, 3).time), (Some(d("2026-12-30")), Some(hm("1:00"))));
    // Перенесли его там на день позже — на месте остались и часы, и пояс.
    send(&mut st, &ekb, 3, Some("2026-12-31"));
    let z = find(&page(&st, &ekb, "2026-12-31"), 3).zoned.clone().unwrap();
    assert_eq!((z.day, z.time, z.zone.as_str()), (Some(d("2026-12-30")), hm("23:00"), "Europe/Moscow"));
    // Вернулись домой: всё стоит по-прежнему.
    assert_eq!(find(&page(&st, &home, "2026-12-29"), 2).time, Some(hm("10:00")));
    assert_eq!(find(&page(&st, &home, "2026-12-30"), 3).time, Some(hm("23:00")));
    assert!(Desk::new(&mut st, &home).change(&id(1), &Patch { zone: Some(Some("Луна/Море".into())), ..Patch::default() }).is_err());
    // Время убрали — пояс ни к чему.
    Desk::new(&mut st, &home).change(&id(2), &Patch { time: Some(None), ..Patch::default() }).unwrap();
    assert_eq!(find(&page(&st, &home, "2026-12-29"), 2).zoned, None);
}

/// Случай 3. Перелёт на запад: вчера снова сегодня. Страница дня одна, полоска второй раз не появляется.
#[test]
fn flying_west_does_not_ask_about_leftovers_twice() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    add(&mut st, &Clock::at(NOON, 0), line(1, "2026-12-24", "Позвонить в автосервис"));
    add(&mut st, &Clock::at(NOON, 0), line(2, "2026-12-24", "Оплатить интернет"));
    let morning = Clock::at("2026-12-25T00:30[Europe/Moscow]", 0);
    assert_eq!(Book::new(&st, &morning).leftovers().unwrap().len(), 2);
    // Одно — на сегодня, второе оставлено на старой странице.
    send(&mut st, &morning, 1, Some("2026-12-25"));
    let settled = Desk::new(&mut st, &morning).settle().unwrap();
    assert!(Book::new(&st, &morning).leftovers().unwrap().is_empty());
    // Прилетели в Лондон: там ещё 24-е.
    let west = Clock::at("2026-12-24T22:00[Europe/London]", 0);
    assert_eq!(west.today(), d("2026-12-24"));
    assert!(Book::new(&st, &west).leftovers().unwrap().is_empty());
    let p = page(&st, &west, "2026-12-24");
    assert_eq!(words(&p).len(), 2, "страница та же: след и оставленное дело");
    // И когда 25-е наступает второй раз — тоже.
    let again = Clock::at("2026-12-25T08:00[Europe/London]", 0);
    assert!(Book::new(&st, &again).leftovers().unwrap().is_empty());
    // «Оставить на старых страницах» можно вернуть: полоска появится снова.
    Desk::new(&mut st, &again).undo(&settled).unwrap();
    assert_eq!(Book::new(&st, &again).leftovers().unwrap().len(), 1);
}

/// Случай 4. Текст правили на телефоне, отметили и переставили на компьютере: сохранились все три правки.
#[test]
fn edits_on_two_devices_do_not_fight() {
    let dir = Tmp::new();
    let (mut phone, mut desk, c) = (dir.store("phone"), dir.store("desk"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    add(&mut phone, &c, line(1, day, "Отправить акты"));
    add(&mut phone, &c, line(2, day, "Выбрать подарки"));
    sync(&mut phone, &mut desk);
    Desk::new(&mut phone, &c).change(&id(2), &Patch { text: Some("Выбрать подарки детям".into()), ..Patch::default() }).unwrap();
    Desk::new(&mut desk, &c).mark(&id(2), Some(State::Done)).unwrap();
    Desk::new(&mut desk, &c).send(&[id(2)], Some(d(day)), &Spot::Before(id(1))).unwrap();
    sync(&mut phone, &mut desk);
    let (a, b) = (page(&phone, &c, day), page(&desk, &c, day));
    assert_eq!(a, b, "на обоих устройствах одно и то же");
    assert_eq!(words(&a), ["Выбрать подарки детям", "Отправить акты"]);
    assert_eq!(a.rest[0].state, Some(State::Done));
}

/// Случай 5. Главные дела выбрали на обоих устройствах: их не больше трёх.
#[test]
fn three_main_lines_at_most() {
    let dir = Tmp::new();
    let (mut a, mut b, c) = (dir.store("a"), dir.store("b"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    for n in 1..=6 {
        add(&mut a, &c, line(n, day, &format!("Дело {n}")));
    }
    sync(&mut a, &mut b);
    for n in 1..=3 {
        Desk::new(&mut a, &c).star(&id(n), true).unwrap();
        Desk::new(&mut b, &c).star(&id(n + 3), true).unwrap();
    }
    let e = Desk::new(&mut a, &c).star(&id(4), true).unwrap_err();
    assert!(e.contains("не больше трёх"), "{e}");
    sync(&mut a, &mut b);
    let p = page(&a, &c, day);
    assert_eq!(p, page(&b, &c, day));
    assert_eq!(p.top.len(), 3);
    assert_eq!(p.lines().count(), 6);
    // Главное сняли — место освободилось.
    let first = p.top[0].id.clone();
    Desk::new(&mut a, &c).star(&first, false).unwrap();
    let free = page(&a, &c, day).rest[0].id.clone();
    Desk::new(&mut a, &c).star(&free, true).unwrap();
    // Удалили главное — тоже.
    let main = page(&a, &c, day).top[1].id.clone();
    Desk::new(&mut a, &c).remove(&main).unwrap();
    let next = page(&a, &c, day).rest[0].id.clone();
    Desk::new(&mut a, &c).star(&next, true).unwrap();
    assert_eq!(page(&a, &c, day).top.len(), 3);
}

#[test]
fn moving_leaves_a_trace_on_old_pages() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, line(1, "2026-12-23", "Проверить смету"));
    add(&mut st, &c, at(2, "2026-12-23", "10:00", "Заказать пропуск"));
    add(&mut st, &c, line(3, "2026-12-23", "Оплатить интернет"));
    Desk::new(&mut st, &c).star(&id(2), true).unwrap();
    send(&mut st, &c, 2, Some("2026-12-26"));
    // На старой странице — след на том же месте и с тем же временем; на новой дело осталось главным.
    let old = page(&st, &c, "2026-12-23");
    assert_eq!(words(&old), ["Проверить смету", "Заказать пропуск", "Оплатить интернет"]);
    let t = find(&old, 2);
    assert_eq!((t.moved.unwrap().to, t.time, t.top), (Some(d("2026-12-26")), Some(hm("10:00")), 0));
    assert_eq!(old.done(), (0, 2), "след — не дело");
    let new = page(&st, &c, "2026-12-26");
    assert_eq!((new.top.len(), new.top[0].time), (1, Some(hm("10:00"))));
    // Перенесли ещё дальше: с будущей страницы следа нет, а старый ведёт туда, где дело теперь.
    send(&mut st, &c, 2, Some("2026-12-28"));
    assert!(words(&page(&st, &c, "2026-12-26")).is_empty());
    assert_eq!(find(&page(&st, &c, "2026-12-23"), 2).moved.unwrap().to, Some(d("2026-12-28")));
    // Вернули на ту же страницу — след исчез, строка одна.
    send(&mut st, &c, 2, Some("2026-12-23"));
    let back = page(&st, &c, "2026-12-23");
    assert_eq!(back.lines().filter(|l| l.id == id(2)).count(), 1);
    assert_eq!(find(&back, 2).moved, None);
    // «Когда-нибудь» — без времени; след остаётся.
    send(&mut st, &c, 2, None);
    let someday = Book::new(&st, &c).page(None).unwrap();
    assert_eq!((words(&someday), someday.rest[0].time), (vec!["Заказать пропуск"], None));
    assert_eq!(find(&page(&st, &c, "2026-12-23"), 2).moved.unwrap().to, None);
    // Сделанное переезжает без следа, след можно убрать, а удалённое дело забирает его с собой.
    Desk::new(&mut st, &c).mark(&id(3), Some(State::Done)).unwrap();
    send(&mut st, &c, 3, Some("2026-12-24"));
    assert_eq!(words(&page(&st, &c, "2026-12-23")), ["Проверить смету", "Заказать пропуск"]);
    send(&mut st, &c, 1, Some("2026-12-24"));
    Desk::new(&mut st, &c).untrace(&id(1), d("2026-12-23")).unwrap();
    Desk::new(&mut st, &c).remove(&id(2)).unwrap();
    assert!(words(&page(&st, &c, "2026-12-23")).is_empty());
}

#[test]
fn leftovers_come_from_all_past_pages() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, line(1, "2026-12-23", "Позже"));
    add(&mut st, &c, line(2, "2026-12-20", "Раньше"));
    add(&mut st, &c, line(3, "2026-12-23", "Сделано"));
    add(&mut st, &c, NewLine { kind: Kind::Note, ..line(4, "2026-12-23", "Заметка") });
    add(&mut st, &c, line(5, "2026-12-24", "Сегодняшнее"));
    add(&mut st, &c, line(6, "2026-12-22", "Удалено"));
    Desk::new(&mut st, &c).mark(&id(3), Some(State::Dropped)).unwrap();
    Desk::new(&mut st, &c).remove(&id(6)).unwrap();
    let left = Book::new(&st, &c).leftovers().unwrap();
    assert_eq!(left.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Раньше", "Позже"]);
    // «Все на сегодня»: ложатся вниз страницы в том же порядке, одним действием.
    let ids: Vec<String> = left.into_iter().map(|l| l.id).collect();
    let all = Desk::new(&mut st, &c).send(&ids, Some(d("2026-12-24")), &Spot::End).unwrap();
    assert_eq!(words(&page(&st, &c, "2026-12-24")), ["Сегодняшнее", "Раньше", "Позже"]);
    assert!(Book::new(&st, &c).leftovers().unwrap().is_empty());
    Desk::new(&mut st, &c).undo(&all).unwrap();
    assert_eq!(Book::new(&st, &c).leftovers().unwrap().len(), 2);
    assert_eq!(words(&page(&st, &c, "2026-12-24")), ["Сегодняшнее"]);
    assert_eq!(find(&page(&st, &c, "2026-12-23"), 1).moved, None, "следа не осталось");
}

#[test]
fn undo_returns_only_what_nobody_touched_since() {
    let dir = Tmp::new();
    let (mut phone, mut desk, c) = (dir.store("phone"), dir.store("desk"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    add(&mut phone, &c, line(1, day, "Каток"));
    sync(&mut phone, &mut desk);
    // Удалили на телефоне, вернули.
    let gone = Desk::new(&mut phone, &c).remove(&id(1)).unwrap();
    assert!(words(&page(&phone, &c, day)).is_empty());
    assert_eq!(Book::new(&phone, &c).deleted().unwrap()[0].text, "Каток");
    Desk::new(&mut phone, &c).undo(&gone).unwrap();
    assert_eq!(words(&page(&phone, &c, day)), ["Каток"]);
    // Поправили текст и время; после этого текст поправили на компьютере — отмена вернёт только время.
    let patch = Patch { text: Some("Каток с Костей".into()), time: Some(Some(hm("19:00"))), ..Patch::default() };
    let edit = Desk::new(&mut phone, &c).change(&id(1), &patch).unwrap();
    sync(&mut phone, &mut desk);
    Desk::new(&mut desk, &c).change(&id(1), &Patch { text: Some("Каток с Леной".into()), ..Patch::default() }).unwrap();
    sync(&mut phone, &mut desk);
    let undone = Desk::new(&mut phone, &c).undo(&edit).unwrap();
    let l = find(&page(&phone, &c, day), 1).clone();
    assert_eq!((l.text.as_str(), l.time), ("Каток с Леной", None));
    // Отмену тоже можно отменить.
    Desk::new(&mut phone, &c).undo(&undone).unwrap();
    assert_eq!(find(&page(&phone, &c, day), 1).time, Some(hm("19:00")));
}

#[test]
fn history_folds_the_saves_of_one_line() {
    let dir = Tmp::new();
    let (mut st, c, mut history) = (dir.store("a"), Clock::at(NOON, 0), History::default());
    let day = "2026-12-24";
    let first = history.push(add(&mut st, &c, line(1, day, "Планёрка")), None).unwrap();
    // Строку пишут с остановками: три сохранения — одно действие.
    let new = history.push(add(&mut st, &c, line(2, day, "Отп")), Some("line-2"));
    for t in ["Отправить", "Отправить смету"] {
        let ch = Desk::new(&mut st, &c).change(&id(2), &Patch { text: Some(t.into()), ..Patch::default() }).unwrap();
        assert_eq!(history.push(ch, Some("line-2")), new);
    }
    assert_eq!(history.push(Change::default(), None), None);
    let last = history.take(None).unwrap();
    Desk::new(&mut st, &c).undo(&last).unwrap();
    assert_eq!(words(&page(&st, &c, day)), ["Планёрка"], "строка исчезла целиком");
    // «Вернуть» в сообщении — по номеру действия, даже если после него было другое.
    history.push(add(&mut st, &c, line(3, day, "Ещё одно")), None);
    let change = history.take(Some(first)).unwrap();
    Desk::new(&mut st, &c).undo(&change).unwrap();
    assert_eq!(words(&page(&st, &c, day)), ["Ещё одно"]);
    assert!(history.take(Some(first)).is_none());
}

#[test]
fn notes_kinds_and_hours() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    add(&mut st, &c, NewLine { top: true, dur: Some(30), ..at(1, day, "16:00", "Забрать посылку") });
    let mut change = |p: Patch| Desk::new(&mut st, &c).change(&id(1), &p).unwrap();
    change(Patch { note: Some("Пункт выдачи на углу\n".into()), ..Patch::default() });
    change(Patch { ink: Some(Ink::Work), dur: Some(Some(0)), ..Patch::default() });
    let l = find(&page(&st, &c, day), 1).clone();
    assert_eq!((l.top, l.note.as_str(), l.ink, l.dur), (1, "Пункт выдачи на углу", Ink::Work, None));
    // Заметку не отмечают, и главной она не бывает.
    Desk::new(&mut st, &c).mark(&id(1), Some(State::Done)).unwrap();
    Desk::new(&mut st, &c).change(&id(1), &Patch { kind: Some(Kind::Note), note: Some(" ".into()), ..Patch::default() }).unwrap();
    let l = find(&page(&st, &c, day), 1).clone();
    assert_eq!((l.top, l.state, l.note.as_str()), (0, None, ""));
    assert!(Desk::new(&mut st, &c).mark(&id(1), Some(State::Done)).is_err());
    assert!(Desk::new(&mut st, &c).star(&id(1), true).is_err());
    // Время переезжает вместе со строкой, а без даты его нет.
    send(&mut st, &c, 1, Some("2026-12-26"));
    assert_eq!(find(&page(&st, &c, "2026-12-26"), 1).time, Some(hm("16:00")));
    send(&mut st, &c, 1, None);
    Desk::new(&mut st, &c).change(&id(1), &Patch { time: Some(Some(hm("9:30"))), ..Patch::default() }).unwrap();
    assert_eq!(Book::new(&st, &c).page(None).unwrap().rest[0].time, None);
    assert!(Desk::new(&mut st, &c).mark(&id(99), None).is_err());
}

/// Новый день — в 3:00: ночные дела стоят в конце страницы, а «сегодня» ночью — ещё вчерашнее.
#[test]
fn a_day_that_starts_at_three() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at("2026-12-25T01:30[Europe/Moscow]", 3));
    assert_eq!(c.today(), d("2026-12-24"));
    add(&mut st, &c, at(1, "2026-12-24", "1:00", "Встретить поезд"));
    add(&mut st, &c, at(2, "2026-12-24", "9:00", "Планёрка"));
    assert_eq!(words(&page(&st, &c, "2026-12-24")), ["Планёрка", "Встретить поезд"]);
    // Настройка — общая запись.
    assert_eq!(Book::day_start(&st), 0);
    Desk::new(&mut st, &c).set_day_start(3).unwrap();
    assert!(Desk::new(&mut st, &c).set_day_start(6).is_err());
    assert_eq!(Book::day_start(&st), 3);
    Desk::new(&mut st, &c).remove(&id(1)).unwrap();
    assert_eq!(Book::count(&st).unwrap(), (1, 1));
}

/// Два устройства поставили строки на одно и то же место: порядок одинаковый, между ними можно вставить ещё.
#[test]
fn the_same_place_on_two_devices() {
    let dir = Tmp::new();
    let (mut a, mut b, c) = (dir.store("a"), dir.store("b"), Clock::at(NOON, 0));
    let day = "2026-12-24";
    add(&mut a, &c, line(1, day, "Первая"));
    sync(&mut a, &mut b);
    add(&mut a, &c, line(2, day, "С телефона"));
    add(&mut b, &c, line(3, day, "С компьютера"));
    sync(&mut a, &mut b);
    assert_eq!(words(&page(&a, &c, day)), words(&page(&b, &c, day)));
    add(&mut a, &c, line(4, day, "Последняя"));
    Desk::new(&mut a, &c).send(&[id(4)], Some(d(day)), &Spot::Before(id(1))).unwrap();
    assert_eq!(words(&page(&a, &c, day)), ["Последняя", "Первая", "С телефона", "С компьютера"]);
}

/// Страница ищется по указателям, а не перебором всех записей.
#[test]
fn pages_are_found_by_index() {
    let dir = Tmp::new();
    let st = dir.store("a");
    for (sql, how) in [
        ("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') BETWEEN '2026-12-23' AND '2026-12-25'", "INDEX doska_day (kind=? AND <expr>>? AND <expr><?)"),
        ("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'place' AND json_extract(body, '$.day') IS NULL", "INDEX doska_day (kind=? AND <expr>=?)"),
        ("SELECT id, body FROM items WHERE deleted = 0 AND kind = 'trace' AND json_extract(body, '$.day') = '2026-12-24'", "INDEX doska_day (kind=? AND <expr>=?)"),
        (&LONG.replace("?1", "'2026-12-24'"), "INDEX doska_until (<expr>>?)"),
    ] {
        let mut q = st.conn().prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let plan: Vec<String> = q.query_map([], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
        assert!(plan.len() == 1 && plan[0].ends_with(how), "{sql}\n{plan:?}");
    }
}
