mod audit;
mod birthdays;
mod cart;
mod history;
mod model;
mod projects;
mod review;
mod rollover;
mod sessions;
mod settings;
mod suggestions;
mod tasks;
mod tracked_dates;
#[cfg(test)]
mod tests;

use anyhow::Context;
use chrono::NaiveDate;
use include_dir::{Dir, include_dir};
use rusqlite::{Connection, OptionalExtension};
use rusqlite::functions::FunctionFlags;
use rusqlite_migration::{MigrationDefinitionError, Migrations};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use crate::clock::Hlc;
use crate::dates::DATE_FORMAT;

pub use audit::AUDIT_RETENTION_DAYS;
pub use cart::{CartLifetime, CartUsage};
pub use history::compute_daily_streak;
pub use model::{
  AGENT_PREFIX, AgentAction, Authors, Birthday, BirthdayEdit, DEFAULT_BIRTHDAY_GROUP, HistoryEntry,
  MAX_TASK_NOTES, NewBirthday, NewTask, NewTrackedDate, Policy, Project, Session, SessionState, Status,
  Suggestion, SuggestionAction, SuggestionState, Task, TaskEdit, TaskFilter, TaskSort, TrackedDate,
  TrackedDateEdit, USER, clean_notes,
};
pub use settings::{
  CART_LIFETIME_RANGE, CART_LIMIT_RANGE, DEFAULT_REVIEW_WEEKS, META_ACTIVE_WINDOW, META_CART_AUTO_RETURN,
  META_CART_LIFETIME, META_CART_LIMIT, META_DEVICE_ID, META_LAST_REVIEW, META_LAST_ROLLOVER,
  META_PRIVATE_DEFAULT, META_PRIVATE_DEFAULT_CLOCK, META_REVIEW_WEEKS, META_TASK_SORT, REVIEW_WEEKS_RANGE,
  SETTING_OFF, SETTING_ON, SYNCED_SETTINGS, is_valid_setting, setting_clock_key,
};
pub(crate) use settings::write_synced_setting;

// Embed the entire migrations directory into the binary at compile-time.
//
// Regra das migrations: só acréscimos (tabela, coluna com default ou que aceita NULL, índice,
// trigger que não quebra escritas antigas). Nunca renomear nem apagar o que já existe. Assim uma
// versão anterior consegue abrir um banco migrado por uma mais nova (ver `setup`), porque a CLI
// dos hooks e os apps não se atualizam ao mesmo tempo.
static MIGRATIONS_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/migrations");

static MIGRATIONS: LazyLock<Migrations<'static>> =
  LazyLock::new(|| Migrations::from_directory(&MIGRATIONS_DIR).unwrap());

pub struct Database {
  conn: Connection,
  clock: Arc<Mutex<Hlc>>,
}

fn parse_date_column(value: Option<String>) -> Option<NaiveDate> {
  value.and_then(|s| NaiveDate::parse_from_str(&s, DATE_FORMAT).ok())
}

fn date_to_sql(date: Option<NaiveDate>) -> Option<String> {
  date.map(|d| d.format(DATE_FORMAT).to_string())
}

pub fn new_uuid() -> String {
  uuid::Uuid::new_v4().to_string()
}

/// `arca_uuid()` e `arca_clock()`, usadas pelos triggers de sincronização.
fn register_sync_functions(conn: &Connection, clock: &Arc<Mutex<Hlc>>) -> rusqlite::Result<()> {
  conn.create_scalar_function("arca_uuid", 0, FunctionFlags::SQLITE_UTF8, |_| Ok(new_uuid()))?;
  let clock = Arc::clone(clock);
  conn.create_scalar_function("arca_clock", 0, FunctionFlags::SQLITE_UTF8, move |ctx| {
    let mut clock = clock.lock().map_err(|_| rusqlite::Error::UserFunctionError("relógio indisponível".into()))?;
    // O relógio em memória é de um processo só. Outro pode ter gravado um maior, vindo de um aparelho
    // adiantado, e uma escrita menor que ele ficaria atrás dos cursores já entregues.
    // SAFETY: a conexão está viva durante a chamada, e daqui só saem leituras.
    let conn = unsafe { ctx.get_connection()? };
    // Falha só no meio das migrations, com tabelas ainda por criar.
    if let Ok(Some(latest)) = latest_clock(&conn) {
      clock.observe(&latest);
    }
    Ok(clock.tick())
  })
}

