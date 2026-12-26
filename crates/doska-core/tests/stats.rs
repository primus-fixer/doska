//! Итоги: счёт тот же, что на страницах; сравнение, метки, занятые часы, слова — и фильтр.

mod common;
use common::*;
use doska_core::book::Book;
use doska_core::clock::{add_days, days_between, Clock};
use doska_core::edit::{Desk, NewLine, Patch, Spot};
use doska_core::filter::{Filter, Hide, What};
use doska_core::records::{day_id, Ink, Kind, State, Term};
use doska_core::repeat::Rule;
use doska_core::stats::{before, term_of, Ask, Stats, Words};
use doska_core::{Date, Store};
use jiff::civil::date;

/// Четверг 24 декабря, 12:40; неделя — с 21-го по 27-е.
fn now() -> Clock {
    Clock::at(NOON, 0)
}

fn stats_of(st: &Store, c: &Clock, term: Term, from: Date, to: Date, filter: Filter) -> Stats {
    Book::new(st, c).stats(&Ask { term, from, to, before: before(term, from, to, c.today()), filter }).unwrap()
}

fn stats(st: &Store, c: &Clock, term: Term, day: &str) -> Stats {
    let (from, to) = term_of(term, d(day));
    stats_of(st, c, term, from, to, Filter::default())
}

fn done(st: &mut Store, c: &Clock, id: &str) {
    Desk::new(st, c).mark(id, Some(State::Done)).unwrap();
}

fn work(l: NewLine) -> NewLine {
    NewLine { ink: Ink::Work, ..l }
}

/// Сделано, не сделано, впереди, вычеркнуто — личное и рабочее вместе.
fn sum(s: &Stats) -> [u32; 4] {
    s.days.iter().fold([0; 4], |a, d| {
        let (o, w) = (&d.of.own, &d.of.work);
        [a[0] + o.done + w.done, a[1] + o.left + w.left, a[2] + o.ahead + w.ahead, a[3] + o.dropped + w.dropped]
    })
}

fn texts<'a>(l: impl IntoIterator<Item = &'a doska_core::stats::Brief>) -> Vec<String> {
    l.into_iter().map(|b| format!("{} {}", b.day.strftime("%d.%m"), b.text)).collect()
}

#[test]
fn a_week_counts_what_its_pages_show() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    add(&mut st, &c, line(1, "2026-12-21", "Акты"));
    add(&mut st, &c, work(at(2, "2026-12-21", "10:00", "Созвон")));
    add(&mut st, &c, work(NewLine { top: true, ..line(3, "2026-12-22", "Смета") }));
    add(&mut st, &c, line(4, "2026-12-22", "Полить цветы"));
    add(&mut st, &c, line(5, "2026-12-24", "Сегодняшнее"));
    add(&mut st, &c, line(6, "2026-12-26", "Субботнее"));
    // Не дела: событие, заметка и событие на несколько дней, которое началось раньше.
    add(&mut st, &c, NewLine { kind: Kind::Event, ..at(7, "2026-12-22", "10:30", "Совещание") });
    add(&mut st, &c, NewLine { kind: Kind::Note, ..line(8, "2026-12-22", "Пропуск 12") });
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-22")), ..line(9, "2026-12-18", "Командировка") });
    // На прошлой неделе: по тот же день — одно из двух, а всё воскресенье — уже после.
    add(&mut st, &c, line(10, "2026-12-15", "Прошлое"));
    add(&mut st, &c, line(11, "2026-12-16", "Прошлое 2"));
    add(&mut st, &c, line(12, "2026-12-20", "Прошлое воскресенье"));
    add(&mut st, &c, line(13, "2026-12-07", "Первое"));
    for n in [1, 2, 3, 10, 12] {
        done(&mut st, &c, &id(n));
    }
    Desk::new(&mut st, &c).mark(&id(4), Some(State::Dropped)).unwrap();
    let s = stats(&st, &c, Term::Week, "2026-12-24");
    assert_eq!((s.from, s.to, s.first), (d("2026-12-21"), d("2026-12-27"), Some(d("2026-12-07"))));
    assert_eq!(sum(&s), [3, 0, 2, 1]);
    assert_eq!((s.days[0].of.own.done, s.days[0].of.work.done, s.days[1].of.own.dropped, s.days[5].off), (1, 1, 1, true));
    assert_eq!((s.before.own, s.before.work), ((1, 2), (0, 0)), "за те же дни — по четверг");
    assert_eq!((s.main.own, s.main.work), ((0, 0), (1, 1)));
    assert_eq!((texts(&s.done), texts(&s.left)), (vec!["21.12 Акты".into(), "21.12 Созвон".into(), "22.12 Смета".into()], vec![]));
    assert_eq!(s.events.iter().map(|e| (e.text.as_str(), e.day, e.until)).collect::<Vec<_>>(), [("Командировка", d("2026-12-18"), d("2026-12-22"))]);
    // Неделя кончилась — сравнивается целиком, а не сделанное видно.
    let s = stats(&st, &c, Term::Week, "2026-12-16");
    assert_eq!((sum(&s), s.before.own, texts(&s.left)), ([2, 1, 0, 0], (0, 1), vec!["16.12 Прошлое 2".into()]));
}

