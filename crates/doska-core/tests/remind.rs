//! Напоминания: когда звонят, что говорят и что делают кнопки. Случаи 14, 15 и 18 — из таблицы «Трудные случаи» в
//! docs/plan.md: перезагрузка, смена пояса, PIN-код.

mod common;
use common::*;
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine, Patch};
use doska_core::habits::{Amount, NewHabit};
use doska_core::records::{Goal, Kind, Often, State};
use doska_core::remind::{act, set_common, test, tick, Act, Notice, Prefs, Tick, Why};
use doska_core::repeat::Rule;
use doska_core::Store;

const DAY: &str = "2026-12-24";

fn clock(at: &str) -> Clock {
    Clock::at(&format!("2026-12-24T{at}[Europe/Moscow]"), 0)
}

fn ask(st: &Store, at: &str) -> Tick {
    tick(st, &clock(at), Why::Time, false).unwrap()
}

/// Заголовок и текст показанного.
fn said(t: &Tick) -> Vec<String> {
    t.show.iter().map(|n| format!("{} | {}", n.title, n.text).replace('\u{a0}', " ").replace('\n', " / ")).collect()
}

fn labels(n: &Notice) -> Vec<&str> {
    n.buttons.iter().map(|b| b.label.as_str()).collect()
}

/// Часы, на которые поставлены будильники, — «15:00» или «25 15:00».
fn wakes(t: &Tick) -> Vec<String> {
    let c = clock("12:00");
    t.wake
        .iter()
        .map(|at| {
            let c = c.moved(*at);
            if c.today() == d(DAY) { c.time().to_string() } else { format!("{} {}", c.today().day(), c.time()) }
        })
        .collect()
}

fn remind(st: &mut Store, c: &Clock, n: u32, before: &[u32]) {
    Desk::new(st, c).change(&id(n), &Patch { remind: Some(Some(before.to_vec())), ..Patch::default() }, false).unwrap();
}

#[test]
fn a_timed_line_rings_once_and_on_time() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    add(&mut st, &c, at(1, DAY, "16:00", "Забрать посылку"));
    add(&mut st, &c, NewLine { kind: Kind::Event, ..at(2, DAY, "18:30", "Встреча") });
    add(&mut st, &c, line(3, DAY, "Купить хлеб"));
    add(&mut st, &c, NewLine { kind: Kind::Note, ..at(4, DAY, "17:00", "Код от двери") });
    let t = ask(&st, "12:00");
    assert_eq!((said(&t), wakes(&t)), (vec![], vec!["16:00".to_string(), "18:30".into()]));
    // Раньше времени — тихо, в срок — один раз.
    assert_eq!(said(&ask(&st, "15:59")), Vec::<String>::new());
    let t = ask(&st, "16:00");
    assert_eq!(said(&t), ["Забрать посылку | Сегодня в 16:00"]);
    assert_eq!((labels(&t.show[0]), t.show[0].cover.as_str(), wakes(&t)), (vec!["Сделано", "Через час", "Завтра"], "Напоминание на 16:00", vec!["18:30".to_string()]));
    assert_eq!(said(&ask(&st, "16:00")), Vec::<String>::new());
    // Событие отмечать нечем.
    let t = ask(&st, "18:30");
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Встреча | Сегодня в 18:30".to_string()], vec![]));
}

