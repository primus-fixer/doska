//! Настоящая база во временной папке и короткие слова для проверок.
#![allow(dead_code)]

use doska_core::book::{Book, Line, Page};
use doska_core::clock::{Clock, Hm};
use doska_core::edit::{Change, Desk, NewLine, Spot};
use doska_core::Store;
use jiff::civil::Date;
use std::path::PathBuf;

pub const NOON: &str = "2026-12-24T12:40[Europe/Moscow]";

pub struct Tmp(PathBuf);

impl Tmp {
    pub fn new() -> Tmp {
        let d = std::env::temp_dir().join(format!("doska-day-{}", doska_core::new_id().unwrap()));
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    pub fn store(&self, device: &str) -> Store {
        doska_core::open(&self.0.join(format!("{device}.db")), &[9u8; 32], device).unwrap()
    }

    /// Та же база у «Доски» до 0.6: ни о привычках, ни о снимках она не знает.
    pub fn old_store(&self, device: &str) -> Store {
        Store::open(&self.0.join(format!("{device}.db")), &[9u8; 32], device, &kit_core::store::NO_BLOBS).unwrap_or_else(|_| panic!("база не открылась"))
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn d(s: &str) -> Date {
    s.parse().unwrap()
}

pub fn hm(s: &str) -> Hm {
    Hm::parse(s).unwrap()
}

/// Номер строки для проверок: 1 → «0000000000000001».
pub fn id(n: u32) -> String {
    format!("{n:016x}")
}

pub fn line(n: u32, day: &str, text: &str) -> NewLine {
    NewLine { id: id(n), day: Some(d(day)), text: text.into(), ..NewLine::default() }
}

pub fn at(n: u32, day: &str, time: &str, text: &str) -> NewLine {
    NewLine { time: Some(hm(time)), ..line(n, day, text) }
}

pub fn add(st: &mut Store, c: &Clock, new: NewLine) -> Change {
    Desk::new(st, c).add(new).unwrap()
}

pub fn page(st: &Store, c: &Clock, day: &str) -> Page {
    Book::new(st, c).page(Some(d(day))).unwrap()
}

pub fn words(p: &Page) -> Vec<&str> {
    p.lines().map(|l| l.text.as_str()).collect()
}

pub fn find(p: &Page, n: u32) -> &Line {
    p.lines().find(|l| l.id == id(n)).unwrap_or_else(|| panic!("строки {n} на странице нет"))
}

pub fn send(st: &mut Store, c: &Clock, n: u32, day: Option<&str>) -> Change {
    Desk::new(st, c).send(&[id(n)], day.map(d), &Spot::Keep).unwrap()
}

/// Обмен в обе стороны.
pub fn sync(a: &mut Store, b: &mut Store) {
    let to_b = a.events_missing(&b.versions().unwrap()).unwrap();
    let to_a = b.events_missing(&a.versions().unwrap()).unwrap();
    b.apply_remote(&to_b).unwrap();
    a.apply_remote(&to_a).unwrap();
}