#[test]
fn a_moved_line_counts_where_it_stands_now() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    add(&mut st, &c, NewLine { tags: vec!["Объект".into()], ..work(line(1, "2026-12-21", "Стенд")) });
    add(&mut st, &c, line(2, "2026-12-22", "Книга"));
    add(&mut st, &c, line(3, "2026-12-22", "Внутри недели"));
    // Дважды перенесли и сделали уже на следующей неделе; книгу — в «Когда-нибудь».
    send(&mut st, &c, 1, Some("2026-12-23"));
    send(&mut st, &c, 1, Some("2026-12-29"));
    send(&mut st, &c, 2, None);
    send(&mut st, &c, 3, Some("2026-12-23"));
    let s = stats(&st, &c, Term::Week, "2026-12-24");
    assert_eq!((sum(&s), s.moved.own, s.moved.work), ([0, 1, 0, 0], 2, 1), "ушло трое, осталось — одно, на 23-м");
    let later: Vec<_> = s.later.iter().map(|l| (l.line.text.as_str(), l.line.moves, l.to)).collect();
    assert_eq!(later, [("Стенд", 2, Some(d("2026-12-29"))), ("Книга", 1, None)]);
    assert_eq!((texts(&s.left), s.left[0].moves), (vec!["23.12 Внутри недели".into()], 1));
    done(&mut st, &c, &id(1));
    let s = stats(&st, &c, Term::Week, "2026-12-24");
    assert_eq!((s.later.len(), s.moved.work), (1, 1), "сделано — больше не ждёт, но и отсюда ушло");
    assert_eq!(sum(&stats(&st, &c, Term::Week, "2026-12-29")), [1, 0, 0, 0], "сделано — в следующей неделе");
    // Под меткой виден и след.
    let (from, to) = term_of(Term::Week, d("2026-12-24"));
    let s = stats_of(&st, &c, Term::Week, from, to, Filter { tags: vec!["объект".into()], ..Filter::default() });
    assert_eq!((s.moved.own, s.moved.work), (0, 1));
}

#[test]
fn a_repeat_counts_every_day() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    add(&mut st, &c, NewLine { repeat: Some(Rule::Workday), ..work(at(1, "2026-12-14", "9:00", "Планёрка")) });
    for day in ["2026-12-14", "2026-12-15", "2026-12-21"] {
        done(&mut st, &c, &day_id(&id(1), d(day)));
    }
    Desk::new(&mut st, &c).remove(&day_id(&id(1), d("2026-12-22")), false).unwrap();
    // Одну перенесли на субботу.
    Desk::new(&mut st, &c).send(&[day_id(&id(1), d("2026-12-23"))], Some(d("2026-12-26")), &Spot::Keep).unwrap();
    let s = stats(&st, &c, Term::Week, "2026-12-24");
    // Пн — сделана, вт — удалена, ср — ушла на субботу, чт и пт — впереди.
    assert_eq!(sum(&s), [1, 0, 3, 0]);
    assert_eq!((s.before.work, s.first), ((2, 4), Some(d("2026-12-14"))));
    assert_eq!((s.moved.work, s.later.len(), s.done[0].repeat), (1, 0, true), "внутри недели — не «позже»");
    let s = stats(&st, &c, Term::Month, "2026-12-24");
    // Впереди шесть: 31 декабря 2026 года — выходной.
    assert_eq!((sum(&s), s.left.iter().filter(|l| l.repeat).count()), ([3, 3, 6, 0], 3));
    // Без повторов — пусто; ничего не сделано и не осталось.
    let s = stats_of(&st, &c, Term::Month, s.from, s.to, Filter { hide: vec![Hide::Repeat], ..Filter::default() });
    assert_eq!(sum(&s), [0; 4]);
}

