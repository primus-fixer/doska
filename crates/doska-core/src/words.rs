//! Даты словами: «25 декабря», «чт», «завтра».

use crate::clock::{days_between, Hm};
use jiff::civil::Date;

pub const MONTHS: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
/// На отрывном календаре: «декабрь».
pub const MONTH_NAMES: [&str; 12] = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];
pub const WEEKDAYS: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
/// Дни недели коротко, с понедельника.
pub const SHORT: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];
/// «со среды», «кроме среды»
pub const FROM_DAY: [&str; 7] = ["понедельника", "вторника", "среды", "четверга", "пятницы", "субботы", "воскресенья"];

/// День недели: 1 — понедельник, 7 — воскресенье.
pub fn weekday(day: Date) -> u8 {
    day.weekday().to_monday_one_offset() as u8
}

/// «25 декабря»; в другом году — «5 января 2027».
pub fn day_month(day: Date, today: Date) -> String {
    let words = format!("{}\u{a0}{}", day.day(), MONTHS[day.month() as usize - 1]);
    if day.year() == today.year() { words } else { format!("{words} {}", day.year()) }
}

/// «25 декабря, пт»
pub fn full(day: Date, today: Date) -> String {
    format!("{}, {}", day_month(day, today), SHORT[weekday(day) as usize - 1])
}

/// «28–30 декабря», а через границу месяца — «28 декабря – 8 января 2027».
pub fn range(from: Date, to: Date, today: Date) -> String {
    if (from.year(), from.month()) == (to.year(), to.month()) {
        format!("{}–{}", from.day(), day_month(to, today))
    } else {
        format!("{} – {}", day_month(from, today), day_month(to, today))
    }
}

/// Куда попало дело: «сегодня», «завтра», «26 декабря», «когда-нибудь».
pub fn when(day: Option<Date>, today: Date) -> String {
    match day {
        None => "когда-нибудь".into(),
        Some(d) => match days_between(today, d) {
            0 => "сегодня".into(),
            1 => "завтра".into(),
            _ => day_month(d, today),
        },
    }
}

/// «9:30», «0:05» — без лишнего нуля впереди.
pub fn clock(time: Hm) -> String {
    format!("{}:{:02}", time.minutes() / 60, time.minutes() % 60)
}

/// «1 ч 30 мин»
pub fn span(minutes: u32) -> String {
    let (h, m) = (minutes / 60, minutes % 60);
    match (h, m) {
        (0, m) => format!("{m}\u{a0}мин"),
        (h, 0) => format!("{h}\u{a0}ч"),
        (h, m) => format!("{h}\u{a0}ч {m}\u{a0}мин"),
    }
}

/// Слово в нужной форме: `plural(3, "день", "дня", "дней")` → «дня».
pub fn plural<'a>(n: u32, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    match (n % 10, n % 100) {
        (1, b) if b != 11 => one,
        (2..=4, b) if !(12..=14).contains(&b) => few,
        _ => many,
    }
}

/// «а», «а и б», «а, б и в»
pub fn list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => format!("{} и {last}", head.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn dates_in_words() {
        let today = date(2026, 12, 24);
        assert_eq!(full(date(2026, 12, 25), today), "25\u{a0}декабря, пт");
        assert_eq!(full(date(2027, 1, 5), today), "5\u{a0}января 2027, вт");
        assert_eq!(range(date(2026, 12, 28), date(2026, 12, 30), today), "28–30\u{a0}декабря");
        assert_eq!(range(date(2026, 12, 28), date(2027, 1, 8), today), "28\u{a0}декабря – 8\u{a0}января 2027");
        assert_eq!([when(Some(today), today), when(Some(date(2026, 12, 25)), today), when(None, today)], ["сегодня", "завтра", "когда-нибудь"]);
        assert_eq!([Hm::new(570), Hm::new(5), Hm::new(900)].map(clock), ["9:30", "0:05", "15:00"]);
        assert_eq!([span(30), span(120), span(90)], ["30\u{a0}мин", "2\u{a0}ч", "1\u{a0}ч 30\u{a0}мин"]);
        assert_eq!([1, 3, 5, 11, 12, 21, 22].map(|n| plural(n, "день", "дня", "дней")), ["день", "дня", "дней", "дней", "дней", "день", "дня"]);
    }
}
