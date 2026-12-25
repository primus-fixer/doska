//! Личное или рабочее — по словам строки, без ИИ и без сети.
//!
//! Сначала прежние записи: слово, которое писали одним цветом, тянет к нему, а бывавшее и тем и другим — молчит. Для слов,
//! которых ещё не было, — короткий список обычных. Поровну за оба цвета («созвон с мамой») — ничего не угадываем.

use crate::records::Ink;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const ENDINGS: &[&str] = &[
    "иями", "ями", "ами", "иях", "иям", "ием", "ией", "ого", "его", "ому", "ему", "ыми", "ими", "ах", "ях", "ам", "ям", "ом", "ем", "ой", "ей", "ою", "ею", "ов", "ев", "ий", "ый",
    "ая", "яя", "ое", "ее", "ые", "ие", "ую", "юю", "ия", "ию", "ии",
];
const LETTERS: &[char] = &['а', 'я', 'о', 'е', 'ы', 'и', 'у', 'ю', 'ь', 'й'];
/// Даты и части дня о цвете не говорят.
const DATES: &[&str] = &[
    "январ", "феврал", "март", "апрел", "май", "мая", "июн", "июл", "август", "сентябр", "октябр", "ноябр", "декабр", "понедельник", "вторник", "сред", "четверг", "пятниц", "суббот",
    "воскресен", "сегодня", "завтра", "послезавтра", "недел", "месяц", "день", "дня", "дней", "год", "час", "минут", "утр", "вечер",
];
const SMALL: &str = "для про под над при без после перед или как что это все его еще уже пока надо нужно новый новая новое другой свой большой один два три лично";
const WORK: &str = "планерка совещание созвон заказчик подрядчик поставщик монтажник проектировщик наладчик инженер смета акт накладная
    договор спецификация чертеж отчет заявка объект склад командировка дежурство отдел тендер протокол испытания стенд инструктаж
    регламент клиент проект коллега начальник директор бухгалтер презентация производство цех подстанция уставки наладка
    согласование техзадание работа рабочий служебный";
const OWN: &str = "мама папа родители бабушка дедушка жена муж сын дочка дочь дети ребенок сестра семья друзья подруга гости врач доктор
    стоматолог поликлиника аптека лекарства тренировка спортзал бассейн каток пробежка кино кинотеатр театр музей концерт продукты
    подарки подарок елка гирлянда салат ужин рецепт уборка стирка химчистка стрижка парикмахер дача квартира коммуналка автосервис
    техосмотр велосипед собака кошка корм ветеринар праздник рождения отпуск школа садик кружок посылка баня рыбалка дом личный";

static USUAL: LazyLock<HashMap<String, Ink>> = LazyLock::new(|| {
    let list = |words: &'static str, ink| words.split_whitespace().map(move |w| (stem(w), ink));
    list(WORK, Ink::Work).chain(list(OWN, Ink::Own)).collect()
});
static QUIET: LazyLock<HashSet<&str>> = LazyLock::new(|| SMALL.split_whitespace().collect());

fn plain(w: &str) -> String {
    w.to_lowercase().replace('ё', "е")
}

/// Основа слова: «смету», «сметой» и «смета» — одно и то же. Неизменными остаются хотя бы три буквы.
fn stem(word: &str) -> String {
    let w = plain(word);
    let cut = match ENDINGS.iter().filter(|e| w.chars().count() > 4 && w.ends_with(**e)).max_by_key(|e| e.len()) {
        Some(e) => &w[..w.len() - e.len()],
        None => w.strip_suffix(LETTERS).unwrap_or(&w),
    };
    if cut.chars().count() < 3 { w } else { cut.to_string() }
}

/// Слова от трёх букв; составные — «бизнес-план» — целиком.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphabetic() && c != '-').map(|w| w.trim_matches('-')).filter(|w| w.chars().count() > 2)
}

/// «Гости» и «ГОСТ» без окончаний совпадают; стандарт пишут заглавными.
fn standard(w: &str) -> bool {
    w.starts_with("ГОСТ")
}

fn usual(w: &str) -> Option<Ink> {
    if standard(w) { Some(Ink::Work) } else { USUAL.get(&stem(w)).copied() }
}

/// Слово ничего не говорит о цвете: «позвонить» бывает и заказчику, и маме.
fn empty(w: &str) -> bool {
    let p = plain(w);
    let verb = ["ть", "ться", "ти", "тись", "чь"].iter().any(|e| p.ends_with(e));
    QUIET.contains(p.as_str()) || DATES.iter().any(|d| p.starts_with(d)) || verb && usual(w).is_none()
}

/// Основы слов, которые о цвете что-то говорят.
pub(crate) fn stems(text: &str) -> HashSet<String> {
    words(text).filter(|w| !empty(w) && !standard(w)).map(stem).collect()
}

/// Сколько строк с этим словом писали каждым цветом.
#[derive(Clone, Debug, Default)]
pub struct Seen(HashMap<String, [u32; 2]>);

impl Seen {
    pub(crate) fn add(&mut self, stems: &HashSet<String>, ink: Ink) {
        for s in stems {
            self.0.entry(s.clone()).or_default()[(ink == Ink::Work) as usize] += 1;
        }
    }

    /// Строку переписали или удалили.
    pub(crate) fn forget(&mut self, stems: &HashSet<String>, ink: Ink) {
        for s in stems {
            if let Some(n) = self.0.get_mut(s) {
                n[(ink == Ink::Work) as usize] = n[(ink == Ink::Work) as usize].saturating_sub(1);
            }
        }
    }

