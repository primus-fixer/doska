//! Поиск: по чему находится, в каком порядке и как догоняет правки — свои и другого устройства.

mod common;
use common::*;
use doska_core::book::Book;
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine, Patch, SubEdit};
use doska_core::filter::{Filter, Hide, What};
use doska_core::find::{Found, Hit, Index, Where};
use doska_core::records::{Ink, Kind, State, Term};
use doska_core::repeat::Rule;
use doska_core::stats::Words;
use doska_core::Store;

fn find(ix: &mut Index, st: &Store, c: &Clock, q: &str) -> Found {
    ix.find(&Book::new(st, c), q, &Filter::default()).unwrap()
}

/// Найденное словами: «28.12 Созвон | 20.12 Созвон вчерашний | - Без даты».
fn told(f: &Found) -> String {
    let one = |h: &Hit| format!("{} {}", h.line.day.map_or("-".into(), |d| d.strftime("%d.%m").to_string()), h.line.text);
    let list = |l: &[Hit]| l.iter().map(one).collect::<Vec<_>>().join(", ");
    format!("{} | {} | {}", list(&f.ahead), list(&f.past), list(&f.loose))
}

fn change(st: &mut Store, c: &Clock, id: &str, p: Patch, next: bool) {
    Desk::new(st, c).change(id, &p, next).unwrap();
}

fn text(s: &str) -> Patch {
    Patch { text: Some(s.into()), ..Patch::default() }
}

fn note(s: &str) -> Patch {
    Patch { note: Some(s.into()), ..Patch::default() }
}

#[test]
fn a_word_is_found_in_any_form_and_place() {
    let tmp = Tmp::new();
    let (mut st, c, mut ix) = (tmp.store("aaaa"), Clock::at(NOON, 0), Index::default());
    add(&mut st, &c, NewLine { tags: vec!["Объект_110".into()], ..line(1, "2026-12-24", "Отправить акты заказчику") });
    add(&mut st, &c, NewLine { note: "Адрес: Ленина, 5.\nПропуск заказан, спросить Щукина на проходной; без пропуска не пустят никого и никогда, проверено".into(), ..line(2, "2026-12-26", "Склад") });
    add(&mut st, &c, line(3, "2026-12-20", "Отчёт за ноябрь"));
    add(&mut st, &c, NewLine { day: None, ..line(4, "2026-12-24", "Прочитать про отчётность") });
    Desk::new(&mut st, &c).sub(&id(1), "1", &SubEdit::Text("Подписать у директора".into()), false).unwrap();

    let mut told_of = |q: &str| told(&find(&mut ix, &st, &c, q));
    assert_eq!(told_of("отчеты"), " | 20.12 Отчёт за ноябрь | - Прочитать про отчётность");
    assert_eq!(told_of("otchet"), told_of("отчёт"), "в транслите");
    assert_eq!(told_of("акт директору"), "24.12 Отправить акты заказчику |  | ", "одно слово в тексте, другое в подпункте");
    assert_eq!((told_of("объект"), told_of("#объ")), ("24.12 Отправить акты заказчику |  | ".into(), "24.12 Отправить акты заказчику |  | ".into()));
    assert_eq!(told_of("#акты"), " |  | ", "после # — только метки");
    assert_eq!(told_of("#объект_110 склад"), " |  | ");
    assert_eq!((told_of(""), told_of(" # "), told_of("а")), (" |  | ".into(), " |  | ".into(), " |  | ".into()));

    // Забыли переключить раскладку.
    let f = find(&mut ix, &st, &c, "crkfl");
    assert_eq!((told(&f), f.other.as_deref()), ("26.12 Склад |  | ".into(), Some("склад")));
    assert_eq!(find(&mut ix, &st, &c, "склад").other, None);

    // Что подошло — видно: в тексте, в заметке, в подпункте, в метке.
    let hit = |ix: &mut Index, q: &str| find(ix, &st, &c, q).ahead.remove(0);
    let shown = |h: &Hit| {
        let cut = |s: &str, spots: &[(usize, usize)]| spots.iter().map(|(a, b)| String::from_utf16_lossy(&s.encode_utf16().collect::<Vec<_>>()[*a..*b])).collect::<Vec<_>>().join("+");
        let also = h.also.as_ref().map(|a| format!("{:?}: {} [{}]", a.what, a.text, cut(&a.text, &a.spots)));
        format!("[{}] {}", cut(&h.line.text, &h.spots), also.unwrap_or_default())
    };
    assert_eq!(shown(&hit(&mut ix, "заказчики акт")), "[акты+заказчику] ");
    assert_eq!(shown(&hit(&mut ix, "щукин")), "[] Note: Пропуск заказан, спросить Щукина на проходной; без пропуска не пустят никого и никогда, проверено [Щукина]");
    assert_eq!(shown(&hit(&mut ix, "ленина склад")), "[Склад] Note: Адрес: Ленина, 5. [Ленина]");
    assert_eq!(shown(&hit(&mut ix, "проверить")), "[] Note: … не пустят никого и никогда, проверено [проверено]", "длинная — только вокруг слова");
    assert_eq!(shown(&hit(&mut ix, "подписать")), "[] Sub: Подписать у директора [Подписать]");
    assert_eq!(shown(&hit(&mut ix, "110")), "[] Tag: #Объект_110 [110]");
    assert_eq!(shown(&hit(&mut ix, "#объект")), "[] ", "искали по метке — она и так ясна");
    assert_eq!(hit(&mut ix, "подписать").also.unwrap().what, Where::Sub);

    add(&mut st, &c, line(6, "2026-12-25", "созвон"));
    for q in ["созвонами", "sozvon", "cjpdjy"] {
        assert_eq!(told(&find(&mut ix, &st, &c, q)), "25.12 созвон |  | ", "{q}");
    }

    // Смайлик в JavaScript — два знака.
    add(&mut st, &c, line(5, "2026-12-25", "🎄 ёлка"));
    assert_eq!(find(&mut ix, &st, &c, "елку").ahead[0].spots, [(3, 7)]);
}

