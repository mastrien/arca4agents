//! Estado do app: a conexão com o banco e o servidor de sincronização, que roda numa thread com
//! conexão própria.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use arca_core::dates;
use arca_core::net::server::{self, Event};
use arca_core::persistence::Database;

pub(crate) const META_SYNC_ENABLED: &str = "desktop_sync_enabled";
const MAX_LOG: usize = 50;
/// Espera entre as tentativas de abrir a porta.
const RETRY_INTERVAL: Duration = Duration::from_secs(5);

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err(error: impl std::fmt::Display) -> String {
  format!("{error:#}")
}

pub(crate) struct SyncServer {
  stop: Arc<AtomicBool>,
  pub(crate) port: u16,
}

/// Último contato de cada aparelho que sincronizou desde que o app abriu.
pub(crate) struct Client {
  pub(crate) name: String,
  pub(crate) last_seen: chrono::NaiveDateTime,
}

/// O que a thread do servidor escreve e a tela de sincronização mostra.
#[derive(Clone, Default)]
pub(crate) struct SyncActivity {
  pub(crate) log: Arc<Mutex<Vec<String>>>,
  pub(crate) clients: Arc<Mutex<HashMap<String, Client>>>,
  pub(crate) last_error: Arc<Mutex<Option<String>>>,
}

impl SyncActivity {
  fn record(&self, event: Event) {
    let now = dates::now().format("%H:%M:%S");
    let line = match event {
      Event::Pushed { client, name, report } => {
        format!("{now} recebidas de {}: {} aplicadas", self.seen(&client, name), report.applied)
      }
      Event::Pulled { client, name, rows } => format!("{now} {rows} enviadas para {}", self.seen(&client, name)),
      Event::Rejected { reason } => format!("{now} recusada: {reason}"),
    };
    self.push_log(line);
  }

  /// Anota o contato do aparelho e devolve o nome para exibir.
  fn seen(&self, client: &str, name: Option<String>) -> String {
    let name = name.unwrap_or_else(|| client.chars().take(8).collect());
    if let Ok(mut clients) = self.clients.lock() {
      clients.insert(client.to_string(), Client { name: name.clone(), last_seen: dates::now() });
    }
    name
  }

  fn push_log(&self, line: String) {
    if let Ok(mut log) = self.log.lock() {
      log.push(line);
      let overflow = log.len().saturating_sub(MAX_LOG);
      log.drain(..overflow);
    }
  }

  fn set_error(&self, error: Option<String>) {
    if let Ok(mut last) = self.last_error.lock() {
      *last = error;
    }
  }
}

pub(crate) struct AppState {
  db_path: PathBuf,
  db: Mutex<Database>,
  pub(crate) server: Mutex<Option<SyncServer>>,
  pub(crate) activity: SyncActivity,
}

impl AppState {
  pub(crate) fn new(db_path: PathBuf, db: Database) -> Self {
    Self { db_path, db: Mutex::new(db), server: Mutex::new(None), activity: SyncActivity::default() }
  }

  pub(crate) fn with_db<T>(&self, f: impl FnOnce(&Database) -> anyhow::Result<T>) -> CmdResult<T> {
    let db = self.db.lock().map_err(|_| "banco indisponível".to_string())?;
    f(&db).map_err(|e| format!("{e:#}"))
  }

  pub(crate) fn start_server(&self, port: u16) -> CmdResult<()> {
    let mut slot = self.server.lock().map_err(err)?;
    if slot.is_some() {
      return Ok(());
    }
    self.activity.set_error(None);
    let stop = Arc::new(AtomicBool::new(false));
    let (db_path, activity, thread_stop) = (self.db_path.clone(), self.activity.clone(), Arc::clone(&stop));
    std::thread::spawn(move || serve_until_stopped(db_path, port, activity, thread_stop));
    *slot = Some(SyncServer { stop, port });
    Ok(())
  }

  pub(crate) fn stop_server(&self) -> CmdResult<()> {
    if let Some(server) = self.server.lock().map_err(err)?.take() {
      server.stop.store(true, Ordering::Relaxed);
    }
    Ok(())
  }
}

/// A porta pode estar ocupada (ex.: um `arca serve` aberto): tenta de novo a cada 5 s até
/// conseguir ou até a sincronização ser desligada.
fn serve_until_stopped(db_path: PathBuf, port: u16, activity: SyncActivity, stop: Arc<AtomicBool>) {
  loop {
    if std::net::TcpListener::bind(("0.0.0.0", port)).is_ok() {
      activity.set_error(None);
    }
    let result = Database::init(&db_path)
      .and_then(|db| server::serve(db, "0.0.0.0", port, Arc::clone(&stop), |event| activity.record(event)));
    if let Err(error) = result {
      activity.set_error(Some(format!("{error:#}")));
    }
    if stopped_while_waiting(&stop) {
      return;
    }
  }
}

/// Espera `RETRY_INTERVAL` em passos curtos, para desligar logo quando pedirem.
fn stopped_while_waiting(stop: &AtomicBool) -> bool {
  const STEP: Duration = Duration::from_millis(100);
  let steps = RETRY_INTERVAL.as_millis() / STEP.as_millis();
  for _ in 0..steps {
    if stop.load(Ordering::Relaxed) {
      return true;
    }
    std::thread::sleep(STEP);
  }
  false
}

#[cfg(test)]
mod tests;
