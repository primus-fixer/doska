//! Наборы: что в них, куда встанут дела и правка. Всё — в ядре (`doska_core::sets`).

use crate::day::{act, act_with, read, Done};
use crate::{AppState, Res};
use doska_core::edit::Wrote;
use doska_core::sets::{NewSet, Packs, Planned};
use doska_core::Date;
use serde::Serialize;
use tauri::State;

#[tauri::command]
pub fn sets(state: State<'_, AppState>) -> Res<Packs> {
    read(&state, |b| b.sets())
}

/// Куда встанут дела набора, если первый день — `first`, а последний — `last`.
#[tauri::command]
pub fn set_plan(state: State<'_, AppState>, id: String, first: Date, last: Date) -> Res<Vec<Planned>> {
    read(&state, |b| b.plan(&id, first, last))
}

#[derive(Serialize)]
pub struct Placed {
    #[serde(flatten)]
    done: Done,
    /// Сколько строк встало.
    n: usize,
}

/// Ставит набор одним действием. `name` — как назвать событие, `skip` — какие строки плана не ставить.
#[tauri::command]
pub fn set_place(state: State<'_, AppState>, id: String, first: Date, last: Date, name: Option<String>, skip: Vec<usize>) -> Res<Placed> {
    let mut n = 0;
    let done = act_with(&state, None, |d| {
        let (change, count) = d.place_set(&id, first, last, name.as_deref(), &skip)?;
        n = count;
        Ok((change, Wrote::default()))
    })?;
    Ok(Placed { done, n })
}

#[tauri::command]
pub fn set_save(state: State<'_, AppState>, id: String, set: NewSet) -> Res<Done> {
    act(&state, None, |d| d.save_set(&id, set))
}

#[tauri::command]
pub fn set_remove(state: State<'_, AppState>, id: String) -> Res<Done> {
    act(&state, None, |d| d.remove_set(&id))
}

/// Вернуть готовую «Командировку».
#[tauri::command]
pub fn set_restore(state: State<'_, AppState>) -> Res<Done> {
    act(&state, None, |d| d.restore_trip())
}
