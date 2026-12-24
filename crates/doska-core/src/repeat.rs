//! Правило повтора: по каким дням стоит дело.
//!
//! Повторы не размножаются: хранится правило, а дни считаются при показе. Нет такого числа в месяце — повтор встаёт на
//! последний день: 31-е в апреле — 30-го, 29 февраля в обычный год — 28-го.

use crate::book::day_kind;
use crate::clock::{add_days, days_between};
use crate::words::{list, plural, weekday, FROM_DAY, MONTHS, SHORT};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "every", rename_all = "lowercase")]
pub enum Rule {
    /// С этого дня повтора нет.
    Never,
    /// Только этот день: повтор убрали, а дело осталось.
    Once,
    Day,
    /// По рабочим дням производственного календаря.
    Workday,
    /// По дням недели: 1 — понедельник, 7 — воскресенье.
    Week { days: Vec<u8> },
    /// По числам.
    Month { days: Vec<u8> },
    /// В последний день месяца.
    Last,
    Year { month: u8, day: u8 },
    /// Каждые `n` дней, считая от дня, с которого действует правило.
    Days { n: u16 },
    /// Через `n` дней после выполнения: пока дело не сделано, следующего нет.
    After { n: u16 },
    /// Правило из более новой версии: здесь такой повтор не виден.
    #[serde(other)]
    Unknown,
}

const EVERY: [&str; 7] = ["каждый понедельник", "каждый вторник", "каждую среду", "каждый четверг", "каждую пятницу", "каждую субботу", "каждое воскресенье"];
const ON: [&str; 7] = ["понедельникам", "вторникам", "средам", "четвергам", "пятницам", "субботам", "воскресеньям"];
/// Реже, чем раз в столько дней, повторов не бывает.
const MAX_DAYS: u16 = 999;

impl Rule {
    /// Правило, каким его задали: дни по порядку и без повторов, «каждый 1 день» — это каждый день. `None` — так не бывает.
    pub fn clean(self) -> Option<Rule> {
        let tidy = |mut days: Vec<u8>, max: u8| {
            days.retain(|d| (1..=max).contains(d));
            days.sort_unstable();
            days.dedup();
            (!days.is_empty()).then_some(days)
        };
        match self {
            Rule::Week { days } => tidy(days, 7).map(|days| if days.len() == 7 { Rule::Day } else { Rule::Week { days } }),
            Rule::Month { days } => tidy(days, 31).map(|days| Rule::Month { days }),
            Rule::Year { month, day } => Date::new(2028, month as i8, day as i8).is_ok().then_some(Rule::Year { month, day }),
            Rule::Days { n: 1 } => Some(Rule::Day),
            Rule::Days { n } | Rule::After { n } if !(1..=MAX_DAYS).contains(&n) => None,
            Rule::Never | Rule::Unknown => None,
            other => Some(other),
        }
    }

    /// Стоит ли повтор в этот день. `start` — день, с которого действует правило. У «после выполнения» следующие дни зависят
    /// от отметок: их считает [`crate::book`].
    pub fn hits(&self, start: Date, day: Date) -> bool {
        let last = day.days_in_month() as u8;
        let n = day.day() as u8;
        day >= start
            && match self {
                Rule::Never | Rule::Unknown => false,
                Rule::Once | Rule::After { .. } => day == start,
                Rule::Day => true,
                Rule::Workday => !day_kind(day).0,
                Rule::Week { days } => days.contains(&weekday(day)),
                Rule::Month { days } => days.iter().any(|d| n == (*d).min(last)),
                Rule::Last => n == last,
                Rule::Year { month, day: d } => day.month() as u8 == *month && n == (*d).min(last),
                Rule::Days { n } => days_between(start, day) % (*n).max(1) as i32 == 0,
            }
    }

    /// Первый день повтора: ближайший подходящий, сам `from` тоже считается.
    pub fn first(&self, from: Date) -> Option<Date> {
        (0..=366).map(|n| add_days(from, n)).find(|d| self.hits(from, *d))
    }

    /// То же правило, когда день `from` со всеми следующими перенесли на `to`: каждый вторник → каждую среду.
    pub fn moved(&self, from: Date, to: Date) -> Rule {
        let (last, was) = (from.days_in_month() as u8, from.day() as u8);
        let rule = match self {
            Rule::Week { days } => Rule::Week { days: days.iter().map(|d| if *d == weekday(from) { weekday(to) } else { *d }).collect() },
            Rule::Month { days } => Rule::Month { days: days.iter().map(|d| if (*d).min(last) == was { to.day() as u8 } else { *d }).collect() },
            Rule::Last if to.day() != to.days_in_month() => Rule::Month { days: vec![to.day() as u8] },
            Rule::Year { .. } => Rule::Year { month: to.month() as u8, day: to.day() as u8 },
            other => other.clone(),
        };
        rule.clean().unwrap_or(Rule::Never)
    }

