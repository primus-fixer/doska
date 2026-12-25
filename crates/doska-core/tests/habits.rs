//! Привычки: отметки с нескольких устройств, количество, прежние цели, счёт и серия.

mod common;

use common::*;
use doska_core::book::Book;
use doska_core::clock::{add_days, Clock};
use doska_core::edit::{Change, Desk};
use doska_core::habits::{Amount, NewHabit, Run, View};
use doska_core::records::{Goal, Ink, Often};
use doska_core::Store;

fn days(days: &[u8]) -> Often {
    Often::Days { days: days.to_vec() }
}

fn new(text: &str, often: Often, goal: Option<(u32, &str)>) -> NewHabit {
    NewHabit { text: text.into(), ink: Ink::Own, often, remind: None, goal: goal.map(|(n, unit)| Goal { n, unit: unit.into(), step: 1 }) }
}

fn daily(text: &str) -> NewHabit {
    new(text, days(&[1, 2, 3, 4, 5, 6, 7]), None)
}

fn save(st: &mut Store, c: &Clock, n: u32, h: NewHabit) -> Change {
    Desk::new(st, c).habit_save(&id(n), h).unwrap()
}

fn mark(st: &mut Store, c: &Clock, n: u32, day: &str, amount: Amount) -> Change {
    Desk::new(st, c).habit_mark(&id(n), d(day), amount).unwrap()
}

/// Отметить несколько дней декабря.
fn did(st: &mut Store, c: &Clock, n: u32, list: &[u8]) {
    for day in list {
        mark(st, c, n, &format!("2026-12-{day:02}"), Amount::Exact { n: 1 });
    }
}

fn month(st: &Store, c: &Clock) -> Vec<View> {
    Book::new(st, c).habits(d("2026-12-01"), d("2026-12-31")).unwrap()
}

fn one(st: &Store, c: &Clock, n: u32) -> View {
    month(st, c).into_iter().find(|h| h.id == id(n)).unwrap_or_else(|| panic!("привычки {n} нет"))
}

fn done(h: &View) -> Vec<i8> {
    h.done.iter().map(|d| d.day()).collect()
}

#[test]
fn a_habit_goes_from_the_day_it_was_made() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, daily("Зарядка"));
    save(&mut st, &c, 2, new("Английский", days(&[5, 1, 3, 3, 9]), None));
    let list = month(&st, &c);
    assert_eq!(list.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["Зарядка", "Английский"]);
    assert_eq!((list[0].from, list[0].until, list[0].plan, done(&list[0])), (d("2026-12-24"), None, 1, vec![]));
    // Дни недели — по порядку и без лишних; 24 декабря — четверг, он ей не нужен.
    assert_eq!((list[1].often.clone(), list[1].plan), (days(&[1, 3, 5]), 0));
    // Пустое имя, ни одного дня, чужой номер.
    let mut desk = Desk::new(&mut st, &c);
    assert!(desk.habit_save(&id(3), daily("  ")).is_err());
    assert!(desk.habit_save(&id(3), new("Бег", days(&[]), None)).is_err());
    assert!(desk.habit_save("7", daily("Бег")).is_err());
    assert_eq!(month(&st, &c).len(), 2);
}

#[test]
fn past_days_can_be_marked_and_future_ones_cannot() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, daily("Зарядка"));
    did(&mut st, &c, 1, &[24, 22]);
    let h = one(&st, &c, 1);
    // Отметка раньше начала сдвигает начало к ней: 22, 23 и 24 декабря.
    assert_eq!((h.from, h.plan, done(&h)), (d("2026-12-22"), 3, vec![22, 24]));
    assert!(Desk::new(&mut st, &c).habit_mark(&id(1), d("2026-12-25"), Amount::Exact { n: 1 }).is_err());
    assert!(Desk::new(&mut st, &c).habit_mark(&id(9), d("2026-12-24"), Amount::Exact { n: 1 }).is_err());
    let back = mark(&mut st, &c, 1, "2026-12-22", Amount::Exact { n: 0 });
    assert_eq!((one(&st, &c, 1).from, done(&one(&st, &c, 1))), (d("2026-12-24"), vec![24]));
    Desk::new(&mut st, &c).undo(&back).unwrap();
    assert_eq!(done(&one(&st, &c, 1)), [22, 24]);
    // Час ночи при начале дня в 3:00 — ещё вчерашняя страница: 25-е наступит позже.
    let night = Clock::at("2026-12-25T01:10[Europe/Moscow]", 3);
    assert!(Desk::new(&mut st, &night).habit_mark(&id(1), d("2026-12-25"), Amount::Exact { n: 1 }).is_err());
}

