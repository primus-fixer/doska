//! Разбор строки: «завтра в 15 созвон» → завтра, 15:00, «созвон». Правилами, на устройстве, без сети.
//!
//! Строка делится на слова, и каждое правило ищет в ней своё: сначала повтор, потом время, длительность, дату, личное или
//! рабочее, «главное», метки. Понятое уходит из текста, и человек видит его до сохранения ([`Read::parts`]); отказался — слова
//! остаются текстом ([`Ctx::skip`]). Слова в кавычках не трогаем. Понимать лишнее хуже, чем не понять: «акт от 12.11» и «в 3
//! этапа» — не дата и не время.

use crate::clock::{add_days, days_between, Hm};
use crate::records::{Ink, Kind};
use crate::repeat::Rule;
use crate::words::{self, FROM_DAY, SHORT};
use jiff::civil::Date;
use jiff::ToSpan;
use serde::Serialize;

/// Когда и где пишут.
#[derive(Clone, Copy, Debug)]
pub struct Ctx<'a> {
    pub today: Date,
    pub now: Hm,
    /// На какой странице; `None` — «Когда-нибудь».
    pub page: Option<Date>,
    /// Слова, которые велено оставить текстом: [`Part::words`] понятого, от которого отказались.
    pub skip: &'a [String],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Day,
    Repeat,
    Time,
    Dur,
    Zone,
    Kind,
    Ink,
    Top,
    Tag,
}

/// Понятое.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub what: What,
    /// Как показать: «25 декабря, пт».
    pub label: String,
    /// Из каких слов: «завтра»; у «ежемесячно … 5-го» — из двух мест строки.
    pub words: Vec<String>,
    /// Слово, по которому подсказан цвет.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Read {
    /// Текст без понятых слов. Пустой — в строке не осталось самого дела: тогда понятое не применяется.
    pub text: String,
    pub day: Option<Date>,
    pub until: Option<Date>,
    pub time: Option<Hm>,
    pub zone: Option<&'static str>,
    pub dur: Option<u32>,
    /// Повтор; первый его день — в `day`.
    pub repeat: Option<Rule>,
    pub kind: Option<Kind>,
    pub ink: Option<Ink>,
    pub top: bool,
    /// Метки, как их написали: «#Объект» → «Объект».
    pub tags: Vec<String>,
    pub parts: Vec<Part>,
}

/* ---------- Слова ---------- */

#[derive(Clone, Copy, PartialEq)]
enum Use {
    Free,
    /// Понято и уйдёт из текста.
    Taken,
    /// В кавычках или отказались: остаётся текстом.
    Text,
}

/// Слово, число или знак.
struct Tok {
    from: usize,
    to: usize,
    /// Строчными буквами, «ё» — как «е».
    low: String,
    num: Option<u32>,
    /// Вплотную к предыдущему.
    glued: bool,
    used: Use,
}

fn low(s: &str) -> String {
    s.to_lowercase().replace('ё', "е")
}

fn tokens(src: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::new();
    let mut chars = src.char_indices().peekable();
    let (mut glued, mut quoted) = (false, false);
    while let Some((from, c)) = chars.next() {
        if c.is_whitespace() {
            glued = false;
            continue;
        }
        let same: Option<fn(char) -> bool> = if c.is_ascii_digit() {
            Some(|c| c.is_ascii_digit())
        } else if c.is_alphabetic() {
            Some(char::is_alphabetic)
        } else {
            None
        };
        let mut to = from + c.len_utf8();
        while let (Some(same), Some((i, n))) = (same, chars.peek().copied()) {
            if !same(n) {
                break;
            }
            to = i + n.len_utf8();
            chars.next();
        }
        let word = &src[from..to];
        if matches!(c, '«' | '“' | '„') || c == '"' && !quoted {
            quoted = true;
        } else if matches!(c, '»' | '”' | '"') {
            quoted = false;
        }
        let num = word.parse().ok().filter(|_| c.is_ascii_digit() && word.len() <= 4);
        out.push(Tok { from, to, low: low(word), num, glued, used: if quoted { Use::Text } else { Use::Free } });
        glued = true;
    }
    out
}

/// Слова и сколько их: «два», «2» → 2.
const COUNT: &[(&str, u32)] = &[
    ("один", 1), ("одну", 1), ("одно", 1), ("два", 2), ("две", 2), ("три", 3), ("четыре", 4), ("пять", 5), ("шесть", 6), ("семь", 7),
    ("восемь", 8), ("девять", 9), ("десять", 10), ("одиннадцать", 11), ("двенадцать", 12),
];
/// Которая половина часа: «в половине третьего» — 2:30.
const HALF: [&str; 12] = ["первого", "второго", "третьего", "четвертого", "пятого", "шестого", "седьмого", "восьмого", "девятого", "десятого", "одиннадцатого", "двенадцатого"];
const HOURS: &[&str] = &["час", "часа", "часов", "ч"];
const MINUTES: &[&str] = &["минут", "минуты", "минуту", "мин"];
const PARTS: &[&str] = &["утра", "дня", "вечера", "ночи"];
const DASH: &[&str] = &["-", "–", "—"];
const WEEKDAY: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
/// «в среду»
const ON_DAY: [&str; 7] = ["понедельник", "вторник", "среду", "четверг", "пятницу", "субботу", "воскресенье"];
/// «по средам»
const EACH_DAY: [&str; 7] = ["понедельникам", "вторникам", "средам", "четвергам", "пятницам", "субботам", "воскресеньям"];
const MONTH: [&[&str]; 12] = [
    &["января", "янв"], &["февраля", "февр", "фев"], &["марта", "мар"], &["апреля", "апр"], &["мая"], &["июня", "июн"],
    &["июля", "июл"], &["августа", "авг"], &["сентября", "сент", "сен"], &["октября", "окт"], &["ноября", "нояб", "ноя"], &["декабря", "дек"],
];
/// Предлоги, после которых дата или время — не про то, когда делать: «акт от 12.11», «сдать до пятницы».
const ABOUT: &[&str] = &["за", "от", "до", "к", "ко", "после", "перед", "с", "со", "по", "про", "о", "об", "из", "между", "около", "районе", "позднее", "позже", "ранее", "раньше", "№", "n"];
/// «План на завтра» пишут сегодня: день относится к самому слову, а не к тому, когда делать.
const FOR_DAY: &[&str] = &["план", "планы", "список", "меню", "прогноз", "погода", "погоду", "билет", "билеты", "билета", "билетов", "повестка", "повестку", "расписание", "график", "задачи", "дела", "заявка", "заявку", "заявки"];
/// Перед «3.12» — номер пункта или версии, а не дата: «п. 3.12 договора», «прошивка 1.04».
const CLAUSE: &[&str] = &[
    "п", "пп", "пункт", "пункта", "пункту", "пункте", "рис", "табл", "ст", "гост", "сп", "снип", "пуэ", "раздел", "раздела", "приложение", "приложения", "глава", "№", "версия", "версии", "версию",
    "прошивка", "прошивки", "прошивку", "прошивке", "прошивкой", "релиз", "релиза", "релизу", "ревизия", "ревизии", "ревизию", "редакция", "редакции", "сборка", "сборки", "сборку", "уставка", "уставки", "уставку",
    "v", "ver", "rev", "fw",
];
/// После «в 3» — не время, а счёт: «в 3 этапа», «в 10 ячейке», «в 2 раза».
const NOT_HOURS: &[&str] = &[
    "раз", "раза", "разу", "этап", "этапа", "этапе", "этапов", "этапах", "смену", "смены", "смен", "смене", "экземпляра", "экземпляре", "экземплярах", "слой", "слоя", "слоев",
    "слое", "ряд", "ряда", "рядов", "ряду", "руки", "рук", "захода", "заходов", "потока", "потоков", "очереди", "очередь", "цвета", "цветов", "места", "мест", "месте", "местах",
    "точках", "точке", "точки", "пункте", "пункта", "пунктов", "городе", "городах", "города", "шкафа", "шкафу", "шкафах", "шкафов", "ячейке", "ячейки", "ячейках", "ячеек",
    "корпусе", "корпусах", "кабинете", "кабинет", "школе", "школу", "офисе", "офис", "квартире", "квартиру", "доме", "домах", "комнате", "комнату", "аудитории", "аудиторию",
    "цехе", "цехах", "цех", "подъезде", "подъезд", "палате", "палату", "секции", "секциях", "фидере", "фидера", "отделе", "отдел", "странице", "страницах", "страниц", "части",
    "частях", "частей", "файле", "файлах", "проекте", "проектах", "процентах", "процентов", "штук", "шт", "человек", "человека", "комплектах", "комплекта", "блоке", "блоках",
    "вагоне", "вагон", "купе", "группе", "группах", "группу", "классе", "класс", "зале", "зал", "терминале", "терминал", "томе", "томах", "главе", "разделе", "листах", "листе",
    "версии", "варианта", "вариантах", "варианте", "строке", "строках", "столбца", "столбцах", "кв", "в", "а", "ом", "гц", "мм", "см", "м", "км", "кг", "г", "т", "л", "руб", "р",
    "рублей", "тыс", "тысяч", "млн", "мб", "гб", "поликлинике", "поликлинику", "больнице", "больницу", "микрорайоне", "квартале", "участке", "километрах", "метрах", "минутах",
    "минут", "днях", "дней", "неделях", "месяцах", "часах", "градусов", "градусах", "пик", "линии", "линию", "линий",
];
/// Единицы, после которых «3.05» — не дата.
const UNITS: &[&str] = &["мм", "см", "м", "км", "кв", "в", "мв", "а", "ма", "ка", "квт", "мвт", "вт", "ква", "мва", "кг", "г", "т", "л", "га", "ом", "мом", "гц", "%", "руб", "р", "шт", "х", "x", "версия", "версии", "тыс", "млн"];
/// Этими метками выбирают ручку.
const WORK_TAGS: &[&str] = &["работа", "рабочее"];
const OWN_TAGS: &[&str] = &["личное"];
/// Пояса по названию города: «по Москве», «по московскому времени».
const ZONES: &[(&str, &[&str])] = &[
    ("Europe/Moscow", &["москве", "мск", "московскому", "питеру", "петербургу"]),
    ("Europe/Kaliningrad", &["калининграду", "калининградскому"]),
    ("Europe/Samara", &["самаре", "самарскому"]),
    ("Asia/Yekaterinburg", &["екатеринбургу", "екб", "екатеринбургскому", "уфе", "перми", "челябинску", "тюмени", "уральскому"]),
    ("Asia/Omsk", &["омску", "омскому"]),
    ("Asia/Novosibirsk", &["новосибирску", "нск", "новосибирскому", "томску"]),
    ("Asia/Krasnoyarsk", &["красноярску", "красноярскому"]),
    ("Asia/Irkutsk", &["иркутску", "иркутскому"]),
    ("Asia/Yakutsk", &["якутску", "якутскому", "чите"]),
    ("Asia/Vladivostok", &["владивостоку", "владивостокскому", "хабаровску"]),
    ("Asia/Magadan", &["магадану", "магаданскому"]),
    ("Asia/Kamchatka", &["камчатке", "камчатскому"]),
    ("Europe/Minsk", &["минску", "минскому"]),
    ("Asia/Almaty", &["алматы", "астане", "казахстану", "караганде", "кызылорде"]),
    ("Asia/Tashkent", &["ташкенту", "ташкентскому"]),
    ("Asia/Tbilisi", &["тбилиси", "тбилисскому"]),
    ("Asia/Yerevan", &["еревану", "ереванскому"]),
    ("Asia/Baku", &["баку", "бакинскому"]),
    ("Europe/Istanbul", &["стамбулу", "стамбульскому"]),
    ("Asia/Dubai", &["дубаю", "дубайскому"]),
    ("Asia/Shanghai", &["пекину", "пекинскому", "шанхаю"]),
    ("Europe/Berlin", &["берлину", "берлинскому"]),
    ("Europe/London", &["лондону", "лондонскому"]),
    ("UTC", &["гринвичу", "utc", "gmt"]),
];

