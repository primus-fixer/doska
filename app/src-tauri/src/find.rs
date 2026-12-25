//! Поиск по всем страницам и метки. Слова всех строк держит в памяти указатель ядра (`doska_core::find`): первый поиск его
//! готовит, на пяти годах записей это заметно, поэтому команда выполняется не в главном потоке, а экран зовёт её заранее.

use crate::day::{lock, read};
use crate::{AppState, Res};
use doska_core::find::Found;
use doska_core::tags::Tag;
use tauri::State;

#[tauri::command(async)]
pub fn find(state: State<'_, AppState>, q: String) -> Res<Found> {
    read(&state, |b| lock(&state.index).find(&b, &q))
}

/// Метки, которые уже есть: частые — первыми.
#[tauri::command]
pub fn tags(state: State<'_, AppState>) -> Res<Vec<Tag>> {
    read(&state, |b| b.tags())
}