/// Стаканы отмечали на телефоне, в виджете и на компьютере, пока обмена не было.
#[test]
fn glasses_from_all_devices_add_up() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let (mut a, mut b) = (dir.store("a"), dir.store("b"));
    save(&mut a, &c, 1, new("Вода", days(&[1, 2, 3, 4, 5, 6, 7]), Some((8, "стаканов"))));
    sync(&mut a, &mut b);
    let today = d("2026-12-24");
    for _ in 0..2 {
        mark(&mut a, &c, 1, "2026-12-24", Amount::By { by: 1 });
    }
    for _ in 0..3 {
        mark(&mut b, &c, 1, "2026-12-24", Amount::By { by: 1 });
    }
    assert_eq!((one(&a, &c, 1).amount(today), one(&b, &c, 1).amount(today)), ((2, 8), (3, 8)));
    sync(&mut a, &mut b);
    for st in [&a, &b] {
        let h = one(st, &c, 1);
        assert_eq!((h.amount(today), h.amount_text(today).as_deref(), done(&h)), ((5, 8), Some("5 из 8 стаканов"), vec![]));
    }
    // Точное число — вместе с тем, что отмечено на другом; повторный обмен ничего не прибавляет.
    mark(&mut b, &c, 1, "2026-12-24", Amount::Exact { n: 8 });
    sync(&mut a, &mut b);
    sync(&mut a, &mut b);
    assert_eq!((one(&a, &c, 1).amount(today), done(&one(&a, &c, 1))), ((8, 8), vec![24]));
    // Больше цели — тоже считается, меньше нуля не бывает.
    mark(&mut a, &c, 1, "2026-12-24", Amount::By { by: 1 });
    assert_eq!(one(&a, &c, 1).amount(today), (9, 8));
    mark(&mut a, &c, 1, "2026-12-24", Amount::By { by: -50 });
    assert_eq!(one(&a, &c, 1).amount(today), (0, 8));
    sync(&mut a, &mut b);
    assert_eq!(one(&b, &c, 1).amount(today), (0, 8));
}

#[test]
fn a_plain_habit_marked_twice_is_done_once() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let (mut a, mut b) = (dir.store("a"), dir.store("b"));
    save(&mut a, &c, 1, daily("Зарядка"));
    sync(&mut a, &mut b);
    // Отметили на обоих, а на компьютере ещё и переименовали.
    did(&mut a, &c, 1, &[24]);
    did(&mut b, &c, 1, &[24]);
    save(&mut b, &c, 1, daily("Зарядка и растяжка"));
    sync(&mut a, &mut b);
    let h = one(&a, &c, 1);
    assert_eq!((h.text.as_str(), done(&h), h.amount(d("2026-12-24"))), ("Зарядка и растяжка", vec![24], (1, 1)));
    // Сняли отметку на обоих сразу, потом отметили на одном: один раз и хватает.
    for st in [&mut a, &mut b] {
        mark(st, &c, 1, "2026-12-24", Amount::Exact { n: 0 });
    }
    sync(&mut a, &mut b);
    assert!(done(&one(&b, &c, 1)).is_empty());
    did(&mut a, &c, 1, &[24]);
    sync(&mut a, &mut b);
    assert_eq!((done(&one(&a, &c, 1)), done(&one(&b, &c, 1))), (vec![24], vec![24]));
}