/// Maior relógio gravado no banco. Todo cursor de sincronização sai daqui ou é menor.
fn latest_clock(conn: &Connection) -> rusqlite::Result<Option<String>> {
  let mut latest: Option<String> = conn.prepare_cached(
    "SELECT MAX(c) FROM (
      SELECT MAX(sync_clock) AS c FROM projects UNION ALL SELECT MAX(sync_clock) FROM tasks
      UNION ALL SELECT MAX(sync_clock) FROM task_history UNION ALL SELECT MAX(sync_clock) FROM suggestions
      UNION ALL SELECT MAX(sync_clock) FROM birthdays UNION ALL SELECT MAX(sync_clock) FROM tracked_dates
      UNION ALL SELECT MAX(sync_clock) FROM decisions UNION ALL SELECT MAX(sync_clock) FROM decision_attachments
      UNION ALL SELECT MAX(sync_clock) FROM task_links UNION ALL SELECT MAX(sync_clock) FROM sync_tombstones
      UNION ALL SELECT MAX(arrived_at) FROM sync_arrivals)",
  )?.query_row([], |r| r.get(0))?;
  let mut meta = conn.prepare_cached("SELECT value FROM app_meta WHERE key = ?1")?;
  for key in SYNCED_SETTINGS.iter().map(|key| setting_clock_key(key)).chain([META_PRIVATE_DEFAULT_CLOCK.to_string()]) {
    latest = latest.max(meta.query_row([key], |r| r.get(0)).optional()?);
  }
  Ok(latest)
}

/// O banco guarda títulos de tarefas: em Unix, só o dono lê (0600). No Windows, o diretório de
/// dados do usuário já é restrito. Falhas são ignoradas (ex.: sistema de arquivos sem permissões).
fn restrict_permissions(path: &Path) {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    if path.is_file() {
      let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
  }
  #[cfg(not(unix))]
  let _ = path;
}

impl Database {
  pub fn init(db_path: impl AsRef<Path>) -> anyhow::Result<Self> {
    let db_path = db_path.as_ref();
    let conn = Connection::open(db_path)
      .context("Failed to open SQLite database")?;
    restrict_permissions(db_path);
    Self::setup(conn)
  }

  pub fn open_in_memory() -> anyhow::Result<Self> {
    Self::setup(Connection::open_in_memory()?)
  }

  fn setup(mut conn: Connection) -> anyhow::Result<Self> {
    // CLI, hooks e MCP escrevem no mesmo banco em processos diferentes.
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    // O id do dispositivo só é conhecido depois das migrations; até lá vale um id novo, que
    // vira o definitivo se o banco ainda não tinha um (a migration de sync carimba com ele).
    let clock = Arc::new(Mutex::new(Hlc::new(new_uuid())));
    register_sync_functions(&conn, &clock)?;

    match MIGRATIONS.to_latest(&mut conn) {
      Ok(()) => {}
      // Banco migrado por uma versão mais nova do Arca (ex.: o app desktop atualizou antes da CLI
      // dos hooks). As migrations são só acréscimos (ver MIGRATIONS_DIR), então o que esta
      // versão conhece continua lá: segue com o banco como está, em vez de quebrar.
      Err(rusqlite_migration::Error::MigrationDefinition(MigrationDefinitionError::DatabaseTooFarAhead)) => {
        // stderr, nunca stdout: no `arca mcp` o stdout é do protocolo.
        eprintln!("arca: o banco foi migrado por uma versão mais nova do Arca; atualize este binário.");
      }
      Err(error) => return Err(error.into()),
    }

    let db = Self { conn, clock };
    db.init_clock()?;
    Ok(db)
  }

  fn init_clock(&self) -> anyhow::Result<()> {
    let mut clock = self.clock.lock().map_err(|_| anyhow::anyhow!("relógio indisponível"))?;
    match self.get_meta(META_DEVICE_ID)? {
      Some(device) => clock.set_device(device),
      None => self.set_meta(META_DEVICE_ID, clock.device())?,
    }
    // Continua de onde o banco parou, mesmo que o relógio do sistema tenha voltado.
    if let Some(latest) = latest_clock(&self.conn)? {
      clock.observe(&latest);
    }
    Ok(())
  }

  /// Id deste dispositivo na sincronização.
  pub fn device_id(&self) -> String {
    self.clock.lock().map(|c| c.device().to_string()).unwrap_or_default()
  }

  /// Avança o relógio local para depois de um relógio remoto.
  pub fn observe_clock(&self, clock: &str) {
    if let Ok(mut hlc) = self.clock.lock() {
      hlc.observe(clock);
    }
  }

  /// Gera um novo relógio lógico monotônico deste dispositivo.
  pub fn tick_clock(&self) -> anyhow::Result<String> {
    Ok(self.conn.query_row("SELECT arca_clock()", [], |r| r.get(0))?)
  }

  pub fn conn(&self) -> &Connection {
    &self.conn
  }
}