#[test]
fn ahead_by_the_common_setting_or_by_its_own() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    add(&mut st, &c, NewLine { note: "Пункт выдачи на углу".into(), ..at(1, DAY, "16:00", "Забрать посылку") });
    add(&mut st, &c, NewLine { kind: Kind::Event, ..at(2, DAY, "18:00", "Встреча") });
    add(&mut st, &c, at(3, "2026-12-25", "10:00", "Созвон"));
    add(&mut st, &c, line(4, "2026-12-25", "Сдать отчёт"));
    set_common(&mut st, &[10]).unwrap();
    remind(&mut st, &c, 2, &[0, 60]);
    remind(&mut st, &c, 3, &[1440]);
    remind(&mut st, &c, 4, &[0]);
    assert_eq!(wakes(&ask(&st, "09:00")), ["10:00", "15:50", "17:00", "18:00", "25 09:00"]);
    // За день — о завтрашнем; «Завтра» у него ни к чему.
    let t = ask(&st, "10:00");
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Созвон | Завтра в 10:00".to_string()], vec!["Сделано", "Через час"]));
    assert_eq!(said(&ask(&st, "15:50")), ["Забрать посылку | Сегодня в 16:00. Пункт выдачи на углу"]);
    // Заранее о событии — можно напомнить ещё раз, когда начнётся.
    let t = ask(&st, "17:00");
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Встреча | Сегодня в 18:00".to_string()], vec!["Ещё раз в 18:00"]));
    // Дело без времени — утром.
    let t = tick(&st, &Clock::at("2026-12-25T09:00[Europe/Moscow]", 0), Why::Time, false).unwrap();
    assert_eq!(said(&t), ["Сдать отчёт | Сегодня"]);
    // «Не напоминать» — у этой строки и вообще.
    remind(&mut st, &c, 2, &[]);
    set_common(&mut st, &[]).unwrap();
    assert_eq!(wakes(&ask(&st, "10:00")), ["25 09:00"]);
}

#[test]
fn what_is_done_or_moved_keeps_silent() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    for (n, text) in [(1, "Сделанное"), (2, "Перенесённое"), (3, "Удалённое"), (4, "Обычное")] {
        add(&mut st, &c, at(n, DAY, "16:00", text));
    }
    ask(&st, "12:00");
    assert_eq!(ask(&st, "16:00").show.len(), 4);
    // Дело сделали на странице — уведомление о нём убирается.
    Desk::new(&mut st, &c).mark(&id(1), Some(doska_core::records::State::Done)).unwrap();
    send(&mut st, &c, 2, Some("2026-12-25"));
    Desk::new(&mut st, &c).remove(&id(3), false).unwrap();
    let t = tick(&st, &clock("16:01"), Why::Edit, false).unwrap();
    assert_eq!((t.show.len(), t.drop, wakes(&ask(&st, "16:01"))), (0, vec![id(1), id(2), id(3)], vec!["25 16:00".to_string()]));
    // Новый день — вчерашнему уведомлению не место.
    let t = tick(&st, &Clock::at("2026-12-25T00:01[Europe/Moscow]", 0), Why::Time, false).unwrap();
    assert_eq!(t.drop, [id(4)]);
}

#[test]
fn a_line_written_after_its_time_does_not_ring() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    ask(&st, "12:00");
    add(&mut st, &c, at(1, DAY, "11:00", "Уже прошло"));
    add(&mut st, &c, at(2, DAY, "16:00", "Ещё будет"));
    let edit = |st: &Store, at: &str| tick(st, &clock(at), Why::Edit, false).unwrap();
    assert_eq!(edit(&st, "12:00").show.len(), 0);
    // Перенесли на прошедшее время — тоже тихо, и потом тоже.
    Desk::new(&mut st, &c).change(&id(2), &Patch { time: Some(Some(hm("13:00"))), ..Patch::default() }, false).unwrap();
    assert_eq!((edit(&st, "14:00").show.len(), ask(&st, "17:00").show.len()), (0, 0));
    // А если правка совпала с самим временем, напоминание не теряется.
    add(&mut st, &c, at(3, DAY, "18:00", "В ту же минуту"));
    edit(&st, "17:30");
    assert_eq!(said(&edit(&st, "18:00")), ["В ту же минуту | Сегодня в 18:00"]);
}