/// Цель поменяли — прошлые дни остаются, какими были.
#[test]
fn past_days_remember_their_goal() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    let at = |day: u8| Clock::at(&format!("2026-12-{day}T12:00[Europe/Moscow]"), 0);
    let goal = |n| new("Вода", days(&[1, 2, 3, 4, 5, 6, 7]), Some((n, "стаканов")));
    save(&mut st, &at(20), 1, goal(8));
    for (day, n) in [(20, 8), (21, 7), (22, 8)] {
        mark(&mut st, &at(22), 1, &format!("2026-12-{day}"), Amount::Exact { n });
    }
    // 23-го: десять, нет, двенадцать, нет, всё-таки десять.
    for n in [10, 12, 8, 10] {
        save(&mut st, &at(23), 1, goal(n));
    }
    mark(&mut st, &at(23), 1, "2026-12-23", Amount::Exact { n: 8 });
    let h = one(&st, &at(23), 1);
    assert_eq!(done(&h), [20, 22]);
    assert_eq!([20, 21, 22, 23].map(|n| h.amount(d(&format!("2026-12-{n}")))), [(8, 8), (7, 8), (8, 8), (8, 10)]);
    // На следующий день — просто «пить воду»: в прошлом всё так же.
    save(&mut st, &at(24), 1, daily("Вода"));
    did(&mut st, &at(24), 1, &[24]);
    let h = one(&st, &at(24), 1);
    assert_eq!(done(&h), [20, 22, 24]);
    assert_eq!([21, 23, 24].map(|n| h.amount(d(&format!("2026-12-{n}")))), [(7, 8), (8, 10), (1, 1)]);
    // Пустой прошлый день — с целью, которая тогда была.
    mark(&mut st, &at(24), 1, "2026-12-21", Amount::Exact { n: 0 });
    assert_eq!(one(&st, &at(24), 1).amount(d("2026-12-21")), (0, 8));
}

/// К простой привычке добавили количество: отмеченное остаётся сделанным.
#[test]
fn a_goal_added_later_does_not_undo_the_past() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, daily("Читать"));
    did(&mut st, &c, 1, &[21, 22, 23, 24]);
    save(&mut st, &c, 1, new("Читать", days(&[1, 2, 3, 4, 5, 6, 7]), Some((20, "страниц"))));
    let h = one(&st, &c, 1);
    assert_eq!((done(&h), h.amount(d("2026-12-23")), h.amount(d("2026-12-24"))), (vec![21, 22, 23], (1, 1), (1, 20)));
    assert_eq!(h.run, Run { now: 3, best: 3 });
}

fn run(often: Often, list: &[u8]) -> Run {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, new("Спорт", often, None));
    did(&mut st, &c, 1, list);
    one(&st, &c, 1).run
}

/// 24 декабря 2026 года — четверг; понедельник этой недели — 21-е.
#[test]
fn runs_are_counted_by_the_days_it_was_wanted() {
    let every = || days(&[1, 2, 3, 4, 5, 6, 7]);
    // Сегодня ещё не отмечено — серия стоит, где была.
    assert_eq!(run(every(), &[20, 21, 22, 23]), Run { now: 4, best: 4 });
    assert_eq!(run(every(), &[20, 21, 22, 23, 24]), Run { now: 5, best: 5 });
    // Вчера пропустили — началась заново.
    assert_eq!(run(every(), &[18, 19, 20, 21, 22]), Run { now: 0, best: 5 });
    assert_eq!(run(every(), &[18, 19, 20, 22, 23, 24]), Run { now: 3, best: 3 });
    // «Пн, ср, пт»: остальные дни серию не прерывают и не удлиняют.
    let some = || days(&[1, 3, 5]);
    assert_eq!(run(some(), &[14, 16, 18, 21, 23]), Run { now: 5, best: 5 });
    assert_eq!(run(some(), &[14, 15, 16, 17, 18, 21, 23]), Run { now: 5, best: 5 });
    // Среду пропустили, сделали в четверг: тренировку перенесли.
    assert_eq!(run(some(), &[14, 17, 18, 21, 23]), Run { now: 5, best: 5 });
    // А чужая неделя пропуска не закрывает.
    assert_eq!(run(some(), &[14, 16, 19, 20, 21, 23]), Run { now: 5, best: 5 });
    assert_eq!(run(some(), &[8, 14, 16, 21, 23]), Run { now: 2, best: 2 });
    // «3 раза в неделю» — недели: эта ещё не кончилась и серию не прерывает.
    let times = || Often::Times { times: 3 };
    assert_eq!(run(times(), &[7, 9, 11, 14, 15, 20, 22]), Run { now: 2, best: 2 });
    assert_eq!(run(times(), &[7, 9, 11, 14, 15, 20, 22, 23, 24]), Run { now: 3, best: 3 });
    assert_eq!(run(times(), &[7, 9, 11, 14, 15, 21, 22, 23]), Run { now: 1, best: 1 });
    assert_eq!(run(every(), &[]), Run::default());
}

