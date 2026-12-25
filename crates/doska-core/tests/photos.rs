//! Фото к строкам: у строки, у дня повтора, обмен, удаление и чистка.

mod common;

use common::*;
use doska_core::book::Book;
use doska_core::clock::Clock;
use doska_core::edit::{Desk, Spot};
use doska_core::habits::{Amount, NewHabit};
use doska_core::photos::{self, NewPhoto, MAX_PHOTOS};
use doska_core::records::State;
use doska_core::repeat::Rule;
use doska_core::Store;

/// Снимок для проверок: первые байты — как у JPEG, дальше — чем отличается.
fn jpeg(n: u8, len: usize) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
    v.resize(len.max(5), n);
    v
}

fn shot(n: u8) -> NewPhoto {
    NewPhoto { id: format!("{n:08x}"), full: jpeg(n, 3000), small: jpeg(n, 300), w: 1600, h: 1200 }
}

fn put(st: &mut Store, c: &Clock, line: &str, n: u8) {
    Desk::new(st, c).photo_add(line, &shot(n)).unwrap();
}

fn ids(st: &Store, c: &Clock, line: &str) -> Vec<String> {
    Book::new(st, c).line(line).unwrap().unwrap().photos.into_iter().map(|p| p.id).collect()
}

fn blobs(st: &Store) -> usize {
    st.present_blobs().unwrap().len()
}

#[test]
fn photos_stick_to_a_line_in_their_order() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    add(&mut st, &c, line(1, "2026-12-24", "Щит в подвале"));
    for n in [9, 3, 5] {
        put(&mut st, &c, &id(1), n);
    }
    let p = page(&st, &c, "2026-12-24");
    let l = find(&p, 1);
    assert_eq!(l.photos.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["00000009", "00000003", "00000005"]);
    assert_eq!((l.photos[0].w, l.photos[0].h, l.photos[0].size), (1600, 1200, 3000));
    assert_eq!(st.blob(&l.photos[1].small).unwrap().unwrap(), ("image/jpeg".into(), jpeg(3, 300)));
    // Удалили и вернули — на том же месте.
    let gone = Desk::new(&mut st, &c).photo_remove(&id(1), "00000003").unwrap();
    assert_eq!(ids(&st, &c, &id(1)), ["00000009", "00000005"]);
    Desk::new(&mut st, &c).undo(&gone).unwrap();
    assert_eq!(ids(&st, &c, &id(1)), ["00000009", "00000003", "00000005"]);
    // Не снимок, слишком большой, нет такой строки, чужой номер, больше десяти.
    let mut desk = Desk::new(&mut st, &c);
    for bad in [NewPhoto { full: b"GIF89a".to_vec(), ..shot(1) }, NewPhoto { full: jpeg(1, 4 << 20), ..shot(1) }, NewPhoto { id: "../1".into(), ..shot(1) }] {
        assert!(desk.photo_add(&id(1), &bad).is_err());
    }
    assert!(desk.photo_add(&id(7), &shot(1)).is_err());
    for n in 20..27 {
        desk.photo_add(&id(1), &shot(n)).unwrap();
    }
    assert_eq!(MAX_PHOTOS, 10);
    assert!(desk.photo_add(&id(1), &shot(40)).unwrap_err().contains("не больше 10"));
}

/// Дело с фото перенесли, сделали повтором, повтор передвинули — фото остаётся с ним.
#[test]
fn photos_follow_the_line() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut st = dir.store("a");
    add(&mut st, &c, line(1, "2026-12-24", "Забрать посылку"));
    put(&mut st, &c, &id(1), 1);
    Desk::new(&mut st, &c).send(&[id(1)], Some(d("2026-12-25")), &Spot::Keep).unwrap();
    assert_eq!(ids(&st, &c, &id(1)), ["00000001"]);
    // Повтор: фото — у этого дня, у остальных его нет.
    let every = Desk::new(&mut st, &c).repeat(&id(1), Some(Rule::Week { days: vec![5] })).unwrap().line.unwrap();
    assert_eq!(every, format!("{}@2026-12-25", id(1)));
    assert_eq!(ids(&st, &c, &every), ["00000001"]);
    assert!(ids(&st, &c, &format!("{}@2027-01-01", id(1))).is_empty());
    // Был каждую пятницу, стал каждую субботу — строка переехала вместе с фото.
    let moved = Desk::new(&mut st, &c).send_next(&every, d("2026-12-26")).unwrap().line.unwrap();
    assert_eq!((moved.as_str(), ids(&st, &c, &moved)), (format!("{}@2026-12-26", id(1)).as_str(), vec!["00000001".to_string()]));
    // Больше не повторять — и тогда на месте.
    Desk::new(&mut st, &c).repeat(&moved, None).unwrap();
    assert_eq!(ids(&st, &c, &moved), ["00000001"]);
    // У следа на старой странице фото нет.
    let old = page(&st, &c, "2026-12-24");
    assert!(old.lines().all(|l| l.photos.is_empty()));
}