/// Который час, если сказано только «в 3» или «в 3 часа ночи». Час от 1 до 7 без «утра» — после полудня.
fn hour(n: u32, part: &str) -> u32 {
    match (part, n) {
        ("утра", n) => n % 12,
        ("ночи", 12) => 0,
        ("ночи", 6..=11) => n + 12,
        ("дня", 1..=6) | ("вечера", 1..=11) => n + 12,
        ("вечера", 12) => 0,
        ("", 1..=7) => n + 12,
        _ => n,
    }
}

/// Понятое место в строке: слова с `from` по `to` (без него), что это и как показать.
struct Hit<T> {
    from: usize,
    to: usize,
    value: T,
    label: String,
}

fn hit<T>(from: usize, to: usize, value: T, label: impl Into<String>) -> Option<Hit<T>> {
    Some(Hit { from, to, value, label: label.into() })
}

struct Scan<'a> {
    src: &'a str,
    ctx: Ctx<'a>,
    toks: Vec<Tok>,
    parts: Vec<Part>,
}

impl Scan<'_> {
    /// Свободное слово; занятое, чужое и то, чего нет, — пусто.
    fn w(&self, i: usize) -> &str {
        self.toks.get(i).filter(|t| t.used == Use::Free).map_or("", |t| &t.low)
    }

    fn one(&self, i: usize, list: &[&str]) -> bool {
        let w = self.w(i);
        !w.is_empty() && list.contains(&w)
    }

    fn place(&self, i: usize, list: &[&str]) -> Option<usize> {
        let w = self.w(i);
        list.iter().position(|x| *x == w)
    }

    fn glued(&self, i: usize) -> bool {
        self.toks.get(i).is_some_and(|t| t.glued)
    }

    fn num(&self, i: usize) -> Option<u32> {
        self.toks.get(i).filter(|t| t.used == Use::Free)?.num
    }

    /// Число цифрами или словом.
    fn count(&self, i: usize) -> Option<u32> {
        self.num(i).or_else(|| COUNT.iter().find(|(w, _)| *w == self.w(i)).map(|(_, n)| *n))
    }

    /// Перед датой или временем стоит предлог, с которым это не «когда»: «от 12.11». О «на завтра» решают отдельно.
    fn about(&self, i: usize) -> bool {
        ABOUT.contains(&self.before(i)) || self.before(i) == "на"
    }

    /// Слово перед `i`, каким бы оно ни было.
    fn before(&self, i: usize) -> &str {
        i.checked_sub(1).and_then(|i| self.toks.get(i)).map_or("", |t| &t.low)
    }

    /// Слова стоят отдельно: слева и справа — пробел, край строки или знак препинания, а не продолжение номера.
    fn apart(&self, from: usize, to: usize) -> bool {
        let left = !self.glued(from) || matches!(self.before(from), "(" | "," | ";" | "!" | "—" | "–");
        let right = !self.glued(to)
            || match self.toks[to].low.as_str() {
                // «в 0,4 кВ» — дробь
                "," => !(self.glued(to + 1) && self.num(to + 1).is_some()),
                ")" | "»" | "!" | "?" | ";" | "…" => true,
                "." | ":" => !self.glued(to + 1),
                _ => false,
            };
        left && right
    }

    /// Ищет первое понятное место. От чего отказались, остаётся текстом, и поиск идёт дальше.
    fn pick<T>(&mut self, what: What, find: impl Fn(&Self, usize) -> Option<Hit<T>>) -> Option<T> {
        for i in 0..self.toks.len() {
            let fits = |h: &Hit<T>| (what == What::Top || self.apart(h.from, h.to)) && self.toks[h.from..h.to].iter().all(|t| t.used == Use::Free);
            let Some(h) = find(self, i).filter(fits) else { continue };
            let words = self.words(h.from, h.to);
            let refused = self.ctx.skip.contains(&words);
            for t in &mut self.toks[h.from..h.to] {
                t.used = if refused { Use::Text } else { Use::Taken };
            }
            if !refused {
                self.parts.push(Part { what, label: h.label, words: vec![words], why: None });
                return Some(h.value);
            }
        }
        None
    }

    fn words(&self, from: usize, to: usize) -> String {
        let text = &self.src[self.toks[from].from..self.toks[to - 1].to];
        low(&text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /* ---------- Время ---------- */

    /// «15:30»; с предлогом — ещё «15.30» и «15-30». Возвращает, где кончилось, и минуты от полуночи.
    fn exact(&self, i: usize, loose: bool) -> Option<(usize, u32)> {
        let (h, m) = (self.num(i)?, self.num(i + 2)?);
        // «в 10-11» — два часа, а не минуты; «в 14-15» — то ли минуты, то ли часы: пусть остаётся текстом.
        if self.one(i + 1, DASH) && (m % 5 != 0 || m == h + 1) {
            return None;
        }
        let sep = self.w(i + 1) == ":" || loose && (self.w(i + 1) == "." || self.one(i + 1, DASH));
        let two = self.toks[i + 2].to - self.toks[i + 2].from == 2;
        let more = self.glued(i + 3) && (self.w(i + 3) == ":" || self.w(i + 3) == "." && self.glued(i + 4));
        (sep && two && !more && self.glued(i + 1) && self.glued(i + 2) && h < 24 && m < 60).then_some((i + 3, h * 60 + m))
    }

    /// Время без предлога: «15:30», «3 часа дня», «час дня», «полдень», «половине третьего». `part` — часть дня, если её
    /// назвали раньше: «вечером в 8». Третье — сказано ли прямо, что это время: просто «в 3» может быть и счётом.
    fn point(&self, i: usize, loose: bool, part: &str) -> Option<(usize, u32, bool)> {
        let said = |j: usize| if self.one(j, PARTS) { (j + 1, self.w(j).to_string()) } else { (j, part.to_string()) };
        if let Some((j, m)) = self.exact(i, loose) {
            let (k, part) = said(j + (self.w(i + 1) == ":" && self.w(j) == "ч") as usize);
            let m = if part.is_empty() { m } else { hour(m / 60, &part) * 60 + m % 60 };
            // «в 10-15 минутах» — не время.
            return Some((k, m, self.w(i + 1) == ":" || !part.is_empty()));
        }
        match self.w(i) {
            "полдень" => return Some((i + 1, 720, true)),
            "полночь" => return Some((i + 1, 0, true)),
            "час" => return Some(match self.w(i + 1) {
                "дня" => (i + 2, 780, true),
                "ночи" => (i + 2, 60, true),
                _ => (i + 1, 780, false),
            }),
            _ => {}
        }
        let half = match self.w(i) {
            "половине" | "половину" | "пол" => self.place(i + 1, &HALF).map(|k| (i + 2, k)),
            w => w.strip_prefix("пол").and_then(|w| HALF.iter().position(|x| *x == w)).map(|k| (i + 1, k)),
        };
        if let Some((j, k)) = half {
            let (j, part) = said(j);
            return Some((j, hour(if k == 0 { 12 } else { k as u32 }, &part) * 60 + 30, true));
        }
        // Словом — только с двух: «в один день» — не про время, а час так и называют — «в час».
        let h = self.num(i).or_else(|| self.count(i).filter(|n| *n > 1)).filter(|h| *h < 24)?;
        let mut j = i + 1;
        let sure = self.one(j, HOURS);
        let mut m = 0;
        if sure {
            j += 1 + (self.w(j) == "ч" && self.w(j + 1) == "." && self.glued(j + 1)) as usize;
            if let (Some(n), true) = (self.count(j).filter(|n| *n < 60), self.one(j + 1, MINUTES)) {
                (j, m) = (j + 2, n);
            }
        }
        let (k, part) = said(j);
        Some((k, hour(h, &part) * 60 + m, sure || !part.is_empty()))
    }

    /// Перед «на завтра» — глагол: «заказать пропуск на завтра» делают сегодня, а «созвон на завтра» — это завтра.
    fn asked(&self, i: usize) -> bool {
        const NOUNS: &[&str] = &["часть", "сеть", "дочь", "ночь", "печь", "мать", "кровать", "память", "путь", "пять", "шесть", "девять", "десять", "двадцать", "тридцать", "треть", "нефть", "печать", "речь", "помощь", "мощь", "вещь"];
        let verb = |w: &str| ["ть", "ться", "ти", "тись", "чь", "чься"].iter().any(|e| w.ends_with(e)) && !w.ends_with("ость") && !NOUNS.contains(&w);
        self.toks[..i].iter().any(|t| t.low.chars().count() > 3 && verb(&t.low))
    }

    /// После «в 3» — счёт, месяц или число, а не конец времени.
    fn counts(&self, i: usize) -> bool {
        self.one(i, NOT_HOURS) || self.w(i) == "%" || self.month(i).is_some() || self.num(i).is_some() && self.date(i).is_none()
    }

    fn time(&self, i: usize) -> Option<Hit<(Hm, Option<u32>)>> {
        let label = |a: u32, b: Option<u32>| match b {
            Some(b) => format!("{}–{}", clock(a), clock(b)),
            None => clock(a),
        };
        let good = |j: usize, sure: bool| sure || !self.counts(j);
        // «вечером в 8» — двадцать, а не восемь.
        if let Some(part) = [("утром", "утра"), ("днем", "дня"), ("вечером", "вечера"), ("ночью", "ночи")].iter().find(|(w, _)| *w == self.w(i)).map(|(_, p)| *p) {
            let (j, m, _) = (self.w(i + 1) == "в").then(|| self.point(i + 2, true, part))??;
            return (!self.counts(j)).then(|| hit(i, j, (Hm::new(m as u16), None), label(m, None)))?;
        }
        // «в 12-14 часов», «в 10-11»
        if let (true, Some(a), true, Some(b)) = (self.w(i) == "в", self.num(i + 1), self.one(i + 2, DASH), self.num(i + 3)) {
            let hours = self.one(i + 4, HOURS);
            if hours || b % 5 != 0 && !self.counts(i + 4) {
                let (a, b) = (hour(a, "") * 60, hour(b, "") * 60);
                return (a < b && b <= 1440).then(|| hit(i, i + 4 + hours as usize, (Hm::new(a as u16), Some(b - a)), label(a, Some(b))))?;
            }
        }
        // «с 10 до 12», «10:00–12:00», «в 10:00-12:00»
        let lead = self.one(i, &["с", "со", "в", "во"]) as usize;
        if let Some((j, a, sure)) = self.point(i + lead, lead == 1, "") {
            // «10:00-12:00», с предлогом — и «в 8.30-9.00»
            let exact = self.exact(i + lead, lead == 1).is_some();
            let dash = exact && self.one(j, DASH);
            if dash || self.w(i) == "с" && self.w(j) == "до" {
                if let Some((k, b, also)) = self.point(j + 1, true, "").filter(|(k, _, also)| good(*k, *also) && (!dash || *also || lead == 1 && self.exact(j + 1, true).is_some())) {
                    // «с 7 до 9 утра» — утро у обоих; «с 6 до 8» — вечер: шесть без «утра» — после полудня, значит, и восемь.
                    let a = if !sure && also && a >= b && a >= 720 { a - 720 } else { a };
                    let b = if !also && b <= a && b < 720 { b + 720 } else { b };
                    if b > a && b <= 1440 && (sure || exact || self.w(i) == "с") {
                        return hit(i, k, (Hm::new(a as u16), Some(b - a)), label(a, Some(b)));
                    }
                }
            }
        }
        match self.w(i) {
            "в" | "во" => {
                let (j, m, sure) = self.point(i + 1, true, "")?;
                (good(j, sure) && !self.glued(i)).then_some(())?;
                hit(i, j, (Hm::new(m as u16), None), label(m, None))
            }
            // «на 15:00», «на 3 часа дня», «на 15 часов» — время, а «на 2 часа» — длительность.
            "на" => {
                let (j, m, sure) = self.point(i + 1, false, "")?;
                // «на 3 дня» — это три дня, а не три часа.
                let part = self.one(j - 1, PARTS) && (self.w(j - 1) != "дня" || self.one(j - 2, HOURS));
                let said = self.exact(i + 1, false).is_some() || part || self.one(i + 1, &["полдень", "полночь"]) || self.num(i + 1).is_some_and(|h| h > 12) && self.w(i + 2) == "часов";
                (sure && said && !self.asked(i)).then(|| hit(i, j, (Hm::new(m as u16), None), label(m, None)))?
            }
            // «с 18:00 корпоратив»
            "с" => {
                let (j, m) = self.exact(i + 1, false).filter(|(j, _)| !self.one(*j, &["до", "по"]))?;
                hit(i, j, (Hm::new(m as u16), None), label(m, None))
            }
            _ if self.about(i) => None,
            // «15:30 созвон», «7 вечера кино»; «3 дня» без «часа» — это дни.
            _ => {
                let h = self.num(i)?;
                // «завтра 15.30 созвон»: в начале строки и сразу за датой это время, если числом и месяцем быть не может.
                if let Some((j, m)) = self.exact(i, true).filter(|_| self.w(i + 1) == "." && (7..24).contains(&h)) {
                    let minutes = m % 60;
                    let after = i == 0 || (i.saturating_sub(4)..i).any(|k| self.when(k).is_some_and(|d| d.to == i));
                    return (after && minutes % 5 == 0 && !(1..=12).contains(&minutes) && !self.one(j, UNITS)).then(|| hit(i, j, (Hm::new(m as u16), None), label(m, None)))?;
                }
                let (j, m, _) = self.point(i, false, "").filter(|_| self.exact(i, false).is_some() || self.one(i + 1, &["утра", "вечера", "ночи"]))?;
                hit(i, j, (Hm::new(m as u16), None), label(m, None))
            }
        }
    }

    /// «Таблетки в 9 и в 15», «подпись 12.01 и 13.01» — их два, и какое из них ставить, не решаем: остаётся текстом.
    fn several<T>(&mut self, find: impl Fn(&Self, usize) -> Option<Hit<T>>) {
        for i in 0..self.toks.len() {
            let Some(first) = find(self, i).filter(|h| self.apart(h.from, h.to)) else { continue };
            let mut to = first.to;
            while let Some(next) = self.one(to, &["и", "или", ","]).then(|| find(self, to + 1)).flatten().filter(|h| self.apart(h.from, h.to)) {
                to = next.to;
            }
            if to > first.to {
                self.toks[first.from..to].iter_mut().for_each(|t| t.used = Use::Text);
            }
        }
    }

    /// Длительность без «на»: «2 часа», «полчаса», «полтора часа», «1,5 часа», «1 час 30 минут», «45 мин».
    fn length(&self, i: usize) -> Option<(usize, u32)> {
        let half = |i: usize| matches!(self.w(i + 1), "," | ".") && self.glued(i + 1) && self.num(i + 2) == Some(5) && self.glued(i + 2);
        let (j, hours) = match self.w(i) {
            "полчаса" => return Some((i + 1, 30)),
            "пол" if self.w(i + 1) == "часа" => return Some((i + 2, 30)),
            "полтора" if self.one(i + 1, HOURS) => return Some((i + 2, 90)),
            "час" => (i + 1, 1),
            _ if half(i) && self.one(i + 3, HOURS) => return Some((i + 4, self.num(i)? * 60 + 30)),
            _ => {
                let n = self.count(i)?;
                if self.one(i + 1, MINUTES) {
                    return (1..=1440).contains(&n).then_some((i + 2, n));
                }
                (self.one(i + 1, HOURS) && (1..=24).contains(&n)).then_some((i + 2, n))?
            }
        };
        match self.count(j) {
            Some(m) if m < 60 && self.one(j + 1, MINUTES) => Some((j + 2, hours * 60 + m)),
            _ => Some((j, hours * 60)),
        }
    }

    /// «на 2 часа»
    fn dur(&self, i: usize) -> Option<Hit<u32>> {
        let (j, m) = (self.w(i) == "на").then(|| self.length(i + 1))??;
        (!self.one(j, PARTS)).then(|| hit(i, j, m, words::span(m)))?
    }

    /// «в 16 созвон 30 минут»: время уже есть, и последнее в строке — сколько это займёт.
    fn last(&self, i: usize) -> Option<Hit<u32>> {
        let (j, m) = self.length(i).filter(|_| self.w(i) != "час" && !self.about(i) && !matches!(self.before(i), "через" | "каждые"))?;
        let end = self.toks[j..].iter().all(|t| t.used == Use::Taken || !t.low.chars().any(char::is_alphanumeric));
        (end && i > 0).then(|| hit(i, j, m, words::span(m)))?
    }

    /// «через 2 часа» — от того времени, что сейчас.
    fn later(&self, i: usize) -> Option<Hit<u32>> {
        let (j, m) = (self.w(i) == "через").then(|| self.length(i + 1))??;
        let at = self.ctx.now.minutes() as u32 + m;
        (self.w(j) != "после" && at < 2880).then(|| hit(i, j, at, clock(at % 1440)))?
    }

    /// Пояс — сразу за временем или прямо перед ним: «в 10 по Москве», «10:00 мск», «10:00 (мск)».
    fn zone(&self, i: usize) -> Option<Hit<&'static str>> {
        let open = (self.w(i) == "(") as usize;
        let by = open + self.one(i + open, &["по"]) as usize;
        let (zone, names) = ZONES.iter().find(|(_, names)| self.one(i + by, names))?;
        let mut j = i + by + 1;
        let short = matches!(self.w(i + by), "мск" | "екб" | "нск" | "utc" | "gmt");
        if by == open && !short {
            return None;
        }
        j += (self.w(j) == "времени") as usize;
        if open == 1 {
            (self.w(j) == ")").then_some(())?;
            j += 1;
        }
        let taken = |i: Option<usize>| i.and_then(|i| self.toks.get(i)).is_some_and(|t| t.used == Use::Taken);
        let near = taken(i.checked_sub(1)) || taken(Some(j));
        let label = match names[0] {
            "гринвичу" => "UTC".to_string(),
            name => {
                let mut c = name.chars();
                format!("по {}{}", c.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(), c.as_str())
            }
        };
        near.then(|| hit(i, j, *zone, label))?
    }

    /* ---------- Дни ---------- */

    fn month(&self, i: usize) -> Option<i8> {
        let w = self.w(i);
        MONTH.iter().position(|names| names.contains(&w)).map(|m| m as i8 + 1)
    }

    /// Ближайший такой день: прошёл в этом году — значит, в следующем.
    fn soon(&self, month: i8, day: i8) -> Option<Date> {
        let year = self.ctx.today.year();
        // 29 февраля — ближайшее, какое бывает.
        (0..=4).filter_map(|n| Date::new(year + n, month, day).ok()).find(|d| *d >= self.ctx.today).filter(|d| d.year() <= year + 1 || (month, day) == (2, 29))
    }

    /// Год после даты: «.2027», «2027 года».
    fn year(&self, i: usize, dotted: bool) -> Option<(usize, i16)> {
        let j = i + dotted as usize;
        let n = self.num(j)?;
        let digits = self.toks[j].to - self.toks[j].from;
        if dotted {
            (self.w(i) == "." && self.glued(i) && self.glued(j)).then_some(())?;
        }
        let year = match digits {
            4 if (2000..2200).contains(&n) => n as i16,
            2 if dotted => 2000 + n as i16,
            _ => return None,
        };
        let j = j + 1;
        let word = match self.w(j) {
            "года" | "году" => 1,
            "г" => 1 + (self.w(j + 1) == "." && self.glued(j + 1)) as usize,
            _ => 0,
        };
        Some((j + word, year))
    }

    /// Дата цифрами или словами: «25.12», «25.12.2027», «25 декабря», «5-го января 2027». Без месяца — `None`.
    fn date(&self, i: usize) -> Option<(usize, Date)> {
        let day = i8::try_from(self.num(i)?).ok()?;
        if self.w(i + 1) == "." && self.glued(i + 1) && self.glued(i + 2) {
            let month = i8::try_from(self.num(i + 2)?).ok()?;
            (self.toks[i + 2].to - self.toks[i + 2].from == 2).then_some(())?;
            if let Some((j, year)) = self.year(i + 3, true) {
                return Some((j, Date::new(year, month, day).ok()?));
            }
            // «3.05 мм», «12.11/05», «п. 3.12» — не даты; «28.12–30.12» — две.
            let more = self.glued(i + 3) && self.glued(i + 4) && (matches!(self.w(i + 3), "." | "," | "/") || self.one(i + 3, DASH) && self.date(i + 4).is_none());
            let dot = (self.before(i) == ".") as usize;
            let clause = i > dot && CLAUSE.contains(&self.before(i - dot));
            return (!more && !clause && !self.one(i + 3, UNITS)).then(|| Some((i + 3, self.soon(month, day)?)))?;
        }
        let j = self.ending(i + 1);
        let month = self.month(j)?;
        let j = j + 1 + (self.w(j + 1) == "." && self.glued(j + 1) && MONTH[month as usize - 1][0] != self.w(j)) as usize;
        match self.year(j, false) {
            Some((k, year)) => Some((k, Date::new(year, month, day).ok()?)),
            None => Some((j, self.soon(month, day)?)),
        }
    }

    /// Окончание числа: «5-го», «5го», «5-е», «5-м».
    fn ending(&self, i: usize) -> usize {
        let ends = |i: usize| self.glued(i) && self.one(i, &["го", "е", "м", "ое", "ого", "й", "я", "ю"]);
        if self.one(i, DASH) && self.glued(i) && ends(i + 1) {
            i + 2
        } else {
            i + ends(i) as usize
        }
    }

    /// День недели после предлога: «среду», «ср».
    fn weekday(&self, i: usize, forms: &[&str; 7]) -> Option<(usize, u8)> {
        let d = self.place(i, forms).or_else(|| self.place(i, &SHORT))?;
        let dot = forms[d] != self.w(i) && self.w(i + 1) == "." && self.glued(i + 1);
        Some((i + 1 + dot as usize, d as u8 + 1))
    }

    /// Ближайший день недели; сегодняшний — через неделю.
    fn next(&self, d: u8) -> Date {
        let n = (d + 7 - words::weekday(self.ctx.today)) % 7;
        add_days(self.ctx.today, if n == 0 { 7 } else { n as i32 })
    }

    /// Понедельник следующей недели.
    fn next_week(&self) -> Date {
        add_days(self.ctx.today, 8 - words::weekday(self.ctx.today) as i32)
    }

    /// «дня», «недели»: сколько в них дней.
    fn period(&self, i: usize) -> Option<(usize, u32)> {
        let n = self.count(i);
        let j = i + n.is_some() as usize;
        let one = match self.w(j) {
            "день" | "дня" | "дней" | "сутки" | "суток" => 1,
            "неделю" | "недели" | "недель" | "нед" => 7,
            _ => return None,
        };
        Some((j + 1, n.unwrap_or(1) * one))
    }

    /// День словами или числом, без предлога: «завтра», «25.12», «5-го»; после «на» — ещё «5-е».
    fn day(&self, i: usize) -> Option<(usize, Date)> {
        let today = self.ctx.today;
        match self.w(i) {
            "сегодня" => return Some((i + 1, today)),
            "завтра" => return Some((i + 1, add_days(today, 1))),
            "послезавтра" => return Some((i + 1, add_days(today, 2))),
            _ => {}
        }
        if let Some(found) = self.date(i) {
            return Some(found);
        }
        // «5-го», «5 числа» — ближайшее пятое.
        let n = i8::try_from(self.num(i)?).ok().filter(|n| (1..=31).contains(n))?;
        let j = self.ending(i + 1);
        let word = self.one(j, &["числа", "число"]) as usize;
        let said = word == 1 || j > i + 1 && (self.toks[j - 1].low == "го" || self.toks[j - 1].low == "е" && self.before(i) == "на");
        said.then_some(())?;
        let day = (0..62).map(|k| add_days(today, k)).find(|d| d.day() == n)?;
        Some((j + word, day))
    }

    /// Когда: день с предлогом или без.
    fn when(&self, i: usize) -> Option<Hit<Date>> {
        let today = self.ctx.today;
        let say = |from: usize, to: usize, day: Date| {
            // «30.12 (ср)», «30 декабря, среда», «завтра, 25 декабря» — это один и тот же день.
            let open = self.one(to, &["(", ","]) as usize;
            if let Some((j, _)) = self.date(to + open).filter(|(_, d)| *d == day) {
                return hit(from, j + (self.w(to) == "(" && self.w(j) == ")") as usize, day, words::full(day, today));
            }
            let named = self.weekday(to + open, &WEEKDAY).or_else(|| self.weekday(to + open, &ON_DAY)).filter(|(_, d)| *d == words::weekday(day));
            let to = match named {
                Some((j, _)) if self.w(to) == "(" => j + (self.w(j) == ")") as usize,
                Some((j, _)) if open == 1 || self.glued(to) || self.num(to - 1).is_some() || self.month(to - 1).is_some() => j,
                _ => to,
            };
            hit(from, to, day, words::full(day, today))
        };
        let w = self.w(i);
        if w == "на" && (self.asked(i) || FOR_DAY.contains(&self.before(i))) {
            return None;
        }
        // «1 и 15 января» — дней два.
        if matches!(self.before(i), "и" | ",") && self.num(i).is_some() && i.checked_sub(2).is_some_and(|k| self.toks[k].num.is_some() && !self.glued(k)) {
            return None;
        }
        if matches!(w, "в" | "во" | "на") {
            let which = match self.w(i + 1) {
                "следующий" | "следующую" | "следующее" => 2,
                "этот" | "эту" | "это" | "ближайший" | "ближайшую" | "ближайшее" => 1,
                _ => 0,
            };
            if let Some((j, d)) = self.weekday(i + 1 + (which > 0) as usize, &ON_DAY).filter(|(j, _)| w != "на" || !self.one(*j, NOT_HOURS)) {
                let later = self.one(j, &["на"]) && self.w(j + 1) == "следующей" && self.w(j + 2) == "неделе";
                // «в среду, 30 декабря» — число важнее.
                let comma = self.one(j, &[","]) as usize;
                if let Some((k, day)) = self.date(j + comma) {
                    return hit(i, k, day, words::full(day, today));
                }
                let day = if later || which == 2 { add_days(self.next_week(), d as i32 - 1) } else { self.next(d) };
                return hit(i, j + if later { 3 } else { 0 }, day, words::full(day, today));
            }
            if w == "на" && self.w(i + 1) == "следующей" && self.w(i + 2) == "неделе" {
                // «на следующей неделе в среду»
                let named = self.one(i + 3, &["в", "во"]).then(|| self.weekday(i + 4, &ON_DAY)).flatten();
                let (j, d) = named.unwrap_or((i + 3, 1));
                let day = add_days(self.next_week(), d as i32 - 1);
                return hit(i, j, day, words::full(day, today));
            }
            if matches!(self.w(i + 1), "выходные" | "выходных") {
                let day = if words::weekday(today) >= 6 { today } else { self.next(6) };
                return hit(i, i + 2, day, words::full(day, today));
            }
            if let Some((j, day)) = self.day(i + 1).filter(|_| w == "на" || self.date(i + 1).is_some()) {
                return say(i, j, day);
            }
            return None;
        }
        if self.about(i) {
            return None;
        }
        if w == "через" {
            let n = self.count(i + 1);
            let j = i + 1 + n.is_some() as usize;
            let k = n.unwrap_or(1) as i64;
            let day = match self.w(j) {
                "месяц" | "месяца" | "месяцев" if k <= 24 => today.checked_add(k.months()).ok()?,
                "полгода" if n.is_none() => today.checked_add(6.months()).ok()?,
                "год" | "года" | "лет" if k <= 10 => today.checked_add(k.years()).ok()?,
                // «через день» — это повтор, а не завтра.
                "день" if n.is_none() => return None,
                _ => add_days(today, self.period(i + 1).filter(|(_, n)| (1..=999).contains(n))?.1 as i32),
            };
            return (self.w(j + 1) != "после").then(|| hit(i, j + 1, day, words::full(day, today)))?;
        }
        // День недели без предлога — только рядом с числом или временем: «пт 15:00», «ср, 30.12».
        if let Some((j, d)) = self.weekday(i, &WEEKDAY) {
            let comma = self.one(j, &[","]) as usize;
            if let Some((k, day)) = self.date(j + comma) {
                return hit(i, k, day, words::full(day, today));
            }
            let clock = self.toks.get(j + comma).is_some_and(|t| t.used == Use::Taken);
            return clock.then(|| hit(i, j, self.next(d), words::full(self.next(d), today)))?;
        }
        let (j, day) = self.day(i)?;
        say(i, j, day)
    }

    /// Несколько дней подряд: «с 28 по 30 декабря», «28–30 декабря», «с понедельника по среду». Командировка, отпуск — событие.
    fn days(&self, i: usize) -> Option<Hit<(Date, Date)>> {
        let today = self.ctx.today;
        let with = self.one(i, &["с", "со"]) as usize;
        let from = i + with;
        if with == 0 && self.about(i) {
            return None;
        }
        let say = |j: usize, a: Date, b: Date| hit(i, j, (a, b), words::range(a, b, today));
        let by = |j: usize| if with == 1 { self.w(j) == "по" } else { self.one(j, DASH) };
        // Дни недели
        if let Some((j, a)) = self.weekday(from, &FROM_DAY).filter(|(j, _)| with == 1 && by(*j)) {
            if let Some((k, b)) = self.weekday(j + 1, &ON_DAY) {
                let a = self.next(a);
                let b = (1..=7).map(|n| add_days(a, n)).find(|d| words::weekday(*d) == b)?;
                return say(k, a, b);
            }
        }
        // «с 28 по 30 декабря»: месяц один на двоих
        // «с понедельника на 3 дня», «на 3 дня с 28 декабря», «14 дней с 1 июля»
        let long = |i: usize| self.period(i).filter(|(_, n)| (2..=366).contains(n) && self.count(i).is_some());
        let begin = |i: usize| self.weekday(i, &FROM_DAY).map(|(j, d)| (j, self.next(d))).or_else(|| self.date(i));
        let last = |a: Date, n: u32| add_days(a, n as i32 - 1);
        if let Some((j, a)) = (with == 1).then(|| begin(from)).flatten().filter(|(j, _)| self.w(*j) == "на") {
            let (k, n) = long(j + 1)?;
            return say(k, a, last(a, n));
        }
        let on = (self.w(i) == "на") as usize;
        if let Some((j, n)) = long(i + on).filter(|(j, _)| self.one(*j, &["с", "со"])) {
            let (k, a) = begin(j + 1)?;
            return say(k, a, last(a, n));
        }
        let first = self.num(from).and_then(|n| i8::try_from(n).ok());
        let j = self.ending(from + 1);
        if let (Some(a), true) = (first, by(j)) {
            if let Some((k, b)) = self.date(j + 1).filter(|_| self.num(j + 1).is_some()) {
                // Отпуск уже идёт: начало в прошлом, конец впереди.
                if let Some(a) = Date::new(b.year(), b.month(), a).ok().filter(|a| *a < b) {
                    return say(k, a, b);
                }
            }
        }
        let (j, a) = self.date(from).filter(|(j, _)| by(*j))?;
        let (k, b) = self.date(j + 1)?;
        // «с 20 декабря по 10 января», когда сегодня 24-е: началось в этом году.
        let a = if a > b { a.checked_sub(1.year()).ok()? } else { a };
        (1..=366).contains(&days_between(a, b)).then(|| say(k, a, b))?
    }

    /// С какого дня повторять: «с 12 января», «со среды», «с завтрашнего дня».
    fn start(&self, i: usize) -> Option<Hit<Date>> {
        let i = i + (self.w(i) == "начиная") as usize;
        self.one(i, &["с", "со"]).then_some(())?;
        let from = i - (self.before(i) == "начиная") as usize;
        let (j, day) = if self.w(i + 1) == "завтрашнего" && self.w(i + 2) == "дня" {
            (i + 3, add_days(self.ctx.today, 1))
        } else if self.w(i + 1) == "сегодняшнего" && self.w(i + 2) == "дня" {
            (i + 3, self.ctx.today)
        } else if self.w(i + 1) == "следующей" && self.w(i + 2) == "недели" {
            (i + 3, self.next_week())
        } else if let Some((j, d)) = self.weekday(i + 1, &FROM_DAY) {
            (j, self.next(d))
        } else {
            self.day(i + 1)?
        };
        hit(from, j, day, format!("с {}", words::day_month(day, self.ctx.today)))
    }

    /* ---------- Повторы ---------- */

    /// Дни недели списком: «понедельник и четверг», «пн, ср и пт», «пн–пт».
    fn weekdays(&self, i: usize, forms: &[&str; 7]) -> Option<(usize, Vec<u8>)> {
        let (mut j, d) = self.weekday(i, forms)?;
        let mut out = vec![d];
        if let Some((k, last)) = self.one(j, DASH).then(|| self.weekday(j + 1, forms)).flatten().filter(|(_, last)| *last > d) {
            return Some((k, (d..=last).collect()));
        }
        loop {
            let mut k = j;
            k += (self.w(k) == ",") as usize;
            k += (self.w(k) == "и") as usize;
            if k == j {
                break;
            }
            k += self.one(k, &["каждый", "каждую", "каждое", "по"]) as usize;
            let Some((next, d)) = self.weekday(k, forms) else { break };
            out.push(d);
            j = next;
        }
        Some((j, out))
    }

    /// Числа списком: «5-е и 20-е», «1, 10 и 20».
    fn numbers(&self, i: usize) -> Option<(usize, Vec<u8>)> {
        let one = |i: usize| self.num(i).filter(|n| (1..=31).contains(n)).map(|n| (self.ending(i + 1), n as u8));
        let (mut j, d) = one(i)?;
        let mut out = vec![d];
        loop {
            let mut k = j;
            k += (self.w(k) == ",") as usize;
            k += (self.w(k) == "и") as usize;
            let Some((next, d)) = (k > j).then(|| one(k)).flatten() else { break };
            out.push(d);
            j = next;
        }
        Some((j, out))
    }

    /// Повтор. Какой именно раз в неделю, месяц или год — скажет дата, если она есть: [`Often`].
    fn often(&self, i: usize) -> Option<Hit<Often>> {
        let rule = |to: usize, r: Rule| hit(i, to, Often::Rule(r), "");
        let week = |to: usize, days: Vec<u8>| rule(to, Rule::Week { days });
        let done = |j: usize| (self.w(j) == "после" && self.one(j + 1, &["выполнения", "сделанного", "отметки", "предыдущего"])).then_some(j + 2);
        let n = |n: u32| u16::try_from(n).ok();
        // «каждый день, кроме воскресенья»; исключение незнакомое — повтор не понят вовсе.
        let daily = |j: usize| {
            let k = j + (self.w(j) == ",") as usize;
            match self.w(k) {
                "кроме" if self.w(k + 1) == "выходных" => rule(k + 2, Rule::Workday),
                "кроме" => self.weekdays(k + 1, &FROM_DAY).and_then(|(to, not)| week(to, (1..=7).filter(|d| !not.contains(d)).collect())),
                _ => rule(j, Rule::Day),
            }
        };
        match self.w(i) {
            "ежедневно" => daily(i + 1),
            "еженедельно" => hit(i, i + 1, Often::Week, ""),
            "ежемесячно" => hit(i, i + 1, Often::Month, ""),
            "ежегодно" => hit(i, i + 1, Often::Year, ""),
            "через" => {
                if let Some((k, days)) = self.period(i + 1).and_then(|(j, days)| Some((done(j)?, days))) {
                    return rule(k, Rule::After { n: n(days)? });
                }
                (self.w(i + 1) == "день" && self.w(i + 2) != "после").then(|| rule(i + 2, Rule::Days { n: 2 }))?
            }
            "каждый" | "каждую" | "каждое" | "каждые" | "каждого" => {
                let j = i + 1;
                match self.w(j) {
                    "день" | "сутки" | "дня" => return daily(j + 1),
                    "будень" => return rule(j + 1, Rule::Workday),
                    "будний" | "рабочий" if self.w(j + 1) == "день" => return rule(j + 2, Rule::Workday),
                    "выходной" | "выходные" => return week(j + 1, vec![6, 7]),
                    "второй" if self.w(j + 1) == "день" => return rule(j + 2, Rule::Days { n: 2 }),
                    "последний" if self.w(j + 1) == "день" && self.w(j + 2) == "месяца" => return rule(j + 3, Rule::Last),
                    "неделю" => return hit(i, j + 1, Often::Week, ""),
                    // «20–25 числа каждого месяца» — не одно число и не каждый месяц в этот день.
                    "месяц" | "месяца" => return (!self.before(i).starts_with("числ")).then(|| hit(i, j + 1, Often::Month, ""))?,
                    "год" | "года" => return hit(i, j + 1, Often::Year, ""),
                    _ => {}
                }
                if let Some((j, days)) = self.weekdays(j, &ON_DAY) {
                    return week(j, days);
                }
                // «каждый второй вторник» — через неделю; «каждый второй вторник месяца» пока не умеем.
                if let Some((j, day)) = self.one(j, &["второй", "вторую", "второе"]).then(|| self.weekday(j + 1, &ON_DAY)).flatten() {
                    return (self.w(j) != "месяца").then(|| hit(i, j, Often::Weeks { n: 14, day }, ""))?;
                }
                if let Some((j, days)) = self.period(j).filter(|_| self.count(j).is_some()) {
                    return match done(j) {
                        Some(k) => rule(k, Rule::After { n: n(days)? }),
                        None => rule(j, Rule::Days { n: n(days)? }),
                    };
                }
                // «каждое 25 декабря», «каждое 5-е и 20-е число»
                if let Some((k, day)) = self.date(j) {
                    return rule(k, Rule::Year { month: day.month() as u8, day: self.num(j)? as u8 });
                }
                let (k, days) = self.numbers(j).filter(|(k, _)| matches!(self.w(i), "каждое" | "каждого") && !self.one(*k, &["минут", "часов", "часа"]))?;
                rule(k + self.one(k, &["число", "числа"]) as usize, Rule::Month { days })
            }
            "раз" => {
                let from = i - matches!(self.before(i), "один" | "1") as usize;
                (self.w(i + 1) == "в").then_some(())?;
                let j = i + 2;
                let found = match self.w(j) {
                    "день" => Often::Rule(Rule::Day),
                    "неделю" => Often::Week,
                    "месяц" => Often::Month,
                    "год" => Often::Year,
                    _ => {
                        let (k, days) = self.period(j).filter(|_| self.count(j).is_some())?;
                        let n = n(days)?;
                        return match done(k) {
                            Some(k) => hit(from, k, Often::Rule(Rule::After { n }), ""),
                            None => hit(from, k, Often::Rule(Rule::Days { n }), ""),
                        };
                    }
                };
                hit(from, j + 1, found, "")
            }
            "по" => {
                match self.w(i + 1) {
                    "будням" => return rule(i + 2, Rule::Workday),
                    "выходным" => return week(i + 2, vec![6, 7]),
                    "рабочим" | "будним" if self.w(i + 2) == "дням" => return rule(i + 3, Rule::Workday),
                    _ => {}
                }
                if let Some((j, days)) = self.weekdays(i + 1, &EACH_DAY) {
                    return week(j, days);
                }
                let (j, days) = self.numbers(i + 1).filter(|(j, _)| self.w(*j) == "числам")?;
                rule(j + 1, Rule::Month { days })
            }
            "в" => match self.w(i + 1) {
                "последний" if self.w(i + 2) == "день" => {
                    let j = i + 3 + (self.w(i + 3) == "каждого") as usize;
                    (self.w(j) == "месяца").then(|| rule(j + 1, Rule::Last))?
                }
                "конце" if self.w(i + 2) == "каждого" && self.w(i + 3) == "месяца" => rule(i + 4, Rule::Last),
                "начале" if self.w(i + 2) == "каждого" && self.w(i + 3) == "месяца" => rule(i + 4, Rule::Month { days: vec![1] }),
                "будни" => rule(i + 2, Rule::Workday),
                "будние" | "рабочие" if self.w(i + 2) == "дни" => rule(i + 3, Rule::Workday),
                _ => None,
            },
            _ => {
                // «пн–пт 9:00 планёрка»
                if let Some((j, days)) = self.weekdays(i, &WEEKDAY).filter(|(_, days)| days.len() > 1 && self.one(i + 1, DASH)) {
                    return week(j, days);
                }
                // «5 и 20 числа каждого месяца»
                let (j, days) = self.numbers(i).filter(|_| !self.about(i))?;
                let j = j + self.one(j, &["числа", "число"]) as usize;
                (self.w(j) == "каждого" && self.w(j + 1) == "месяца").then(|| rule(j + 2, Rule::Month { days }))?
            }
        }
    }

    /* ---------- Чем написано ---------- */

    /// «по работе», «#личное» — где угодно; «рабочее», «личное» — в начале или в конце. «Рабочее место» — просто слова.
    fn whose(&self, i: usize) -> Option<Hit<Ink>> {
        const NOT_ALONE: &[&str] = &["мест", "врем", "пространств", "напряжен", "давлен", "колес", "окно", "состоян", "назван", "дел", "сообщен", "присутств"];
        let edge = |i: usize| -> bool {
            let free = |t: &Tok| t.used != Use::Taken && t.low.chars().any(char::is_alphanumeric);
            let next = self.toks.iter().skip(i + 1).find(|t| free(t));
            let first = !self.toks[..i].iter().any(free);
            let guard = next.is_some_and(|t| NOT_ALONE.iter().any(|s| t.low.starts_with(s)));
            first && next.is_some() && !guard || next.is_none() && !first
        };
        let dot = |i: usize| i + 1 + (self.w(i + 1) == "." && self.glued(i + 1)) as usize;
        for (ink, name, nouns, tags, edges) in [
            (Ink::Work, "рабочее", &["работе", "рабочему", "рабочим"][..], WORK_TAGS, &["рабочее", "раб"][..]),
            (Ink::Own, "личное", &["личному", "личным"][..], OWN_TAGS, &["личное", "лич"][..]),
        ] {
            if self.w(i) == "#" && self.glued(i + 1) && self.one(i + 1, tags) {
                return hit(i, i + 2, ink, name);
            }
            if self.w(i) == "по" && self.one(i + 1, nouns) {
                let j = i + 2;
                let more = self.w(i + 1) != "работе" && self.one(j, &["делу", "делам", "вопросу", "вопросам"]);
                return hit(i, j + more as usize, ink, name);
            }
            if self.one(i, edges) && edge(i) {
                let j = dot(i);
                return hit(i, j + self.one(j, &[":", ","]) as usize, ink, name);
            }
        }
        None
    }

    /// «#объект»: буквы и цифры, внутри — «-» и «_». Одно число — номер, а не метка: «заявка #123».
    fn tag(&self, i: usize) -> Option<Hit<String>> {
        (self.w(i) == "#").then_some(())?;
        let word = |j: usize| self.glued(j) && self.w(j).starts_with(char::is_alphanumeric);
        let mut j = i + 1;
        while word(j) || j > i + 1 && self.glued(j) && self.one(j, &["-", "_"]) && word(j + 1) {
            j += 1;
        }
        let name = &self.src[self.toks[i].to..self.toks[j - 1].to];
        // «#личное» и «#работа» — чем написано.
        let ink = j == i + 2 && (self.one(i + 1, WORK_TAGS) || self.one(i + 1, OWN_TAGS));
        (!ink && name.contains(char::is_alphabetic)).then(|| hit(i, j, name.to_string(), format!("#{name}")))?
    }

    /// «!» в начале строки или отдельно в её конце. «Поздравить маму!» — просто восклицание.
    fn top(&self, i: usize) -> Option<Hit<()>> {
        let mut j = i;
        while self.w(j) == "!" && (j == i || self.glued(j)) {
            j += 1;
        }
        let at_start = i == 0;
        let at_end = j == self.toks.len() && !self.glued(i);
        (j > i && (at_start || at_end)).then(|| hit(i, j, (), "главное"))?
    }

    /// Текст без понятых слов.
    fn rest(&self) -> String {
        if self.parts.is_empty() {
            return self.src.trim().to_string();
        }
        let mut out = String::new();
        let mut gap = false;
        for t in &self.toks {
            if t.used == Use::Taken {
                gap = true;
                continue;
            }
            let word = &self.src[t.from..t.to];
            // Знак, оставшийся от понятого, прижимается к слову; два подряд — один.
            let sign = matches!(word, "," | ";" | ":" | "." | ")" | "!" | "?" | "…");
            if gap && sign && (out.is_empty() || out.ends_with([',', ';', ':', '(', '.', '!', '?'])) {
                if word == ")" && out.ends_with('(') {
                    out.pop();
                }
                continue;
            }
            if (gap || !t.glued) && !sign && !out.is_empty() && !out.ends_with('(') {
                out.push(' ');
            }
            out.push_str(word);
            gap = false;
        }
        let out = out.trim_start_matches(|c: char| c.is_whitespace() || ",.;:–—-".contains(c)).trim_end_matches(|c: char| c.is_whitespace() || ",;:–—-".contains(c));
        let mut chars = out.chars();
        match chars.next() {
            // Понятое стояло в начале фразы — новая первая буква берёт регистр прежней.
            Some(c) if self.src.trim_start().chars().next().is_some_and(char::is_uppercase) => c.to_uppercase().chain(chars).collect(),
            _ => out.to_string(),
        }
    }
}

