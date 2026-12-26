//! Projetos e pastas ligadas.

use arca_core::api::{self, ProjectChanges};
use tauri::State;

use crate::state::{AppState, CmdResult};

#[tauri::command]
pub(crate) fn add_project(state: State<AppState>, name: String, policy: String, private: Option<bool>) -> CmdResult<i64> {
  state.with_db(|db| api::add_project_with_privacy(db, &name, &policy, private))
}

#[tauri::command]
pub(crate) fn edit_project(state: State<AppState>, id: i64, changes: ProjectChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_project(db, id, &changes))
}

#[tauri::command]
pub(crate) fn delete_project(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_project(db, id))
}

#[tauri::command]
pub(crate) fn link_folder(state: State<AppState>, id: i64, folder: String) -> CmdResult<()> {
  state.with_db(|db| api::link_folder(db, id, &folder))
}

#[tauri::command]
pub(crate) fn unlink_folder(state: State<AppState>, folder: String) -> CmdResult<()> {
  state.with_db(|db| api::unlink_folder(db, &folder))
}

#[tauri::command]
pub(crate) fn private_default(state: State<AppState>) -> CmdResult<bool> {
  state.with_db(api::private_default)
}

#[tauri::command]
pub(crate) fn set_private_default(state: State<AppState>, enabled: bool) -> CmdResult<bool> {
  state.with_db(|db| api::set_private_default(db, enabled))
}
