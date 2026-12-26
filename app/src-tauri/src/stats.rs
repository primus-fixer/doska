//! Итоги: счёт за неделю, месяц, год или свои дни и слова о них. Считает ядро (`doska_core::stats`); год — это сотни страниц,
//! поэтому команда выполняется не в главном потоке.

use crate::day::{act, read, Done};
use crate::{AppState, Res};
use doska_core::stats::{Ask, Stats, Words};
use tauri::State;

#[tauri::command(async)]
pub fn stats(state: State<'_, AppState>, ask: Ask) -> Res<Stats> {
    read(&state, |b| b.stats(&ask))
}

/// Своими словами; пусто — убрать. `session` — всё написанное подряд возвращается одним «Вернуть».
#[tauri::command(async)]
pub fn words_save(state: State<'_, AppState>, words: Words, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.say(&words))
}