/// Телефон был выключен: пропущенное собрано в одно уведомление, вчерашнее не догоняет.
#[test]
fn missed_ones_come_together() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("09:00"));
    add(&mut st, &c, at(1, DAY, "10:00", "Созвон"));
    ask(&st, "09:00");
    assert_eq!(said(&tick(&st, &clock("11:00"), Why::Clock, false).unwrap()), ["Созвон | Было в 10:00"]);
    add(&mut st, &c, at(2, DAY, "12:00", "Обед"));
    add(&mut st, &c, at(3, DAY, "13:00", "Отчёт"));
    add(&mut st, &c, at(4, DAY, "14:58", "Звонок"));
    ask(&st, "11:00");
    let t = tick(&st, &clock("15:00"), Why::Clock, false).unwrap();
    assert_eq!(said(&t), ["Звонок | Сегодня в 14:58", "Пропущено 2 напоминания | 12:00 Обед / 13:00 Отчёт"]);
    // Открыли «Доску» на компьютере — пропущенное видно на странице.
    add(&mut st, &c, at(5, DAY, "16:00", "Склад"));
    ask(&st, "15:00");
    assert_eq!(tick(&st, &clock("17:00"), Why::Open, false).unwrap().show, []);
    // Выключен до завтра — о вчерашнем скажет полоска «Вчера осталось».
    add(&mut st, &c, at(6, DAY, "18:00", "Вчерашнее"));
    ask(&st, "17:30");
    assert_eq!(tick(&st, &Clock::at("2026-12-25T09:00[Europe/Moscow]", 0), Why::Clock, false).unwrap().show, []);
}

#[test]
fn in_another_zone_three_o_clock_is_still_three() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    add(&mut st, &c, at(1, DAY, "15:00", "Обед"));
    add(&mut st, &c, NewLine { zone: Some("Europe/Moscow".into()), ..at(2, DAY, "18:00", "Созвон") });
    assert_eq!(wakes(&ask(&st, "12:00")), ["15:00", "18:00"]);
    // Прилетели в Екатеринбург (+2 часа): своё время сдвинулось, время по Москве — нет.
    let there = |at: &str| Clock::at(&format!("2026-12-24T{at}[Asia/Yekaterinburg]"), 0);
    let t = tick(&st, &there("14:00"), Why::Clock, false).unwrap();
    assert_eq!((said(&t), wakes(&t)), (vec![], vec!["13:00".to_string(), "18:00".into()]));
    assert_eq!(said(&tick(&st, &there("20:00"), Why::Time, false).unwrap()), ["Обед | Было в 15:00", "Созвон | Сегодня в 20:00"]);
    // А во Владивостоке (+7) трёх часов дня уже не застать: говорим сразу.
    let dir = Tmp::new();
    let mut st = dir.store("a");
    add(&mut st, &c, at(1, DAY, "15:00", "Обед"));
    ask(&st, "12:00");
    let t = tick(&st, &Clock::at("2026-12-24T19:00[Asia/Vladivostok]", 0), Why::Clock, false).unwrap();
    assert_eq!(said(&t), ["Обед | Было в 15:00"]);
}

#[test]
fn repeats_ring_each_day() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("08:00"));
    add(&mut st, &c, NewLine { repeat: Some(Rule::Day), remind: Some(vec![5]), ..at(1, DAY, "09:00", "Зарядка") });
    let t = ask(&st, "08:00");
    assert_eq!(wakes(&t)[..3], ["08:55", "25 08:55", "26 08:55"]);
    // «Только это» — без напоминания, «это и следующие» — за полчаса.
    let day = |n: u32, day: &str| format!("{}@{day}", id(n));
    let patch = |b: &[u32]| Patch { remind: Some(Some(b.to_vec())), ..Patch::default() };
    Desk::new(&mut st, &c).change(&day(1, "2026-12-25"), &patch(&[]), false).unwrap();
    Desk::new(&mut st, &c).change(&day(1, "2026-12-27"), &patch(&[30]), true).unwrap();
    assert_eq!(wakes(&ask(&st, "08:00"))[..4], ["08:55", "26 08:55", "27 08:30", "28 08:30"]);
    let t = ask(&st, "08:55");
    assert_eq!((t.show[0].tag.clone(), said(&t)), (day(1, DAY), vec!["Зарядка | Сегодня в 9:00".to_string()]));
}

