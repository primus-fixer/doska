//! Привычки: команды экранов. Счёт, серии и правила — в ядре (`doska_core::habits`).

use crate::day::{act, read, Done};
use crate::{AppState, Res};
use doska_core::habits::{Amount, NewHabit, View};
use doska_core::Date;
use tauri::State;

/// Привычки, какими они были с `from` по `to`.
#[tauri::command(async)]
pub fn habits(state: State<'_, AppState>, from: Date, to: Date) -> Res<Vec<View>> {
    read(&state, |b| b.habits(from, to))
}

/// Новая или поправленная.
#[tauri::command(async)]
pub fn habit_save(state: State<'_, AppState>, id: String, habit: NewHabit, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.habit_save(&id, habit))
}

/// Отметить день: прибавить столько-то или поставить ровно столько.
#[tauri::command(async)]
pub fn habit_mark(state: State<'_, AppState>, id: String, day: Date, amount: Amount, session: Option<String>) -> Res<Done> {
    act(&state, session.as_deref(), |d| d.habit_mark(&id, day, amount))
}

/// На место выше (-1) или ниже (1).
#[tauri::command(async)]
pub fn habit_move(state: State<'_, AppState>, id: String, by: i32) -> Res<Done> {
    act(&state, None, |d| d.habit_move(&id, by))
}

/// Последний день; `null` — идёт дальше.
#[tauri::command(async)]
pub fn habit_end(state: State<'_, AppState>, id: String, until: Option<Date>) -> Res<Done> {
    act(&state, None, |d| d.habit_end(&id, until))
}

/// Удалить вместе с отметками: 30 дней её можно вернуть.
#[tauri::command(async)]
pub fn habit_remove(state: State<'_, AppState>, id: String) -> Res<Done> {
    act(&state, None, |d| d.habit_remove(&id))
}