#[test]
fn the_count_knows_how_many_times_it_was_wanted() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, new("Английский", days(&[1, 3, 5]), None));
    save(&mut st, &c, 2, new("Бег", Often::Times { times: 4 }, None));
    // С 1 по 24 декабря: понедельников, сред и пятниц — 10 (2, 4, 7, 9, 11, 14, 16, 18, 21, 23).
    did(&mut st, &c, 1, &[1, 2, 7]);
    did(&mut st, &c, 2, &[1, 5]);
    let (a, b) = (one(&st, &c, 1), one(&st, &c, 2));
    // Вторник, хоть он ей и не нужен, засчитан.
    assert_eq!((a.plan, done(&a)), (10, vec![1, 2, 7]));
    // 4 раза в неделю за 24 дня — 13,7, то есть 14.
    assert_eq!((b.plan, done(&b)), (14, vec![1, 5]));
    // Поменяли, когда нужна: прошлые отметки на месте, счёт — по новому правилу.
    save(&mut st, &c, 1, new("Английский", days(&[2, 4]), None));
    let a = one(&st, &c, 1);
    assert_eq!((a.plan, done(&a)), (8, vec![1, 2, 7]));
    // Неделя: «2 раза из 4», и на этой неделе она ещё ждёт, пока не наберётся четыре.
    let week = |st: &Store| Book::new(st, &c).habits_of(d("2026-12-24")).unwrap().remove(1);
    did(&mut st, &c, 2, &[21, 22, 23]);
    assert_eq!((week(&st).done.len(), week(&st).waits(d("2026-12-24"))), (3, true));
    did(&mut st, &c, 2, &[24]);
    assert!(!week(&st).waits(d("2026-12-24")));
}

#[test]
fn an_ended_habit_stays_in_its_months() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, daily("Зарядка"));
    did(&mut st, &c, 1, &[10, 11, 12]);
    Desk::new(&mut st, &c).habit_end(&id(1), Some(d("2026-12-12"))).unwrap();
    let h = one(&st, &c, 1);
    assert_eq!((h.until, h.plan, h.run, h.goes(d("2026-12-13"))), (Some(d("2026-12-12")), 3, Run { now: 0, best: 3 }, false));
    let book = |st: &Store, a: &str, b: &str| Book::new(st, &c).habits(d(a), d(b)).unwrap().len();
    assert_eq!((book(&st, "2026-12-13", "2026-12-31"), book(&st, "2026-11-01", "2026-11-30"), book(&st, "2026-12-12", "2026-12-12")), (0, 0, 1));
    assert!(Desk::new(&mut st, &c).habit_mark(&id(1), d("2026-12-13"), Amount::Exact { n: 1 }).is_err());
    Desk::new(&mut st, &c).habit_end(&id(1), None).unwrap();
    assert_eq!((one(&st, &c, 1).until, one(&st, &c, 1).run), (None, Run { now: 0, best: 3 }));
}

