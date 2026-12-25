//! Подпункты и метки: у обычного дела, у повтора — «только это» и «это и следующие», — и на двух устройствах сразу.

mod common;
use common::*;
use doska_core::book::{Book, Colours, Line, Reading};
use doska_core::clock::Clock;
use doska_core::edit::{Change, Desk, NewLine, Patch, SubEdit, Written};
use doska_core::repeat::Rule;
use doska_core::Store;

fn sub(st: &mut Store, c: &Clock, id: &str, n: u32, edit: SubEdit, next: bool) -> Change {
    Desk::new(st, c).sub(id, &id_of(n), &edit, next).unwrap()
}

fn id_of(n: u32) -> String {
    format!("{n:x}")
}

fn write(st: &mut Store, c: &Clock, id: &str, n: u32, text: &str, next: bool) -> Change {
    sub(st, c, id, n, SubEdit::Text(text.into()), next)
}

fn line_of(st: &Store, c: &Clock, id: &str) -> Line {
    Book::new(st, c).line(id).unwrap().unwrap_or_else(|| panic!("строки {id} нет"))
}

/// Подпункты словами: «+Подписать, Отсканировать».
fn subs(st: &Store, c: &Clock, id: &str) -> String {
    line_of(st, c, id).subs.iter().map(|p| format!("{}{}", if p.done { "+" } else { "" }, p.text)).collect::<Vec<_>>().join(", ")
}

/// «Каждый день» с 21 декабря, строка — `серия@день`.
fn daily(st: &mut Store, c: &Clock) -> impl Fn(&str) -> String {
    add(st, c, NewLine { repeat: Some(Rule::Day), ..line(1, "2026-12-21", "Обход") });
    |day: &str| format!("{}@{day}", id(1))
}

#[test]
fn a_task_has_steps() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    add(&mut st, &c, line(1, "2026-12-24", "Отправить акты"));
    let l = id(1);
    write(&mut st, &c, &l, 1, "Подписать", false);
    write(&mut st, &c, &l, 2, "  Отсканировать\n", false);
    write(&mut st, &c, &l, 3, "Отправить", false);
    sub(&mut st, &c, &l, 1, SubEdit::Done(true), false);
    assert_eq!(subs(&st, &c, &l), "+Подписать, Отсканировать, Отправить");
    assert_eq!(find(&page(&st, &c, "2026-12-24"), 1).subs.len(), 3, "они видны и на странице");

    // Отметка дела — сама по себе.
    Desk::new(&mut st, &c).mark(&l, Some(doska_core::records::State::Done)).unwrap();
    assert_eq!(subs(&st, &c, &l), "+Подписать, Отсканировать, Отправить");

    write(&mut st, &c, &l, 2, "Отсканировать в цвете", false);
    sub(&mut st, &c, &l, 1, SubEdit::Done(false), false);
    let gone = sub(&mut st, &c, &l, 3, SubEdit::Gone, false);
    assert_eq!(subs(&st, &c, &l), "Подписать, Отсканировать в цвете");
    Desk::new(&mut st, &c).undo(&gone).unwrap();
    assert_eq!(subs(&st, &c, &l), "Подписать, Отсканировать в цвете, Отправить");
    // Стёрли текст — подпункт исчез.
    write(&mut st, &c, &l, 1, " ", false);
    assert_eq!(subs(&st, &c, &l), "Отсканировать в цвете, Отправить");

    // Ушло на другой день — подпункты с ним; у события их не видно, но они не пропали.
    send(&mut st, &c, 1, Some("2026-12-26"));
    assert_eq!(subs(&st, &c, &l), "Отсканировать в цвете, Отправить");
    let kind = |k| Patch { kind: Some(k), ..Patch::default() };
    Desk::new(&mut st, &c).change(&l, &kind(doska_core::records::Kind::Event), false).unwrap();
    assert_eq!(subs(&st, &c, &l), "");
    Desk::new(&mut st, &c).change(&l, &kind(doska_core::records::Kind::Task), false).unwrap();
    assert_eq!(subs(&st, &c, &l), "Отсканировать в цвете, Отправить");

    let mut d = Desk::new(&mut st, &c);
    assert!(d.sub(&l, "не номер", &SubEdit::Done(true), false).is_err());
    assert!(d.sub(&id(9), "1", &SubEdit::Done(true), false).is_err(), "дела нет");
    for n in 10..58 {
        write(&mut st, &c, &l, n, "ещё", false);
    }
    assert!(Desk::new(&mut st, &c).sub(&l, "ff", &SubEdit::Text("пятьдесят первый".into()), false).is_err());
}

