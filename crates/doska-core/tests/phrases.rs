//! Разбор строки: фразы с ответами — `tests/phrases.txt`. Случай 13 из таблицы «Трудные случаи» — здесь же.

mod common;
use common::*;
use doska_core::clock::Hm;
use doska_core::parse::{read, Ctx, Read, What};
use doska_core::records::{Ink, Kind};
use doska_core::Date;

const TODAY: &str = "2026-12-24";

fn ctx<'a>(page: Option<&str>, skip: &'a [String]) -> Ctx<'a> {
    Ctx { today: d(TODAY), now: hm("12:40"), page: page.map(d), skip }
}

/// Понятое — строкой, как в файле с ответами.
fn told(r: &Read) -> String {
    let day = |d: Date| if d.year() == 2026 { d.strftime("%d.%m").to_string() } else { d.strftime("%d.%m.%Y").to_string() };
    let mut out: Vec<String> = Vec::new();
    out.extend(r.day.map(|a| format!("{}{}", day(a), r.until.map_or(String::new(), |b| format!("..{}", day(b))))));
    out.extend(r.time.map(|t: Hm| t.to_string()));
    out.extend(r.dur.map(|m| format!("+{m}")));
    out.extend(r.zone.map(str::to_string));
    out.extend(r.repeat.as_ref().map(|x| format!("«{}»", x.label().replace('\u{a0}', " "))));
    out.extend(r.kind.map(|k| if k == Kind::Note { "заметка".into() } else { "событие".to_string() }));
    out.extend(r.ink.map(|i| if i == Ink::Work { "рабочее".into() } else { "личное".to_string() }));
    out.extend(r.top.then(|| "главное".into()));
    out.extend(r.tags.iter().map(|t| format!("#{t}")));
    out.join(" ")
}

#[test]
fn phrases_are_understood() {
    let (mut all, mut bad) = (0, Vec::new());
    for line in include_str!("phrases.txt").lines().filter(|l| !l.is_empty() && !l.starts_with("# ")) {
        let (phrase, text, want) = match line.strip_suffix(" =") {
            Some(p) => (p, p, ""),
            None => {
                let (p, rest) = line.split_once(" → ").unwrap_or_else(|| panic!("нет ответа: {line}"));
                let (text, want) = rest.split_once('|').unwrap_or_else(|| panic!("нет черты: {line}"));
                (p, text.trim(), want.trim())
            }
        };
        let r = read(phrase, ctx(Some(TODAY), &[]));
        all += 1;
        if (r.text.as_str(), told(&r).as_str()) != (text, want) {
            bad.push(format!("{phrase}\n    ждали: {text} | {want}\n    вышло: {} | {}", r.text, told(&r)));
        }
    }
    assert!(bad.is_empty(), "{} из {all}:\n{}", bad.len(), bad.join("\n"));
    assert!(all >= 250, "фраз {all}");
}

