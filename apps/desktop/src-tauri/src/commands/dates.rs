//! Aniversários e datas acompanhadas.

use arca_core::api::{
  self, BirthdayChanges, BirthdayInput, DatesOverview, TrackedDateChanges, TrackedDateInput,
};
use tauri::State;

use crate::state::{AppState, CmdResult};

#[tauri::command]
pub(crate) fn dates_overview(state: State<AppState>, max_days: Option<i64>) -> CmdResult<DatesOverview> {
  state.with_db(|db| api::dates_overview(db, max_days))
}

#[tauri::command]
pub(crate) fn add_birthday(state: State<AppState>, input: BirthdayInput) -> CmdResult<i64> {
  state.with_db(|db| api::add_birthday(db, &input))
}

#[tauri::command]
pub(crate) fn edit_birthday(state: State<AppState>, id: i64, changes: BirthdayChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_birthday(db, id, &changes))
}

#[tauri::command]
pub(crate) fn delete_birthday(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_birthday(db, id))
}

#[tauri::command]
pub(crate) fn add_tracked_date(state: State<AppState>, input: TrackedDateInput) -> CmdResult<i64> {
  state.with_db(|db| api::add_tracked_date(db, &input))
}

#[tauri::command]
pub(crate) fn edit_tracked_date(state: State<AppState>, id: i64, changes: TrackedDateChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_tracked_date(db, id, &changes))
}

#[tauri::command]
pub(crate) fn delete_tracked_date(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_tracked_date(db, id))
}
