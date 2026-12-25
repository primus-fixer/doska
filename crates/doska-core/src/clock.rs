//! Местные дата и время: какой сейчас день на странице, где стоит дело, закреплённое за другим поясом.
//!
//! «В 15:00» — это 15:00 там, где человек сейчас: дата и время лежат в записях без пояса и при переезде не меняются.
//! «Созвон в 10:00 по Москве» закреплён за поясом: в другом городе он стоит по местным часам, иногда и на другой
//! странице.
//!
//! Новый день начинается в полночь или, по настройке, до 5:00. Тогда час ночи — это конец вчерашней страницы.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Время дня с точностью до минуты: «15:00». Внутри — минуты от полуночи.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hm(u16);

pub const DAY: u16 = 24 * 60;

impl Hm {
    pub const fn new(minutes: u16) -> Hm {
        Hm(minutes % DAY)
    }

    pub fn minutes(self) -> u16 {
        self.0
    }

    pub fn parse(s: &str) -> Option<Hm> {
        let (h, m) = s.split_once(':')?;
        if !(1..=2).contains(&h.len()) || m.len() != 2 || !s.bytes().all(|b| b == b':' || b.is_ascii_digit()) {
            return None;
        }
        let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
        (h < 24 && m < 60).then_some(Hm(h * 60 + m))
    }
}

impl fmt::Display for Hm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl Serialize for Hm {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Hm, D::Error> {
        let s = String::deserialize(d)?;
        Hm::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("не время: {s}")))
    }
}

/// Который час, где и когда начинается день.
#[derive(Clone, Debug)]
pub struct Clock {
    pub now: Timestamp,
    pub zone: TimeZone,
    /// Час, с которого начинается новый день: 0–5.
    pub start: u8,
}

impl Clock {
    /// Часы этого устройства. `zone` — пояс, который назвал экран: он узнаёт о переезде сразу; без него — пояс системы.
    pub fn here(zone: Option<&str>, start: u8) -> Clock {
        let zone = zone.and_then(|z| TimeZone::get(z).ok()).unwrap_or_else(TimeZone::system);
        Clock { now: Timestamp::now(), zone, start: start.min(5) }
    }

    /// Часы, которые показывают `at` — «2026-12-24T12:40[Europe/Moscow]». Для проверок.
    pub fn at(at: &str, start: u8) -> Clock {
        let z: ZonedDateTime = at.parse().unwrap_or_else(|e| panic!("{at}: {e}"));
        Clock { now: z.timestamp(), zone: z.time_zone().clone(), start }
    }

    pub fn zoned(&self) -> ZonedDateTime {
        self.now.to_zoned_datetime(self.zone.clone())
    }

    /// Название пояса: «Europe/Moscow».
    pub fn zone_name(&self) -> Option<&str> {
        self.zone.iana_name()
    }

    /// Какая страница сегодня.
    pub fn today(&self) -> Date {
        self.page_of(self.zoned().datetime()).0
    }

    /// Который час: минуты от полуночи.
    pub fn time(&self) -> Hm {
        self.page_of(self.zoned().datetime()).1
    }

    /// Страница и время для местных даты и часов: до начала дня — ещё вчерашняя страница.
    fn page_of(&self, dt: DateTime) -> (Date, Hm) {
        let day = if (dt.hour() as u8) < self.start { dt.date().yesterday().unwrap_or(dt.date()) } else { dt.date() };
        (day, Hm(dt.hour() as u16 * 60 + dt.minute() as u16))
    }

    /// Дата и часы для строки страницы `day` со временем `time` — обратное к [`Clock::page_of`].
    fn moment(&self, day: Date, time: Hm) -> DateTime {
        let date = if time.0 < self.start as u16 * 60 { day.tomorrow().unwrap_or(day) } else { day };
        date.at((time.0 / 60) as i8, (time.0 % 60) as i8, 0, 0)
    }

    /// Точное время строки, которая стоит на странице `day` в `time`: секунды Unix.
    pub fn unix(&self, day: Date, time: Hm) -> i64 {
        self.zone.to_ambiguous_zoned_datetime(self.moment(day, time)).compatible().map_or(0, |z| z.timestamp().as_second())
    }

    /// Те же часы в другой момент — секунды Unix.
    pub fn moved(&self, unix: i64) -> Clock {
        Clock { now: Timestamp::from_second(unix).unwrap_or(self.now), ..self.clone() }
    }

    /// Где стоит здесь то, что записано на `day` в `time` по часам пояса `zone`. Пояс не нашёлся — как записано.
    pub fn from_zone(&self, day: Date, time: Hm, zone: &str) -> (Date, Hm) {
        let Ok(tz) = TimeZone::get(zone) else { return (day, time) };
        match tz.to_ambiguous_zoned_datetime(self.moment(day, time)).compatible() {
            Ok(z) => self.page_of(z.with_time_zone(self.zone.clone()).datetime()),
            Err(_) => (day, time),
        }
    }

    /// Место времени в порядке страницы: ночные часы до начала дня — в её конце.
    pub fn rank(&self, time: Hm) -> u16 {
        (time.0 + DAY - self.start as u16 * 60) % DAY
    }

    /// Через сколько секунд наступит следующий день.
    pub fn till_next_day(&self) -> i64 {
        let next = self.today().tomorrow().unwrap_or(self.today()).at(self.start as i8, 0, 0, 0);
        self.zone.to_ambiguous_zoned_datetime(next).compatible().map_or(3600, |z| z.timestamp().as_second() - self.now.as_second()).max(1)
    }