#[test]
fn hours_tags_and_the_filter() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    add(&mut st, &c, NewLine { dur: Some(60), tags: tags(&["объект", "щит"]), ..work(at(1, "2026-12-21", "10:00", "Монтаж")) });
    add(&mut st, &c, NewLine { dur: Some(90), ..at(2, "2026-12-21", "10:30", "Врач") });
    add(&mut st, &c, NewLine { kind: Kind::Note, ..at(3, "2026-12-21", "15:00", "Не занято") });
    add(&mut st, &c, NewLine { kind: Kind::Event, ..at(4, "2026-12-22", "9:00", "Без длительности — полчаса") });
    add(&mut st, &c, NewLine { top: true, tags: tags(&["объект"]), ..line(5, "2026-12-22", "Акт") });
    add(&mut st, &c, NewLine { tags: tags(&["ёлка"]), ..line(6, "2026-12-23", "Купить") });
    done(&mut st, &c, &id(1));
    done(&mut st, &c, &id(5));
    let (from, to) = term_of(Term::Week, d("2026-12-24"));
    let of = |f: Filter| stats_of(&st, &c, Term::Week, from, to, f);
    let s = of(Filter::default());
    assert_eq!((s.busy.all, s.busy.of.own, s.busy.of.work), (150, 120, 60), "10:00–12:00 и полчаса; пересечение — один раз");
    let told = |s: &Stats| s.tags.iter().map(|t| format!("{} {:?} {:?}", t.name, t.of.own, t.of.work)).collect::<Vec<_>>();
    assert_eq!(told(&s), ["объект (1, 1) (1, 1)", "ёлка (0, 1) (0, 0)", "щит (0, 0) (1, 1)"]);
    // Метка — в любом написании, цвет, главное; ряды действуют вместе.
    let tag = |t: &str| Filter { tags: tags(&[t]), ..Filter::default() };
    assert_eq!((sum(&of(tag("#ОБЪЕКТ"))), sum(&of(tag("елка"))), sum(&of(tag("нет такой")))), ([2, 0, 0, 0], [0, 1, 0, 0], [0; 4]));
    let s = of(Filter { ink: Some(Ink::Work), ..tag("объект") });
    assert_eq!((sum(&s), texts(&s.done), s.busy.all), ([1, 0, 0, 0], vec!["21.12 Монтаж".into()], 60));
    let s = of(Filter { what: vec![What::Main], ..Filter::default() });
    assert_eq!((sum(&s), s.main.own), ([1, 0, 0, 0], (1, 1)));
}

#[test]
fn a_long_term_lists_only_the_main_things() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    for n in 0..120u32 {
        let day = add_days(d("2026-08-01"), n as i32).to_string();
        add(&mut st, &c, NewLine { top: n % 30 == 0, ..line(n + 1, &day, &format!("Дело {n}")) });
        if n % 2 == 0 {
            done(&mut st, &c, &id(n + 1));
        }
    }
    let s = stats(&st, &c, Term::Year, "2026-12-24");
    assert_eq!((s.days.len(), sum(&s), s.main.own), (365, [60, 60, 0, 0], (4, 4)));
    assert_eq!((texts(&s.done).len(), s.left.len(), s.later.len()), (4, 0, 0));
    // Два месяца ещё перечисляются целиком, 63 дня — уже нет; больше года не считаем.
    let of = |days: i32| stats_of(&st, &c, Term::Days, d("2026-08-01"), add_days(d("2026-08-01"), days - 1), Filter::default());
    assert_eq!((of(62).done.len(), of(63).done.len()), (31, 3));
    assert_eq!(of(62).before.own, (0, 0));
    let ask = Ask { term: Term::Days, from: d("2025-01-01"), to: d("2026-12-31"), before: (d("2024-01-01"), d("2024-12-31")), filter: Filter::default() };
    assert!(Book::new(&st, &c).stats(&ask).is_err());
}