/// Каждый подпункт и каждая отметка — своя запись: правки двух устройств складываются.
#[test]
fn steps_from_two_devices_add_up() {
    let tmp = Tmp::new();
    let (mut a, mut b, c) = (tmp.store("aaaa"), tmp.store("bbbb"), Clock::at(NOON, 0));
    let l = id(1);
    add(&mut a, &c, line(1, "2026-12-24", "Отправить акты"));
    write(&mut a, &c, &l, 1, "Подписать", false);
    sync(&mut a, &mut b);
    write(&mut a, &c, &l, 2, "Отсканировать", false);
    write(&mut b, &c, &l, 3, "Отправить", false);
    sub(&mut b, &c, &l, 1, SubEdit::Done(true), false);
    write(&mut a, &c, &l, 1, "Подписать у директора", false);
    sync(&mut a, &mut b);
    let both = subs(&a, &c, &l);
    assert_eq!(both, subs(&b, &c, &l));
    assert_eq!(both, "+Подписать у директора, Отсканировать, Отправить");
}

/// Из дела с подпунктами сделали повтор: сами подпункты — у каждого дня, а отмечено только сегодня.
#[test]
fn steps_of_a_repeat_are_ticked_by_day() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    add(&mut st, &c, line(1, "2026-12-24", "Обход"));
    write(&mut st, &c, &id(1), 1, "Щит", false);
    write(&mut st, &c, &id(1), 2, "Насосная", false);
    sub(&mut st, &c, &id(1), 1, SubEdit::Done(true), false);
    let made = Desk::new(&mut st, &c).repeat(&id(1), Some(Rule::Day)).unwrap();
    let day = |d: &str| format!("{}@{d}", id(1));
    assert_eq!(made.line, Some(day("2026-12-24")));
    assert_eq!((subs(&st, &c, &day("2026-12-24")), subs(&st, &c, &day("2026-12-25"))), ("+Щит, Насосная".into(), "Щит, Насосная".into()));
    sub(&mut st, &c, &day("2026-12-25"), 2, SubEdit::Done(true), false);
    assert_eq!((subs(&st, &c, &day("2026-12-24")), subs(&st, &c, &day("2026-12-25"))), ("+Щит, Насосная".into(), "Щит, +Насосная".into()));
    Desk::new(&mut st, &c).undo(&made).unwrap();
    assert_eq!(subs(&st, &c, &id(1)), "+Щит, Насосная");
}

#[test]
fn only_this_step_or_the_following_too() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let day = daily(&mut st, &c);
    let (past, today, next) = (day("2026-12-22"), day("2026-12-24"), day("2026-12-25"));
    let all = |st: &Store| [&past, &today, &next].map(|l| subs(st, &c, l)).join(" | ");
    // С первого дня серии — у всех.
    write(&mut st, &c, &day("2026-12-21"), 1, "Щит", true);
    assert_eq!(all(&st), "Щит | Щит | Щит");
    // Новый: только сегодня и с сегодняшнего дня.
    write(&mut st, &c, &today, 2, "Лампы", false);
    write(&mut st, &c, &today, 3, "Насосная", true);
    assert_eq!(all(&st), "Щит | Щит, Лампы, Насосная | Щит, Насосная");
    // Другой текст
    write(&mut st, &c, &today, 1, "Щит 2", false);
    assert_eq!(all(&st), "Щит | Щит 2, Лампы, Насосная | Щит, Насосная");
    sub(&mut st, &c, &today, 1, SubEdit::Done(true), false);
    let wide = write(&mut st, &c, &today, 1, "Щит 3", true);
    assert_eq!(all(&st), "Щит | +Щит 3, Лампы, Насосная | Щит 3, Насосная");
    Desk::new(&mut st, &c).undo(&wide).unwrap();
    assert_eq!(all(&st), "Щит | +Щит 2, Лампы, Насосная | Щит, Насосная");
    // Вернули общий текст — своего у дня больше нет, и правка серии его снова меняет.
    write(&mut st, &c, &today, 1, "Щит", false);
    write(&mut st, &c, &day("2026-12-23"), 1, "Щит 4", true);
    assert_eq!(all(&st), "Щит | +Щит 4, Лампы, Насосная | Щит 4, Насосная");
    // Убрали: только сегодня, потом с сегодняшнего дня.
    let one = sub(&mut st, &c, &today, 1, SubEdit::Gone, false);
    assert_eq!(all(&st), "Щит | Лампы, Насосная | Щит 4, Насосная");
    Desk::new(&mut st, &c).undo(&one).unwrap();
    assert_eq!(all(&st), "Щит | +Щит 4, Лампы, Насосная | Щит 4, Насосная");
    sub(&mut st, &c, &today, 1, SubEdit::Gone, true);
    sub(&mut st, &c, &today, 2, SubEdit::Gone, true);
    assert_eq!(all(&st), "Щит | Насосная | Насосная");
    assert_eq!(subs(&st, &c, &day("2026-12-23")), "Щит 4");
    // Тот, что появился сегодня, исчезает совсем.
    sub(&mut st, &c, &today, 3, SubEdit::Gone, true);
    assert_eq!(all(&st), "Щит |  | ");
}