    /// Точное время сейчас — для записей: «2026-12-24T12:40:05+03:00[Europe/Moscow]».
    pub fn stamp(&self) -> String {
        let z = self.zoned();
        z.with().subsec_nanosecond(0).build().unwrap_or(z).to_string()
    }
}

/// `n` дней вперёд (или назад).
pub fn add_days(day: Date, n: i32) -> Date {
    day.checked_add(n.days()).unwrap_or(day)
}

/// На сколько дней `b` позже `a`.
pub fn days_between(a: Date, b: Date) -> i32 {
    a.until(b).map_or(0, |s| s.get_days())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn hm(s: &str) -> Hm {
        Hm::parse(s).unwrap()
    }

    #[test]
    fn times_are_read_and_written() {
        for (s, m) in [("0:00", 0), ("9:05", 545), ("15:00", 900), ("23:59", 1439)] {
            assert_eq!(hm(s).minutes(), m);
        }
        assert_eq!(hm("9:05").to_string(), "09:05");
        assert_eq!(serde_json::to_string(&hm("15:00")).unwrap(), "\"15:00\"");
        for bad in ["", "15", "24:00", "12:60", "1:5", "-1:00", "12:00:00", "+9:00"] {
            assert_eq!(Hm::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_day_starts_at_midnight_or_later() {
        let at = |t: &str, start| Clock::at(&format!("2026-12-25T{t}[Europe/Moscow]"), start);
        assert_eq!(at("00:00", 0).today(), date(2026, 12, 25));
        assert_eq!(at("02:59", 3).today(), date(2026, 12, 24));
        assert_eq!(at("03:00", 3).today(), date(2026, 12, 25));
        // Час ночи при начале дня в 3:00 — в конце страницы, а не в начале.
        let c = at("12:00", 3);
        assert!(c.rank(hm("1:00")) > c.rank(hm("23:30")));
        assert_eq!(at("23:59", 0).till_next_day(), 60);
        assert_eq!(at("23:59", 3).till_next_day(), 60 + 3 * 3600);
        // Час ночи на странице 25-го — это уже 26-е число.
        let c = at("12:00", 3);
        assert_eq!(c.unix(date(2026, 12, 25), hm("12:00")), c.now.as_second());
        assert_eq!(c.unix(date(2026, 12, 25), hm("1:00")) - c.now.as_second(), 13 * 3600);
        assert_eq!((c.moved(c.unix(date(2026, 12, 25), hm("1:00"))).today(), c.moved(c.now.as_second() + 60).time()), (date(2026, 12, 25), hm("12:01")));
    }

    #[test]
    fn a_call_at_ten_by_moscow_moves_with_the_traveller() {
        let ten = hm("10:00");
        let day = date(2026, 12, 29);
        for (zone, want) in [("Europe/Moscow", "10:00"), ("Asia/Yekaterinburg", "12:00"), ("Asia/Vladivostok", "17:00"), ("Europe/Kaliningrad", "09:00")] {
            let c = Clock::at(&format!("2026-12-28T12:00[{zone}]"), 0);
            assert_eq!(c.from_zone(day, ten, "Europe/Moscow"), (day, hm(want)), "{zone}");
        }
        // Поздний вечер по Москве во Владивостоке — уже следующая страница.
        let c = Clock::at("2026-12-28T12:00[Asia/Vladivostok]", 0);
        assert_eq!(c.from_zone(day, hm("23:00"), "Europe/Moscow"), (date(2026, 12, 30), hm("6:00")));
        // А если день там начинается в 5:00 и дело в 23:30 по Владивостоку, то в Москве оно в 16:30 того же дня.
        let c = Clock::at("2026-12-28T12:00[Europe/Moscow]", 5);
        assert_eq!(c.from_zone(day, hm("23:30"), "Asia/Vladivostok"), (day, hm("16:30")));
        // Час ночи по Владивостоку на странице 29-го (день с 5:00) — это 30-е число там и 18:00 29-го в Москве.
        assert_eq!(c.from_zone(day, hm("1:00"), "Asia/Vladivostok"), (day, hm("18:00")));
        // Пояса не знаем — стоит, как записано.
        assert_eq!(c.from_zone(day, ten, "Луна/Море"), (day, ten));
    }

    #[test]
    fn clocks_change_in_other_countries() {
        // 28 марта 2027 года в Берлине 2:30 не бывает: часы переводят с 2:00 на 3:00.
        let c = Clock::at("2027-03-27T12:00[Europe/Moscow]", 0);
        assert_eq!(c.from_zone(date(2027, 3, 28), hm("2:30"), "Europe/Berlin").1, hm("4:30"));
        // В США летнее время начинается раньше, чем в Европе: разница с Москвой меняется с 8 на 7 часов.
        assert_eq!(c.from_zone(date(2027, 3, 1), hm("9:00"), "America/New_York").1, hm("17:00"));
        assert_eq!(c.from_zone(date(2027, 3, 20), hm("9:00"), "America/New_York").1, hm("16:00"));
    }

    #[test]
    fn stamps_keep_the_zone() {
        assert_eq!(Clock::at("2026-12-24T12:40:05.123[Europe/Moscow]", 0).stamp(), "2026-12-24T12:40:05+03:00[Europe/Moscow]");
    }
}
