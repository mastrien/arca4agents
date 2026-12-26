//! Quadro, tarefas, sugestões, revisão e histórico.

use arca_core::api::{
  self, BlockerOption, Board, BoardFilter, CartOverflow, HistoryView, ReviewItem, StatusSnapshotView, TaskChanges, TaskInput,
};
use tauri::State;

use crate::state::{AppState, CmdResult};

#[tauri::command]
pub(crate) fn board(state: State<AppState>, filter: BoardFilter) -> CmdResult<Board> {
  state.with_db(|db| api::board(db, &filter))
}

#[tauri::command]
pub(crate) fn add_task(state: State<AppState>, input: TaskInput) -> CmdResult<i64> {
  state.with_db(|db| api::add_task(db, &input))
}

#[tauri::command]
pub(crate) fn edit_task(state: State<AppState>, id: i64, changes: TaskChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_task(db, id, &changes))
}

#[tauri::command]
pub(crate) fn move_task(state: State<AppState>, id: i64, status: String) -> CmdResult<()> {
  state.with_db(|db| api::move_task(db, id, &status))
}

#[tauri::command]
pub(crate) fn delete_task(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_task(db, id))
}

#[tauri::command]
pub(crate) fn keep_task(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::keep_task(db, id))
}

#[tauri::command]
pub(crate) fn blocker_options(state: State<AppState>, id: i64) -> CmdResult<Vec<BlockerOption>> {
  state.with_db(|db| api::blocker_options(db, id))
}

#[tauri::command]
pub(crate) fn start_review(state: State<AppState>) -> CmdResult<Vec<ReviewItem>> {
  state.with_db(api::start_review)
}

#[tauri::command]
pub(crate) fn keep_on_shelf(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::keep_on_shelf(db, id))
}

#[tauri::command]
pub(crate) fn cart_overflow(state: State<AppState>, id: i64) -> CmdResult<Option<CartOverflow>> {
  state.with_db(|db| api::cart_overflow(db, id))
}

#[tauri::command]
pub(crate) fn approve_suggestion(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::approve_suggestion(db, id))
}

#[tauri::command]
pub(crate) fn reject_suggestion(state: State<AppState>, id: i64, reason: Option<String>) -> CmdResult<()> {
  state.with_db(|db| api::reject_suggestion(db, id, reason.as_deref()))
}

#[tauri::command]
pub(crate) fn history(state: State<AppState>) -> CmdResult<Vec<HistoryView>> {
  state.with_db(api::history)
}

#[tauri::command]
pub(crate) fn status_snapshots(state: State<AppState>) -> CmdResult<Vec<StatusSnapshotView>> {
  state.with_db(api::status_snapshots)
}
