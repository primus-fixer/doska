//! Метки: «#объект». Буквы, цифры, «-» и «_»; большие и маленькие буквы, «ё» и «е» — одно и то же, а пишется метка так,
//! как её написали чаще.

use serde::Serialize;

/// Метка и сколько строк с ней.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tag {
    pub name: String,
    pub n: usize,
}

const MAX_TAG: usize = 40;
/// Больше у одной строки — уже не метки, а текст.
const MAX_TAGS: usize = 10;

/// Какая это метка, как бы её ни написали.
pub fn key(name: &str) -> String {
    name.trim_start_matches('#').to_lowercase().replace('ё', "е")
}

/// Метка без лишнего: пробел внутри — «_», остальные знаки уходят. `None` — ничего не осталось.
pub fn clean(name: &str) -> Option<String> {
    let words: Vec<String> = name
        .trim_start_matches(|c: char| c == '#' || c.is_whitespace())
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect();
    let name: String = words.join("_").chars().take(MAX_TAG).collect();
    let name = name.trim_matches(['-', '_']);
    name.contains(char::is_alphanumeric).then(|| name.to_string())
}

/// Метки строки: без повторов, в том написании, в каком они уже есть.
pub fn tidy<'a>(names: impl IntoIterator<Item = &'a String>, known: &[Tag]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names.into_iter().filter_map(|n| clean(n)) {
        let k = key(&name);
        if out.len() < MAX_TAGS && !out.iter().any(|x| key(x) == k) {
            out.push(known.iter().find(|t| key(&t.name) == k).map_or(name, |t| t.name.clone()));
        }
    }
    out
}

/// Сколько раз встретилась каждая метка: частые — первыми.
pub fn count(names: impl IntoIterator<Item = String>) -> Vec<Tag> {
    let mut found: std::collections::HashMap<String, (usize, std::collections::HashMap<String, usize>)> = Default::default();
    for name in names {
        let (n, forms) = found.entry(key(&name)).or_default();
        *n += 1;
        *forms.entry(name).or_default() += 1;
    }
    let mut out: Vec<Tag> = found
        .into_values()
        .filter_map(|(n, forms)| Some(Tag { name: forms.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?.0, n }))
        .collect();
    out.sort_by(|a, b| b.n.cmp(&a.n).then_with(|| key(&a.name).cmp(&key(&b.name))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_letters_and_digits() {
        let c = |s: &str| clean(s).unwrap_or_default();
        assert_eq!([c("объект"), c("#Объект"), c(" # объект  12 "), c("п/ст 110 кВ"), c("ЛЗШ-2")], ["объект", "Объект", "объект_12", "пст_110_кВ", "ЛЗШ-2"]);
        assert_eq!([c(""), c("#"), c("--"), c(" !? ")], ["", "", "", ""]);
        assert_eq!(c(&"я".repeat(60)).chars().count(), MAX_TAG);
    }

    #[test]
    fn one_tag_is_written_one_way() {
        let known = count(["Ёлка", "ёлка", "Ёлка", "дом"].map(String::from));
        assert_eq!(known, [Tag { name: "Ёлка".into(), n: 3 }, Tag { name: "дом".into(), n: 1 }]);
        let list = |names: &[&str]| tidy(&names.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &known);
        assert_eq!(list(&["елка", "#ДОМ", "дом", "новая"]), ["Ёлка", "дом", "новая"]);
        assert_eq!(list(&["", "#"]), [""; 0]);
    }
}