#[test]
fn buttons_do_their_work_and_can_be_undone() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    add(&mut st, &c, at(1, DAY, "16:00", "Забрать посылку"));
    ask(&st, "12:00");
    ask(&st, "16:00");
    let press = |st: &mut Store, at: &str, a: Act| act(st, &clock(at), &a).unwrap();
    // Сделано — и вернуть: уведомление снова на месте, без звука.
    let n = press(&mut st, "16:01", Act::Done { id: id(1) }).unwrap();
    assert_eq!((n.title.as_str(), n.text.as_str(), labels(&n), n.quiet), ("Сделано", "Забрать посылку", vec!["Вернуть"], true));
    assert!(find(&page(&st, &c, DAY), 1).state.is_some());
    let back = press(&mut st, "16:02", Act::Undo).unwrap();
    assert_eq!((back.title.as_str(), back.quiet, labels(&back)), ("Забрать посылку", true, vec!["Сделано", "Через час", "Завтра"]));
    assert!(find(&page(&st, &c, DAY), 1).state.is_none());
    assert_eq!((press(&mut st, "16:02", Act::Undo), ask(&st, "16:02").drop.len()), (None, 0));
    // Через час — ровно в минуту; дело остаётся на 16:00.
    let n = press(&mut st, "16:02:40", Act::Hour { id: id(1) }).unwrap();
    assert_eq!((n.title.as_str(), wakes(&ask(&st, "16:03"))), ("Напомню в 17:02", vec!["17:02".to_string()]));
    assert_eq!(said(&ask(&st, "17:02")), ["Забрать посылку | Было в 16:00"]);
    // Отложили и сделали на странице — молчит.
    press(&mut st, "17:03", Act::Hour { id: id(1) });
    Desk::new(&mut st, &c).mark(&id(1), Some(doska_core::records::State::Done)).unwrap();
    assert_eq!(ask(&st, "17:04").wake.len(), 0);
    press(&mut st, "17:05", Act::Toggle { id: id(1) });
    assert_eq!((ask(&st, "18:03").show.len(), find(&page(&st, &c, DAY), 1).state), (0, None));
    // Завтра — со следом на сегодняшней странице.
    let n = press(&mut st, "18:04", Act::Tomorrow { id: id(1) }).unwrap();
    assert_eq!(n.title, "Перенесено на завтра");
    assert_eq!((words(&page(&st, &c, "2026-12-25")), page(&st, &c, DAY).rest[0].moved.is_some()), (vec!["Забрать посылку"], true));
    press(&mut st, "18:05", Act::Undo);
    assert_eq!((words(&page(&st, &c, "2026-12-25")).len(), page(&st, &c, DAY).rest[0].moved), (0, None));
}

/// Уведомление дождалось полуночи: «Завтра» на нём — это уже сегодня.
#[test]
fn tomorrow_is_counted_from_the_day_it_rang() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("22:00"));
    add(&mut st, &c, at(1, DAY, "23:00", "Таблетки"));
    ask(&st, "22:00");
    ask(&st, "23:00");
    let night = Clock::at("2026-12-25T00:10[Europe/Moscow]", 0);
    let n = act(&mut st, &night, &Act::Tomorrow { id: id(1) }).unwrap().unwrap();
    assert_eq!((n.title.as_str(), words(&page(&st, &night, "2026-12-25"))), ("Перенесено на сегодня", vec!["Таблетки"]));
}