/// Как часто: готовое правило или «раз в неделю», которому день подскажет дата.
#[derive(Clone)]
enum Often {
    Rule(Rule),
    /// Раз в `n` дней, начиная с ближайшего такого дня недели: «раз в две недели по понедельникам».
    Weeks { n: u16, day: u8 },
    Week,
    Month,
    Year,
}

impl Often {
    fn rule(self, day: Date) -> Rule {
        match self {
            Often::Rule(r) => r,
            Often::Weeks { n, .. } => Rule::Days { n },
            Often::Week => Rule::Week { days: vec![words::weekday(day)] },
            Often::Month => Rule::Month { days: vec![day.day() as u8] },
            Often::Year => Rule::Year { month: day.month() as u8, day: day.day() as u8 },
        }
    }
}

/// «9:30» — без нуля впереди.
fn clock(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// Понимает строку.
pub fn read(src: &str, ctx: Ctx) -> Read {
    let today = ctx.today;
    let mut out = Read::default();
    let mut s = Scan { src, ctx, toks: tokens(src), parts: Vec::new() };

    // «- » в начале — заметка.
    if s.one(0, DASH) && !s.glued(1) && s.toks.len() > 1 && s.pick(What::Kind, |s, i| (i == 0 && s.one(0, DASH)).then(|| hit(0, 1, (), "заметка"))?).is_some() {
        out.kind = Some(Kind::Note);
    }

    // Повтор — раньше дат: в «каждый вторник» день недели — его часть. «Еженедельно по вторникам» — одно правило, а не два.
    let mut often = s.pick(What::Repeat, |s, i| s.often(i));
    if let Some(first) = often.take() {
        let vague = |o: &Often| matches!(o, Often::Week | Often::Month | Often::Year);
        let both = |a: &Often, b: &Often| match (a, b) {
            (Often::Rule(Rule::Days { n }), Often::Rule(Rule::Week { days })) if n % 7 == 0 && days.len() == 1 => Some(Often::Weeks { n: *n, day: days[0] }),
            _ => None,
        };
        let joined = |a: &Often, b: &Often| both(a, b).or_else(|| both(b, a)).or_else(|| vague(a).then(|| b.clone())).or_else(|| vague(b).then(|| a.clone()));
        let second = s.pick(What::Repeat, |s, i| {
            let h = s.often(i)?;
            let value = joined(&first, &h.value)?;
            Some(Hit { value, from: h.from, to: h.to, label: h.label })
        });
        often = Some(second.unwrap_or(first));
    }

    // Время, пояс и длительность.
    s.several(|s, i| s.time(i));
    if let Some((time, dur)) = s.pick(What::Time, |s, i| s.time(i)) {
        (out.time, out.dur) = (Some(time), dur);
        out.zone = s.pick(What::Zone, |s, i| s.zone(i));
    } else if let Some(at) = s.pick(What::Time, |s, i| s.later(i)) {
        // Считается от «сейчас», поэтому и день — сегодняшний, а за полночью — завтрашний.
        (out.time, out.day) = (Some(Hm::new((at % 1440) as u16)), Some(add_days(today, (at / 1440) as i32)));
    }
    if out.dur.is_none() {
        out.dur = s.pick(What::Dur, |s, i| s.dur(i).or_else(|| s.last(i).filter(|_| out.time.is_some())));
    }

    // День.
    if let Some(often) = often {
        let vague = matches!(often, Often::Week | Often::Month | Often::Year);
        let mut from = s.pick(What::Day, |s, i| s.start(i));
        if let (None, Some(day)) = (from, s.pick(What::Day, |s, i| s.when(i))) {
            from = Some(day);
            let at = s.parts.iter().position(|p| p.what == What::Day);
            if let (Some(i), true) = (at, vague) {
                // «Ежемесячно 5-го»: число — часть правила.
                s.parts[i].what = What::Repeat;
            } else if let Some(i) = at {
                s.parts[i].label = format!("с {}", words::day_month(day, today));
            }
        }
        // Пишут на будущей странице — повтор начинается с неё, а не с сегодняшнего дня.
        let mut base = from.unwrap_or_else(|| ctx.page.map_or(today, |p| p.max(today)));
        if let Often::Weeks { day, .. } = often {
            base = (0..7).map(|n| add_days(base, n)).find(|d| words::weekday(*d) == day).unwrap_or(base);
        }
        if let Some(rule) = often.rule(base).clean() {
            // Високосный день бывает раз в четыре года, а в обычный год повтор встаёт на 28-е.
            let base = if rule == (Rule::Year { month: 2, day: 29 }) { today } else { base };
            out.day = rule.first(base);
            merge(&mut s.parts, What::Repeat, rule.label());
            out.repeat = Some(rule);
        }
    } else if out.day.is_none() {
        if let Some((a, b)) = s.pick(What::Day, |s, i| s.days(i)) {
            (out.day, out.until, out.kind) = (Some(a), Some(b), Some(Kind::Event));
        } else {
            s.several(|s, i| s.when(i));
            out.day = s.pick(What::Day, |s, i| s.when(i));
            // «28.12 командировка на 3 дня»; «взять машину на 3 дня» — просто слова.
            if let Some(a) = out.day {
                let long = |s: &Scan, i: usize| {
                    let (j, n) = (s.w(i) == "на" && !s.asked(i)).then(|| s.period(i + 1)).flatten().filter(|(_, n)| (2..=366).contains(n))?;
                    s.count(i + 1)?;
                    let b = add_days(a, n as i32 - 1);
                    hit(i, j, b, words::range(a, b, today))
                };
                if let Some(b) = s.pick(What::Day, long) {
                    (out.until, out.kind) = (Some(b), Some(Kind::Event));
                    merge(&mut s.parts, What::Day, words::range(a, b, today));
                }
            }
        }
    }

    // Метки — раньше: «#объект рабочее сдать отчёт» — «рабочее» здесь стоит в начале.
    while let Some(tag) = s.pick(What::Tag, |s, i| s.tag(i)) {
        out.tags.push(tag);
    }
    out.ink = s.pick(What::Ink, |s, i| s.whose(i));
    out.top = s.pick(What::Top, |s, i| s.top(i)).is_some();

    // Без даты нет и времени: в «Когда-нибудь» оно остаётся словами.
    if out.time.is_some() && out.day.is_none() && ctx.page.is_none() {
        let hours = s.parts.iter().filter(|p| matches!(p.what, What::Time | What::Zone)).flat_map(|p| p.words.clone());
        let skip: Vec<String> = ctx.skip.iter().cloned().chain(hours).collect();
        return read(src, Ctx { skip: &skip, ..ctx });
    }
    out.text = s.rest();
    s.parts.sort_by_key(|p| p.what);
    out.parts = s.parts;
    out
}

/// Сказанное в двух местах — одно понятое: «еженедельно по вторникам», «28.12 командировка на 3 дня».
fn merge(parts: &mut Vec<Part>, what: What, label: String) {
    let words = parts.iter().filter(|p| p.what == what).flat_map(|p| p.words.clone()).collect();
    parts.retain(|p| p.what != what);
    parts.push(Part { what, label, words, why: None });
}