    /// Словами: «каждый вторник», «каждое 5-е и 20-е», «через 3 дня после выполнения».
    pub fn label(&self) -> String {
        // «каждые 3 дня», «каждые 2 недели»
        let period = |n: u16| match n {
            n if n % 7 == 0 => format!("{} {}", n / 7, plural(n as u32 / 7, "неделю", "недели", "недель")),
            n => format!("{n} {}", plural(n as u32, "день", "дня", "дней")),
        };
        match self {
            Rule::Never | Rule::Once | Rule::Unknown => String::new(),
            Rule::Day => "каждый день".into(),
            Rule::Workday => "по будням".into(),
            Rule::Week { days } => match days.as_slice() {
                [6, 7] => "по выходным".into(),
                [d] => EVERY[*d as usize - 1].into(),
                [a, b] => format!("по {} и {}", ON[*a as usize - 1], ON[*b as usize - 1]),
                // «По будням» — по производственному календарю, а здесь и праздничный понедельник — понедельник.
                [1, 2, 3, 4, 5] => "с понедельника по пятницу".into(),
                six if six.len() == 6 => {
                    let free = (1..=7).find(|d| !six.contains(d)).unwrap_or(7);
                    format!("каждый день, кроме {}", FROM_DAY[free as usize - 1])
                }
                many => format!("по {}", list(&many.iter().map(|d| SHORT[*d as usize - 1].into()).collect::<Vec<_>>())),
            },
            Rule::Month { days } => format!("каждое {}", list(&days.iter().map(|d| format!("{d}-е")).collect::<Vec<_>>())),
            Rule::Last => "в последний день месяца".into(),
            Rule::Year { month, day } => format!("каждый год {day}\u{a0}{}", MONTHS[*month as usize - 1]),
            Rule::Days { n: 2 } => "через день".into(),
            Rule::Days { n: 7 } => "раз в неделю".into(),
            Rule::Days { n } => match if n % 7 == 0 { n / 7 } else { *n } {
                k if k % 10 == 1 && k % 100 != 11 => format!("раз в {}", period(*n)),
                _ => format!("каждые {}", period(*n)),
            },
            Rule::After { n: 7 } => "через неделю после выполнения".into(),
            Rule::After { n } => format!("через {} после выполнения", period(*n)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use serde_json::json;

    fn d(s: &str) -> Date {
        s.parse().unwrap()
    }

    /// Дни повтора с `start`, первые `n`.
    fn days(rule: &Rule, start: &str, n: usize) -> Vec<String> {
        let start = d(start);
        (0..2000).map(|i| add_days(start, i)).filter(|x| rule.hits(start, *x)).take(n).map(|x| x.to_string()).collect()
    }

    /// Правила лежат на устройствах и ходят между ними: их вид не меняется.
    #[test]
    fn rules_keep_their_shape() {
        for (rule, want) in [
            (Rule::Day, json!({"every": "day"})),
            (Rule::Workday, json!({"every": "workday"})),
            (Rule::Week { days: vec![2, 4] }, json!({"every": "week", "days": [2, 4]})),
            (Rule::Month { days: vec![31] }, json!({"every": "month", "days": [31]})),
            (Rule::Last, json!({"every": "last"})),
            (Rule::Year { month: 2, day: 29 }, json!({"every": "year", "month": 2, "day": 29})),
            (Rule::Days { n: 3 }, json!({"every": "days", "n": 3})),
            (Rule::After { n: 3 }, json!({"every": "after", "n": 3})),
            (Rule::Once, json!({"every": "once"})),
            (Rule::Never, json!({"every": "never"})),
        ] {
            assert_eq!(serde_json::to_value(&rule).unwrap(), want);
            assert_eq!(serde_json::from_value::<Rule>(want).unwrap(), rule);
        }
        // Правило из новой версии не мешает читать остальное и нигде не стоит.
        let newer: Rule = serde_json::from_value(json!({"every": "moon", "phase": "full"})).unwrap();
        assert_eq!((newer.clone(), days(&newer, "2026-12-24", 1).len(), newer.clean()), (Rule::Unknown, 0, None));
    }

    /// Случай 6. Повтор 31-го числа: в коротком месяце — последний день.
    #[test]
    fn the_thirty_first() {
        let rule = Rule::Month { days: vec![31] };
        assert_eq!(days(&rule, "2026-12-31", 5), ["2026-12-31", "2027-01-31", "2027-02-28", "2027-03-31", "2027-04-30"]);
        // 30-е и 31-е в феврале — один день, а не два.
        let both = Rule::Month { days: vec![30, 31] };
        assert_eq!(days(&both, "2027-02-01", 3), ["2027-02-28", "2027-03-30", "2027-03-31"]);
        assert_eq!(days(&Rule::Last, "2027-02-01", 3), ["2027-02-28", "2027-03-31", "2027-04-30"]);
        assert_eq!(days(&Rule::Month { days: vec![5, 20] }, "2026-12-24", 3), ["2027-01-05", "2027-01-20", "2027-02-05"]);
    }

    /// Случай 7. Раз в год 29 февраля: в обычный год — 28 февраля.
    #[test]
    fn the_twenty_ninth_of_february() {
        let rule = Rule::Year { month: 2, day: 29 };
        assert_eq!(days(&rule, "2026-12-24", 3), ["2027-02-28", "2028-02-29", "2029-02-28"]);
        assert_eq!(rule.clone().clean(), Some(rule));
        assert_eq!(Rule::Year { month: 2, day: 30 }.clean(), None);
    }

    #[test]
    fn workdays_weekdays_and_every_few_days() {
        // 31 декабря 2026 года и каникулы — выходные; 11 января — первый рабочий понедельник.
        assert_eq!(days(&Rule::Workday, "2026-12-29", 4), ["2026-12-29", "2026-12-30", "2027-01-11", "2027-01-12"]);
        assert_eq!(days(&Rule::Week { days: vec![2, 4] }, "2026-12-24", 3), ["2026-12-24", "2026-12-29", "2026-12-31"]);
        assert_eq!(days(&Rule::Days { n: 3 }, "2026-12-24", 3), ["2026-12-24", "2026-12-27", "2026-12-30"]);
        assert_eq!(Rule::Week { days: vec![2] }.first(d("2026-12-24")), Some(date(2026, 12, 29)));
        assert_eq!(Rule::Year { month: 12, day: 23 }.first(d("2026-12-24")), Some(date(2027, 12, 23)));
        assert_eq!(Rule::Never.first(d("2026-12-24")), None);
    }

    #[test]
    fn rules_are_tidied() {
        assert_eq!(Rule::Week { days: vec![4, 2, 4, 9] }.clean(), Some(Rule::Week { days: vec![2, 4] }));
        assert_eq!(Rule::Week { days: (1..=7).collect() }.clean(), Some(Rule::Day));
        assert_eq!((Rule::Week { days: vec![] }.clean(), Rule::Month { days: vec![0, 32] }.clean()), (None, None));
        assert_eq!((Rule::Days { n: 1 }.clean(), Rule::Days { n: 0 }.clean(), Rule::After { n: 1000 }.clean()), (Some(Rule::Day), None, None));
    }

    #[test]
    fn a_moved_series_follows_its_day() {
        let (tue, wed) = (d("2026-12-29"), d("2026-12-30"));
        assert_eq!(Rule::Week { days: vec![2, 4] }.moved(tue, wed), Rule::Week { days: vec![3, 4] });
        assert_eq!(Rule::Month { days: vec![31] }.moved(d("2027-02-28"), d("2027-02-25")), Rule::Month { days: vec![25] });
        assert_eq!(Rule::Last.moved(d("2026-12-31"), d("2027-01-31")), Rule::Last);
        assert_eq!(Rule::Year { month: 12, day: 25 }.moved(d("2026-12-25"), d("2027-01-07")), Rule::Year { month: 1, day: 7 });
        assert_eq!(Rule::Days { n: 3 }.moved(tue, wed), Rule::Days { n: 3 });
    }

    #[test]
    fn rules_in_words() {
        for (rule, want) in [
            (Rule::Week { days: vec![3] }, "каждую среду"),
            (Rule::Week { days: vec![2, 4] }, "по вторникам и четвергам"),
            (Rule::Week { days: vec![1, 3, 5] }, "по пн, ср и пт"),
            (Rule::Week { days: vec![6, 7] }, "по выходным"),
            (Rule::Week { days: (1..=5).collect() }, "с понедельника по пятницу"),
            (Rule::Week { days: (1..=6).collect() }, "каждый день, кроме воскресенья"),
            (Rule::Month { days: vec![5] }, "каждое 5-е"),
            (Rule::Month { days: vec![5, 20] }, "каждое 5-е и 20-е"),
            (Rule::Year { month: 12, day: 25 }, "каждый год 25\u{a0}декабря"),
            (Rule::Days { n: 2 }, "через день"),
            (Rule::Days { n: 3 }, "каждые 3 дня"),
            (Rule::Days { n: 14 }, "каждые 2 недели"),
            (Rule::Days { n: 21 }, "каждые 3 недели"),
            (Rule::Days { n: 7 }, "раз в неделю"),
            (Rule::Days { n: 31 }, "раз в 31 день"),
            (Rule::After { n: 3 }, "через 3 дня после выполнения"),
            (Rule::After { n: 1 }, "через 1 день после выполнения"),
        ] {
            assert_eq!(rule.label(), want);
        }
    }
}
