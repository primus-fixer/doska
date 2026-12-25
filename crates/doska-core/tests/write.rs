//! Ввод строкой целиком: от написанного до записей. Случай 13 — из таблицы «Трудные случаи» в docs/plan.md.

mod common;
use common::*;
use doska_core::book::{Book, Colours, Line, Reading};
use doska_core::clock::Clock;
use doska_core::edit::{Desk, NewLine, Patch, SubEdit, Written, Wrote};
use doska_core::records::{Ink, Kind, State};
use doska_core::Store;

const DAY: &str = "2026-12-24";

fn how() -> Reading {
    Reading { guess: true, ..Reading::default() }
}

fn write(st: &mut Store, c: &Clock, w: Written) -> (doska_core::edit::Change, Wrote) {
    Desk::new(st, c).write(w, &mut Colours::default()).unwrap()
}

/// Правят готовую строку; `next` — и у всех следующих.
fn rewrite(st: &mut Store, c: &Clock, id: &str, was: &str, text: &str, next: bool) -> (doska_core::edit::Change, Wrote) {
    write(st, c, Written { id: id.into(), text: text.into(), new: None, next, how: Reading { was: Some(was.into()), ..Reading::default() } })
}

/// Новая строка на сегодняшней странице.
fn new(st: &mut Store, c: &Clock, n: u32, text: &str) -> Wrote {
    write(st, c, Written { id: id(n), text: text.into(), new: Some(line(n, DAY, "")), how: how(), ..Written::default() }).1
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
    let (change, w) = write(&mut st, &c, Written { id: id(1), text: "каждый вторник в 9 пробежка".into(), new: Some(line(1, DAY, "")), how: how(), ..Written::default() });
    assert_eq!((said(&w), change.line), ("каждый вторник, 9:00, с 29 декабря".into(), Some(format!("{}@2026-12-29", id(1)))));
    assert_eq!(words(&page(&st, &c, "2027-01-05")), ["пробежка"]);
    assert_eq!(said(&new(&mut st, &c, 2, "каждый день зарядка")), "каждый день");
    // Строка сохранилась, пока её писали, а потом стала повтором: всё вместе — одно «Вернуть».
    add(&mut st, &c, line(3, DAY, "по средам бассе"));
    let (change, _) = write(&mut st, &c, Written { id: id(3), text: "по средам бассейн".into(), how: how(), ..Written::default() });
    assert_eq!((change.line, words(&page(&st, &c, "2026-12-30"))), (Some(format!("{}@2026-12-30", id(3))), vec!["зарядка", "бассейн"]));
    assert_eq!(words(&page(&st, &c, DAY)), ["зарядка"]);
    // В строке повтора написали новое правило: дальше — по нему, а прошлые дни те же.
    let day = format!("{}@2027-01-06", id(3));
    let (change, _) = rewrite(&mut st, &c, &day, "бассейн", "бассейн каждую пятницу", false);
    assert_eq!(change.line, Some(format!("{}@2027-01-08", id(3))));
    let on = |day: &str| words(&page(&st, &c, day)).contains(&"бассейн");
    assert_eq!(["2026-12-30", "2027-01-06", "2027-01-08", "2027-01-15"].map(on), [true, false, true, true]);
}

/// Строку повтора правят на странице: сначала только у этого дня, «И следующие» — у всей серии с этого дня.
#[test]
fn a_repeat_is_rewritten_for_one_day_or_all_that_follow() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    new(&mut st, &c, 1, "каждый день в 9 зарядка");
    let of = |day: &str| format!("{}@{day}", id(1));
    let on = |st: &Store, day: &str| {
        let l = page(st, &c, day).rest.into_iter().next().unwrap();
        format!("{} {}", l.time.unwrap(), l.text)
    };
    rewrite(&mut st, &c, &of("2026-12-26"), "зарядка", "зарядка и душ в 10", false);
    assert_eq!(["2026-12-25", "2026-12-26", "2026-12-27"].map(|day| on(&st, day)), ["09:00 зарядка", "10:00 зарядка и душ", "09:00 зарядка"]);
    let (change, wrote) = rewrite(&mut st, &c, &of("2026-12-28"), "зарядка", "разминка в 8", true);
    assert_eq!((change.line, wrote), (None, Wrote::default()));
    assert_eq!(["2026-12-27", "2026-12-28", "2027-01-15"].map(|day| on(&st, day)), ["09:00 зарядка", "08:00 разминка", "08:00 разминка"]);
    // С новой датой переезжает вся серия: каждый вторник → каждую среду.
    new(&mut st, &c, 2, "по вторникам бассейн");
    let tue = format!("{}@2026-12-29", id(2));
    let (change, wrote) = rewrite(&mut st, &c, &tue, "бассейн", "бассейн 30.12", true);
    assert_eq!((change.line, said(&wrote)), (Some(format!("{}@2026-12-30", id(2))), "30 декабря".into()));
    let swims = |day: &str| words(&page(&st, &c, day)).contains(&"бассейн");
    assert_eq!(["2026-12-29", "2026-12-30", "2027-01-05", "2027-01-06"].map(swims), [false, true, false, true]);
}