    /// Личным и рабочим; `except` — строка, которую сейчас пишут: сама себе она не пример.
    fn of(&self, stem: &str, except: Option<&(HashSet<String>, Ink)>) -> [u32; 2] {
        let mut n = self.0.get(stem).copied().unwrap_or_default();
        if let Some((_, ink)) = except.filter(|(own, _)| own.contains(stem)) {
            let i = (*ink == Ink::Work) as usize;
            n[i] = n[i].saturating_sub(1);
        }
        n
    }
}

/// Какого цвета строка, судя по словам, и по какому из них. `except` — как эта же строка записана сейчас.
pub fn guess(text: &str, seen: &Seen, except: Option<(&str, Ink)>) -> Option<(Ink, String)> {
    let except = except.map(|(t, ink)| (stems(t), ink));
    let (mut score, mut top, mut why) = ([0.0f32; 2], [0.0f32; 2], [""; 2]);
    for w in words(text).filter(|w| !empty(w)) {
        let known = usual(w);
        let [own, work] = if standard(w) { [0, 0] } else { seen.of(&stem(w), except.as_ref()) };
        let all = own + work;
        let more = if own > work { Ink::Own } else { Ink::Work };
        let (vote, weight) = match (all, known) {
            // Прежние записи важнее списка, если почти все они одного цвета.
            (2.., _) => ((own.max(work) as f32 / all as f32 >= 0.8).then_some(more), (1.0 + all as f32 / 2.0).min(3.0)),
            (1, Some(k)) if k != more => (None, 0.0),
            _ => (known, 2.0),
        };
        let Some(vote) = vote else { continue };
        let i = (vote == Ink::Work) as usize;
        if weight > top[i] {
            (top[i], why[i]) = (weight, w);
        }
        score[i] += weight;
    }
    let i = (score[1] >= score[0]) as usize;
    (score[i] > 0.0 && score[i] >= score[1 - i] * 2.0).then(|| (if i == 1 { Ink::Work } else { Ink::Own }, why[i].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_words(text: &str) -> Option<Ink> {
        guess(text, &Seen::default(), None).map(|(ink, _)| ink)
    }

    #[test]
    fn usual_words_have_a_colour() {
        for (text, want) in [
            ("отправить смету", Some(Ink::Work)), ("Планёрка", Some(Ink::Work)), ("ГОСТ 2.105 перечитать", Some(Ink::Work)), ("акты подписать", Some(Ink::Work)), ("принести чертежи", Some(Ink::Work)),
            ("рабочее место убрать", Some(Ink::Work)), ("к врачу", Some(Ink::Own)), ("забрать детей из садика", Some(Ink::Own)), ("позвонить маме", Some(Ink::Own)), ("купить подарок", Some(Ink::Own)),
            ("гости", Some(Ink::Own)), ("дочке на кружок", Some(Ink::Own)), ("дети к бабушке", Some(Ink::Own)), ("личное дело забрать", Some(Ink::Own)),
            // Спорное и пустое
            ("созвон с мамой", None), ("подарок заказчику", None), ("позвонить", None), ("купить билеты", None), ("семь ламп", None), ("актёр", None), ("деталь заказать", None), ("банк", None), ("папка", None),
            ("найти ключи", None), ("завтра", None), ("", None),
        ] {
            assert_eq!(by_words(text), want, "{text}");
        }
        assert_eq!(guess("отправить смету", &Seen::default(), None).unwrap().1, "смету");
    }

    #[test]
    fn what_was_written_before_matters_more() {
        let learn = |lines: &[(&'static str, Ink)]| {
            let mut seen = Seen::default();
            lines.iter().for_each(|(text, ink)| seen.add(&stems(text), *ink));
            seen
        };
        let ink = |seen: &Seen, text: &str| guess(text, seen, None).map(|g| g.0);
        let (own, work) = (Ink::Own, Ink::Work);
        assert_eq!(ink(&learn(&[("калибровка", work)]), "калибровка"), None, "одна запись — рано");
        assert_eq!(ink(&learn(&[("калибровка приборов", work), ("калибровка весов", work)]), "калибровку"), Some(work));
        assert_eq!(ink(&learn(&[("смета на ремонт дома", own)]), "смета"), None, "однажды была личной — молчим");
        assert_eq!(ink(&learn(&[("смета на ремонт", own), ("смета на забор", own)]), "смета"), Some(own));
        assert_eq!(ink(&learn(&[("лампы", own), ("лампы", work), ("лампы", work)]), "лампы"), None);
        // Строка, которую пишут, сама себе не пример: записали её личной ручкой — подсказка не пропадает.
        let seen = learn(&[("смета", own)]);
        assert_eq!(guess("смета на кабель", &seen, Some(("смета", own))).map(|g| g.0), Some(work));
        // Переписали строку другим цветом — прежний не считается.
        let mut seen = learn(&[("смета на ремонт", own), ("смета на забор", own)]);
        seen.forget(&stems("смета на забор"), own);
        seen.add(&stems("смета на забор"), work);
        assert_eq!(ink(&seen, "смета"), None);
    }

    #[test]
    fn forms_of_a_word_are_one_word() {
        for (a, b) in [("смету", "смета"), ("сметами", "смета"), ("заказчику", "заказчик"), ("ёлки", "елка"), ("мамой", "мама")] {
            assert_eq!(stem(a), stem(b), "{a} {b}");
        }
        assert_ne!(stem("папка"), stem("папа"));
        assert_ne!(stem("актёр"), stem("акт"));
    }
}
