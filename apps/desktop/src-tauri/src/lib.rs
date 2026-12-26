//! Backend do app desktop: comandos finos sobre `arca_core::api` e o servidor de sincronização,
//! que roda numa thread com conexão própria enquanto o app está aberto.
//! O banco é o mesmo da CLI, então hooks, MCP e app enxergam as mesmas tarefas.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use arca_core::api::{
  self, BirthdayChanges, BirthdayInput, Board, BoardFilter, CartOverflow, DatesOverview, DecisionResolutionInput,
  DecisionSummaryView, DecisionView, HistoryView, ProjectChanges, BlockerOption, ReviewItem, StatusSnapshotView, TaskChanges, TaskInput,
  TrackedDateChanges, TrackedDateInput,
};
use arca_core::changelog::{self, ChangelogView};

#[tauri::command]
fn dates_overview(state: tauri::State<'_, AppState>, max_days: Option<i64>) -> Result<DatesOverview, String> {
  state.with_db(|db| api::dates_overview(db, max_days))
}

#[tauri::command]
fn add_birthday(state: tauri::State<'_, AppState>, input: BirthdayInput) -> Result<i64, String> {
  state.with_db(|db| api::add_birthday(db, &input))
}

#[tauri::command]
fn edit_birthday(state: tauri::State<'_, AppState>, id: i64, changes: BirthdayChanges) -> Result<(), String> {
  state.with_db(|db| api::edit_birthday(db, id, &changes))
}

#[tauri::command]
fn delete_birthday(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
  state.with_db(|db| api::delete_birthday(db, id))
}

#[tauri::command]
fn add_tracked_date(state: tauri::State<'_, AppState>, input: TrackedDateInput) -> Result<i64, String> {
  state.with_db(|db| api::add_tracked_date(db, &input))
}

#[tauri::command]
fn edit_tracked_date(state: tauri::State<'_, AppState>, id: i64, changes: TrackedDateChanges) -> Result<(), String> {
  state.with_db(|db| api::edit_tracked_date(db, id, &changes))
}

#[tauri::command]
fn delete_tracked_date(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
  state.with_db(|db| api::delete_tracked_date(db, id))
}
use arca_core::net::{self, server};
use arca_core::persistence::Database;
use arca_core::usage::{self, UsageSample};
use serde::Serialize;
use tauri::{Manager, State};

const META_SYNC_ENABLED: &str = "desktop_sync_enabled";
const MAX_LOG: usize = 50;
const USAGE_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15 * 60);

struct SyncServer {
  stop: Arc<AtomicBool>,
  port: u16,
}

/// Último contato de cada aparelho que sincronizou desde que o app abriu.
struct Client {
  name: String,
  last_seen: chrono::NaiveDateTime,
}

type Clients = Arc<Mutex<HashMap<String, Client>>>;

struct AppState {
  db_path: PathBuf,
  db: Mutex<Database>,
  server: Mutex<Option<SyncServer>>,
  log: Arc<Mutex<Vec<String>>>,
  clients: Clients,
  last_error: Arc<Mutex<Option<String>>>,
}

type CmdResult<T> = Result<T, String>;

fn err(error: impl std::fmt::Display) -> String {
  format!("{error:#}")
}

impl AppState {
  fn with_db<T>(&self, f: impl FnOnce(&Database) -> anyhow::Result<T>) -> CmdResult<T> {
    let db = self.db.lock().map_err(|_| "banco indisponível".to_string())?;
    f(&db).map_err(|e| format!("{e:#}"))
  }

  fn push_log(log: &Mutex<Vec<String>>, line: String) {
    if let Ok(mut log) = log.lock() {
      log.push(line);
      let overflow = log.len().saturating_sub(MAX_LOG);
      log.drain(..overflow);
    }
  }