#[test]
fn near_days_come_first() {
    let tmp = Tmp::new();
    let (mut st, c, mut ix) = (tmp.store("aaaa"), Clock::at(NOON, 0), Index::default());
    for (n, day) in [(1, "2026-12-28"), (2, "2026-12-24"), (3, "2026-12-10"), (4, "2026-12-23"), (5, "2027-01-15")] {
        add(&mut st, &c, line(n, day, &format!("сверка {n}")));
    }
    add(&mut st, &c, at(6, "2026-12-24", "18:00", "сверка 6"));
    add(&mut st, &c, at(7, "2026-12-24", "9:00", "сверка 7"));
    // Событие ещё идёт — оно не в прошлом.
    add(&mut st, &c, NewLine { kind: doska_core::records::Kind::Event, until: Some(d("2026-12-25")), ..line(8, "2026-12-21", "сверка 8") });
    assert_eq!(told(&find(&mut ix, &st, &c, "сверка")), "21.12 сверка 8, 24.12 сверка 7, 24.12 сверка 6, 24.12 сверка 2, 28.12 сверка 1, 15.01 сверка 5 | 23.12 сверка 4, 10.12 сверка 3 | ");
    for n in 100..400 {
        let day = doska_core::clock::add_days(d("2026-01-01"), n as i32 - 100).to_string();
        add(&mut st, &c, line(n, &day, "сверка старая"));
    }
    let f = find(&mut ix, &st, &c, "сверка");
    assert_eq!((f.all, f.ahead.len(), f.past.len()), (308, 6, 100));
}

#[test]
fn a_repeat_is_found_once_and_its_day_by_its_own_words() {
    let tmp = Tmp::new();
    let (mut st, c, mut ix) = (tmp.store("aaaa"), Clock::at(NOON, 0), Index::default());
    add(&mut st, &c, NewLine { repeat: Some(Rule::Week { days: vec![2] }), ..line(1, "2026-12-01", "Планёрка") });
    let day = |d: &str| format!("{}@{d}", id(1));
    change(&mut st, &c, &day("2026-12-15"), note("Обсудили смету на кабель"), false);
    assert_eq!(told(&find(&mut ix, &st, &c, "планерки")), "29.12 Планёрка |  | ", "ближайший вторник");
    assert_eq!(told(&find(&mut ix, &st, &c, "смета")), " | 15.12 Планёрка | ", "слово есть только у этого дня");
    assert_eq!(told(&find(&mut ix, &st, &c, "планёрка смета")), " | 15.12 Планёрка | ", "одно слово общее, другое — его");
    assert_eq!(find(&mut ix, &st, &c, "смета").past[0].line.repeat.as_ref().unwrap().label, "каждый вторник");

    // С 22 декабря она называется иначе: старое название находит старый день.
    change(&mut st, &c, &day("2026-12-22"), text("Летучка"), true);
    assert_eq!(told(&find(&mut ix, &st, &c, "летучка")), "29.12 Летучка |  | ");
    assert_eq!(told(&find(&mut ix, &st, &c, "планёрка")), " | 15.12 Планёрка | ");
    // Больше не повторяется — последний день; удалили день — его нет.
    Desk::new(&mut st, &c).remove(&day("2026-12-29"), true).unwrap();
    assert_eq!(told(&find(&mut ix, &st, &c, "летучка")), " | 22.12 Летучка | ");
    Desk::new(&mut st, &c).remove(&day("2026-12-15"), false).unwrap();
    assert_eq!(told(&find(&mut ix, &st, &c, "смета")), " |  | ");
}