/// Запись пришла, а снимок ещё нет; одна картинка у двух дел — одно вложение.
#[test]
fn photos_travel_between_devices() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let (mut a, mut b) = (dir.store("a"), dir.store("b"));
    add(&mut a, &c, line(1, "2026-12-24", "Первое"));
    add(&mut a, &c, line(2, "2026-12-24", "Второе"));
    put(&mut a, &c, &id(1), 1);
    put(&mut a, &c, &id(2), 1);
    assert_eq!(blobs(&a), 2, "снимок и маленький");
    sync(&mut a, &mut b);
    assert_eq!((ids(&b, &c, &id(1)), b.missing_blobs().unwrap().len()), (vec!["00000001".to_string()], 2));
    for want in b.missing_blobs().unwrap() {
        let (mime, data) = a.blob(&want).unwrap().unwrap();
        b.put_blob_checked(&want, &mime, &data).unwrap();
    }
    assert!(b.missing_blobs().unwrap().is_empty());
    // У одного дела картинку удалили — у второго она осталась и после чистки.
    Desk::new(&mut a, &c).photo_remove(&id(1), "00000001").unwrap();
    photos::sweep(&mut a, &c).unwrap();
    assert_eq!((blobs(&a), ids(&a, &c, &id(2)).len()), (2, 1));
}

/// На втором устройстве «Доска» 0.5: обмен идёт, снимков она не просит, а после обновления всё на месте.
#[test]
fn an_older_version_keeps_what_it_does_not_know() {
    let (dir, c) = (Tmp::new(), Clock::at(NOON, 0));
    let mut a = dir.store("a");
    // Базу второго устройства завела ещё прежняя версия.
    drop(dir.store("b"));
    let mut old = dir.old_store("b");
    add(&mut a, &c, line(1, "2026-12-24", "Сверить щит"));
    put(&mut a, &c, &id(1), 1);
    Desk::new(&mut a, &c).habit_save(&id(7), NewHabit { text: "Вода".into(), ink: Default::default(), often: Default::default(), remind: None, goal: None }).unwrap();
    Desk::new(&mut a, &c).habit_mark(&id(7), d("2026-12-24"), Amount::Exact { n: 1 }).unwrap();
    sync(&mut a, &mut old);
    assert_eq!((words(&page(&old, &c, "2026-12-24")), old.missing_blobs().unwrap().len()), (vec!["Сверить щит"], 0));
    // Правка со старой версии доходит и снимок не отцепляет.
    Desk::new(&mut old, &c).mark(&id(1), Some(State::Done)).unwrap();
    sync(&mut a, &mut old);
    assert_eq!((find(&page(&a, &c, "2026-12-24"), 1).state, ids(&a, &c, &id(1)).len()), (Some(State::Done), 1));
    // Обновили — и привычка, и снимок на месте.
    drop(old);
    let b = dir.store("b");
    let today = d("2026-12-24");
    let habits = Book::new(&b, &c).habits(today, today).unwrap();
    assert_eq!((habits[0].text.as_str(), habits[0].is_done(today)), ("Вода", true));
    assert_eq!((ids(&b, &c, &id(1)), b.missing_blobs().unwrap().len()), (vec!["00000001".to_string()], 2));
}

/// Снимки удалённой строки живут столько же, сколько её можно вернуть.
#[test]
fn photos_of_a_removed_line_are_kept_for_a_month() {
    let dir = Tmp::new();
    let mut st = dir.store("a");
    let at = |day: &str| Clock::at(&format!("{day}T12:00[Europe/Moscow]"), 0);
    let c = at("2026-12-01");
    for (n, t) in [(1, "Удалят"), (2, "Останется"), (3, "Удалят день повтора"), (4, "Удалят с этого дня")] {
        add(&mut st, &c, line(n, "2026-12-01", t));
        put(&mut st, &c, &id(n), n as u8);
    }
    let day = Desk::new(&mut st, &c).repeat(&id(3), Some(Rule::Days { n: 1 })).unwrap().line.unwrap();
    let next = Desk::new(&mut st, &c).repeat(&id(4), Some(Rule::Days { n: 1 })).unwrap().line.unwrap();
    Desk::new(&mut st, &c).remove(&id(1), false).unwrap();
    Desk::new(&mut st, &c).remove(&day, false).unwrap();
    Desk::new(&mut st, &c).remove(&next, true).unwrap();
    let photos = |st: &Store| st.list::<serde_json::Value>("photo").unwrap().len();
    photos::sweep(&mut st, &at("2026-12-31")).unwrap();
    assert_eq!((photos(&st), blobs(&st)), (4, 8), "ещё можно вернуть");
    Desk::new(&mut st, &at("2026-12-30")).restore(&id(1)).unwrap();
    assert_eq!(ids(&st, &c, &id(1)), ["00000001"]);
    photos::sweep(&mut st, &at("2027-01-02")).unwrap();
    assert_eq!(photos(&st), 2, "остались у возвращённой и у той, что не трогали");
}
