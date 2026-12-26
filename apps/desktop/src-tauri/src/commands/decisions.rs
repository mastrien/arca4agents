//! Decisões pedidas pelos agentes.

use arca_core::api::{self, DecisionResolutionInput, DecisionSummaryView, DecisionView};
use tauri::State;

use crate::state::{AppState, CmdResult};

#[tauri::command]
pub(crate) fn decisions(state: State<AppState>, project: Option<String>, include_all: bool) -> CmdResult<Vec<DecisionSummaryView>> {
  state.with_db(|db| api::decisions(db, project.as_deref(), include_all))
}

#[tauri::command]
pub(crate) fn decision(state: State<AppState>, id: i64) -> CmdResult<DecisionView> {
  state.with_db(|db| api::decision(db, id))
}

#[tauri::command]
pub(crate) fn resolve_decision(state: State<AppState>, id: i64, input: DecisionResolutionInput) -> CmdResult<DecisionView> {
  state.with_db(|db| api::resolve_decision(db, id, &input))
}

#[tauri::command]
pub(crate) fn reopen_decision(state: State<AppState>, id: i64) -> CmdResult<DecisionView> {
  state.with_db(|db| api::reopen_decision(db, id))
}

#[tauri::command]
pub(crate) fn delete_decision(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_decision(db, id))
}