/// Указатель живёт, пока открыта «Доска»: всё, что меняется, он догоняет.
#[test]
fn the_index_keeps_up() {
    let tmp = Tmp::new();
    let (mut a, mut b, c, mut ix) = (tmp.store("aaaa"), tmp.store("bbbb"), Clock::at(NOON, 0), Index::default());
    add(&mut a, &c, line(1, "2026-12-24", "Купить ёлку"));
    assert_eq!(told(&find(&mut ix, &a, &c, "ёлка")), "24.12 Купить ёлку |  | ");
    change(&mut a, &c, &id(1), Patch { tags: Some(vec!["дом".into()]), ..text("Купить гирлянду") }, false);
    assert_eq!((told(&find(&mut ix, &a, &c, "ёлка")), told(&find(&mut ix, &a, &c, "#дом"))), (" |  | ".into(), "24.12 Купить гирлянду |  | ".into()));
    let gone = Desk::new(&mut a, &c).remove(&id(1), false).unwrap();
    assert_eq!(told(&find(&mut ix, &a, &c, "гирлянда")), " |  | ");
    Desk::new(&mut a, &c).undo(&gone).unwrap();
    assert_eq!(told(&find(&mut ix, &a, &c, "гирлянда")), "24.12 Купить гирлянду |  | ");

    // На другом устройстве писали, пока связи не было: его правки старше наших, но в поиск попадают.
    add(&mut b, &c, line(2, "2026-12-25", "Позвонить в сервис"));
    for n in 10..30 {
        add(&mut a, &c, line(n, "2026-12-26", "Дело"));
    }
    assert_eq!(told(&find(&mut ix, &a, &c, "сервис")), " |  | ");
    sync(&mut a, &mut b);
    assert_eq!(told(&find(&mut ix, &a, &c, "сервис")), "25.12 Позвонить в сервис |  | ");
    assert_eq!(told(&find(&mut Index::default(), &b, &c, "гирлянда")), "24.12 Купить гирлянду |  | ");
    // Подпункт и заметка пропали — слово больше не находится.
    Desk::new(&mut a, &c).sub(&id(2), "1", &SubEdit::Text("взять квитанцию".into()), false).unwrap();
    change(&mut a, &c, &id(2), note("номер заказа 5512"), false);
    assert_eq!((find(&mut ix, &a, &c, "квитанция").all, find(&mut ix, &a, &c, "5512").all), (1, 1));
    Desk::new(&mut a, &c).sub(&id(2), "1", &SubEdit::Gone, false).unwrap();
    change(&mut a, &c, &id(2), note(""), false);
    assert_eq!((find(&mut ix, &a, &c, "квитанция").all, find(&mut ix, &a, &c, "5512").all), (0, 0));
}