#[test]
fn the_morning_and_the_evening() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("07:00"));
    add(&mut st, &c, line(1, "2026-12-23", "Вчерашнее"));
    add(&mut st, &c, line(2, "2026-12-23", "Ещё одно"));
    add(&mut st, &c, NewLine { top: true, ..line(3, DAY, "Сдать отчёт") });
    add(&mut st, &c, at(4, DAY, "09:30", "Созвон"));
    add(&mut st, &c, NewLine { kind: Kind::Event, ..at(5, DAY, "11:00", "Совещание") });
    add(&mut st, &c, NewLine { repeat: Some(Rule::Day), ..line(6, DAY, "Зарядка") });
    Prefs { morning: Some(hm("08:00")), evening: Some(hm("21:00")), ..Prefs::default() }.keep(&st).unwrap();
    assert_eq!(wakes(&ask(&st, "07:00")), ["08:00", "09:30", "11:00", "21:00", "25 08:00", "25 21:00"]);
    let t = ask(&st, "08:00");
    assert_eq!(said(&t), ["Сегодня 3 дела и 1 событие, первое в 9:30 | Вчера осталось 2. Главное: Сдать отчёт"]);
    assert_eq!(labels(&t.show[0]), ["Всё на сегодня", "Разобрать"]);
    let n = act(&mut st, &clock("08:01"), &Act::TodayAll).unwrap().unwrap();
    assert_eq!((n.title.replace('\u{a0}', " "), n.text.len(), page(&st, &c, DAY).done().1), ("На сегодня перенесено 2 дела".to_string(), 0, 5));
    // Вечером: ежедневное завтра стоит и так — его не переносим.
    Desk::new(&mut st, &c).mark(&id(4), Some(doska_core::records::State::Done)).unwrap();
    let t = ask(&st, "21:00");
    assert_eq!(said(&t)[0].split(" | ").next(), Some("Осталось 4 дела из 5"));
    let n = act(&mut st, &clock("21:01"), &Act::TomorrowAll).unwrap().unwrap();
    assert_eq!((n.title.as_str(), words(&page(&st, &c, "2026-12-25")).len()), ("На завтра перенесено 3 дела", 4));
    // Днём утренняя сводка не догоняет.
    let next = |at: &str| Clock::at(&format!("2026-12-25T{at}[Europe/Moscow]"), 0);
    tick(&st, &next("07:00"), Why::Time, false).unwrap();
    assert_eq!(tick(&st, &next("13:00"), Why::Clock, false).unwrap().show, []);
    // Пустой день — молчим.
    let st = Tmp::new().store("b");
    Prefs { morning: Some(hm("08:00")), evening: Some(hm("21:00")), ..Prefs::default() }.keep(&st).unwrap();
    ask(&st, "07:00");
    assert_eq!((ask(&st, "08:00").show, ask(&st, "21:00").show), (vec![], vec![]));
    // Одно дело — «первым» его не назвать.
    let mut st = Tmp::new().store("c");
    add(&mut st, &c, at(1, DAY, "15:00", "Каток"));
    Prefs { morning: Some(hm("08:00")), ..Prefs::default() }.keep(&st).unwrap();
    ask(&st, "07:00");
    assert_eq!(said(&ask(&st, "08:00")), ["Сегодня 1 дело, в 15:00 | "]);
}

#[test]
fn a_pin_code_hides_the_words() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("07:00"));
    add(&mut st, &c, NewLine { note: "секрет".into(), top: true, ..at(1, DAY, "16:00", "Забрать посылку") });
    add(&mut st, &c, at(2, DAY, "16:30", "Каток"));
    add(&mut st, &c, at(3, DAY, "16:40", "Ужин"));
    Prefs { morning: Some(hm("08:00")), evening: Some(hm("21:00")), ..Prefs::default() }.keep(&st).unwrap();
    let ask = |at: &str| tick(&st, &clock(at), Why::Clock, true).unwrap();
    ask("07:00");
    assert_eq!(said(&ask("08:00")), ["Сегодня 3 дела, первое в 16:00 | "]);
    let t = ask("16:00");
    assert_eq!((said(&t), labels(&t.show[0]).len()), (vec!["Напоминание на 16:00 | Текст скрыт PIN-кодом".to_string()], 3));
    assert_eq!(said(&ask("16:50")), ["Пропущено 2 напоминания | Текст скрыт PIN-кодом"]);
    assert_eq!(said(&ask("21:00")), ["Осталось 3 дела из 3 | "]);
    assert!(!serde_json::to_string(&t).unwrap().contains("секрет"));
}