  fn start_server(&self, port: u16) -> CmdResult<()> {
    let mut slot = self.server.lock().map_err(err)?;
    if slot.is_some() {
      return Ok(());
    }
    let db_path = self.db_path.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let log = Arc::clone(&self.log);
    let clients = Arc::clone(&self.clients);
    let last_error = Arc::clone(&self.last_error);
    if let Ok(mut e) = last_error.lock() {
      *e = None;
    }

    // A porta pode estar ocupada (ex.: um `arca serve` aberto): tenta de novo a cada 5 s até
    // conseguir ou até a sincronização ser desligada.
    std::thread::spawn(move || loop {
      let now = || arca_core::dates::now().format("%H:%M:%S").to_string();
      if std::net::TcpListener::bind(("0.0.0.0", port)).is_ok()
        && let Ok(mut e) = last_error.lock() {
          *e = None;
        }
      let result = Database::init(&db_path).and_then(|db| server::serve(db, "0.0.0.0", port, Arc::clone(&thread_stop), |event| {
        let seen = |client: &str, name: Option<String>| {
          let name = name.unwrap_or_else(|| client.chars().take(8).collect());
          if let Ok(mut clients) = clients.lock() {
            clients.insert(client.to_string(), Client { name: name.clone(), last_seen: arca_core::dates::now() });
          }
          name
        };
        let line = match event {
          server::Event::Pushed { client, name, report } => format!("{} recebidas de {}: {} aplicadas", now(), seen(&client, name), report.applied),
          server::Event::Pulled { client, name, rows } => format!("{} {rows} enviadas para {}", now(), seen(&client, name)),
          server::Event::Rejected { reason } => format!("{} recusada: {reason}", now()),
        };
        AppState::push_log(&log, line);
      }));
      if let Err(error) = result
        && let Ok(mut e) = last_error.lock() {
          *e = Some(format!("{error:#}"));
        }
      for _ in 0..50 {
        if thread_stop.load(Ordering::Relaxed) {
          return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
      }
    });

    *slot = Some(SyncServer { stop, port });
    Ok(())
  }

  fn stop_server(&self) -> CmdResult<()> {
    if let Some(server) = self.server.lock().map_err(err)?.take() {
      server.stop.store(true, Ordering::Relaxed);
    }
    Ok(())
  }
}

// ---------- Board e tarefas ----------

#[tauri::command]
fn board(state: State<AppState>, filter: BoardFilter) -> CmdResult<Board> {
  state.with_db(|db| api::board(db, &filter))
}

#[tauri::command]
fn add_task(state: State<AppState>, input: TaskInput) -> CmdResult<i64> {
  state.with_db(|db| api::add_task(db, &input))
}

#[tauri::command]
fn edit_task(state: State<AppState>, id: i64, changes: TaskChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_task(db, id, &changes))
}

#[tauri::command]
fn move_task(state: State<AppState>, id: i64, status: String) -> CmdResult<()> {
  state.with_db(|db| api::move_task(db, id, &status))
}

#[tauri::command]
fn delete_task(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_task(db, id))
}

#[tauri::command]
fn approve_suggestion(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::approve_suggestion(db, id))
}

#[tauri::command]
fn reject_suggestion(state: State<AppState>, id: i64, reason: Option<String>) -> CmdResult<()> {
  state.with_db(|db| api::reject_suggestion(db, id, reason.as_deref()))
}

#[tauri::command]
fn decisions(state: State<AppState>, project: Option<String>, include_all: bool) -> CmdResult<Vec<DecisionSummaryView>> {
  state.with_db(|db| api::decisions(db, project.as_deref(), include_all))
}

#[tauri::command]
fn decision(state: State<AppState>, id: i64) -> CmdResult<DecisionView> {
  state.with_db(|db| api::decision(db, id))
}

#[tauri::command]
fn resolve_decision(state: State<AppState>, id: i64, input: DecisionResolutionInput) -> CmdResult<DecisionView> {
  state.with_db(|db| api::resolve_decision(db, id, &input))
}

#[tauri::command]
fn reopen_decision(state: State<AppState>, id: i64) -> CmdResult<DecisionView> {
  state.with_db(|db| api::reopen_decision(db, id))
}

#[tauri::command]
fn delete_decision(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_decision(db, id))
}

#[tauri::command]
fn history(state: State<AppState>) -> CmdResult<Vec<HistoryView>> {
  state.with_db(api::history)
}

#[tauri::command]
fn changelog(state: State<AppState>) -> CmdResult<ChangelogView> {
  state.with_db(changelog::view)
}

#[tauri::command]
fn mark_changelog_seen(state: State<AppState>, version: Option<String>) -> CmdResult<String> {
  state.with_db(|db| changelog::mark_seen(db, version.as_deref()))
}

fn apply_window_theme(window: &tauri::WebviewWindow, mode: &str) {
  let theme = match mode {
    "light" => Some(tauri::Theme::Light),
    "dark" => Some(tauri::Theme::Dark),
    _ => None,
  };
  let _ = window.set_theme(theme);
}

#[tauri::command]
fn theme_mode(state: State<AppState>) -> CmdResult<String> {
  state.with_db(api::theme_mode)
}

#[tauri::command]
fn set_theme_mode(state: State<AppState>, window: tauri::WebviewWindow, mode: String) -> CmdResult<String> {
  let saved = state.with_db(|db| api::set_theme_mode(db, &mode))?;
  apply_window_theme(&window, &saved);
  Ok(saved)
}

#[tauri::command]
fn set_task_sort(state: State<AppState>, sort: String) -> CmdResult<String> {
  state.with_db(|db| api::set_task_sort(db, &sort))
}

#[tauri::command]
fn set_cart_limit(state: State<AppState>, limit: Option<i64>) -> CmdResult<()> {
  state.with_db(|db| api::set_cart_limit(db, limit))
}