/// Отказались от понятого — слова остаются текстом, остальное по-прежнему понято.
#[test]
fn what_is_refused_stays_in_the_text() {
    let words = |phrase: &str, skip: &[&str]| {
        let skip: Vec<String> = skip.iter().map(|s| s.to_string()).collect();
        let r = read(phrase, ctx(Some(TODAY), &skip));
        (r.text.clone(), told(&r))
    };
    let r = read("Завтра в 15 созвон", ctx(Some(TODAY), &[]));
    let parts: Vec<_> = r.parts.iter().map(|p| (p.what, p.label.replace('\u{a0}', " "), p.words.join(" + "))).collect();
    assert_eq!(parts, [(What::Day, "25 декабря, пт".into(), "завтра".into()), (What::Time, "15:00".into(), "в 15".into())]);
    assert_eq!(words("Завтра в 15 созвон", &["завтра"]), ("Завтра созвон".into(), "15:00".into()));
    assert_eq!(words("Завтра в 15 созвон", &["завтра", "в 15"]), ("Завтра в 15 созвон".into(), "".into()));
    // Отказались от первой даты — понимаем вторую.
    assert_eq!(words("25.12 созвон в среду", &["25.12"]), ("25.12 созвон".into(), "30.12".into()));
    // Правило из двух мест строки снимается целиком.
    let r = read("ежемесячно 25-го оплатить хостинг", ctx(Some(TODAY), &[]));
    assert_eq!((r.parts.len(), r.parts[0].words.clone()), (1, vec!["ежемесячно".to_string(), "25-го".into()]));
    assert_eq!(words("ежемесячно 25-го оплатить хостинг", &["ежемесячно", "25-го"]), ("ежемесячно 25-го оплатить хостинг".into(), "".into()));
    // У повтора с днём начала понятых два: само правило и «с 12 января».
    let r = read("каждый вторник с 12 января английский", ctx(Some(TODAY), &[]));
    assert_eq!(r.parts.iter().map(|p| p.label.replace('\u{a0}', " ")).collect::<Vec<_>>(), ["с 12 января 2027", "каждый вторник"]);
}

#[test]
fn the_page_matters() {
    let on = |phrase: &str, page: Option<&str>| {
        let r = read(phrase, ctx(page, &[]));
        format!("{} | {}", r.text, told(&r))
    };
    // Слова о дне считаются от сегодня, на какой странице ни пиши.
    assert_eq!(on("завтра созвон", Some("2027-01-05")), "созвон | 25.12");
    assert_eq!(on("в 15 созвон", Some("2027-01-05")), "созвон | 15:00");
    // Повтор начинается с будущей страницы, на которой его написали, а с прошлой — с сегодняшнего дня.
    assert_eq!(on("каждый день зарядка", Some("2027-01-05")), "зарядка | 05.01.2027 «каждый день»");
    assert_eq!(on("каждый день зарядка", Some("2026-12-20")), "зарядка | 24.12 «каждый день»");
    assert_eq!(on("каждый вторник зарядка", Some("2027-01-06")), "зарядка | 12.01.2027 «каждый вторник»");
    // В «Когда-нибудь» времени без даты нет — оно остаётся словами.
    assert_eq!(on("в 15 созвон", None), "в 15 созвон | ");
    assert_eq!(on("созвон в 10:00 мск на час", None), "созвон в 10:00 мск | +60");
    assert_eq!(on("завтра в 15 созвон", None), "созвон | 25.12 15:00");
    assert_eq!(on("каждый день в 8 зарядка", None), "зарядка | 24.12 08:00 «каждый день»");
}

/// Слова на границе года, недели и месяца.
#[test]
fn days_are_counted_from_today() {
    let from = |today: &str, phrase: &str| {
        let r = read(phrase, Ctx { today: d(today), now: hm("23:30"), page: Some(d(today)), skip: &[] });
        r.day.unwrap().to_string()
    };
    assert_eq!(from("2026-12-31", "завтра на работу"), "2027-01-01");
    assert_eq!(from("2027-01-31", "через месяц поверка"), "2027-02-28");
    assert_eq!(from("2026-12-28", "в понедельник планёрка"), "2027-01-04", "сегодня понедельник — значит, следующий");
    assert_eq!(from("2026-12-28", "в следующий вторник сверка"), "2027-01-05", "завтра — этот вторник, а не следующий");
    assert_eq!(from("2026-12-27", "в выходные на дачу"), "2026-12-27", "выходные ещё идут");
    assert_eq!(from("2028-02-01", "29 февраля праздник"), "2028-02-29");
    assert_eq!(from("2027-01-30", "30-го сверка"), "2027-01-30");
    assert_eq!(from("2027-02-01", "31-го сверка"), "2027-03-31", "в феврале тридцать первого нет");
    assert_eq!(from("2026-12-24", "через час звонок"), "2026-12-25", "время ушло за полночь");
}
