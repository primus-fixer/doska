//! Фильтр: какие строки показать — личное или рабочее, дела, события, заметки, главное, метки, — и что убрать: сделанное,
//! повторы. В одном ряду подходит любое из выбранного, ряды действуют вместе.
//!
//! Страницы на экране отбирает сам экран (`app/src/filter.ts`) — по тем же правилам: они у него уже есть. Здесь — для итогов
//! ([`crate::stats`]) и поиска ([`crate::find`]).

use crate::book::Line;
use crate::records::{Ink, Kind};
use crate::tags;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Task,
    Event,
    Note,
    /// Главное дело дня.
    Main,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hide {
    /// Сделанное, вычеркнутое и ушедшее на другой день.
    Done,
    Repeat,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub ink: Option<Ink>,
    pub what: Vec<What>,
    pub tags: Vec<String>,
    pub hide: Vec<Hide>,
}

impl Filter {
    pub fn is_on(&self) -> bool {
        self.ink.is_some() || !(self.what.is_empty() && self.tags.is_empty() && self.hide.is_empty())
    }

    pub fn fits(&self, l: &Line) -> bool {
        self.ink(l.ink)
            && self.kind(l.kind, l.top > 0)
            && self.tagged(l.tags.iter().map(|t| tags::key(t)))
            && !(self.hides(Hide::Done) && (l.state.is_some() || l.moved.is_some()))
            && !(self.hides(Hide::Repeat) && l.repeat.is_some())
    }

    pub(crate) fn hides(&self, what: Hide) -> bool {
        self.hide.contains(&what)
    }

    pub(crate) fn ink(&self, ink: Ink) -> bool {
        self.ink.is_none_or(|i| i == ink)
    }

    /// Подходит ли вид строки; главное дело подходит и как дело, и как главное.
    pub(crate) fn kind(&self, kind: Kind, main: bool) -> bool {
        self.what.is_empty()
            || self.what.iter().any(|w| match w {
                What::Task => kind == Kind::Task,
                What::Event => kind == Kind::Event,
                What::Note => kind == Kind::Note,
                What::Main => main,
            })
    }

    /// Спрашивают ли о главном: у строки этого не видно, пока не посмотришь на её страницу.
    pub(crate) fn asks_main(&self) -> bool {
        self.what.contains(&What::Main)
    }

    /// Есть ли среди меток строки (они — ключами, [`tags::key`]) хоть одна из выбранных.
    pub(crate) fn tagged(&self, mut keys: impl Iterator<Item = String>) -> bool {
        self.tags.is_empty() || keys.any(|k| self.tags.iter().any(|t| tags::key(t) == k))
    }
}