#[tauri::command]
fn set_cart_lifetime(state: State<AppState>, days: Option<i64>) -> CmdResult<()> {
  state.with_db(|db| api::set_cart_lifetime(db, days))
}

#[tauri::command]
fn set_cart_auto_return(state: State<AppState>, enabled: bool) -> CmdResult<Option<String>> {
  state.with_db(|db| api::set_cart_auto_return(db, enabled))
}

#[tauri::command]
fn set_review_weeks(state: State<AppState>, weeks: i64) -> CmdResult<()> {
  state.with_db(|db| api::set_review_weeks(db, weeks))
}

#[tauri::command]
fn blocker_options(state: State<AppState>, id: i64) -> CmdResult<Vec<BlockerOption>> {
  state.with_db(|db| api::blocker_options(db, id))
}

#[tauri::command]
fn start_review(state: State<AppState>) -> CmdResult<Vec<ReviewItem>> {
  state.with_db(api::start_review)
}

#[tauri::command]
fn keep_on_shelf(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::keep_on_shelf(db, id))
}

#[tauri::command]
fn keep_task(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::keep_task(db, id))
}

#[tauri::command]
fn cart_overflow(state: State<AppState>, id: i64) -> CmdResult<Option<CartOverflow>> {
  state.with_db(|db| api::cart_overflow(db, id))
}

#[tauri::command]
fn status_snapshots(state: State<AppState>) -> CmdResult<Vec<StatusSnapshotView>> {
  state.with_db(api::status_snapshots)
}

/// Horas de trabalho e de espera dos agentes, por projeto e semana.
#[tauri::command]
fn agent_time(state: State<AppState>) -> CmdResult<arca_core::periods::AgentTime> {
  state.with_db(|db| arca_core::periods::agent_time(db, arca_core::dates::now()))
}

/// Leituras de cota dos últimos `days` dias.
#[tauri::command]
fn usage_samples(state: State<AppState>, days: i64) -> CmdResult<Vec<UsageSample>> {
  let since = arca_core::dates::now() - chrono::Duration::days(days.max(1));
  state.with_db(|db| usage::samples(db, Some(since)))
}

/// Pergunta a cota ao Codex agora. Roda fora do lock do banco: o `codex app-server` leva ~1 s.
#[tauri::command]
async fn refresh_codex_usage(state: State<'_, AppState>) -> CmdResult<()> {
  let readings = tauri::async_runtime::spawn_blocking(|| usage::fetch_codex().map(|r| usage::parse_codex_rate_limits(&r)))
    .await
    .map_err(err)?
    .map_err(err)?;
  state.with_db(|db| usage::record(db, usage::CODEX, &readings, arca_core::dates::now()).map(|_| ()))
}

/// Pergunta a cota ao Antigravity agora (`agy usage`, ~4 s), fora do lock do banco.
#[tauri::command]
async fn refresh_antigravity_usage(state: State<'_, AppState>) -> CmdResult<()> {
  let readings = tauri::async_runtime::spawn_blocking(|| usage::fetch_antigravity().map(|r| usage::parse_antigravity_usage(&r)))
    .await
    .map_err(err)?
    .map_err(err)?;
  state.with_db(|db| usage::record(db, usage::ANTIGRAVITY, &readings, arca_core::dates::now()).map(|_| ()))
}

/// Cotas que os gráficos deste aparelho não mostram (agente inteiro ou `agente|janela`).
#[tauri::command]
fn usage_hidden(state: State<AppState>) -> CmdResult<Vec<String>> {
  state.with_db(usage::hidden)
}

