//! Поиск по всем страницам и метки. Слова всех строк держит в памяти указатель ядра (`doska_core::find`): первый поиск его
//! готовит, на пяти годах записей это заметно, поэтому команда выполняется не в главном потоке, а экран зовёт её заранее.

use crate::day::{lock, read};
use crate::{AppState, Res};
use doska_core::filter::Filter;
use doska_core::find::Found;
use doska_core::tags::Tag;
use tauri::State;

/// `filter` — что из найденного показать; с ним запрос может быть и пустым.
#[tauri::command(async)]
pub fn find(state: State<'_, AppState>, q: String, filter: Filter) -> Res<Found> {
    read(&state, |b| lock(&state.index).find(&b, &q, &filter))
}

/// Метки, которые уже есть: частые — первыми.
#[tauri::command]
pub fn tags(state: State<'_, AppState>) -> Res<Vec<Tag>> {
    read(&state, |b| b.tags())
}
