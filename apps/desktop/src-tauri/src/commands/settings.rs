//! Aparência, limites do carrinho, revisão e novidades.

use arca_core::api;
use arca_core::changelog::{self, ChangelogView};
use tauri::State;

use crate::apply_window_theme;
use crate::state::{AppState, CmdResult};

#[tauri::command]
pub(crate) fn changelog(state: State<AppState>) -> CmdResult<ChangelogView> {
  state.with_db(changelog::view)
}

#[tauri::command]
pub(crate) fn mark_changelog_seen(state: State<AppState>, version: Option<String>) -> CmdResult<String> {
  state.with_db(|db| changelog::mark_seen(db, version.as_deref()))
}

#[tauri::command]
pub(crate) fn theme_mode(state: State<AppState>) -> CmdResult<String> {
  state.with_db(api::theme_mode)
}

#[tauri::command]
pub(crate) fn set_theme_mode(state: State<AppState>, window: tauri::WebviewWindow, mode: String) -> CmdResult<String> {
  let saved = state.with_db(|db| api::set_theme_mode(db, &mode))?;
  apply_window_theme(&window, &saved);
  Ok(saved)
}

#[tauri::command]
pub(crate) fn set_task_sort(state: State<AppState>, sort: String) -> CmdResult<String> {
  state.with_db(|db| api::set_task_sort(db, &sort))
}

#[tauri::command]
pub(crate) fn set_cart_limit(state: State<AppState>, limit: Option<i64>) -> CmdResult<()> {
  state.with_db(|db| api::set_cart_limit(db, limit))
}

#[tauri::command]
pub(crate) fn set_cart_lifetime(state: State<AppState>, days: Option<i64>) -> CmdResult<()> {
  state.with_db(|db| api::set_cart_lifetime(db, days))
}

#[tauri::command]
pub(crate) fn set_cart_auto_return(state: State<AppState>, enabled: bool) -> CmdResult<Option<String>> {
  state.with_db(|db| api::set_cart_auto_return(db, enabled))
}

#[tauri::command]
pub(crate) fn set_review_weeks(state: State<AppState>, weeks: i64) -> CmdResult<()> {
  state.with_db(|db| api::set_review_weeks(db, weeks))
}