#[test]
fn the_same_days_before() {
    let pair = |a: &str, b: &str| (d(a), d(b));
    let of = |term, day: &str, today: &str| {
        let (from, to) = term_of(term, d(day));
        before(term, from, to, d(today))
    };
    assert_eq!(of(Term::Week, "2026-12-24", "2026-12-24"), pair("2026-12-14", "2026-12-17"));
    assert_eq!(of(Term::Week, "2026-12-16", "2026-12-24"), pair("2026-12-07", "2026-12-13"));
    assert_eq!(of(Term::Month, "2026-12-24", "2026-12-24"), pair("2026-11-01", "2026-11-24"));
    assert_eq!(of(Term::Month, "2026-12-31", "2026-12-31"), pair("2026-11-01", "2026-11-30"), "31-го в ноябре нет");
    assert_eq!(of(Term::Month, "2027-01-10", "2027-03-01"), pair("2026-12-01", "2026-12-31"));
    assert_eq!(of(Term::Year, "2028-02-29", "2028-02-29"), pair("2027-01-01", "2027-02-28"), "29 февраля год назад не было");
    assert_eq!(of(Term::Year, "2026-05-05", "2028-02-29"), pair("2025-01-01", "2025-12-31"));
    // Свои дни — столько же перед ними; ещё идут — столько, сколько прошло.
    assert_eq!(before(Term::Days, d("2026-11-17"), d("2026-11-19"), d("2026-12-24")), pair("2026-11-14", "2026-11-16"));
    assert_eq!(before(Term::Days, d("2026-12-23"), d("2026-12-30"), d("2026-12-24")), pair("2026-12-21", "2026-12-22"));
}

#[test]
fn own_words_belong_to_their_term() {
    let tmp = Tmp::new();
    let (mut a, mut b, c) = (tmp.store("aaaa"), tmp.store("bbbb"), now());
    let say = |st: &mut Store, term, day: &str, text: &str| Desk::new(st, &c).say(&Words { term, from: d(day), text: text.into() }).unwrap();
    let told = |st: &Store, term, day: &str| stats(st, &c, term, day).words.iter().map(|w| format!("{:?} {} {}", w.term, w.from, w.text)).collect::<Vec<_>>();
    // Любой день недели — это её понедельник. Неделя с 28 декабря — декабрьская: её четверг 31-го.
    say(&mut a, Term::Week, "2026-12-24", "  Стенд готов.  ");
    say(&mut a, Term::Week, "2026-12-30", "Последняя");
    say(&mut a, Term::Week, "2026-12-03", "Первая");
    say(&mut a, Term::Week, "2026-11-28", "Ноябрьская");
    say(&mut a, Term::Month, "2026-12-15", "Декабрь");
    say(&mut a, Term::Month, "2026-01-31", "Январь");
    say(&mut a, Term::Year, "2026-07-01", "Год");
    assert_eq!(told(&a, Term::Week, "2026-12-21"), ["Week 2026-12-21 Стенд готов."]);
    assert_eq!(told(&a, Term::Month, "2026-12-01"), ["Month 2026-12-01 Декабрь", "Week 2026-11-30 Первая", "Week 2026-12-21 Стенд готов.", "Week 2026-12-28 Последняя"]);
    assert_eq!(told(&a, Term::Month, "2026-11-01"), ["Week 2026-11-23 Ноябрьская"]);
    assert_eq!(told(&a, Term::Year, "2026-12-01"), ["Year 2026-01-01 Год", "Month 2026-01-01 Январь", "Month 2026-12-01 Декабрь"]);
    assert_eq!(told(&a, Term::Month, "2027-01-01"), [""; 0], "начало января — ещё неделя декабря");
    // Свои дни: недели внутри них, а за полгода — месяцы. Своих слов у них нет.
    let of = |from: &str, to: &str| stats_of(&a, &c, Term::Days, d(from), d(to), Filter::default()).words.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
    assert_eq!((of("2026-12-01", "2026-12-24"), of("2026-06-01", "2026-12-24")), (vec!["Первая".to_string(), "Стенд готов.".into()], vec!["Декабрь".to_string()]));
    assert!(Desk::new(&mut a, &c).say(&Words { term: Term::Days, from: d("2026-12-01"), text: "Нет".into() }).is_err());
    // Пусто — записи нет, «Вернуть» её возвращает.
    let gone = say(&mut a, Term::Week, "2026-12-21", " \n ");
    assert_eq!(told(&a, Term::Week, "2026-12-21"), [""; 0]);
    Desk::new(&mut a, &c).undo(&gone).unwrap();
    assert_eq!(told(&a, Term::Week, "2026-12-21"), ["Week 2026-12-21 Стенд готов."]);
    // На двух устройствах до обмена — остаётся более поздняя правка, как у заметки.
    sync(&mut a, &mut b);
    say(&mut a, Term::Week, "2026-12-21", "С компьютера");
    say(&mut b, Term::Week, "2026-12-21", "С телефона");
    say(&mut b, Term::Week, "2026-12-21", "С телефона, позже");
    sync(&mut a, &mut b);
    assert_eq!((told(&a, Term::Week, "2026-12-21"), told(&b, Term::Week, "2026-12-21")), (vec!["Week 2026-12-21 С телефона, позже".to_string()], vec!["Week 2026-12-21 С телефона, позже".to_string()]));
}