/// Подпункт поменяли на телефоне у одного дня, а на компьютере — у всей серии; отметка с телефона не потерялась.
#[test]
fn a_day_and_its_series_from_two_devices() {
    let tmp = Tmp::new();
    let (mut a, mut b, c) = (tmp.store("aaaa"), tmp.store("bbbb"), Clock::at(NOON, 0));
    let day = daily(&mut a, &c);
    let today = day("2026-12-24");
    write(&mut a, &c, &day("2026-12-21"), 1, "Щит", true);
    sync(&mut a, &mut b);
    sub(&mut b, &c, &today, 1, SubEdit::Done(true), false);
    write(&mut b, &c, &day("2026-12-25"), 1, "Щит и ключи", false);
    write(&mut a, &c, &today, 1, "Щит 0,4 кВ", true);
    sync(&mut a, &mut b);
    for st in [&a, &b] {
        assert_eq!(subs(st, &c, &today), "+Щит 0,4 кВ");
        assert_eq!(subs(st, &c, &day("2026-12-25")), "Щит и ключи");
        assert_eq!(subs(st, &c, &day("2026-12-26")), "Щит 0,4 кВ");
    }
}

/// «Это и следующие» перенесли на другой день — раньше или позже: всё, что меняли с этого дня, уходит вместе с ним.
#[test]
fn a_moved_series_keeps_its_text_and_steps() {
    let tmp = Tmp::new();
    let c = Clock::at(NOON, 0);
    // Каждый четверг с 10 декабря; 24-го текст, заметка и подпункты — уже другие.
    for (to, name) in [("2026-12-22", "aaaa"), ("2026-12-26", "bbbb")] {
        let mut st = tmp.store(name);
        add(&mut st, &c, NewLine { repeat: Some(Rule::Week { days: vec![4] }), note: "старая".into(), ..line(1, "2026-12-10", "Сверка") });
        let day = |d: &str| format!("{}@{d}", id(1));
        write(&mut st, &c, &day("2026-12-10"), 1, "Акт", true);
        write(&mut st, &c, &day("2026-12-10"), 2, "Счёт", true);
        let p = Patch { text: Some("Сверка с заказчиком".into()), note: Some("новая".into()), remind: Some(Some(vec![60])), ..Patch::default() };
        Desk::new(&mut st, &c).change(&day("2026-12-24"), &p, true).unwrap();
        write(&mut st, &c, &day("2026-12-24"), 1, "Акт и опись", true);
        sub(&mut st, &c, &day("2026-12-24"), 2, SubEdit::Gone, true);
        write(&mut st, &c, &day("2026-12-24"), 3, "Позвонить", false);
        sub(&mut st, &c, &day("2026-12-24"), 1, SubEdit::Done(true), false);
        let moved = Desk::new(&mut st, &c).send_next(&day("2026-12-24"), d(to)).unwrap();
        assert_eq!(moved.line, Some(day(to)));
        let l = line_of(&st, &c, &day(to));
        assert_eq!((l.text.as_str(), l.note.as_str(), l.remind.clone()), ("Сверка с заказчиком", "новая", Some(vec![60])), "{to}");
        assert_eq!(subs(&st, &c, &day(to)), "+Акт и опись, Позвонить", "{to}");
        let week = doska_core::clock::add_days(d(to), 7).to_string();
        let l = line_of(&st, &c, &day(&week));
        assert_eq!((l.text.as_str(), subs(&st, &c, &day(&week)).as_str()), ("Сверка с заказчиком", "Акт и опись"), "{week}");
        // Прошлая страница — какой была.
        let l = line_of(&st, &c, &day("2026-12-17"));
        assert_eq!((l.text.as_str(), l.note.as_str(), subs(&st, &c, &l.id).as_str()), ("Сверка", "старая", "Акт, Счёт"));
        Desk::new(&mut st, &c).undo(&moved).unwrap();
        assert_eq!(subs(&st, &c, &day("2026-12-24")), "+Акт и опись, Позвонить");
    }
}

