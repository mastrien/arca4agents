//! Sincronização com o celular.

use arca_core::net::{self, server};
use serde::Serialize;
use tauri::State;

use crate::state::{AppState, Client, CmdResult, META_SYNC_ENABLED, err};

#[derive(Serialize)]
pub(crate) struct SyncStatus {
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
pub(crate) struct ClientView {
  name: String,
  /// "há 2 min".
  last_seen_label: String,
}

#[tauri::command]
pub(crate) fn sync_status(state: State<AppState>) -> CmdResult<SyncStatus> {
  let server = state.server.lock().map_err(err)?;
  let port = server.as_ref().map(|s| s.port).unwrap_or(net::DEFAULT_PORT);
  Ok(SyncStatus {
    running: server.is_some(),
    port,
    name: net::host_name(),
    device: state.with_db(|db| Ok(db.device_id()))?,
    urls: server::lan_urls(port),
    log: state.activity.log.lock().map(|l| l.clone()).unwrap_or_default(),
    clients: client_views(&state)?,
    error: state.activity.last_error.lock().ok().and_then(|e| e.clone()),
  })
}

fn client_views(state: &AppState) -> CmdResult<Vec<ClientView>> {
  let now = arca_core::dates::now();
  let clients = state.activity.clients.lock().map_err(err)?;
  let mut list: Vec<&Client> = clients.values().collect();
  list.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
  Ok(list.into_iter()
    .map(|c| ClientView { name: c.name.clone(), last_seen_label: arca_core::dates::humanize_ago(c.last_seen, now) })
    .collect())
}

#[tauri::command]
pub(crate) fn set_sync_enabled(state: State<AppState>, enabled: bool) -> CmdResult<()> {
  state.with_db(|db| db.set_meta(META_SYNC_ENABLED, if enabled { "1" } else { "0" }))?;
  if enabled { state.start_server(net::DEFAULT_PORT) } else { state.stop_server() }
}

#[derive(Serialize)]
pub(crate) struct PairingView {
  /// QR code em SVG, pronto para `innerHTML`.
  svg: String,
  /// O mesmo conteúdo em texto, para `arca sync pair`.
  code: String,
}

#[tauri::command]
pub(crate) fn pairing(state: State<AppState>) -> CmdResult<PairingView> {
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
pub(crate) fn rotate_token(state: State<AppState>) -> CmdResult<()> {
  state.with_db(|db| arca_core::sync::rotate_server_token(db).map(|_| ()))
}