#[test]
fn a_past_day_fixed_on_the_phone_changes_the_numbers_here() {
    let tmp = Tmp::new();
    let (mut a, mut b, c) = (tmp.store("aaaa"), tmp.store("bbbb"), now());
    add(&mut a, &c, line(1, "2026-11-30", "Счёт"));
    add(&mut a, &c, work(line(2, "2026-11-30", "Акт")));
    sync(&mut a, &mut b);
    let all = |st: &Store| [Term::Week, Term::Month, Term::Year].map(|t| sum(&stats(st, &c, t, "2026-11-30")));
    assert_eq!(all(&a), [[0, 2, 0, 0]; 3]);
    // На телефоне отметили одно и дописали ещё одно, уже сделанное.
    done(&mut b, &c, &id(1));
    add(&mut b, &c, line(3, "2026-11-30", "Забыли записать"));
    done(&mut b, &c, &id(3));
    assert_eq!(all(&a), [[0, 2, 0, 0]; 3], "до обмена — как было");
    sync(&mut a, &mut b);
    assert_eq!((all(&a), all(&b)), ([[2, 1, 0, 0]; 3], [[2, 1, 0, 0]; 3]));
}

#[test]
fn the_first_page_is_the_earliest_with_a_line() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), now());
    let first = |st: &Store| stats(st, &c, Term::Week, "2026-12-24").first;
    assert_eq!(first(&st), None);
    add(&mut st, &c, NewLine { day: None, ..line(1, "2026-12-24", "Без даты") });
    add(&mut st, &c, line(2, "2026-12-10", "Удалят"));
    add(&mut st, &c, line(3, "2026-12-20", "Останется"));
    assert_eq!(first(&st), Some(d("2026-12-10")));
    Desk::new(&mut st, &c).remove(&id(2), false).unwrap();
    assert_eq!(first(&st), Some(d("2026-12-20")));
    add(&mut st, &c, NewLine { repeat: Some(Rule::Day), ..line(4, "2026-12-01", "Каждый день") });
    assert_eq!(first(&st), Some(d("2026-12-01")));
    Desk::new(&mut st, &c).remove(&day_id(&id(4), d("2026-12-01")), true).unwrap();
    assert_eq!(first(&st), Some(d("2026-12-20")), "серию удалили целиком");
}

