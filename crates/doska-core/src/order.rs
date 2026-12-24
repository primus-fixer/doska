//! Место строки на странице — ключ, между двумя которых всегда можно вставить третий: перестановка меняет одну запись,
//! а не всю страницу.
//!
//! Ключи сравниваются как обычные строки. Устроены они как дробь: целая часть («a0», «a1», … «az», «b00») растёт, когда
//! пишут в конец страницы, поэтому ключи остаются короткими; дробная появляется, только когда вставляют между.

const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn digit(c: u8) -> Option<usize> {
    DIGITS.iter().position(|d| *d == c)
}

/// Длина целой части по её первой букве: `a` — две, `b` — три…; `Z` — две, `Y` — три (это места раньше первого).
fn whole_len(head: u8) -> Option<usize> {
    match head {
        b'a'..=b'z' => Some((head - b'a') as usize + 2),
        b'A'..=b'Z' => Some((b'Z' - head) as usize + 2),
        _ => None,
    }
}

/// Разбирает ключ на целую и дробную части; `None` — это не ключ.
fn split(key: &str) -> Option<(&str, &str)> {
    let n = whole_len(*key.as_bytes().first()?)?;
    if key.len() < n || !key.bytes().skip(1).all(|c| digit(c).is_some()) {
        return None;
    }
    let (whole, part) = key.split_at(n);
    (!part.ends_with('0')).then_some((whole, part))
}

/// Следующая целая часть: «a0» → «a1», «az» → «b00». `None` — больше некуда.
fn next(whole: &str) -> Option<String> {
    let mut s = whole.as_bytes().to_vec();
    for i in (1..s.len()).rev() {
        let d = digit(s[i])? + 1;
        if d < DIGITS.len() {
            s[i] = DIGITS[d];
            return String::from_utf8(s).ok();
        }
        s[i] = DIGITS[0];
    }
    match s[0] {
        b'Z' => Some("a0".into()),
        b'z' => None,
        head => {
            let head = head + 1;
            Some(std::iter::once(head as char).chain(std::iter::repeat_n('0', whole_len(head)? - 1)).collect())
        }
    }
}

/// Предыдущая целая часть: «a1» → «a0», «a0» → «Zz».
fn previous(whole: &str) -> Option<String> {
    let mut s = whole.as_bytes().to_vec();
    for i in (1..s.len()).rev() {
        let d = digit(s[i])?;
        if d > 0 {
            s[i] = DIGITS[d - 1];
            return String::from_utf8(s).ok();
        }
        s[i] = DIGITS[DIGITS.len() - 1];
    }
    match s[0] {
        b'a' => Some("Zz".into()),
        b'A' => None,
        head => {
            let head = head - 1;
            Some(std::iter::once(head as char).chain(std::iter::repeat_n('z', whole_len(head)? - 1)).collect())
        }
    }
}

/// Дробь строго между `a` и `b` (`None` — до конца). Не кончается на «0», поэтому между любыми двумя есть место.
fn middle(a: &str, b: Option<&str>) -> String {
    if let Some(b) = b {
        // Общее начало остаётся как есть; недостающие знаки у `a` считаются нулями.
        let n = b.bytes().enumerate().take_while(|(i, c)| a.as_bytes().get(*i).copied().unwrap_or(b'0') == *c).count();
        if n > 0 {
            return format!("{}{}", &b[..n], middle(a.get(n..).unwrap_or(""), Some(&b[n..])));
        }
    }
    let lo = a.bytes().next().and_then(digit).unwrap_or(0);
    let hi = b.and_then(|b| b.bytes().next()).and_then(digit).unwrap_or(DIGITS.len());
    if hi - lo > 1 {
        return (DIGITS[(lo + hi) / 2] as char).to_string();
    }
    // Соседние знаки: у `b` есть продолжение — хватит его первого знака; нет — ищем место после `a`.
    match b {
        Some(b) if b.len() > 1 => b[..1].to_string(),
        _ => format!("{}{}", DIGITS[lo] as char, middle(a.get(1..).unwrap_or(""), None)),
    }
}

/// Ключ между двумя соседями; `None` — края страницы. Соседи не по порядку или не ключи — место после `a`.
pub fn between(a: Option<&str>, b: Option<&str>) -> String {
    let a = a.filter(|k| split(k).is_some());
    let b = b.filter(|k| split(k).is_some()).filter(|b| a.is_none_or(|a| a < *b));
    match (a.and_then(split), b.and_then(split)) {
        (None, None) => "a0".into(),
        (None, Some((whole, part))) => match previous(whole) {
            _ if !part.is_empty() => whole.into(),
            Some(w) => w,
            None => format!("{whole}{}", middle("", None)),
        },
        (Some((whole, part)), None) => next(whole).unwrap_or_else(|| format!("{whole}{}", middle(part, None))),
        (Some((wa, pa)), Some((wb, pb))) => {
            if wa == wb {
                return format!("{wa}{}", middle(pa, Some(pb)));
            }
            match next(wa) {
                Some(w) if w.as_str() < b.unwrap_or("~") => w,
                _ => format!("{wa}{}", middle(pa, None)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_lines_go_down_and_keys_stay_short() {
        let mut last = between(None, None);
        for _ in 0..5000 {
            let k = between(Some(&last), None);
            assert!(k > last, "{k} не больше {last}");
            last = k;
        }
        assert!(last.len() <= 4, "{last}");
        let mut first = between(None, None);
        for _ in 0..5000 {
            let k = between(None, Some(&first));
            assert!(k < first, "{k} не меньше {first}");
            first = k;
        }
        assert!(first.len() <= 4, "{first}");
    }

    #[test]
    fn there_is_always_room_between_two() {
        // Всё время вставляем в одно и то же место — с обеих сторон.
        let (mut a, b) = (between(None, None), between(Some("a0"), None));
        for _ in 0..300 {
            let k = between(Some(&a), Some(&b));
            assert!(a < k && k < b, "{a} < {k} < {b}");
            assert!(split(&k).is_some(), "{k} — не ключ");
            a = k;
        }
        let (a, mut b) = (between(None, None), between(Some("a0"), None));
        for _ in 0..300 {
            let k = between(Some(&a), Some(&b));
            assert!(a < k && k < b, "{a} < {k} < {b}");
            b = k;
        }
    }

    #[test]
    fn any_shuffle_keeps_the_order() {
        // Без случайных чисел: место каждой следующей строки считается из номера.
        let mut keys: Vec<String> = Vec::new();
        for n in 0..2000usize {
            let at = (n * 7919 + n / 3) % (keys.len() + 1);
            let k = between(at.checked_sub(1).map(|i| keys[i].as_str()), keys.get(at).map(String::as_str));
            keys.insert(at, k);
        }
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert!(keys.iter().map(String::len).max() < Some(12), "{:?}", keys.iter().max_by_key(|k| k.len()));
    }

    #[test]
    fn broken_neighbours_do_not_break_the_page() {
        for (a, b) in [(Some("a1"), Some("a1")), (Some("a5"), Some("a2")), (Some("?"), None), (None, Some("")), (Some("a1"), Some("я"))] {
            assert!(split(&between(a, b)).is_some(), "{a:?} {b:?}");
        }
        assert!(between(Some("a1"), Some("a1")).as_str() > "a1");
    }
}