#[test]
fn habits_change_places() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    for (n, t) in [(1, "а"), (2, "б"), (3, "в"), (4, "г")] {
        save(&mut st, &c, n, daily(t));
    }
    let names = |st: &Store| month(st, &c).iter().map(|h| h.text.clone()).collect::<String>();
    let go = |st: &mut Store, n: u32, by: i32| Desk::new(st, &c).habit_move(&id(n), by).unwrap();
    go(&mut st, 4, -1);
    assert_eq!(names(&st), "абгв");
    go(&mut st, 1, 1);
    assert_eq!(names(&st), "багв");
    go(&mut st, 3, 1);
    go(&mut st, 2, -1);
    assert_eq!(names(&st), "багв", "дальше края некуда");
    // Закончена — через неё шагают, как будто её нет.
    Desk::new(&mut st, &c).habit_end(&id(1), Some(d("2026-12-23"))).unwrap();
    did(&mut st, &c, 2, &[24]);
    let back = go(&mut st, 2, 1);
    let now: Vec<String> = Book::new(&st, &c).habits(d("2026-12-24"), d("2026-12-24")).unwrap().into_iter().map(|h| h.text).collect();
    assert_eq!(now, ["г", "б", "в"]);
    Desk::new(&mut st, &c).undo(&back).unwrap();
    // Созданные на двух устройствах сразу стоят на одном месте — и всё равно меняются.
    let mut b = dir.store("b");
    sync(&mut st, &mut b);
    save(&mut st, &c, 5, daily("д"));
    save(&mut b, &c, 6, daily("е"));
    sync(&mut st, &mut b);
    assert!(names(&st).ends_with("де"), "{}", names(&st));
    go(&mut st, 5, 1);
    assert!(names(&st).ends_with("ед"), "{}", names(&st));
}

#[test]
fn a_removed_habit_comes_back_with_its_marks() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    save(&mut st, &c, 1, daily("Зарядка"));
    did(&mut st, &c, 1, &[22, 23, 24]);
    Desk::new(&mut st, &c).habit_remove(&id(1)).unwrap();
    assert_eq!(month(&st, &c), []);
    assert!(Desk::new(&mut st, &c).habit_mark(&id(1), d("2026-12-24"), Amount::Exact { n: 0 }).is_err());
    let gone = Book::new(&st, &c).deleted().unwrap();
    assert_eq!(gone.iter().map(|g| (g.text.as_str(), g.habit)).collect::<Vec<_>>(), [("Зарядка", true)]);
    Desk::new(&mut st, &c).restore(&id(1)).unwrap();
    assert_eq!((done(&one(&st, &c, 1)), Book::new(&st, &c).deleted().unwrap().len()), (vec![22, 23, 24], 0));
}

/// Поля из более новой версии переживают правку, а запись, которую эта версия не понимает, просто не видна.
#[test]
fn fields_of_a_newer_version_are_kept() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    st.put("habit", &id(1), &serde_json::json!({"text": "Вода", "often": {"days": [1, 2, 3, 4, 5, 6, 7]}, "icon": "drop"})).unwrap();
    st.put("habit", &id(2), &serde_json::json!({"text": "Луна", "often": {"moon": true}})).unwrap();
    assert_eq!(month(&st, &c).len(), 1);
    save(&mut st, &c, 1, daily("Пить воду"));
    let v: serde_json::Value = st.get("habit", &id(1)).unwrap().unwrap();
    assert_eq!((v["icon"].as_str(), v["text"].as_str()), (Some("drop"), Some("Пить воду")));
}

/// Десять привычек за пять лет с двух устройств — и месяц, и страница открываются сразу.
#[test]
fn five_years_of_habits_open_at_once() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    let mut all = Vec::new();
    for n in 1..=10u32 {
        save(&mut st, &c, n, new("Привычка", days(&[1, 2, 3, 4, 5, 6, 7]), (n % 2 == 0).then_some((8, "стаканов"))));
        for back in 0..5 * 365 {
            for device in ["aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb"] {
                let key = format!("{}@{}/{device}", id(n), add_days(c.today(), -back));
                all.push(doska_core::EventBody::Put { kind: "habit_day".into(), id: key, data: serde_json::json!({ "n": 4 }) });
            }
        }
    }
    st.write(all).unwrap();
    let t = std::time::Instant::now();
    let list = month(&st, &c);
    let spent = t.elapsed();
    println!("месяц: {spent:?}");
    assert_eq!((list.len(), list[1].run.now, list[1].done.len()), (10, 5 * 365, 24));
    assert!(spent.as_millis() < 1500, "{spent:?}");
}