/// Уведомления уже на экране, и тут поставили PIN-код: текст пропадает сразу, без звука, а кнопки остаются.
#[test]
fn a_pin_code_covers_what_is_already_shown() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("07:00"));
    add(&mut st, &c, at(1, DAY, "16:00", "Забрать посылку"));
    add(&mut st, &c, at(2, DAY, "19:00", "Каток"));
    Prefs { morning: Some(hm("08:00")), ..Prefs::default() }.keep(&st).unwrap();
    let ask = |at: &str, hidden: bool| tick(&st, &clock(at), Why::Edit, hidden).unwrap();
    ask("07:00", false);
    ask("08:00", false);
    ask("16:00", false);
    let t = ask("16:01", true);
    assert_eq!(said(&t), ["Напоминание на 16:00 | Текст скрыт PIN-кодом", "Сегодня 2 дела, первое в 19:00 | "]);
    assert_eq!((labels(&t.show[0]).len(), t.show.iter().all(|n| n.quiet), t.drop.len()), (3, true, 0));
    // Ответ на кнопку текста тоже не выдаёт.
    let n = act(&mut st, &clock("16:01"), &Act::Done { id: id(1) }).unwrap().unwrap();
    assert_eq!((n.title.as_str(), n.text.as_str()), ("Сделано", "Напоминание на 16:00"));
    act(&mut st, &clock("16:01"), &Act::Undo).unwrap();
    let ask = |at: &str, hidden: bool| tick(&st, &clock(at), Why::Edit, hidden).unwrap();
    // Второй раз — уже нечего менять; PIN-код сняли — текст вернулся.
    assert_eq!(ask("16:02", true).show, []);
    assert_eq!(said(&ask("16:03", false))[0], "Забрать посылку | Сегодня в 16:00");
    // Сделали — уведомление убирается, как обычно.
    act(&mut st, &clock("16:04"), &Act::Done { id: id(1) }).unwrap();
    let t = tick(&st, &clock("16:05"), Why::Edit, false).unwrap();
    assert_eq!((t.show.len(), t.drop.len(), wakes(&t)), (0, 0, vec!["19:00".to_string(), "25 08:00".to_string()]));
}

#[test]
fn it_can_be_turned_off_and_tried() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    add(&mut st, &c, at(1, DAY, "16:00", "Забрать посылку"));
    ask(&st, "12:00");
    Prefs { on: false, ..Prefs::default() }.keep(&st).unwrap();
    assert_eq!((ask(&st, "12:01").wake, ask(&st, "16:00").show), (vec![], vec![]));
    // Пробное приходит и тогда — один раз.
    test(&st, &clock("16:00"), 10).unwrap();
    assert_eq!(ask(&st, "16:00").wake, [clock("16:00").now.as_second() + 10]);
    assert_eq!((said(&ask(&st, "16:00:10")).len(), ask(&st, "16:00:20").show.len()), (1, 0));
}

fn habit(st: &mut Store, c: &Clock, n: u32, text: &str, often: Often, at: Option<&str>, goal: Option<(u32, u32, &str)>) {
    let goal = goal.map(|(n, step, unit)| Goal { n, step, unit: unit.into() });
    Desk::new(st, c).habit_save(&id(n), NewHabit { text: text.into(), ink: Default::default(), often, remind: at.map(hm), goal }).unwrap();
}

fn mark(st: &mut Store, c: &Clock, n: u32, day: &str, amount: i64) {
    Desk::new(st, c).habit_mark(&id(n), d(day), Amount::Exact { n: amount }).unwrap();
}