#[test]
fn a_tag_is_written_as_it_was_before() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let mut colours = Colours::default();
    let mut say = |st: &mut Store, n: u32, text: &str| {
        let new = NewLine { id: id(n), day: Some(d("2026-12-24")), ..NewLine::default() };
        Desk::new(st, &c).write(Written { id: id(n), text: text.into(), new: Some(new), ..Written::default() }, &mut colours).unwrap();
        let l = line_of(st, &c, &id(n));
        format!("{} | {}", l.text, l.tags.join(" "))
    };
    assert_eq!(say(&mut st, 1, "Сверка #ЛЗШ"), "Сверка | ЛЗШ");
    assert_eq!(say(&mut st, 2, "акт #лзш #объект"), "акт | ЛЗШ объект");
    assert_eq!(say(&mut st, 3, "#дом"), "#дом | ", "самого дела нет — строка остаётся, как написана");

    // В готовой строке понимается только новое; прежние метки остаются.
    let how = Reading { was: Some("акт".into()), ..Reading::default() };
    let w = Written { id: id(2), text: "акт сверки #Дом".into(), how, ..Written::default() };
    Desk::new(&mut st, &c).write(w, &mut colours).unwrap();
    let l = line_of(&st, &c, &id(2));
    assert_eq!((l.text.as_str(), l.tags.join(" ")), ("акт сверки", "ЛЗШ объект Дом".into()));
    let how = Reading { was: Some("#дом".into()), ..Reading::default() };
    Desk::new(&mut st, &c).write(Written { id: id(3), text: "#дом убрать".into(), how, ..Written::default() }, &mut colours).unwrap();
    assert_eq!(line_of(&st, &c, &id(3)).text, "#дом убрать", "слово из прежнего текста меткой не стало");

    // В карточке — весь список сразу.
    let tags = |list: &[&str]| Patch { tags: Some(list.iter().map(|s| s.to_string()).collect()), ..Patch::default() };
    Desk::new(&mut st, &c).change(&id(1), &tags(&["лзш", "ОБЪЕКТ", "Лзш", "подстанция 110"]), false).unwrap();
    assert_eq!(line_of(&st, &c, &id(1)).tags, ["ЛЗШ", "объект", "подстанция_110"]);
    let known = |st: &Store| Book::new(st, &c).tags().unwrap().iter().map(|t| format!("{} {}", t.name, t.n)).collect::<Vec<_>>().join(", ");
    assert_eq!(known(&st), "ЛЗШ 2, объект 2, Дом 1, подстанция_110 1");
    Desk::new(&mut st, &c).remove(&id(1), false).unwrap();
    assert_eq!(known(&st), "Дом 1, ЛЗШ 1, объект 1");
    Desk::new(&mut st, &c).change(&id(2), &tags(&[]), false).unwrap();
    assert_eq!(known(&st), "");
}

#[test]
fn tags_of_a_repeat() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    let day = daily(&mut st, &c);
    let tags = |list: &[&str]| Patch { tags: Some(list.iter().map(|s| s.to_string()).collect()), ..Patch::default() };
    let all = |st: &Store| ["2026-12-22", "2026-12-24", "2026-12-25"].map(|d| line_of(st, &c, &day(d)).tags.join(" ")).join(" | ");
    Desk::new(&mut st, &c).change(&day("2026-12-24"), &tags(&["объект"]), true).unwrap();
    assert_eq!(all(&st), " | объект | объект");
    Desk::new(&mut st, &c).change(&day("2026-12-24"), &tags(&[]), false).unwrap();
    assert_eq!(all(&st), " |  | объект", "у одного дня меток может и не быть");
    Desk::new(&mut st, &c).change(&day("2026-12-24"), &tags(&["дом"]), true).unwrap();
    assert_eq!(all(&st), " | дом | дом");
}

#[test]
fn the_hours_of_the_scale() {
    let tmp = Tmp::new();
    let (mut st, c) = (tmp.store("aaaa"), Clock::at(NOON, 0));
    assert_eq!(Book::hours(&st), [8, 22]);
    Desk::new(&mut st, &c).set_hours(6, 24).unwrap();
    assert_eq!(Book::hours(&st), [6, 24]);
    assert!(Desk::new(&mut st, &c).set_hours(10, 13).is_err() && Desk::new(&mut st, &c).set_hours(8, 25).is_err());
}