#[tauri::command]
fn set_usage_hidden(state: State<AppState>, keys: Vec<String>) -> CmdResult<Vec<String>> {
  state.with_db(|db| usage::set_hidden(db, &keys))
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

// ---------- Projetos ----------

#[tauri::command]
fn add_project(state: State<AppState>, name: String, policy: String, private: Option<bool>) -> CmdResult<i64> {
  state.with_db(|db| api::add_project_with_privacy(db, &name, &policy, private))
}

#[tauri::command]
fn private_default(state: State<AppState>) -> CmdResult<bool> {
  state.with_db(api::private_default)
}

#[tauri::command]
fn set_private_default(state: State<AppState>, enabled: bool) -> CmdResult<bool> {
  state.with_db(|db| api::set_private_default(db, enabled))
}

#[tauri::command]
fn edit_project(state: State<AppState>, id: i64, changes: ProjectChanges) -> CmdResult<()> {
  state.with_db(|db| api::edit_project(db, id, &changes))
}

#[tauri::command]
fn delete_project(state: State<AppState>, id: i64) -> CmdResult<()> {
  state.with_db(|db| api::delete_project(db, id))
}

#[tauri::command]
fn link_folder(state: State<AppState>, id: i64, folder: String) -> CmdResult<()> {
  state.with_db(|db| api::link_folder(db, id, &folder))
}

#[tauri::command]
fn unlink_folder(state: State<AppState>, folder: String) -> CmdResult<()> {
  state.with_db(|db| api::unlink_folder(db, &folder))
}

// ---------- Sincronização ----------

#[derive(Serialize)]
struct SyncStatus {
  running: bool,
  port: u16,
  name: String,
  device: String,
  urls: Vec<String>,
  log: Vec<String>,
  /// Aparelhos que sincronizaram, o mais recente primeiro.
  clients: Vec<ClientView>,
  error: Option<String>,
}

#[derive(Serialize)]
struct ClientView {
  name: String,
  /// "há 2 min".
  last_seen_label: String,
}

#[tauri::command]
fn sync_status(state: State<AppState>) -> CmdResult<SyncStatus> {
  let server = state.server.lock().map_err(err)?;
  let port = server.as_ref().map(|s| s.port).unwrap_or(net::DEFAULT_PORT);
  Ok(SyncStatus {
    running: server.is_some(),
    port,
    name: net::host_name(),
    device: state.with_db(|db| Ok(db.device_id()))?,
    urls: server::lan_urls(port),
    log: state.log.lock().map(|l| l.clone()).unwrap_or_default(),
    clients: {
      let now = arca_core::dates::now();
      let clients = state.clients.lock().map_err(err)?;
      let mut list: Vec<&Client> = clients.values().collect();
      list.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
      list.into_iter()
        .map(|c| ClientView { name: c.name.clone(), last_seen_label: arca_core::dates::humanize_ago(c.last_seen, now) })
        .collect()
    },
    error: state.last_error.lock().ok().and_then(|e| e.clone()),
  })
}

#[tauri::command]
fn set_sync_enabled(state: State<AppState>, enabled: bool) -> CmdResult<()> {
  state.with_db(|db| db.set_meta(META_SYNC_ENABLED, if enabled { "1" } else { "0" }))?;
  if enabled { state.start_server(net::DEFAULT_PORT) } else { state.stop_server() }
}

#[derive(Serialize)]
struct PairingView {
  /// QR code em SVG, pronto para `innerHTML`.
  svg: String,
  /// O mesmo conteúdo em texto, para `arca sync pair`.
  code: String,
}

#[tauri::command]
fn pairing(state: State<AppState>) -> CmdResult<PairingView> {
  let port = state.server.lock().map_err(err)?.as_ref().map(|s| s.port).unwrap_or(net::DEFAULT_PORT);
  let code = state.with_db(|db| server::pairing(db, port))?.to_json();
  let svg = qrcode::QrCode::new(code.as_bytes()).map_err(err)?
    .render::<qrcode::render::svg::Color>()
    .min_dimensions(240, 240)
    .quiet_zone(true)
    .build();
  Ok(PairingView { svg, code })
}

#[tauri::command]
fn rotate_token(state: State<AppState>) -> CmdResult<()> {
  state.with_db(|db| arca_core::sync::rotate_server_token(db).map(|_| ()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let db_path = arca_core::db_path_solver::get_db_path().expect("diretório de dados indisponível");
  let db = Database::init(&db_path).expect("não foi possível abrir o banco do Arca");
  let sync_enabled = db.get_meta(META_SYNC_ENABLED).ok().flatten().as_deref() != Some("0");

  spawn_usage_poller(db_path.clone());

  let state = AppState {
    db_path,
    db: Mutex::new(db),
    server: Mutex::new(None),
    log: Arc::new(Mutex::new(Vec::new())),
    clients: Arc::new(Mutex::new(HashMap::new())),
    last_error: Arc::new(Mutex::new(None)),
  };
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
      board, add_task, edit_task, move_task, delete_task, approve_suggestion, reject_suggestion, history,
      decisions, decision, resolve_decision, reopen_decision, delete_decision,
      changelog, mark_changelog_seen, theme_mode, set_theme_mode, set_task_sort, set_cart_limit, cart_overflow,
      set_cart_lifetime, set_cart_auto_return, keep_task, set_review_weeks, start_review, keep_on_shelf, blocker_options,
      status_snapshots, agent_time, usage_samples, refresh_codex_usage, refresh_antigravity_usage, usage_hidden, set_usage_hidden,
      add_project, edit_project, delete_project, link_folder, unlink_folder, private_default, set_private_default,
      sync_status, set_sync_enabled, pairing, rotate_token,
      dates_overview, add_birthday, edit_birthday, delete_birthday,
      add_tracked_date, edit_tracked_date, delete_tracked_date,
    ])
    .run(tauri::generate_context!())
    .expect("erro ao iniciar o app");
}