/// С фильтром слово писать не обязательно; без фильтра пустой запрос ничего не находит.
#[test]
fn the_filter_works_with_words_and_without() {
    let tmp = Tmp::new();
    let (mut st, c, mut ix) = (tmp.store("aaaa"), Clock::at(NOON, 0), Index::default());
    let tags = |t: &str| vec![t.to_string()];
    add(&mut st, &c, NewLine { ink: Ink::Work, tags: tags("Объект"), top: true, ..line(1, "2026-12-24", "Отправить акты") });
    add(&mut st, &c, NewLine { ink: Ink::Work, ..line(2, "2026-12-22", "Проверить акты") });
    add(&mut st, &c, NewLine { tags: tags("дом"), top: true, ..line(3, "2026-12-26", "Купить лампу") });
    add(&mut st, &c, NewLine { kind: Kind::Event, until: Some(d("2026-12-30")), ink: Ink::Work, ..line(4, "2026-12-28", "Командировка") });
    add(&mut st, &c, NewLine { kind: Kind::Note, day: None, ..line(5, "2026-12-24", "Размеры шкафа") });
    add(&mut st, &c, NewLine { repeat: Some(Rule::Day), ink: Ink::Work, ..line(6, "2026-12-20", "Планёрка") });
    Desk::new(&mut st, &c).mark(&id(2), Some(State::Done)).unwrap();
    let mut of = |st: &Store, q: &str, f: Filter| told(&ix.find(&Book::new(st, &c), q, &f).unwrap());
    let f = Filter::default;
    let work = || Filter { ink: Some(Ink::Work), ..f() };
    assert_eq!(of(&st, "", work()), "24.12 Отправить акты, 24.12 Планёрка, 28.12 Командировка | 22.12 Проверить акты | ", "повтор — один раз");
    assert_eq!(of(&st, "акты", work()), "24.12 Отправить акты | 22.12 Проверить акты | ");
    assert_eq!(of(&st, "акты", Filter { hide: vec![Hide::Done], ..work() }), "24.12 Отправить акты |  | ");
    assert_eq!(of(&st, "", Filter { tags: tags("объект"), ..f() }), "24.12 Отправить акты |  | ");
    assert_eq!(of(&st, "", Filter { tags: vec!["ОБЪЕКТ".into(), "дом".into()], ..f() }), "24.12 Отправить акты, 26.12 Купить лампу |  | ");
    assert_eq!(of(&st, "", Filter { what: vec![What::Event, What::Note], ..f() }), "28.12 Командировка |  | - Размеры шкафа");
    assert_eq!(of(&st, "", Filter { what: vec![What::Main], ..f() }), "24.12 Отправить акты, 26.12 Купить лампу |  | ");
    assert_eq!(of(&st, "", Filter { hide: vec![Hide::Repeat], ..work() }), "24.12 Отправить акты, 28.12 Командировка | 22.12 Проверить акты | ");
    assert_eq!((of(&st, "", f()), of(&st, "лампу", work())), (" |  | ".into(), " |  | ".into()));

    // Сегодня планёрка отмечена — «без сделанного» показывает завтрашнюю; главной сделали послезавтрашнюю — находится она.
    let day = |d: &str| format!("{}@{d}", id(6));
    Desk::new(&mut st, &c).mark(&day("2026-12-24"), Some(State::Done)).unwrap();
    Desk::new(&mut st, &c).star(&day("2026-12-26"), true).unwrap();
    assert_eq!(of(&st, "планёрка", Filter { hide: vec![Hide::Done], ..f() }), "25.12 Планёрка |  | ");
    assert_eq!(of(&st, "", Filter { what: vec![What::Main], ..work() }), "24.12 Отправить акты, 26.12 Планёрка |  | ");
    // Дело перенесли — главным оно остаётся на новой странице; снятая звёздочка из поиска уходит.
    send(&mut st, &c, 3, Some("2026-12-29"));
    assert_eq!(of(&st, "", Filter { what: vec![What::Main], ink: Some(Ink::Own), ..f() }), "29.12 Купить лампу |  | ");
    Desk::new(&mut st, &c).star(&id(3), false).unwrap();
    assert_eq!(of(&st, "", Filter { what: vec![What::Main], ink: Some(Ink::Own), ..f() }), " |  | ");
}

#[test]
fn own_words_are_found_too() {
    let tmp = Tmp::new();
    let (mut a, mut b, c, mut ix) = (tmp.store("aaaa"), tmp.store("bbbb"), Clock::at(NOON, 0), Index::default());
    let say = |st: &mut Store, term, day: &str, text: &str| Desk::new(st, &c).say(&Words { term, from: d(day), text: text.into() }).unwrap();
    add(&mut a, &c, line(1, "2026-12-24", "Доделать смету"));
    say(&mut a, Term::Week, "2026-12-14", "Смету доделал, акты ушли.\nПисьма откладывал до пятницы — отвечать на них с утра.");
    say(&mut a, Term::Month, "2026-11-01", "Две недели съел стенд.");
    let f = find(&mut ix, &a, &c, "смета");
    assert_eq!((f.all, f.ahead.len(), f.said.len()), (2, 1, 1));
    let s = &f.said[0];
    assert_eq!((s.term, s.from, s.text.as_str(), s.spots.clone()), (Term::Week, d("2026-12-14"), "Смету доделал, акты ушли.", vec![(0, 5)]));
    assert_eq!(find(&mut ix, &a, &c, "письмо").said[0].text, "Письма откладывал до пятницы — отвечать на них с утра.", "только строчка со словом");
    assert_eq!((find(&mut ix, &a, &c, "#смета").all, find(&mut ix, &a, &c, "").all), (0, 0));
    assert_eq!(ix.find(&Book::new(&a, &c), "стенд", &Filter { ink: Some(Ink::Work), ..Filter::default() }).unwrap().all, 0, "под фильтром слов нет: они ничьи");
    // Последние — первыми; поправленное и пришедшее с другого устройства — тоже находится.
    say(&mut a, Term::Week, "2026-12-21", "Стенд показали");
    assert_eq!(find(&mut ix, &a, &c, "стенда").said.iter().map(|s| (s.term, s.from)).collect::<Vec<_>>(), [(Term::Week, d("2026-12-21")), (Term::Month, d("2026-11-01"))]);
    say(&mut a, Term::Week, "2026-12-21", "");
    assert_eq!(find(&mut ix, &a, &c, "показали").all, 0);
    sync(&mut a, &mut b);
    say(&mut b, Term::Year, "2026-05-05", "Год прошёл не зря");
    sync(&mut a, &mut b);
    assert_eq!(find(&mut ix, &a, &c, "год").said[0].from, d("2026-01-01"));
    assert_eq!(find(&mut Index::default(), &b, &c, "ujl").said.len(), 1, "и в другой раскладке");
}