/// О привычке напоминают в её время, а отмеченная к этому часу молчит.
#[test]
fn a_habit_rings_until_it_is_done() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    habit(&mut st, &c, 1, "Зарядка", Often::default(), Some("20:00"), None);
    habit(&mut st, &c, 2, "Вода", Often::default(), Some("20:30"), Some((8, 1, "стаканов")));
    habit(&mut st, &c, 3, "Бег", Often::Times { times: 3 }, Some("19:00"), None);
    habit(&mut st, &c, 4, "Английский", Often::Days { days: vec![1, 3, 5] }, Some("18:00"), None);
    habit(&mut st, &c, 5, "Без напоминания", Often::default(), None, None);
    for day in ["2026-12-21", "2026-12-22", "2026-12-23"] {
        mark(&mut st, &c, 1, day, 1);
    }
    mark(&mut st, &c, 2, DAY, 3);
    // Сегодня четверг: английский — только завтра.
    assert_eq!(wakes(&ask(&st, "12:00")), ["19:00", "20:00", "20:30", "25 18:00", "25 19:00", "25 20:00", "25 20:30"]);
    let t = ask(&st, "19:00");
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Бег | На этой неделе 0 из 3".to_string()], vec!["Сделано", "Через час"]));
    let t = ask(&st, "20:00");
    assert_eq!((said(&t), t.show[0].tag.as_str()), (vec!["Зарядка | 3 дня подряд".to_string()], format!("habit:{}", id(1)).as_str()));
    // Кнопка: сделано, вернуть, через час.
    let tag = format!("habit:{}", id(1));
    let n = act(&mut st, &clock("20:01"), &Act::Done { id: tag.clone() }).unwrap().unwrap();
    assert_eq!((n.title.as_str(), n.text.as_str(), labels(&n)), ("Сделано", "Зарядка", vec!["Вернуть"]));
    assert_eq!(ask(&st, "20:01").show, []);
    let back = act(&mut st, &clock("20:02"), &Act::Undo).unwrap().unwrap();
    assert_eq!((back.title.as_str(), back.quiet), ("Зарядка", true));
    assert_eq!(act(&mut st, &clock("20:02"), &Act::Hour { id: tag.clone() }).unwrap().unwrap().title, "Напомню в 21:02");
    // С количеством: «+1» прибавляет, «Всё» — до цели.
    let t = ask(&st, "20:30");
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Вода | 3 из 8 стаканов".to_string()], vec!["+1", "Всё", "Через час"]));
    let water = format!("habit:{}", id(2));
    assert_eq!(act(&mut st, &clock("20:31"), &Act::More { id: water.clone() }).unwrap().unwrap().title, "4 из 8 стаканов");
    assert_eq!(act(&mut st, &clock("20:31"), &Act::Done { id: water }).unwrap().unwrap().title, "8 из 8 стаканов");
    let t = ask(&st, "21:02");
    assert_eq!(said(&t), ["Зарядка | 3 дня подряд"]);
    // Отметили в самой «Доске» — уведомление убирается.
    mark(&mut st, &c, 1, DAY, 1);
    assert_eq!(ask(&st, "21:03").drop, [tag]);
    // Бег на этой неделе уже набран — до понедельника молчит.
    for day in ["2026-12-21", "2026-12-22", "2026-12-23"] {
        mark(&mut st, &c, 3, day, 1);
    }
    assert!(!wakes(&ask(&st, "21:04")).contains(&"25 19:00".to_string()));
    // Телефон был выключен: вчерашнюю привычку не догоняют.
    let next = |at: &str| Clock::at(&format!("2026-12-25T{at}[Europe/Moscow]"), 0);
    tick(&st, &next("12:00"), Why::Time, false).unwrap();
    let late = Clock::at("2026-12-26T00:30[Europe/Moscow]", 0);
    assert_eq!(said(&tick(&st, &late, Why::Clock, false).unwrap()), Vec::<String>::new());
}