/// Долгий срок читается иначе, чем одна страница, — а видно должно быть одно и то же.
#[test]
fn a_term_agrees_with_every_page() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at("2026-12-24T03:10[Asia/Yekaterinburg]", 4));
    // Без случайных чисел из сети: одни и те же при каждом запуске.
    let mut seed = 7u64;
    let mut dice = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let start = d("2026-10-01");
    let rules = [Rule::Day, Rule::Workday, Rule::Week { days: vec![2, 5] }, Rule::Month { days: vec![1, 31] }, Rule::After { n: 3 }, Rule::Days { n: 4 }];
    let mut ids = Vec::new();
    for n in 1..=260u32 {
        let day = add_days(start, dice(100) as i32).to_string();
        let kind = [Kind::Task, Kind::Task, Kind::Task, Kind::Event, Kind::Note][dice(5) as usize];
        let zone = (dice(6) == 0).then(|| ["America/Los_Angeles", "Asia/Tokyo", "Europe/Moscow"][dice(3) as usize].to_string());
        let until = (kind == Kind::Event && dice(2) == 0).then(|| add_days(d(&day), 1 + dice(6) as i32));
        let repeat = (n % 20 == 0).then(|| rules[(n as usize / 20) % rules.len()].clone());
        let new = NewLine { kind, until, repeat, zone: zone.clone(), time: (zone.is_some() || dice(3) == 0).then(|| hm(&format!("{}:30", dice(24)))), top: dice(4) == 0, ink: if dice(2) == 0 { Ink::Work } else { Ink::Own }, tags: if dice(3) == 0 { vec!["объект".into()] } else { vec![] }, ..line(n, &day, &format!("Строка {n}")) };
        let line = add(&mut st, &c, new).line;
        ids.push(line.unwrap_or_else(|| id(n)));
    }
    for n in 0..220 {
        // Строка любого дня: у повтора — случайного.
        let day = add_days(start, dice(100) as i32);
        let page = Book::new(&st, &c).page(Some(day)).unwrap();
        let lines: Vec<_> = page.lines().filter(|l| l.moved.is_none()).cloned().collect();
        let Some(l) = lines.get(dice(lines.len().max(1) as u64) as usize) else { continue };
        let mut desk = Desk::new(&mut st, &c);
        let _ = match n % 6 {
            0 | 1 => desk.mark(&l.id, Some(State::Done)),
            2 => desk.mark(&l.id, Some(State::Dropped)),
            3 => desk.send(std::slice::from_ref(&l.id), Some(add_days(day, dice(20) as i32 - 5)), &Spot::Keep),
            4 => desk.change(&l.id, &Patch { text: Some(format!("Поправлена {n}")), ink: Some(Ink::Work), ..Patch::default() }, dice(2) == 0),
            _ => desk.remove(&l.id, dice(3) == 0),
        };
    }
    let (from, to) = (d("2026-10-05"), d("2026-12-30"));
    let b = Book::new(&st, &c);
    let filters = [Filter::default(), Filter { ink: Some(Ink::Work), ..Filter::default() }, Filter { tags: vec!["Объект".into()], hide: vec![Hide::Repeat], ..Filter::default() }, Filter { what: vec![What::Main], ..Filter::default() }];
    for f in filters {
        let s = stats_of(&st, &c, Term::Days, from, to, f.clone());
        let mut lines = 0;
        for (n, day) in s.days.iter().enumerate() {
            assert_eq!(day.day, add_days(from, n as i32));
            // Каждая страница — отдельным чтением, как на экране.
            let page = b.page(Some(day.day)).unwrap();
            let tasks: Vec<_> = page.lines().filter(|l| l.kind == Kind::Task && l.moved.is_none() && f.fits(l)).collect();
            let of = |ink: Ink, state: Option<State>| tasks.iter().filter(|l| l.ink == ink && l.state == state).count() as u32;
            for (ink, t) in [(Ink::Own, day.of.own), (Ink::Work, day.of.work)] {
                assert_eq!((t.done, t.dropped, t.left + t.ahead), (of(ink, Some(State::Done)), of(ink, Some(State::Dropped)), of(ink, None)), "{} {ink:?} {f:?}", day.day);
            }
            lines += tasks.len();
        }
        let main: usize = (0..=days_between(from, to)).map(|n| b.page(Some(add_days(from, n))).unwrap().top.iter().filter(|l| f.fits(l)).count()).sum();
        assert_eq!((s.main.own.1 + s.main.work.1) as usize, main);
        assert!(lines > 0, "{f:?}");
    }
    assert_eq!(b.done_in(from, to).unwrap(), (0..=days_between(from, to)).map(|n| b.page(Some(add_days(from, n))).unwrap().done()).fold((0, 0), |(a, b), (c, d)| (a + c, b + d)));
    assert_eq!(date(2026, 12, 24), c.today().tomorrow().unwrap(), "в 3:10 ещё вчера: день начинается в 4");
}