/// Экран говорит с ядром на одном языке: поля и слова не меняются по отдельности.
#[test]
fn the_screen_and_the_core_speak_the_same_json() {
    use serde_json::json;
    let w: Written = serde_json::from_value(json!({
        "id": id(1), "text": "завтра в 15 созвон", "next": false,
        "new": {"id": id(1), "day": DAY, "after": null, "text": "завтра в 15 созвон", "kind": "task", "ink": "own", "time": null, "zone": null, "dur": null, "until": null, "top": false, "repeat": {"every": "week", "days": [2]}},
        "how": {"was": null, "skip": ["цвет рабочее"], "pen": "work", "guess": true, "typing": false},
    }))
    .unwrap();
    assert_eq!((w.how.pen, w.how.skip.len(), w.new.unwrap().repeat), (Ink::Work, 1, Some(doska_core::repeat::Rule::Week { days: vec![2] })));
    let dir = Tmp::new();
    let (st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let b = Book::new(&st, &c);
    let read = b.read("каждый вторник в 9 отправить смету #Отдел", &id(1), Some(d(DAY)), &how(), Colours::default().of(&b).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(read).unwrap(),
        json!({
            "text": "отправить смету", "day": "2026-12-29", "until": null, "time": "09:00", "zone": null, "dur": null, "repeat": {"every": "week", "days": [2]}, "kind": null, "ink": "work", "top": false,
            "tags": ["Отдел"],
            "parts": [
                {"what": "repeat", "label": "каждый вторник", "words": ["каждый вторник"]},
                {"what": "time", "label": "9:00", "words": ["в 9"]},
                {"what": "tag", "label": "#Отдел", "words": ["#отдел"]},
                {"what": "ink", "label": "рабочее", "words": ["цвет рабочее"], "why": "смету"},
            ],
        })
    );
    let edits: Vec<SubEdit> = serde_json::from_value(json!([{"text": "Подписать"}, {"done": true}, "gone"])).unwrap();
    assert_eq!(edits, [SubEdit::Text("Подписать".into()), SubEdit::Done(true), SubEdit::Gone]);
}

/// Готовую строку правят: понимаются только новые слова, а перенос оставляет след.
#[test]
fn an_old_line_is_read_only_where_it_is_new() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    add(&mut st, &c, at(1, DAY, "16:00", "Ответ на письмо 25.12"));
    let edit = |st: &mut Store, was: &str, text: &str| rewrite(st, &c, &id(1), was, text, false).1;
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
        let r = b.read(text, &id(9), Some(d(DAY)), &how, Colours::default().of(&b).unwrap()).unwrap();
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

/// Слова считаются один раз, а потом догоняют правки: новую строку, другой цвет, удаление через «Вернуть».
#[test]
fn colours_keep_up_with_edits() {
    let dir = Tmp::new();
    let (mut st, c) = (dir.store("a"), Clock::at(NOON, 0));
    let mut colours = Colours::default();
    let mut ink = |st: &Store| {
        let b = Book::new(st, &c);
        b.read("замеры в щите", &id(9), Some(d(DAY)), &how(), colours.of(&b).unwrap()).unwrap().ink
    };
    add(&mut st, &c, NewLine { ink: Ink::Work, ..line(1, DAY, "Замеры на вводе") });
    assert_eq!(ink(&st), None, "одной записи мало");
    let second = add(&mut st, &c, NewLine { ink: Ink::Work, ..line(2, DAY, "Замеры в шкафу") });
    assert_eq!(ink(&st), Some(Ink::Work));
    Desk::new(&mut st, &c).undo(&second).unwrap();
    assert_eq!(ink(&st), None, "вторую вернули");
    Desk::new(&mut st, &c).change(&id(1), &Patch { ink: Some(Ink::Own), ..Patch::default() }, false).unwrap();
    add(&mut st, &c, NewLine { ink: Ink::Work, ..line(3, DAY, "Замеры на стенде") });
    assert_eq!(ink(&st), None, "то личное, то рабочее");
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
    rewrite(&mut st, &c, &id(4), "ещё одно", "ещё одно завтра", false);
    assert!(!words(&page(&st, &c, DAY)).contains(&"ещё одно"));
}

/// Окошко быстрого ввода: то же понимание, а в ответ — куда легло.
#[test]
fn a_quick_line_says_where_it_went() {
    use doska_core::quick::{add, read, Quick};
    let dir = Tmp::new();
    let (mut st, c, mut colours) = (dir.store("a"), Clock::at(NOON, 0), Colours::default());
    let q = |text: &str| Quick { text: text.into(), guess: true, ..Quick::default() };
    let mut put = |q: &Quick| add(&mut st, &c, &mut colours, q, &[]).unwrap();
    assert_eq!(put(&q("завтра в 15 каток")).said, "Записано: завтра, 15:00");
    assert_eq!(put(&q("в 18 каток")).said, "Записано: сегодня, 18:00");
    // Цвет подсказали слова — об этом тоже сказано.
    assert_eq!((put(&q("завтра в 15 планёрка")).said, put(&q("планёрка")).said), ("Записано: завтра, 15:00, рабочее".into(), "Записано: сегодня, рабочее".to_string()));
    let a = put(&Quick { note: "https://example.com".into(), pen: Ink::Work, ..q("Прочитать статью") });
    assert_eq!((a.said.as_str(), a.day), ("Записано: сегодня", Some(d(DAY))));
    assert_eq!(put(&q("каждый вторник в 9 пробежка")).said.replace('\u{a0}', " "), "Записано: каждый вторник, 9:00, с 29 декабря");
    let today = page(&st, &c, DAY);
    let l = today.lines().find(|l| l.text == "Прочитать статью").unwrap();
    assert_eq!((l.note.as_str(), l.ink), ("https://example.com", Ink::Work));
    // Подсказку сняли — слова остались текстом; пустое не записывается.
    let r = read(&st, &c, &mut colours, &Quick { skip: vec!["завтра".into()], ..q("завтра ужин") }).unwrap();
    assert_eq!((r.text.as_str(), r.parts.len()), ("завтра ужин", 0));
    assert!(add(&mut st, &c, &mut colours, &q("  "), &[]).is_err());
}

/// «Поделиться» снимком: со словами — дело, как обычно, без слов — заметка.
#[test]
fn a_shared_photo_becomes_a_note_or_a_line() {
    use doska_core::photos::NewPhoto;
    use doska_core::quick::{add, Quick};
    let dir = Tmp::new();
    let (mut st, c, mut colours) = (dir.store("a"), Clock::at(NOON, 0), Colours::default());
    let shot = |n: u8| NewPhoto { id: format!("{n:08x}"), full: vec![0xFF, 0xD8, 0xFF, n], small: vec![0xFF, 0xD8, 0xFF, 0, n], w: 40, h: 30 };
    let mut put = |text: &str, photos: &[NewPhoto]| add(&mut st, &c, &mut colours, &Quick { text: text.into(), guess: true, ..Quick::default() }, photos).unwrap();
    assert_eq!(put("", &[shot(1), shot(2)]).said, "Записано: сегодня");
    assert_eq!(put("завтра в 15 сверить щит", &[shot(3)]).said, "Записано: завтра, 15:00");
    // Повтор: снимок — у первого дня.
    put("каждый вторник обход", &[shot(4)]);
    let of = |day: &str| page(&st, &c, day).lines().map(|l| (l.text.clone(), l.kind, l.photos.len())).collect::<Vec<_>>();
    assert_eq!(of(DAY), [("Фото".to_string(), Kind::Note, 2)]);
    assert_eq!(of("2026-12-25"), [("сверить щит".to_string(), Kind::Task, 1)]);
    // Написали только день — заметка на тот день.
    assert_eq!(add(&mut st, &c, &mut colours, &Quick { text: "послезавтра".into(), guess: true, ..Quick::default() }, &[shot(6)]).unwrap().said, "Записано: 26\u{a0}декабря");
    let of = |day: &str| page(&st, &c, day).lines().map(|l| (l.text.clone(), l.kind, l.photos.len())).collect::<Vec<_>>();
    assert_eq!(of("2026-12-26"), [("Фото".to_string(), Kind::Note, 1)]);
    assert_eq!((of("2026-12-29"), of("2027-01-05")), (vec![("обход".to_string(), Kind::Task, 1)], vec![("обход".to_string(), Kind::Task, 0)]));
    // Снимок не подошёл — не записано ничего.
    let bad = NewPhoto { full: b"GIF89a".to_vec(), ..shot(5) };
    let n = st.event_count().unwrap();
    assert!(add(&mut st, &c, &mut colours, &Quick { text: "Лишнее".into(), ..Quick::default() }, &[bad]).is_err());
    assert_eq!(st.event_count().unwrap(), n);
}