#[test]
fn the_evening_remembers_habits() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    Prefs { evening: Some(hm("21:00")), ..Prefs::default() }.keep(&st).unwrap();
    let evening = |st: &Store, hidden: bool| {
        tick(st, &clock("20:00"), Why::Edit, hidden).unwrap();
        let t = tick(st, &clock("21:00"), Why::Time, hidden).unwrap();
        said(&t)
    };
    habit(&mut st, &c, 1, "Зарядка", Often::default(), None, None);
    habit(&mut st, &c, 2, "Вода", Often::default(), None, Some((8, 1, "стаканов")));
    habit(&mut st, &c, 3, "Читать", Often::default(), None, Some((20, 5, "страниц")));
    mark(&mut st, &c, 1, DAY, 1);
    mark(&mut st, &c, 2, DAY, 3);
    // Дел нет, а привычки ещё ждут.
    assert_eq!(evening(&st, false), ["Не отмечено 2 привычки | Вода — 3 из 8 стаканов / Читать"]);
    add(&mut st, &c, line(1, DAY, "Сдать отчёт"));
    assert_eq!(evening(&st, false), ["Осталось 1 дело из 1 | Сдать отчёт / Привычки: Вода — 3 из 8 стаканов, Читать"]);
    // С PIN-кодом — только числа.
    assert_eq!(evening(&st, true), ["Осталось 1 дело из 1 | Не отмечено 2 привычки"]);
    mark(&mut st, &c, 2, DAY, 8);
    mark(&mut st, &c, 3, DAY, 25);
    assert_eq!(evening(&st, false), ["Осталось 1 дело из 1 | Сдать отчёт"]);
}

/// В воскресенье и в последний день месяца вечерний итог говорит и о них, а «Итоги» открывает «Доску».
#[test]
fn the_evening_sums_up_the_week_and_the_month() {
    let evening = |st: &Store, day: &str, hidden: bool| {
        let at = |t: &str| Clock::at(&format!("{day}T{t}[Europe/Moscow]"), 0);
        tick(st, &at("20:00"), Why::Edit, hidden).unwrap();
        tick(st, &at("21:00"), Why::Time, hidden).unwrap()
    };
    let prefs = Prefs { evening: Some(hm("21:00")), ..Prefs::default() };
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), clock("12:00"));
    prefs.keep(&st).unwrap();
    for (n, day) in [(1, "2026-12-21"), (2, "2026-12-22"), (3, "2026-12-27"), (4, "2026-12-29"), (5, "2027-01-04"), (6, "2027-01-26")] {
        add(&mut st, &c, line(n, day, &format!("Дело {n}")));
    }
    for n in [1, 2, 5] {
        Desk::new(&mut st, &c).mark(&id(n), Some(State::Done)).unwrap();
    }
    let t = evening(&st, "2026-12-27", false);
    assert_eq!((said(&t), labels(&t.show[0])), (vec!["Осталось 1 дело из 1 | За неделю сделано 2 из 3 / Дело 3".to_string()], vec!["Всё на завтра", "Итоги"]));
    assert_eq!((t.show[0].buttons[1].act.as_str(), t.show[0].day), ("stats_week", d("2026-12-27")));
    // Счёт — не текст дел: PIN-код его не прячет.
    assert_eq!(said(&evening(&st, "2026-12-27", true)), ["Осталось 1 дело из 1 | За неделю сделано 2 из 3"]);
    // Сегодня дел не было — говорим только о месяце; в обычный пустой день молчим.
    let t = evening(&st, "2026-12-31", false);
    assert_eq!((said(&t), t.show[0].buttons[0].act.as_str(), t.show[0].buttons.len()), (vec!["За декабрь сделано 2 из 4 | ".to_string()], "stats_month", 1));
    assert_eq!(evening(&st, "2026-12-30", false).show, []);
    // 31 января 2027 года — и воскресенье, и конец месяца.
    let t = evening(&st, "2027-01-31", false);
    assert_eq!((said(&t), t.show[0].buttons[0].act.as_str()), (vec!["За неделю сделано 0 из 1 | За январь сделано 1 из 2".to_string()], "stats_month"));
    // Неделя без дел — не повод звенеть.
    assert_eq!(evening(&st, "2027-01-17", false).show, []);
}
