//! Backend do app desktop: comandos finos sobre `arca_core::api` e o servidor de sincronização.
//! O banco é o mesmo da CLI, então hooks, MCP e app enxergam as mesmas tarefas.

mod commands;
mod state;

use std::path::PathBuf;

use arca_core::persistence::Database;
use arca_core::{api, net, usage};
use tauri::Manager;

use commands::{dates, decisions, projects, settings, sync, tasks, usage as usage_commands};
use state::{AppState, META_SYNC_ENABLED};

const USAGE_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15 * 60);

pub(crate) fn apply_window_theme(window: &tauri::WebviewWindow, mode: &str) {
  let theme = match mode {
    "light" => Some(tauri::Theme::Light),
    "dark" => Some(tauri::Theme::Dark),
    _ => None,
  };
  let _ = window.set_theme(theme);
}

/// Enquanto o app está aberto, lê a cota do Codex e do Antigravity de tempos em tempos, com
/// conexão própria. Sem o agente instalado, as tentativas só falham em silêncio; um agente
/// oculto por inteiro nos gráficos não é lido.
fn spawn_usage_poller(db_path: PathBuf) {
  std::thread::spawn(move || loop {
    if let Ok(db) = Database::init(&db_path) {
      let hidden = usage::hidden(&db).unwrap_or_default();
      if !hidden.iter().any(|k| k == usage::CODEX) {
        let _ = usage::collect_codex(&db);
      }
      if !hidden.iter().any(|k| k == usage::ANTIGRAVITY) {
        let _ = usage::collect_antigravity(&db);
      }
    }
    std::thread::sleep(USAGE_POLL_INTERVAL);
  });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let db_path = arca_core::db_path_solver::get_db_path().expect("diretório de dados indisponível");
  let db = Database::init(&db_path).expect("não foi possível abrir o banco do Arca");
  let sync_enabled = db.get_meta(META_SYNC_ENABLED).ok().flatten().as_deref() != Some("0");

  spawn_usage_poller(db_path.clone());

  let state = AppState::new(db_path, db);
  if sync_enabled {
    let _ = state.start_server(net::DEFAULT_PORT);
  }

  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .plugin(tauri_plugin_process::init())
    .manage(state)
    .setup(|app| {
      if let Some(window) = app.get_webview_window("main")
        && let Ok(mode) = app.state::<AppState>().with_db(api::theme_mode)
      {
        apply_window_theme(&window, &mode);
      }
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      tasks::board,
      tasks::add_task,
      tasks::edit_task,
      tasks::move_task,
      tasks::delete_task,
      tasks::approve_suggestion,
      tasks::reject_suggestion,
      tasks::history,
      tasks::cart_overflow,
      tasks::keep_task,
      tasks::start_review,
      tasks::keep_on_shelf,
      tasks::blocker_options,
      tasks::status_snapshots,
      decisions::decisions,
      decisions::decision,
      decisions::resolve_decision,
      decisions::reopen_decision,
      decisions::delete_decision,
      settings::changelog,
      settings::mark_changelog_seen,
      settings::theme_mode,
      settings::set_theme_mode,
      settings::set_task_sort,
      settings::set_cart_limit,
      settings::set_cart_lifetime,
      settings::set_cart_auto_return,
      settings::set_review_weeks,
      usage_commands::agent_time,
      usage_commands::usage_samples,
      usage_commands::refresh_codex_usage,
      usage_commands::refresh_antigravity_usage,
      usage_commands::usage_hidden,
      usage_commands::set_usage_hidden,
      projects::add_project,
      projects::edit_project,
      projects::delete_project,
      projects::link_folder,
      projects::unlink_folder,
      projects::private_default,
      projects::set_private_default,
      sync::sync_status,
      sync::set_sync_enabled,
      sync::pairing,
      sync::rotate_token,
      dates::dates_overview,
      dates::add_birthday,
      dates::edit_birthday,
      dates::delete_birthday,
      dates::add_tracked_date,
      dates::edit_tracked_date,
      dates::delete_tracked_date,
    ])
    .run(tauri::generate_context!())
    .expect("erro ao iniciar o app");
}
