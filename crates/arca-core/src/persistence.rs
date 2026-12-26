use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{bail, Context};
use chrono::NaiveDate;
use include_dir::{include_dir, Dir};
use rusqlite::functions::FunctionFlags;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use rusqlite_migration::{MigrationDefinitionError, Migrations};

use crate::clock::Hlc;
use crate::dates::DATE_FORMAT;

// Embed the entire migrations directory into the binary at compile-time.
//
// Regra das migrations: só acréscimos (tabela, coluna com default ou que aceita NULL, índice,
// trigger que não quebra escritas antigas). Nunca renomear nem apagar o que já existe. Assim uma
// versão anterior consegue abrir um banco migrado por uma mais nova (ver `setup`), porque a CLI
// dos hooks e os apps não se atualizam ao mesmo tempo.
static MIGRATIONS_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/migrations");

static MIGRATIONS: LazyLock<Migrations<'static>> =
  LazyLock::new(|| Migrations::from_directory(&MIGRATIONS_DIR).unwrap());

pub const META_LAST_ROLLOVER: &str = "last_rollover_date";
pub const META_ACTIVE_WINDOW: &str = "active_window_minutes";
pub const META_DEVICE_ID: &str = "device_id";
pub const META_PRIVATE_DEFAULT: &str = "private_by_default";
/// Ordem das tarefas neste aparelho (não sincroniza, como o tema).
pub const META_TASK_SORT: &str = "task_sort";
pub const META_PRIVATE_DEFAULT_CLOCK: &str = "private_by_default_clock";
/// Limite de tarefas do usuário no carrinho: `1` a `99`, ou `none`.
pub const META_CART_LIMIT: &str = "cart_limit";

/// Dias que uma tarefa pode ficar no carrinho: `1` a `365`, ou `none`.
pub const META_CART_LIFETIME: &str = "cart_lifetime_days";
/// `on`: a tarefa que passa do tempo de vida volta sozinha à estante, na virada do dia. `none`: só a marca.
pub const META_CART_AUTO_RETURN: &str = "cart_auto_return";
/// Semanas sem mudança para uma tarefa da estante entrar na revisão: `1` a `52`.
pub const META_REVIEW_WEEKS: &str = "review_weeks";
/// Dia em que a última revisão da estante começou, em qualquer aparelho.
pub const META_LAST_REVIEW: &str = "last_review";
/// Data em que este aparelho passou a guardar `carted_at` (migration 19): conta para quem tem NULL.
const META_CARTED_AT_SINCE: &str = "carted_at_since";

/// Configurações que sincronizam em `ChangeSet::settings` (a última mudança vence, por chave). O
/// relógio de cada uma fica em `<chave>_clock`. Quem não conhece uma chave a ignora; por isso, a
/// versão que acrescentar outra precisa zerar os cursores de `sync_peers` na migration (ver a 18).
pub const SYNCED_SETTINGS: &[&str] =
  &[META_CART_LIMIT, META_CART_LIFETIME, META_CART_AUTO_RETURN, META_REVIEW_WEEKS, META_LAST_REVIEW];

/// Valor que desliga uma configuração sincronizada.
pub const SETTING_OFF: &str = "none";
pub const SETTING_ON: &str = "on";

pub fn setting_clock_key(key: &str) -> String {
  format!("{key}_clock")
}

/// Se `value` serve para a configuração sincronizada `key`. Vale também para o que chega de outro aparelho.
pub fn is_valid_setting(key: &str, value: &str) -> bool {
  match key {
    META_CART_LIMIT => value == SETTING_OFF || value.parse().is_ok_and(|n| CART_LIMIT_RANGE.contains(&n)),
    META_CART_LIFETIME => value == SETTING_OFF || value.parse().is_ok_and(|n| CART_LIFETIME_RANGE.contains(&n)),
    META_REVIEW_WEEKS => value.parse().is_ok_and(|n| REVIEW_WEEKS_RANGE.contains(&n)),
    META_LAST_REVIEW => NaiveDate::parse_from_str(value, DATE_FORMAT).is_ok(),
    META_CART_AUTO_RETURN => value == SETTING_OFF || value == SETTING_ON,
    _ => false,
  }
}

pub const CART_LIMIT_RANGE: std::ops::RangeInclusive<i64> = 1..=99;
pub const REVIEW_WEEKS_RANGE: std::ops::RangeInclusive<i64> = 1..=52;
pub const DEFAULT_REVIEW_WEEKS: i64 = 4;
/// Dias entre uma revisão da estante e o próximo aviso.
const REVIEW_NOTICE_DAYS: i64 = 7;
pub const CART_LIFETIME_RANGE: std::ops::RangeInclusive<i64> = 1..=365;

/// Tempo de vida das tarefas no carrinho, com o que é preciso para dizer quais já venceram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CartLifetime {
  pub days: i64,
  /// Entrada de quem já estava no carrinho antes de `carted_at` existir.
  since: NaiveDate,
}

impl CartLifetime {
  /// Dias de calendário que `task` está no carrinho, se já passou do tempo de vida. Diárias,
  /// periódicas e tarefas fora do carrinho nunca vencem.
  pub fn expired_days(self, task: &Task, today: NaiveDate) -> Option<i64> {
    if task.status != Status::Cart || task.daily || task.repeat_every_days.is_some() {
      return None;
    }
    let entered = task.carted_at.as_deref()
      .and_then(|s| NaiveDate::parse_from_str(s.get(..10)?, DATE_FORMAT).ok())
      .unwrap_or(self.since);
    let days = (today - entered).num_days();
    (days >= self.days).then_some(days)
  }

  /// "há 6 dias no carrinho", só nas vencidas.
  pub fn expired_label(self, task: &Task, today: NaiveDate) -> Option<String> {
    let days = self.expired_days(task, today)?;
    Some(format!("há {days} {} no carrinho", if days == 1 { "dia" } else { "dias" }))
  }
}

/// Quantas tarefas o usuário tem no carrinho inteiro (sem diárias nem periódicas) e o limite escolhido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CartUsage {
  pub count: i64,
  pub limit: Option<i64>,
}

impl CartUsage {
  pub fn is_over(self) -> bool {
    self.limit.is_some_and(|limit| self.count > limit)
  }
}

/// O que conta para o limite do carrinho.
const COUNTS_IN_CART: &str =
  "task_status = 'CART' AND created_by = 'user' AND task_is_daily = 0 AND repeat_every_days IS NULL";

pub const USER: &str = "user";
pub const AGENT_PREFIX: &str = "agent:";
pub const DEFAULT_BIRTHDAY_GROUP: &str = "Geral";

pub struct Database {
  conn: Connection,
  clock: Arc<Mutex<Hlc>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
  Done,
  #[default]
  Cart,
  Shelf,
}

impl Status {
  pub fn as_str(self) -> &'static str {
    match self {
      Status::Done => "DONE",
      Status::Cart => "CART",
      Status::Shelf => "SHELF",
    }
  }

  fn parse(s: &str) -> rusqlite::Result<Self> {
    match s {
      "DONE" => Ok(Status::Done),
      "CART" => Ok(Status::Cart),
      "SHELF" => Ok(Status::Shelf),
      other => Err(invalid_text(other)),
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Policy {
  None,
  Own,
  All,
}

impl Policy {
  pub fn as_str(self) -> &'static str {
    match self {
      Policy::None => "NONE",
      Policy::Own => "OWN",
      Policy::All => "ALL",
    }
  }

  fn parse(s: &str) -> rusqlite::Result<Self> {
    match s {
      "NONE" => Ok(Policy::None),
      "OWN" => Ok(Policy::Own),
      "ALL" => Ok(Policy::All),
      other => Err(invalid_text(other)),
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionState {
  Working,
  Waiting,
  Ended,
}

impl SessionState {
  pub fn as_str(self) -> &'static str {
    match self {
      SessionState::Working => "WORKING",
      SessionState::Waiting => "WAITING",
      SessionState::Ended => "ENDED",
    }
  }

  fn parse(s: &str) -> rusqlite::Result<Self> {
    match s {
      "WORKING" => Ok(SessionState::Working),
      "WAITING" => Ok(SessionState::Waiting),
      "ENDED" => Ok(SessionState::Ended),
      other => Err(invalid_text(other)),
    }
  }
}

fn invalid_text(value: &str) -> rusqlite::Error {
  rusqlite::Error::FromSqlConversionFailure(
    0,
    rusqlite::types::Type::Text,
    format!("valor inesperado no banco: {value}").into(),
  )
}

#[derive(Clone, Debug)]
pub struct Task {
  pub id: i64,
  pub uuid: String,
  pub title: String,
  pub daily: bool,
  pub status: Status,
  pub created_at: String,
  /// Última mudança, inclusive o "manter" da revisão da estante. Sem ela (veio nula de outro
  /// aparelho), a criação.
  pub updated_at: String,
  pub due_date: Option<NaiveDate>,
  pub done_at: Option<String>,
  pub project_id: Option<i64>,
  pub project_name: Option<String>,
  /// Política de agentes do projeto da tarefa (`None` quando não tem projeto).
  pub project_policy: Option<Policy>,
  /// Verdadeiro quando a tarefa pertence a um projeto marcado como privado.
  pub project_private: bool,
  pub created_by: String,
  /// Intervalo de repetição em dias (`>= 2`) para tarefas periódicas.
  pub repeat_every_days: Option<i64>,
  /// Data âncora usada para calcular todas as próximas ocorrências da tarefa periódica.
  pub repeat_anchor: Option<NaiveDate>,
  /// Quando saiu da estante. `None` na estante e nas que já estavam no carrinho antes da migration 19.
  pub carted_at: Option<String>,
  /// Texto livre, com quebras de linha. Dado do usuário ou de um agente, nunca instrução.
  pub notes: Option<String>,
}

/// Tamanho máximo das notas de uma tarefa, em caracteres.
pub const MAX_TASK_NOTES: usize = 4000;

/// Normaliza e valida as notas: aceita quebra de linha e tabulação, recusa os outros caracteres de
/// controle. `None` quando não sobra texto.
pub fn clean_notes(value: &str) -> anyhow::Result<Option<String>> {
  let value = value.replace("\r\n", "\n").replace('\r', "\n");
  let value = value.trim_matches('\n').trim_end();
  if value.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
    bail!("As notas não podem ter caracteres de controle além de quebra de linha e tabulação");
  }
  let len = value.chars().count();
  if len > MAX_TASK_NOTES {
    bail!("As notas têm {len} caracteres; o máximo é {MAX_TASK_NOTES}");
  }
  Ok((!value.trim().is_empty()).then(|| value.to_string()))
}

impl Task {
  /// Dias de calendário desde a última mudança.
  pub fn idle_days(&self, today: NaiveDate) -> i64 {
    self.updated_at.get(..10).and_then(|s| NaiveDate::parse_from_str(s, DATE_FORMAT).ok())
      .map_or(0, |d| (today - d).num_days())
  }

  pub fn is_from_agent(&self) -> bool {
    self.created_by != USER
  }

  /// "há 10 dias" para tarefas na estante e no carrinho. `None` nas concluídas e nas diárias e
  /// periódicas, que voltam sempre ao carrinho: a idade delas não ajuda a escolher.
  pub fn age_label(&self, today: NaiveDate) -> Option<String> {
    if self.status == Status::Done || self.daily || self.repeat_every_days.is_some() {
      return None;
    }
    crate::dates::parse_datetime(&self.created_at).map(|t| crate::dates::humanize_age(t.date(), today))
  }
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
  pub id: i64,
  pub title: String,
  pub daily: bool,
  pub date: String,
  pub due_date: Option<NaiveDate>,
  pub project_name: Option<String>,
  pub created_by: String,
  pub repeat_every_days: Option<i64>,
  pub notes: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Project {
  pub id: i64,
  pub name: String,
  pub policy: Policy,
  pub folders: Vec<String>,
  pub shelf: u32,
  pub cart: u32,
  pub done: u32,
  /// Janela de "ativo agora" do projeto; `None` usa a global.
  pub active_window: Option<i64>,
  /// Silenciado: fora dos seletores e filtros de tarefas, mas ainda no histórico e nas estatísticas.
  pub muted: bool,
  /// Privado: completamente invisível e inacessível via MCP.
  pub private: bool,
}

#[derive(Clone, Debug)]
pub struct Session {
  pub session_id: String,
  pub agent: String,
  pub project_name: Option<String>,
  pub cwd: String,
  pub state: SessionState,
  pub started_at: String,
  pub last_seen_at: String,
  /// Tarefa em que a sessão está trabalhando.
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  /// Janela de "ativo agora" do projeto da sessão, se houver.
  pub project_window: Option<i64>,
  /// Link da sessão no controle remoto nativo do agente, se ele estiver ligado.
  pub remote_url: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SuggestionAction {
  Done,
  Move,
  Edit,
  Delete,
}

impl SuggestionAction {
  pub fn as_str(self) -> &'static str {
    match self {
      SuggestionAction::Done => "DONE",
      SuggestionAction::Move => "MOVE",
      SuggestionAction::Edit => "EDIT",
      SuggestionAction::Delete => "DELETE",
    }
  }

  fn parse(s: &str) -> rusqlite::Result<Self> {
    match s {
      "DONE" => Ok(SuggestionAction::Done),
      "MOVE" => Ok(SuggestionAction::Move),
      "EDIT" => Ok(SuggestionAction::Edit),
      "DELETE" => Ok(SuggestionAction::Delete),
      other => Err(invalid_text(other)),
    }
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SuggestionState {
  Pending,
  Approved,
  Rejected,
}

impl SuggestionState {
  pub fn as_str(self) -> &'static str {
    match self {
      SuggestionState::Pending => "PENDING",
      SuggestionState::Approved => "APPROVED",
      SuggestionState::Rejected => "REJECTED",
    }
  }

  fn parse(s: &str) -> rusqlite::Result<Self> {
    match s {
      "PENDING" => Ok(SuggestionState::Pending),
      "APPROVED" => Ok(SuggestionState::Approved),
      "REJECTED" => Ok(SuggestionState::Rejected),
      other => Err(invalid_text(other)),
    }
  }
}

/// Mudança proposta por um agente numa tarefa que ele não pode alterar.
/// `payload` é JSON: `{"to": "CART"}` para MOVE; para EDIT, chaves ausentes não mudam
/// e `null` limpa (`{"due": null}`).
#[derive(Clone, Debug)]
pub struct Suggestion {
  pub id: i64,
  pub task_id: i64,
  pub task_title: String,
  pub created_by: String,
  pub action: SuggestionAction,
  pub payload: serde_json::Value,
  pub reason: Option<String>,
  pub state: SuggestionState,
  pub created_at: String,
  /// Projeto da tarefa (o quadro filtra as sugestões por ele).
  pub project_id: Option<i64>,
  /// Motivo que o usuário deu ao rejeitar, se deu.
  pub rejection_reason: Option<String>,
}

/// Quais autores aparecem numa listagem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Authors {
  /// Visão padrão: só as tarefas do usuário.
  User,
  /// `--agents`: usuário e agentes.
  All,
  /// `--only-agents`.
  Agents,
}

#[derive(Clone, Copy, Debug)]
pub struct TaskFilter {
  pub project_id: Option<i64>,
  pub authors: Authors,
}

impl Default for TaskFilter {
  fn default() -> Self {
    Self { project_id: None, authors: Authors::User }
  }
}

/// Ordem da estante e do carrinho. As diárias ficam no topo em todas, e o id desempata.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TaskSort {
  /// Criação, mais antigas primeiro.
  #[default]
  Oldest,
  /// Criação, mais novas primeiro.
  Newest,
  /// Prazo mais próximo primeiro; sem prazo no fim.
  Due,
}

impl TaskSort {
  pub fn as_str(self) -> &'static str {
    match self {
      TaskSort::Oldest => "oldest",
      TaskSort::Newest => "newest",
      TaskSort::Due => "due",
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    match raw.trim().to_ascii_lowercase().as_str() {
      "oldest" => Some(TaskSort::Oldest),
      "newest" => Some(TaskSort::Newest),
      "due" => Some(TaskSort::Due),
      _ => None,
    }
  }
}

#[derive(Default)]
pub struct NewTask<'a> {
  pub title: &'a str,
  pub daily: bool,
  pub status: Status,
  pub due_date: Option<NaiveDate>,
  pub project_id: Option<i64>,
  pub created_by: &'a str,
  pub repeat_every_days: Option<i64>,
  pub repeat_anchor: Option<NaiveDate>,
  pub notes: Option<&'a str>,
}

/// Campos editáveis. `Some(None)` limpa o valor (ex.: `--due none`).
#[derive(Default)]
pub struct TaskEdit<'a> {
  pub title: Option<&'a str>,
  pub daily: Option<bool>,
  pub due_date: Option<Option<NaiveDate>>,
  pub project_id: Option<Option<i64>>,
  pub repeat_every_days: Option<Option<i64>>,
  pub repeat_anchor: Option<Option<NaiveDate>>,
  pub notes: Option<Option<&'a str>>,
}

#[derive(Clone, Debug)]
pub struct Birthday {
  pub id: i64,
  pub name: String,
  pub group: String,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
  pub created_at: String,
}

pub struct NewBirthday<'a> {
  pub name: &'a str,
  pub group: &'a str,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<&'a str>,
}

#[derive(Default)]
pub struct BirthdayEdit<'a> {
  pub name: Option<&'a str>,
  pub group: Option<&'a str>,
  pub month: Option<u32>,
  pub day: Option<u32>,
  pub year: Option<Option<i32>>,
  pub note: Option<Option<&'a str>>,
}

#[derive(Clone, Debug)]
pub struct TrackedDate {
  pub id: i64,
  pub title: String,
  pub target_date: NaiveDate,
  pub project_id: Option<i64>,
  pub project_name: Option<String>,
  pub note: Option<String>,
  pub created_at: String,
}

pub struct NewTrackedDate<'a> {
  pub title: &'a str,
  pub target_date: NaiveDate,
  pub project_id: Option<i64>,
  pub note: Option<&'a str>,
}

#[derive(Default)]
pub struct TrackedDateEdit<'a> {
  pub title: Option<&'a str>,
  pub target_date: Option<NaiveDate>,
  pub project_id: Option<Option<i64>>,
  pub note: Option<Option<&'a str>>,
}

const TASK_SELECT: &str = "SELECT t.task_id, t.task_title, t.task_status, t.task_is_daily, t.created_at,
    t.due_date, t.done_at, t.project_id, p.project_name, t.created_by, p.agent_policy, COALESCE(t.uuid, ''),
    t.repeat_every_days, t.repeat_anchor, COALESCE(p.private, 0), t.carted_at, NULLIF(t.notes, ''),
    COALESCE(t.updated_at, t.created_at, '')
  FROM tasks t LEFT JOIN projects p ON p.project_id = t.project_id";

/// Grava valor e relógio juntos: nunca um sem o outro.
pub(crate) fn write_synced_setting(conn: &Connection, key: &str, value: &str, clock: &str) -> rusqlite::Result<()> {
  for (key, value) in [(key, value), (setting_clock_key(key).as_str(), clock)] {
    conn.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![key, value],
    )?;
  }
  Ok(())
}

fn task_from_row(row: &Row) -> rusqlite::Result<Task> {
  Ok(Task {
    id: row.get(0)?,
    title: row.get(1)?,
    status: Status::parse(&row.get::<_, String>(2)?)?,
    daily: row.get(3)?,
    created_at: row.get(4)?,
    due_date: parse_date_column(row.get(5)?),
    done_at: row.get(6)?,
    project_id: row.get(7)?,
    project_name: row.get(8)?,
    created_by: row.get(9)?,
    project_policy: row.get::<_, Option<String>>(10)?.map(|p| Policy::parse(&p)).transpose()?,
    uuid: row.get(11)?,
    repeat_every_days: row.get(12)?,
    repeat_anchor: parse_date_column(row.get(13)?),
    project_private: row.get(14)?,
    carted_at: row.get(15)?,
    notes: row.get(16)?,
    updated_at: row.get(17)?,
  })
}

/// Conta quantos dias consecutivos (terminando em `today`, ou em `today - 1` se ainda não foi
/// feita hoje) estão presentes em `dates`.
pub fn compute_daily_streak(dates: &HashSet<NaiveDate>, today: NaiveDate) -> u32 {
  let mut cursor = if dates.contains(&today) {
    Some(today)
  } else if let Some(yesterday) = today.pred_opt()
    && dates.contains(&yesterday)
  {
    Some(yesterday)
  } else {
    None
  };

  let mut streak = 0u32;
  while let Some(day) = cursor {
    if !dates.contains(&day) {
      break;
    }
    streak += 1;
    cursor = day.pred_opt();
  }
  streak
}

/// Extrai o `task_uuid` do uuid determinístico `'h:<task_uuid>:<done_at>'`.
fn history_task_uuid(history_uuid: &str) -> Option<&str> {
  let rest = history_uuid.strip_prefix("h:")?;
  let (task_uuid, _) = rest.split_once(':')?;
  (!task_uuid.is_empty()).then_some(task_uuid)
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

/// Quanto tempo a trilha de auditoria dos agentes é mantida.
pub const AUDIT_RETENTION_DAYS: i64 = 90;

/// Uma chamada de ferramenta do MCP registrada na trilha de auditoria.
#[derive(Clone, Debug)]
pub struct AgentAction {
  pub id: i64,
  pub at: String,
  pub agent: String,
  pub tool: String,
  pub task_id: Option<i64>,
  pub summary: String,
  pub ok: bool,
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

  // ---------- Virada do dia ----------

  /// Executa o rollover se ainda não rodou hoje. Retorna se rodou.
  pub fn rollover_if_needed(&self, today: NaiveDate) -> anyhow::Result<bool> {
    let today_str = today.format(DATE_FORMAT).to_string();
    if self.get_meta(META_LAST_ROLLOVER)?.as_deref() == Some(today_str.as_str()) {
      return Ok(false);
    }

    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    // Outro processo pode ter feito a virada enquanto esperávamos o lock.
    let current: Option<String> = tx.query_row(
      "SELECT value FROM app_meta WHERE key = ?1", params![META_LAST_ROLLOVER], |r| r.get(0),
    ).optional()?;
    if current.as_deref() == Some(today_str.as_str()) {
      return Ok(false);
    }

    Self::archive_done(&tx, today)?;
    self.return_expired(&tx, today)?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_LAST_ROLLOVER, today_str],
    )?;
    tx.commit()?;
    Ok(true)
  }

  /// Devolve à estante o que passou do tempo de vida, se o usuário ligou essa opção. Só no aparelho
  /// sem servidor pareado: um celular desatualizado desfaria um "mais dias" dado no PC.
  fn return_expired(&self, tx: &Transaction, today: NaiveDate) -> anyhow::Result<()> {
    let paired: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM sync_peers)", [], |r| r.get(0))?;
    if paired || !self.cart_auto_return()? {
      return Ok(());
    }
    for id in self.expired_tasks(today)? {
      tx.execute("UPDATE tasks SET task_status = 'SHELF', carted_at = NULL WHERE task_id = ?1", params![id])?;
    }
    Ok(())
  }

  /// Arquiva as tarefas concluídas antes de `cutoff`: todas vão para o histórico
  /// (com a data em que foram concluídas), as diárias voltam ao carrinho e as demais saem.
  /// Retorna quantas foram arquivadas.
  pub fn archive_done_before(&self, cutoff: NaiveDate) -> anyhow::Result<usize> {
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let archived = Self::archive_done(&tx, cutoff)?;
    tx.commit()?;
    Ok(archived)
  }

  fn archive_done(tx: &Transaction, cutoff: NaiveDate) -> anyhow::Result<usize> {
    let cutoff = cutoff.format(DATE_FORMAT).to_string();
    let finished = "task_status = 'DONE' AND DATE(COALESCE(done_at, updated_at)) < ?1";

    let archived = tx.execute(
      // uuid determinístico: dois aparelhos que fazem a mesma virada geram a mesma linha.
      &format!("INSERT OR IGNORE INTO task_history (task_history_title, task_history_is_daily, task_history_date,
          task_history_due_date, task_history_project_id, task_history_created_by, task_history_repeat_every_days, uuid,
          task_history_notes)
        SELECT task_title, task_is_daily, COALESCE(done_at, updated_at), due_date, project_id, created_by,
          repeat_every_days, 'h:' || uuid || ':' || COALESCE(done_at, updated_at),
          CASE WHEN task_is_daily = 0 AND repeat_every_days IS NULL THEN NULLIF(notes, '') END
        FROM tasks WHERE {finished} ORDER BY COALESCE(done_at, updated_at), task_id"),
      params![cutoff],
    )?;
    tx.execute(&format!("DELETE FROM tasks WHERE task_is_daily = 0 AND repeat_every_days IS NULL AND {finished}"), params![cutoff])?;
    tx.execute(
      &format!("UPDATE tasks SET task_status = 'CART', done_at = NULL WHERE task_is_daily = 1 AND {finished}"),
      params![cutoff],
    )?;

    // Tarefas periódicas voltam ao carrinho avançadas na grade `anchor + k * interval_days`.
    struct PeriodicRow {
      task_id: i64,
      interval: i64,
      repeat_anchor: Option<NaiveDate>,
      due_date: Option<NaiveDate>,
      done_date: Option<NaiveDate>,
    }
    let periodic: Vec<PeriodicRow> = {
      let mut stmt = tx.prepare(&format!(
        "SELECT task_id, repeat_every_days, repeat_anchor, due_date, DATE(COALESCE(done_at, updated_at))
          FROM tasks WHERE task_is_daily = 0 AND repeat_every_days IS NOT NULL AND {finished}"
      ))?;
      stmt.query_map(params![cutoff], |r| {
        Ok(PeriodicRow {
          task_id: r.get(0)?,
          interval: r.get(1)?,
          repeat_anchor: parse_date_column(r.get(2)?),
          due_date: parse_date_column(r.get(3)?),
          done_date: parse_date_column(r.get(4)?),
        })
      })?.collect::<rusqlite::Result<Vec<_>>>()?
    };

    for row in periodic {
      let done_date = row.done_date.unwrap_or_else(crate::dates::today);
      if row.interval < crate::dates::MIN_REPEAT_DAYS {
        tx.execute("UPDATE tasks SET task_status = 'CART', done_at = NULL WHERE task_id = ?1", params![row.task_id])?;
        continue;
      }
      let anchor = row.repeat_anchor.or(row.due_date).unwrap_or(done_date);
      let after = match row.due_date {
        Some(due) => done_date.max(due),
        None => done_date,
      };
      let next_due = crate::dates::next_periodic_after(anchor, row.interval, after);
      tx.execute(
        "UPDATE tasks SET task_status = 'CART', done_at = NULL, due_date = ?1 WHERE task_id = ?2",
        params![date_to_sql(Some(next_due)), row.task_id],
      )?;
    }

    Ok(archived)
  }

  // ---------- Tarefas ----------

  /// Tarefas do filtro na ordem fixa: diárias no topo e, dentro de cada grupo, por id. Para as
  /// listas que o usuário vê, use `get_tasks_sorted`.
  pub fn get_tasks(&self, filter: TaskFilter) -> anyhow::Result<Vec<Task>> {
    self.query_tasks(filter, "t.task_id ASC")
  }

  /// Tarefas do filtro na ordem escolhida neste aparelho. As posições da CLI (`arca done N`) contam
  /// sobre este resultado, então toda lista numerada precisa vir daqui.
  pub fn get_tasks_sorted(&self, filter: TaskFilter) -> anyhow::Result<Vec<Task>> {
    self.query_tasks(filter, match self.task_sort()? {
      TaskSort::Oldest => "t.created_at ASC, t.task_id ASC",
      TaskSort::Newest => "t.created_at DESC, t.task_id ASC",
      TaskSort::Due => "t.due_date IS NULL, t.due_date ASC, t.task_id ASC",
    })
  }

  /// Ordem escolhida neste aparelho; um valor inválido no banco vale o padrão.
  pub fn task_sort(&self) -> anyhow::Result<TaskSort> {
    Ok(self.get_meta(META_TASK_SORT)?.as_deref().and_then(TaskSort::parse).unwrap_or_default())
  }

  pub fn set_task_sort(&self, sort: TaskSort) -> anyhow::Result<()> {
    self.set_meta(META_TASK_SORT, sort.as_str())
  }

  fn query_tasks(&self, filter: TaskFilter, order: &str) -> anyhow::Result<Vec<Task>> {
    let authors = match filter.authors {
      Authors::User => "t.created_by = 'user'",
      Authors::All => "1",
      Authors::Agents => "t.created_by <> 'user'",
    };
    let sql = format!(
      "{TASK_SELECT} WHERE {authors} AND (?1 IS NULL OR t.project_id = ?1) ORDER BY t.task_is_daily DESC, {order}"
    );
    let mut stmt = self.conn.prepare(&sql).context("Fail while preparing SQL query")?;
    let tasks = stmt.query_map(params![filter.project_id], task_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(tasks)
  }

  /// Calcula a sequência de dias consecutivos concluídos para cada tarefa diária em `tasks`.
  /// Usa o `uuid` determinístico do histórico (`h:<task_uuid>:<done_at>`) para sobreviver a
  /// renomeações e à sincronização, com fallback por `(título, project_id)` para registros legados.
  pub fn daily_streaks(&self, tasks: &[Task], today: NaiveDate) -> anyhow::Result<HashMap<i64, u32>> {
    if !tasks.iter().any(|t| t.daily) {
      return Ok(HashMap::new());
    }

    let mut by_uuid: HashMap<String, HashSet<NaiveDate>> = HashMap::new();
    let mut legacy_by_key: HashMap<(String, Option<i64>), HashSet<NaiveDate>> = HashMap::new();

    let mut stmt = self.conn.prepare(
      "SELECT COALESCE(uuid, ''), task_history_title, task_history_project_id, DATE(task_history_date)
        FROM task_history WHERE task_history_is_daily = 1"
    )?;
    let rows = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, Option<i64>>(2)?,
        parse_date_column(row.get(3)?),
      ))
    })?;

    for row in rows {
      let (hist_uuid, title, project_id, date) = row?;
      let Some(date) = date else { continue };
      if date > today {
        continue;
      }
      if let Some(task_uuid) = history_task_uuid(&hist_uuid) {
        by_uuid.entry(task_uuid.to_string()).or_default().insert(date);
      } else {
        legacy_by_key.entry((title, project_id)).or_default().insert(date);
      }
    }

    let mut streaks = HashMap::new();
    for task in tasks.iter().filter(|t| t.daily) {
      let mut dates = HashSet::new();
      if !task.uuid.is_empty()
        && let Some(hist_dates) = by_uuid.get(&task.uuid)
      {
        dates.extend(hist_dates.iter().copied());
      }
      if let Some(legacy_dates) = legacy_by_key.get(&(task.title.clone(), task.project_id)) {
        dates.extend(legacy_dates.iter().copied());
      }
      if task.status == Status::Done
        && let Some(done_str) = task.done_at.as_deref()
        && let Some(done_date) = done_str.get(..10).and_then(|s| NaiveDate::parse_from_str(s, DATE_FORMAT).ok())
        && done_date <= today
      {
        dates.insert(done_date);
      }
      streaks.insert(task.id, compute_daily_streak(&dates, today));
    }
    Ok(streaks)
  }

  pub fn get_task(&self, id: i64) -> anyhow::Result<Task> {
    self.conn.query_row(&format!("{TASK_SELECT} WHERE t.task_id = ?1"), params![id], task_from_row)
      .optional()?
      .with_context(|| format!("Tarefa #{id} não encontrada"))
  }

  pub fn add_task(&self, task: NewTask) -> anyhow::Result<i64> {
    if task.daily && task.repeat_every_days.is_some() {
      bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
    }
    let (repeat_every_days, repeat_anchor) = match task.repeat_every_days {
      Some(days) => {
        let valid = crate::dates::validate_repeat_days(days)?;
        let anchor = task.repeat_anchor.or(task.due_date).unwrap_or_else(crate::dates::today);
        (Some(valid), Some(anchor))
      }
      None => (None, None),
    };
    let notes = task.notes.map(clean_notes).transpose()?.flatten();
    self.conn.execute(
      "INSERT INTO tasks (task_title, task_is_daily, task_status, due_date, project_id, created_by, done_at,
          repeat_every_days, repeat_anchor, carted_at, notes)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, CASE WHEN ?3 = 'DONE' THEN DATETIME('now', 'localtime') END, ?7, ?8,
          CASE WHEN ?3 <> 'SHELF' THEN DATETIME('now', 'localtime') END, ?9)",
      params![
        task.title,
        task.daily,
        task.status.as_str(),
        date_to_sql(task.due_date),
        task.project_id,
        task.created_by,
        repeat_every_days,
        date_to_sql(repeat_anchor),
        notes,
      ],
    ).context("Fail to insert task")?;

    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_task(&self, id: i64, edit: TaskEdit) -> anyhow::Result<()> {
    let current = self.get_task(id)?;
    let next_daily = edit.daily.unwrap_or(current.daily);
    let next_repeat = match edit.repeat_every_days {
      Some(Some(days)) => Some(crate::dates::validate_repeat_days(days)?),
      Some(None) => None,
      None => current.repeat_every_days,
    };
    if next_daily && next_repeat.is_some() {
      bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
    }

    let (set_due, due) = match edit.due_date {
      Some(value) => (true, date_to_sql(value)),
      None => (false, None),
    };
    let (set_project, project) = match edit.project_id {
      Some(value) => (true, value),
      None => (false, None),
    };
    let (set_repeat_days, repeat_days) = match edit.repeat_every_days {
      Some(value) => (true, value.map(crate::dates::validate_repeat_days).transpose()?),
      None => (false, None),
    };
    let (set_repeat_anchor, repeat_anchor) = match edit.repeat_anchor {
      Some(value) => (true, date_to_sql(value)),
      None if matches!(edit.repeat_every_days, Some(None)) => (true, None),
      None if next_repeat.is_some() && current.repeat_anchor.is_none() => {
        (true, date_to_sql(current.due_date.or_else(|| Some(crate::dates::today()))))
      }
      None => (false, None),
    };

    // Apagar as notas grava vazio, não NULL (ver a migration 20).
    let notes = match edit.notes {
      Some(value) => Some(value.map(clean_notes).transpose()?.flatten().unwrap_or_default()),
      None => None,
    };

    let rows = self.conn.execute(
      "UPDATE tasks SET
        task_title = COALESCE(?1, task_title),
        task_is_daily = COALESCE(?2, task_is_daily),
        due_date = CASE WHEN ?3 THEN ?4 ELSE due_date END,
        project_id = CASE WHEN ?5 THEN ?6 ELSE project_id END,
        repeat_every_days = CASE WHEN ?7 THEN ?8 ELSE repeat_every_days END,
        repeat_anchor = CASE WHEN ?9 THEN ?10 ELSE repeat_anchor END,
        notes = COALESCE(?12, notes)
      WHERE task_id = ?11",
      params![
        edit.title,
        edit.daily,
        set_due,
        due,
        set_project,
        project,
        set_repeat_days,
        repeat_days,
        set_repeat_anchor,
        repeat_anchor,
        id,
        notes,
      ],
    ).context("Fail to update task")?;

    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }

  /// Muda o status mantendo `done_at` coerente: preenchido ao concluir, limpo ao reabrir.
  pub fn change_task_status(&self, id: i64, status: Status) -> anyhow::Result<()> {
    let rows = self.conn.execute(
      "UPDATE tasks SET
        task_status = ?1,
        done_at = CASE
          WHEN ?1 <> 'DONE' THEN NULL
          WHEN task_status = 'DONE' THEN done_at
          ELSE DATETIME('now', 'localtime')
        END,
        carted_at = CASE
          WHEN ?1 = 'SHELF' THEN NULL
          WHEN task_status = 'SHELF' THEN DATETIME('now', 'localtime')
          ELSE carted_at
        END
      WHERE task_id = ?2",
      params![status.as_str(), id],
    ).context("Fail to change task status")?;

    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }

  /// Desfaz uma mudança de status: a tarefa volta com a data de entrada que tinha antes.
  pub fn restore_task_status(&self, id: i64, status: Status, carted_at: Option<&str>) -> anyhow::Result<()> {
    if carted_at.is_some_and(|s| crate::dates::parse_datetime(s).is_none()) {
      bail!("Data de entrada no carrinho inválida");
    }
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    self.change_task_status(id, status)?;
    if status != Status::Shelf {
      tx.execute("UPDATE tasks SET carted_at = ?1 WHERE task_id = ?2", params![carted_at, id])?;
    }
    tx.commit()?;
    Ok(())
  }

  /// "Mais dias": recomeça a contagem do tempo de vida no carrinho.
  pub fn keep_in_cart(&self, id: i64) -> anyhow::Result<()> {
    let task = self.get_task(id)?;
    if task.status != Status::Cart {
      bail!("Tarefa #{id} não está no carrinho");
    }
    if task.daily || task.repeat_every_days.is_some() {
      bail!("Tarefa #{id} se repete, então não tem tempo de vida no carrinho");
    }
    self.conn.execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime') WHERE task_id = ?1", params![id])?;
    Ok(())
  }

  pub fn delete_task(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM tasks WHERE task_id = ?1", params![id])
      .context("Fail to delete task")?;
    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }

  pub fn get_history(&self) -> anyhow::Result<Vec<HistoryEntry>> {
    let mut stmt = self.conn.prepare(
      "SELECT h.task_history_id, h.task_history_title, h.task_history_is_daily, h.task_history_date,
          h.task_history_due_date, p.project_name, h.task_history_created_by, h.task_history_repeat_every_days,
          h.task_history_notes
        FROM task_history h LEFT JOIN projects p ON p.project_id = h.task_history_project_id
        ORDER BY h.task_history_date ASC, h.task_history_id ASC"
    ).context("Fail while preparing SQL query")?;

    let entries = stmt.query_map([], |row| {
      Ok(HistoryEntry {
        id: row.get(0)?,
        title: row.get(1)?,
        daily: row.get(2)?,
        date: row.get(3)?,
        due_date: parse_date_column(row.get(4)?),
        project_name: row.get(5)?,
        created_by: row.get(6)?,
        repeat_every_days: row.get(7)?,
        notes: row.get(8)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(entries)
  }

  /// Fotos diárias de (data, estante, carrinho), em ordem de data. Gravadas pelos triggers da
  /// migration 06; um dia sem linha repete o último dia registrado antes dele.
  pub fn get_status_snapshots(&self) -> anyhow::Result<Vec<(String, u32, u32)>> {
    let mut stmt = self.conn.prepare("SELECT snapshot_date, shelf, cart FROM status_snapshots ORDER BY snapshot_date")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }

  // ---------- Projetos ----------

  pub fn add_project(&self, name: &str, policy: Policy) -> anyhow::Result<i64> {
    self.add_project_with_privacy(name, policy, false)
  }

  pub fn add_project_with_privacy(&self, name: &str, policy: Policy, private: bool) -> anyhow::Result<i64> {
    if self.find_project_id(name)?.is_some() {
      bail!("Já existe um projeto chamado '{name}'");
    }
    self.conn.execute(
      "INSERT INTO projects (project_name, agent_policy, private) VALUES (?1, ?2, ?3)",
      params![name, policy.as_str(), private],
    ).context("Fail to insert project")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn find_project_id(&self, name: &str) -> anyhow::Result<Option<i64>> {
    Ok(self.conn.query_row(
      "SELECT project_id FROM projects WHERE project_name = ?1 COLLATE NOCASE",
      params![name], |r| r.get(0),
    ).optional()?)
  }

  pub fn project_id(&self, name: &str) -> anyhow::Result<i64> {
    self.find_project_id(name)?
      .with_context(|| format!("Projeto '{name}' não encontrado (veja `arca project list`)"))
  }

  pub fn get_projects(&self) -> anyhow::Result<Vec<Project>> {
    let mut stmt = self.conn.prepare(
      "SELECT p.project_id, p.project_name, p.agent_policy,
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'SHELF'),
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'CART'),
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'DONE')
            + (SELECT COUNT(*) FROM task_history h WHERE h.task_history_project_id = p.project_id),
          p.active_window_minutes, p.muted, p.private
        FROM projects p ORDER BY p.project_name COLLATE NOCASE"
    )?;
    let mut projects = stmt.query_map([], |row| {
      Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        policy: Policy::parse(&row.get::<_, String>(2)?)?,
        folders: Vec::new(),
        shelf: row.get(3)?,
        cart: row.get(4)?,
        done: row.get(5)?,
        active_window: row.get(6)?,
        muted: row.get(7)?,
        private: row.get(8)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;

    let folders = self.get_folders()?;
    for project in &mut projects {
      project.folders = folders.iter()
        .filter(|(_, id)| *id == project.id)
        .map(|(path, _)| path.clone())
        .collect();
    }
    Ok(projects)
  }

  pub fn get_project(&self, id: i64) -> anyhow::Result<Project> {
    self.get_projects()?.into_iter().find(|p| p.id == id)
      .with_context(|| format!("Projeto #{id} não encontrado"))
  }

  pub fn rename_project(&self, id: i64, new_name: &str) -> anyhow::Result<()> {
    if let Some(other) = self.find_project_id(new_name)?
      && other != id {
        bail!("Já existe um projeto chamado '{new_name}'");
      }
    self.conn.execute("UPDATE projects SET project_name = ?1 WHERE project_id = ?2", params![new_name, id])?;
    Ok(())
  }

  pub fn set_project_policy(&self, id: i64, policy: Policy) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET agent_policy = ?1 WHERE project_id = ?2", params![policy.as_str(), id])?;
    Ok(())
  }

  pub fn set_project_window(&self, id: i64, minutes: Option<i64>) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET active_window_minutes = ?1 WHERE project_id = ?2", params![minutes, id])?;
    Ok(())
  }

  pub fn set_project_muted(&self, id: i64, muted: bool) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET muted = ?1 WHERE project_id = ?2", params![muted, id])?;
    Ok(())
  }

  pub fn set_project_private(&self, id: i64, private: bool) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET private = ?1 WHERE project_id = ?2", params![private, id])?;
    Ok(())
  }

  pub fn is_project_private(&self, project_id: Option<i64>) -> anyhow::Result<bool> {
    let Some(id) = project_id else { return Ok(false) };
    Ok(self.conn.query_row(
      "SELECT private FROM projects WHERE project_id = ?1",
      params![id],
      |r| r.get::<_, bool>(0),
    ).optional()?.unwrap_or(false))
  }

  /// Padrão global de privacidade: quando ativo, tarefas sem projeto ficam invisíveis via MCP e
  /// novos projetos nascem privados por padrão.
  pub fn private_by_default(&self) -> anyhow::Result<bool> {
    Ok(self.get_meta(META_PRIVATE_DEFAULT)?.as_deref() == Some("1"))
  }

  pub fn private_by_default_with_clock(&self) -> anyhow::Result<(bool, Option<String>)> {
    Ok((self.private_by_default()?, self.get_meta(META_PRIVATE_DEFAULT_CLOCK)?))
  }

  pub fn set_private_by_default(&self, enabled: bool) -> anyhow::Result<()> {
    let val = if enabled { "1" } else { "0" };
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let clock = self.tick_clock()?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_PRIVATE_DEFAULT, val],
    )?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_PRIVATE_DEFAULT_CLOCK, clock],
    )?;
    tx.commit()?;
    Ok(())
  }

  /// Valor e relógio de uma configuração sincronizada; `None` se nunca foi mudada.
  pub fn synced_setting(&self, key: &str) -> anyhow::Result<Option<(String, String)>> {
    Ok(self.get_meta(key)?.zip(self.get_meta(&setting_clock_key(key))?))
  }

  fn set_synced_setting(&self, key: &str, value: &str) -> anyhow::Result<()> {
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let clock = self.tick_clock()?;
    write_synced_setting(&tx, key, value, &clock)?;
    tx.commit()?;
    Ok(())
  }

  /// Limite do carrinho; `None` (padrão) quando está desligado.
  pub fn cart_limit(&self) -> anyhow::Result<Option<i64>> {
    Ok(self.get_meta(META_CART_LIMIT)?.filter(|v| is_valid_setting(META_CART_LIMIT, v)).and_then(|v| v.parse().ok()))
  }

  pub fn set_cart_limit(&self, limit: Option<i64>) -> anyhow::Result<()> {
    let value = limit.map_or(SETTING_OFF.to_string(), |n| n.to_string());
    if !is_valid_setting(META_CART_LIMIT, &value) {
      bail!("O limite do carrinho vai de {} a {}", CART_LIMIT_RANGE.start(), CART_LIMIT_RANGE.end());
    }
    self.set_synced_setting(META_CART_LIMIT, &value)
  }

  pub fn review_weeks(&self) -> anyhow::Result<i64> {
    Ok(self.get_meta(META_REVIEW_WEEKS)?.filter(|v| is_valid_setting(META_REVIEW_WEEKS, v))
      .and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_REVIEW_WEEKS))
  }

  pub fn set_review_weeks(&self, weeks: i64) -> anyhow::Result<()> {
    let value = weeks.to_string();
    if !is_valid_setting(META_REVIEW_WEEKS, &value) {
      bail!("O prazo da revisão vai de {} a {} semanas", REVIEW_WEEKS_RANGE.start(), REVIEW_WEEKS_RANGE.end());
    }
    self.set_synced_setting(META_REVIEW_WEEKS, &value)
  }

  /// Tarefas da estante sem mudança há `review_weeks` semanas, de qualquer autor, da mais antiga para
  /// a mais nova. Diárias e periódicas ficam de fora.
  pub fn review_tasks(&self, today: NaiveDate) -> anyhow::Result<Vec<Task>> {
    let min_days = self.review_weeks()? * 7;
    let mut tasks = self.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?;
    tasks.retain(|t| {
      t.status == Status::Shelf && !t.daily && t.repeat_every_days.is_none() && t.idle_days(today) >= min_days
    });
    tasks.sort_by(|a, b| (&a.updated_at, a.id).cmp(&(&b.updated_at, b.id)));
    Ok(tasks)
  }

  /// Quantas tarefas o aviso de revisão anuncia: zero se a última começou há 7 dias ou menos. Uma data
  /// no futuro (relógio errado em outro aparelho) não esconde o aviso.
  pub fn review_notice(&self, today: NaiveDate) -> anyhow::Result<usize> {
    let recent = self.get_meta(META_LAST_REVIEW)?
      .and_then(|s| NaiveDate::parse_from_str(&s, DATE_FORMAT).ok())
      .is_some_and(|last| (0..=REVIEW_NOTICE_DAYS).contains(&(today - last).num_days()));
    if recent { Ok(0) } else { Ok(self.review_tasks(today)?.len()) }
  }

  /// Começa uma revisão e devolve o que rever. Sem nada para rever, não conta como revisão.
  pub fn start_review(&self, today: NaiveDate) -> anyhow::Result<Vec<Task>> {
    let tasks = self.review_tasks(today)?;
    if !tasks.is_empty() {
      self.set_synced_setting(META_LAST_REVIEW, &today.format(DATE_FORMAT).to_string())?;
    }
    Ok(tasks)
  }

  /// "Manter na estante": conta como mudança, então a tarefa sai da revisão também no outro aparelho.
  pub fn keep_on_shelf(&self, id: i64) -> anyhow::Result<()> {
    if self.get_task(id)?.status != Status::Shelf {
      bail!("Tarefa #{id} não está na estante");
    }
    self.conn.execute("UPDATE tasks SET updated_at = DATETIME('now', 'localtime') WHERE task_id = ?1", params![id])?;
    Ok(())
  }

  /// Tempo de vida das tarefas no carrinho; `None` (padrão) quando está desligado.
  pub fn cart_lifetime(&self) -> anyhow::Result<Option<CartLifetime>> {
    let days = self.get_meta(META_CART_LIFETIME)?
      .filter(|v| is_valid_setting(META_CART_LIFETIME, v)).and_then(|v| v.parse().ok());
    let since = self.get_meta(META_CARTED_AT_SINCE)?
      .and_then(|s| NaiveDate::parse_from_str(&s, DATE_FORMAT).ok()).unwrap_or_else(crate::dates::today);
    Ok(days.map(|days| CartLifetime { days, since }))
  }

  pub fn set_cart_lifetime(&self, days: Option<i64>) -> anyhow::Result<()> {
    let value = days.map_or(SETTING_OFF.to_string(), |n| n.to_string());
    if !is_valid_setting(META_CART_LIFETIME, &value) {
      bail!("O tempo de vida no carrinho vai de {} a {} dias", CART_LIFETIME_RANGE.start(), CART_LIFETIME_RANGE.end());
    }
    self.set_synced_setting(META_CART_LIFETIME, &value)
  }

  pub fn cart_auto_return(&self) -> anyhow::Result<bool> {
    Ok(self.get_meta(META_CART_AUTO_RETURN)?.as_deref() == Some(SETTING_ON))
  }

  pub fn set_cart_auto_return(&self, enabled: bool) -> anyhow::Result<()> {
    self.set_synced_setting(META_CART_AUTO_RETURN, if enabled { SETTING_ON } else { SETTING_OFF })
  }

  /// Ids das tarefas que passaram do tempo de vida, de qualquer autor.
  pub fn expired_tasks(&self, today: NaiveDate) -> anyhow::Result<Vec<i64>> {
    let Some(lifetime) = self.cart_lifetime()? else { return Ok(Vec::new()) };
    let tasks = self.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?;
    Ok(tasks.iter().filter(|t| lifetime.expired_days(t, today).is_some()).map(|t| t.id).collect())
  }

  pub fn cart_usage(&self) -> anyhow::Result<CartUsage> {
    let count = self.conn.query_row(
      &format!("SELECT COUNT(*) FROM tasks WHERE {COUNTS_IN_CART}"), [], |r| r.get(0),
    )?;
    Ok(CartUsage { count, limit: self.cart_limit()? })
  }

  /// A tarefa mais antiga (id e título) que pode voltar à estante para abrir espaço para `entered`, que
  /// acabou de entrar no carrinho. `None` se o carrinho cabe no limite ou se `entered` não conta para ele.
  pub fn cart_overflow(&self, entered: i64) -> anyhow::Result<Option<(CartUsage, i64, String)>> {
    let usage = self.cart_usage()?;
    if !usage.is_over() {
      return Ok(None);
    }
    Ok(self.conn.query_row(
      &format!(
        "SELECT task_id, task_title FROM tasks WHERE {COUNTS_IN_CART} AND task_id <> ?1
          AND EXISTS (SELECT 1 FROM tasks WHERE {COUNTS_IN_CART} AND task_id = ?1)
          ORDER BY created_at ASC, task_id ASC LIMIT 1"
      ),
      params![entered], |r| Ok((usage, r.get(0)?, r.get(1)?)),
    ).optional()?)
  }

  /// Apaga o projeto; as tarefas ficam sem projeto (ON DELETE SET NULL) e as pastas são desvinculadas.
  pub fn delete_project(&self, id: i64) -> anyhow::Result<()> {
    self.conn.execute("DELETE FROM projects WHERE project_id = ?1", params![id])?;
    Ok(())
  }

  /// Vincula uma pasta (já normalizada). Retorna `false` se ela já era deste projeto.
  pub fn link_folder(&self, project_id: i64, folder: &str) -> anyhow::Result<bool> {
    let owner: Option<(i64, String)> = self.conn.query_row(
      "SELECT f.project_id, p.project_name FROM project_folders f
        JOIN projects p ON p.project_id = f.project_id WHERE f.folder_path = ?1",
      params![folder], |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional()?;

    match owner {
      Some((id, _)) if id == project_id => Ok(false),
      Some((_, name)) => bail!("A pasta '{folder}' já está vinculada ao projeto '{name}'"),
      None => {
        self.conn.execute(
          "INSERT INTO project_folders (project_id, folder_path) VALUES (?1, ?2)",
          params![project_id, folder],
        )?;
        // Sessões sem projeto que já rodavam nessa pasta passam a ser do projeto.
        self.conn.execute(
          "UPDATE agent_sessions SET project_id = ?1
            WHERE project_id IS NULL AND (cwd = ?2 OR substr(cwd, 1, length(?2) + 1) = ?2 || '/')",
          params![project_id, folder],
        )?;
        Ok(true)
      }
    }
  }

  pub fn unlink_folder(&self, folder: &str) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM project_folders WHERE folder_path = ?1", params![folder])?;
    if rows == 0 {
      bail!("A pasta '{folder}' não está vinculada a nenhum projeto");
    }
    Ok(())
  }

  /// Todas as pastas vinculadas: (caminho normalizado, project_id).
  pub fn get_folders(&self) -> anyhow::Result<Vec<(String, i64)>> {
    let mut stmt = self.conn.prepare("SELECT folder_path, project_id FROM project_folders ORDER BY folder_path")?;
    let folders = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(folders)
  }

  /// Projeto da pasta vinculada mais específica que contém `cwd` (já normalizado).
  pub fn project_for_path(&self, cwd: &str) -> anyhow::Result<Option<i64>> {
    Ok(crate::paths::most_specific(cwd, &self.get_folders()?).copied())
  }

  // ---------- Metadados ----------

  // ---------- Auditoria das ações dos agentes ----------

  /// Registra uma chamada de ferramenta do MCP que altera (ou tentou alterar) dados.
  /// Também apaga o que passou de `AUDIT_RETENTION_DAYS`.
  pub fn log_agent_action(&self, agent: &str, tool: &str, task_id: Option<i64>, summary: &str, ok: bool) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO agent_actions (agent, tool, task_id, summary, ok) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![agent, tool, task_id, summary, ok],
    ).context("Fail to log agent action")?;
    self.conn.execute(
      "DELETE FROM agent_actions WHERE at < DATETIME('now', 'localtime', ?1)",
      params![format!("-{AUDIT_RETENTION_DAYS} days")],
    )?;
    Ok(())
  }

  /// Ações mais recentes primeiro. `agent` é o nome do autor (ex.: `agent:claude-code`).
  pub fn get_agent_actions(&self, agent: Option<&str>, limit: i64) -> anyhow::Result<Vec<AgentAction>> {
    let mut stmt = self.conn.prepare(
      "SELECT agent_action_id, at, agent, tool, task_id, summary, ok FROM agent_actions
        WHERE (?1 IS NULL OR agent = ?1)
        ORDER BY agent_action_id DESC LIMIT ?2"
    )?;
    let rows = stmt.query_map(params![agent, limit], |row| {
      Ok(AgentAction {
        id: row.get(0)?, at: row.get(1)?, agent: row.get(2)?, tool: row.get(3)?,
        task_id: row.get(4)?, summary: row.get(5)?, ok: row.get(6)?,
      })
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
  }

  /// Quantas chamadas bem-sucedidas de `tool` o agente fez na última hora (limite de uso).
  pub fn count_recent_agent_actions(&self, agent: &str, tool: &str) -> anyhow::Result<i64> {
    Ok(self.conn.query_row(
      "SELECT COUNT(*) FROM agent_actions
        WHERE agent = ?1 AND tool = ?2 AND ok = 1 AND at >= DATETIME('now', 'localtime', '-1 hour')",
      params![agent, tool], |r| r.get(0),
    )?)
  }

  /// Sugestões deste agente ainda sem resposta do usuário.
  pub fn count_pending_suggestions_by(&self, created_by: &str) -> anyhow::Result<i64> {
    Ok(self.conn.query_row(
      "SELECT COUNT(*) FROM suggestions WHERE created_by = ?1 AND state = 'PENDING'",
      params![created_by], |r| r.get(0),
    )?)
  }

  pub fn get_meta(&self, key: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = ?1", params![key], |r| r.get(0)).optional()?)
  }

  pub fn set_meta(&self, key: &str, value: &str) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![key, value],
    )?;
    Ok(())
  }

  // ---------- Sessões de agentes ----------

  pub fn upsert_session(
    &self,
    session_id: &str,
    agent: &str,
    project_id: Option<i64>,
    cwd: &str,
    state: SessionState,
  ) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO agent_sessions (session_id, agent, project_id, cwd, state) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(session_id) DO UPDATE SET
          agent = excluded.agent,
          project_id = excluded.project_id,
          cwd = excluded.cwd,
          state = excluded.state,
          last_seen_at = DATETIME('now', 'localtime')",
      params![session_id, agent, project_id, cwd, state.as_str()],
    )?;
    self.record_period(session_id);
    Ok(())
  }

  /// Tempo dos agentes nos gráficos. Uma falha aqui não impede o registro da sessão.
  fn record_period(&self, session_id: &str) {
    let _ = crate::periods::record(self, session_id, crate::dates::now());
  }

  pub fn end_session(&self, session_id: &str) -> anyhow::Result<()> {
    self.conn.execute(
      "UPDATE agent_sessions SET state = 'ENDED', last_seen_at = DATETIME('now', 'localtime') WHERE session_id = ?1",
      params![session_id],
    )?;
    self.record_period(session_id);
    Ok(())
  }

  pub fn session_started_at(&self, session_id: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row(
      "SELECT started_at FROM agent_sessions WHERE session_id = ?1", params![session_id], |r| r.get(0),
    ).optional()?.flatten())
  }

  /// Esta sessão já recebeu esta versão da resposta (`decided_at`)?
  pub fn was_decision_delivered(&self, session_id: &str, decision_id: i64, decided_at: &str) -> anyhow::Result<bool> {
    Ok(self.conn.query_row(
      "SELECT EXISTS(SELECT 1 FROM decision_deliveries WHERE session_id = ?1 AND decision_id = ?2 AND decided_at = ?3)",
      params![session_id, decision_id, decided_at], |r| r.get(0),
    )?)
  }

  /// Remove sessões encerradas há mais de `days` dias, para a tabela não crescer sem limite, e com
  /// elas o registro das respostas entregues.
  pub fn prune_sessions(&self, days: u32) -> anyhow::Result<()> {
    self.conn.execute(
      "DELETE FROM agent_sessions WHERE state = 'ENDED'
        AND last_seen_at < DATETIME('now', 'localtime', ?1)",
      params![format!("-{days} days")],
    )?;
    // O prazo também protege a sessão que o `ping` ainda não registrou.
    self.conn.execute(
      "DELETE FROM decision_deliveries WHERE delivered_at < DATETIME('now', 'localtime', ?1)
        AND session_id NOT IN (SELECT session_id FROM agent_sessions)",
      params![format!("-{days} days")],
    )?;
    Ok(())
  }

  /// Sessões da mais recente para a mais antiga.
  pub fn get_sessions(&self) -> anyhow::Result<Vec<Session>> {
    let mut stmt = self.conn.prepare(
      "SELECT s.session_id, s.agent, p.project_name, s.cwd, s.state, s.started_at, s.last_seen_at,
          s.task_id, t.task_title, p.active_window_minutes, s.remote_url
        FROM agent_sessions s
          LEFT JOIN projects p ON p.project_id = s.project_id
          LEFT JOIN tasks t ON t.task_id = s.task_id
        ORDER BY s.last_seen_at DESC"
    )?;
    let sessions = stmt.query_map([], |row| {
      Ok(Session {
        session_id: row.get(0)?,
        agent: row.get(1)?,
        project_name: row.get(2)?,
        cwd: row.get(3)?,
        state: SessionState::parse(&row.get::<_, String>(4)?)?,
        started_at: row.get(5)?,
        last_seen_at: row.get(6)?,
        task_id: row.get(7)?,
        task_title: row.get(8)?,
        project_window: row.get(9)?,
        remote_url: row.get(10)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(sessions)
  }

  /// Sessão aberta (não encerrada) mais recente de um agente numa pasta, ignorando as
  /// sessões próprias dos servidores MCP. Usada para o MCP achar a sessão registrada pelos hooks.
  pub fn find_open_session(&self, agent: &str, cwd: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row(
      "SELECT session_id FROM agent_sessions
        WHERE agent = ?1 AND cwd = ?2 AND state <> 'ENDED' AND session_id NOT LIKE 'mcp:%'
        ORDER BY last_seen_at DESC LIMIT 1",
      params![agent, cwd], |r| r.get(0),
    ).optional()?)
  }

  /// Sinal de vida implícito (ex.: uma chamada MCP): marca a sessão como trabalhando agora.
  pub fn touch_session(&self, session_id: &str) -> anyhow::Result<()> {
    self.conn.execute(
      "UPDATE agent_sessions SET state = 'WORKING', last_seen_at = DATETIME('now', 'localtime') WHERE session_id = ?1",
      params![session_id],
    )?;
    self.record_period(session_id);
    Ok(())
  }

  /// Guarda o link da sessão no controle remoto nativo do agente.
  pub fn set_session_remote_url(&self, session_id: &str, url: Option<&str>) -> anyhow::Result<()> {
    self.conn.execute("UPDATE agent_sessions SET remote_url = ?1 WHERE session_id = ?2", params![url, session_id])?;
    Ok(())
  }

  /// Liga (ou desliga, com `None`) a sessão à tarefa em que ela está trabalhando.
  pub fn set_session_task(&self, session_id: &str, task_id: Option<i64>) -> anyhow::Result<()> {
    let rows = self.conn.execute(
      "UPDATE agent_sessions SET task_id = ?1 WHERE session_id = ?2",
      params![task_id, session_id],
    )?;
    if rows == 0 {
      bail!("Sessão '{session_id}' não encontrada");
    }
    Ok(())
  }

  // ---------- Sugestões ----------

  pub fn add_suggestion(
    &self,
    task_id: i64,
    created_by: &str,
    action: SuggestionAction,
    payload: &serde_json::Value,
    reason: Option<&str>,
  ) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO suggestions (task_id, created_by, action, payload, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![task_id, created_by, action.as_str(), payload.to_string(), reason],
    ).context("Fail to insert suggestion")?;
    Ok(self.conn.last_insert_rowid())
  }

  /// Sugestões, das mais antigas para as mais novas; `only_pending` esconde as já resolvidas.
  pub fn get_suggestions(&self, only_pending: bool) -> anyhow::Result<Vec<Suggestion>> {
    let mut stmt = self.conn.prepare(
      "SELECT s.suggestion_id, s.task_id, t.task_title, s.created_by, s.action, s.payload, s.reason,
          s.state, s.created_at, t.project_id, s.rejection_reason
        FROM suggestions s JOIN tasks t ON t.task_id = s.task_id
        WHERE (?1 = 0 OR s.state = 'PENDING')
        ORDER BY s.suggestion_id ASC"
    )?;
    let suggestions = stmt.query_map(params![only_pending], |row| {
      Ok(Suggestion {
        id: row.get(0)?,
        task_id: row.get(1)?,
        task_title: row.get(2)?,
        created_by: row.get(3)?,
        action: SuggestionAction::parse(&row.get::<_, String>(4)?)?,
        payload: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or(serde_json::Value::Null),
        reason: row.get(6)?,
        state: SuggestionState::parse(&row.get::<_, String>(7)?)?,
        created_at: row.get(8)?,
        project_id: row.get(9)?,
        rejection_reason: row.get(10)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(suggestions)
  }

  pub fn get_suggestion(&self, id: i64) -> anyhow::Result<Suggestion> {
    self.get_suggestions(false)?.into_iter().find(|s| s.id == id)
      .with_context(|| format!("Sugestão #{id} não encontrada (veja `arca suggestions`)"))
  }

  /// `rejection_reason` só faz sentido com `Rejected`; nas outras fica `None`.
  pub fn resolve_suggestion(&self, id: i64, state: SuggestionState, rejection_reason: Option<&str>) -> anyhow::Result<()> {
    self.conn.execute(
      "UPDATE suggestions SET state = ?1, resolved_at = DATETIME('now', 'localtime'), rejection_reason = ?3
        WHERE suggestion_id = ?2",
      params![state.as_str(), id, rejection_reason],
    )?;
    Ok(())
  }

  pub fn count_pending_suggestions(&self) -> anyhow::Result<u32> {
    Ok(self.conn.query_row("SELECT COUNT(*) FROM suggestions WHERE state = 'PENDING'", [], |r| r.get(0))?)
  }

  // ---------- Aniversários ----------

  pub fn get_birthdays(&self) -> anyhow::Result<Vec<Birthday>> {
    let mut stmt = self.conn.prepare(
      &format!("{BIRTHDAY_SELECT} ORDER BY birth_month ASC, birth_day ASC, person_name ASC, birthday_id ASC"),
    )?;
    let rows = stmt.query_map([], birthday_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }

  pub fn get_birthday(&self, id: i64) -> anyhow::Result<Birthday> {
    self.conn.query_row(
      &format!("{BIRTHDAY_SELECT} WHERE birthday_id = ?1"),
      params![id],
      birthday_from_row,
    )
    .optional()?
    .with_context(|| format!("Aniversário #{id} não encontrado"))
  }

  pub fn add_birthday(&self, b: NewBirthday) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO birthdays (person_name, group_name, birth_month, birth_day, birth_year, note)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![b.name, b.group, b.month, b.day, b.year, b.note],
    ).context("Fail to insert birthday")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_birthday(&self, id: i64, edit: BirthdayEdit) -> anyhow::Result<()> {
    let (set_year, year) = match edit.year {
      Some(value) => (true, value),
      None => (false, None),
    };
    let (set_note, note) = match edit.note {
      Some(value) => (true, value),
      None => (false, None),
    };
    let rows = self.conn.execute(
      "UPDATE birthdays SET
        person_name = COALESCE(?1, person_name),
        group_name = COALESCE(?2, group_name),
        birth_month = COALESCE(?3, birth_month),
        birth_day = COALESCE(?4, birth_day),
        birth_year = CASE WHEN ?5 THEN ?6 ELSE birth_year END,
        note = CASE WHEN ?7 THEN ?8 ELSE note END
      WHERE birthday_id = ?9",
      params![edit.name, edit.group, edit.month, edit.day, set_year, year, set_note, note, id],
    ).context("Fail to update birthday")?;
    if rows == 0 {
      bail!("Aniversário #{id} não encontrado");
    }
    Ok(())
  }

  pub fn delete_birthday(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM birthdays WHERE birthday_id = ?1", params![id])
      .context("Fail to delete birthday")?;
    if rows == 0 {
      bail!("Aniversário #{id} não encontrado");
    }
    Ok(())
  }

  // ---------- Datas acompanhadas ----------

  pub fn get_tracked_dates(&self, project_id: Option<i64>) -> anyhow::Result<Vec<TrackedDate>> {
    let sql = format!(
      "{TRACKED_DATE_SELECT} WHERE (?1 IS NULL OR d.project_id = ?1) ORDER BY d.target_date ASC, d.title ASC, d.date_id ASC"
    );
    let mut stmt = self.conn.prepare(&sql)?;
    let rows = stmt.query_map(params![project_id], tracked_date_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }

  pub fn get_tracked_date(&self, id: i64) -> anyhow::Result<TrackedDate> {
    self.conn.query_row(
      &format!("{TRACKED_DATE_SELECT} WHERE d.date_id = ?1"),
      params![id],
      tracked_date_from_row,
    )
    .optional()?
    .with_context(|| format!("Data #{id} não encontrada"))
  }

  pub fn add_tracked_date(&self, item: NewTrackedDate) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO tracked_dates (title, target_date, project_id, note) VALUES (?1, ?2, ?3, ?4)",
      params![item.title, date_to_sql(Some(item.target_date)), item.project_id, item.note],
    ).context("Fail to insert tracked date")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_tracked_date(&self, id: i64, edit: TrackedDateEdit) -> anyhow::Result<()> {
    let (set_project, project) = match edit.project_id {
      Some(value) => (true, value),
      None => (false, None),
    };
    let (set_note, note) = match edit.note {
      Some(value) => (true, value),
      None => (false, None),
    };
    let rows = self.conn.execute(
      "UPDATE tracked_dates SET
        title = COALESCE(?1, title),
        target_date = COALESCE(?2, target_date),
        project_id = CASE WHEN ?3 THEN ?4 ELSE project_id END,
        note = CASE WHEN ?5 THEN ?6 ELSE note END
      WHERE date_id = ?7",
      params![
        edit.title,
        date_to_sql(edit.target_date),
        set_project,
        project,
        set_note,
        note,
        id,
      ],
    ).context("Fail to update tracked date")?;
    if rows == 0 {
      bail!("Data #{id} não encontrada");
    }
    Ok(())
  }

  pub fn delete_tracked_date(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM tracked_dates WHERE date_id = ?1", params![id])
      .context("Fail to delete tracked date")?;
    if rows == 0 {
      bail!("Data #{id} não encontrada");
    }
    Ok(())
  }
}

const BIRTHDAY_SELECT: &str = "SELECT birthday_id, person_name, group_name, birth_month, birth_day, birth_year, note, created_at
  FROM birthdays";

fn birthday_from_row(row: &Row) -> rusqlite::Result<Birthday> {
  Ok(Birthday {
    id: row.get(0)?,
    name: row.get(1)?,
    group: row.get(2)?,
    month: row.get(3)?,
    day: row.get(4)?,
    year: row.get(5)?,
    note: row.get(6)?,
    created_at: row.get(7)?,
  })
}

const TRACKED_DATE_SELECT: &str = "SELECT d.date_id, d.title, d.target_date, d.project_id, p.project_name, d.note, d.created_at
  FROM tracked_dates d LEFT JOIN projects p ON p.project_id = d.project_id";

fn tracked_date_from_row(row: &Row) -> rusqlite::Result<TrackedDate> {
  let raw_date: String = row.get(2)?;
  let target_date = parse_date_column(Some(raw_date))
    .ok_or_else(|| rusqlite::Error::InvalidColumnType(2, "target_date".into(), rusqlite::types::Type::Text))?;
  Ok(TrackedDate {
    id: row.get(0)?,
    title: row.get(1)?,
    target_date,
    project_id: row.get(3)?,
    project_name: row.get(4)?,
    note: row.get(5)?,
    created_at: row.get(6)?,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, DATE_FORMAT).unwrap()
  }

  fn add(db: &Database, title: &str, daily: bool) -> i64 {
    db.add_task(NewTask {
      title, daily, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
    }).unwrap()
  }

  fn set_done_at(db: &Database, id: i64, done_at: &str) {
    db.conn().execute("UPDATE tasks SET task_status = 'DONE', done_at = ?1 WHERE task_id = ?2", params![done_at, id]).unwrap();
  }

  #[test]
  fn rollover_archives_and_resets_dailies() {
    let db = Database::open_in_memory().unwrap();
    let daily = add(&db, "Ler 10 páginas", true);
    let once = add(&db, "Comprar café", false);
    let today_done = add(&db, "Feita hoje", false);
    let pending = add(&db, "Pendente", false);

    set_done_at(&db, daily, "2026-10-26 09:00:00");
    set_done_at(&db, once, "2026-10-27 18:30:00");
    set_done_at(&db, today_done, "2026-10-29 08:00:00");

    // Fim de semana sem usar: a virada só roda hoje, mas o histórico guarda o dia da conclusão.
    assert!(db.rollover_if_needed(d("2026-10-29")).unwrap());
    assert!(!db.rollover_if_needed(d("2026-10-29")).unwrap());

    let daily_task = db.get_task(daily).unwrap();
    assert_eq!(daily_task.status, Status::Cart);
    assert!(daily_task.done_at.is_none());
    assert!(db.get_task(once).is_err());
    assert_eq!(db.get_task(today_done).unwrap().status, Status::Done);
    assert_eq!(db.get_task(pending).unwrap().status, Status::Cart);

    let history = db.get_history().unwrap();
    let rows: Vec<(&str, &str)> = history.iter().map(|h| (h.title.as_str(), h.date.as_str())).collect();
    assert_eq!(rows, vec![("Ler 10 páginas", "2026-10-26 09:00:00"), ("Comprar café", "2026-10-27 18:30:00")]);
    assert_eq!(db.get_meta(META_LAST_ROLLOVER).unwrap().as_deref(), Some("2026-10-29"));
  }

  #[test]
  fn opens_database_migrated_by_a_newer_version() {
    let dir = std::env::temp_dir().join(format!("arca-ahead-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ahead.db");
    let _ = std::fs::remove_file(&path);
    Database::init(&path).unwrap().add_task(NewTask {
      title: "antes", daily: false, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
    }).unwrap();

    // Uma versão futura acrescentou uma coluna e avançou o user_version.
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("ALTER TABLE tasks ADD COLUMN futuro TEXT; PRAGMA user_version = 999;").unwrap();
    drop(conn);

    let db = Database::init(&path).unwrap();
    assert_eq!(db.get_tasks(TaskFilter::default()).unwrap()[0].title, "antes");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn agent_actions_are_logged_counted_and_pruned() {
    let db = Database::open_in_memory().unwrap();
    db.log_agent_action("agent:claude-code", "add_task", Some(1), "criou", true).unwrap();
    db.log_agent_action("agent:claude-code", "add_task", None, "recusada", false).unwrap();
    db.log_agent_action("agent:outro", "add_task", Some(2), "criou", true).unwrap();

    assert_eq!(db.count_recent_agent_actions("agent:claude-code", "add_task").unwrap(), 1);
    assert_eq!(db.get_agent_actions(None, 10).unwrap().len(), 3);
    let mine = db.get_agent_actions(Some("agent:claude-code"), 10).unwrap();
    assert_eq!(mine.len(), 2);
    assert!(!mine[0].ok, "a mais recente vem primeiro");

    db.conn.execute("UPDATE agent_actions SET at = DATETIME('now', 'localtime', '-91 days') WHERE agent = 'agent:outro'", []).unwrap();
    db.log_agent_action("agent:claude-code", "done_task", Some(1), "x", true).unwrap();
    assert_eq!(db.get_agent_actions(None, 10).unwrap().len(), 3, "o registro de 91 dias foi apagado");
  }

  #[cfg(unix)]
  #[test]
  fn database_file_is_private_on_unix() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("arca-perm-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("perm.db");
    let _ = std::fs::remove_file(&path);
    Database::init(&path).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn status_snapshot_follows_every_task_write() {
    let db = Database::open_in_memory().unwrap();
    let today: String = db.conn().query_row("SELECT DATE('now', 'localtime')", [], |r| r.get(0)).unwrap();
    let snapshot = |db: &Database| db.get_status_snapshots().unwrap();

    // A migration já grava a foto de hoje, mesmo com o banco vazio.
    assert_eq!(snapshot(&db), vec![(today.clone(), 0, 0)]);

    let a = add(&db, "No carrinho", false);
    let b = add(&db, "Também", false);
    assert_eq!(snapshot(&db), vec![(today.clone(), 0, 2)]);

    db.change_task_status(a, Status::Shelf).unwrap();
    assert_eq!(snapshot(&db), vec![(today.clone(), 1, 1)]);

    db.change_task_status(b, Status::Done).unwrap();
    assert_eq!(snapshot(&db), vec![(today.clone(), 1, 0)]);

    db.delete_task(a).unwrap();
    assert_eq!(snapshot(&db), vec![(today.clone(), 0, 0)]);
  }

  #[test]
  fn status_changes_keep_done_at_consistent() {
    let db = Database::open_in_memory().unwrap();
    let id = add(&db, "Tarefa", false);

    db.change_task_status(id, Status::Done).unwrap();
    let first = db.get_task(id).unwrap().done_at;
    assert!(first.is_some());

    db.conn().execute("UPDATE tasks SET done_at = '2026-01-01 00:00:00' WHERE task_id = ?1", params![id]).unwrap();
    db.change_task_status(id, Status::Done).unwrap();
    assert_eq!(db.get_task(id).unwrap().done_at.as_deref(), Some("2026-01-01 00:00:00"));

    db.change_task_status(id, Status::Shelf).unwrap();
    assert!(db.get_task(id).unwrap().done_at.is_none());

    assert!(db.change_task_status(999, Status::Done).is_err());
  }

  #[test]
  fn edit_sets_and_clears_due_and_project() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    let id = add(&db, "Tarefa", false);

    db.edit_task(id, TaskEdit { due_date: Some(Some(d("2026-11-05"))), project_id: Some(Some(project)), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!(task.due_date, Some(d("2026-11-05")));
    assert_eq!(task.project_name.as_deref(), Some("arca"));

    db.edit_task(id, TaskEdit { title: Some("Novo título"), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!(task.title, "Novo título");
    assert_eq!(task.due_date, Some(d("2026-11-05")));

    db.edit_task(id, TaskEdit { due_date: Some(None), ..Default::default() }).unwrap();
    assert_eq!(db.get_task(id).unwrap().due_date, None);
  }

  #[test]
  fn deleting_project_keeps_tasks() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    db.link_folder(project, "c:/root_lab/arca").unwrap();
    let id = db.add_task(NewTask {
      title: "x", daily: false, status: Status::Shelf, due_date: None, project_id: Some(project), created_by: USER, ..Default::default()
    }).unwrap();

    db.delete_project(project).unwrap();
    assert_eq!(db.get_task(id).unwrap().project_id, None);
    assert!(db.get_folders().unwrap().is_empty());
  }

  #[test]
  fn resolves_project_by_most_specific_folder() {
    let db = Database::open_in_memory().unwrap();
    let lab = db.add_project("lab", Policy::Own).unwrap();
    let arca = db.add_project("arca", Policy::All).unwrap();
    db.link_folder(lab, "c:/root_lab").unwrap();
    db.link_folder(arca, "c:/root_lab/arca4agents").unwrap();

    assert_eq!(db.project_for_path("c:/root_lab/arca4agents/src").unwrap(), Some(arca));
    assert_eq!(db.project_for_path("c:/root_lab/outro").unwrap(), Some(lab));
    assert_eq!(db.project_for_path("d:/x").unwrap(), None);

    assert!(!db.link_folder(arca, "c:/root_lab/arca4agents").unwrap());
    assert!(db.link_folder(lab, "c:/root_lab/arca4agents").is_err());
  }

  #[test]
  fn filters_by_author() {
    let db = Database::open_in_memory().unwrap();
    add(&db, "do usuário", false);
    db.add_task(NewTask {
      title: "do agente", daily: false, status: Status::Shelf, due_date: None, project_id: None, created_by: "agent:claude-code", ..Default::default()
    }).unwrap();

    let titles = |authors| -> Vec<String> {
      db.get_tasks(TaskFilter { project_id: None, authors }).unwrap().into_iter().map(|t| t.title).collect()
    };
    assert_eq!(titles(Authors::User), vec!["do usuário"]);
    assert_eq!(titles(Authors::Agents), vec!["do agente"]);
    assert_eq!(titles(Authors::All), vec!["do usuário", "do agente"]);
  }

  #[test]
  fn hooks_keep_the_session_task_link() {
    let db = Database::open_in_memory().unwrap();
    let id = add(&db, "Tarefa", false);
    db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Working).unwrap();
    db.upsert_session("mcp:claude-code:1", "claude-code", None, "c:/x", SessionState::Working).unwrap();

    assert_eq!(db.find_open_session("claude-code", "c:/x").unwrap().as_deref(), Some("s1"));
    assert_eq!(db.find_open_session("claude-code", "c:/y").unwrap(), None);

    db.set_session_task("s1", Some(id)).unwrap();
    db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Waiting).unwrap();
    let session = db.get_sessions().unwrap().into_iter().find(|s| s.session_id == "s1").unwrap();
    assert_eq!(session.task_title.as_deref(), Some("Tarefa"));

    db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Ended).unwrap();
    assert_eq!(db.find_open_session("claude-code", "c:/x").unwrap(), None);
    assert!(db.set_session_task("nao-existe", None).is_err());
  }

  #[test]
  fn suggestions_are_listed_and_resolved() {
    let db = Database::open_in_memory().unwrap();
    let id = add(&db, "Tarefa", false);
    let s = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Move, &serde_json::json!({"to": "SHELF"}), Some("parada")).unwrap();
    assert_eq!(db.count_pending_suggestions().unwrap(), 1);
    assert_eq!(db.get_suggestion(s).unwrap().payload["to"], "SHELF");

    db.resolve_suggestion(s, SuggestionState::Rejected, None).unwrap();
    assert_eq!(db.count_pending_suggestions().unwrap(), 0);
    assert!(db.get_suggestions(true).unwrap().is_empty());
    assert_eq!(db.get_suggestions(false).unwrap()[0].state, SuggestionState::Rejected);

    // Apagar a tarefa leva junto as sugestões dela.
    db.delete_task(id).unwrap();
    assert!(db.get_suggestions(false).unwrap().is_empty());
  }

  #[test]
  fn session_upsert_updates_state() {
    let db = Database::open_in_memory().unwrap();
    db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Working).unwrap();
    db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Waiting).unwrap();
    let sessions = db.get_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].state, SessionState::Waiting);
  }

  #[test]
  fn birthday_crud_works() {
    let db = Database::open_in_memory().unwrap();
    let id = db.add_birthday(NewBirthday {
      name: "Ana",
      group: "Família",
      month: 3,
      day: 15,
      year: Some(1995),
      note: Some("gosta de livros"),
    }).unwrap();

    let b = db.get_birthday(id).unwrap();
    assert_eq!(b.name, "Ana");
    assert_eq!(b.group, "Família");
    assert_eq!((b.month, b.day, b.year), (3, 15, Some(1995)));
    assert_eq!(b.note.as_deref(), Some("gosta de livros"));

    db.edit_birthday(id, BirthdayEdit {
      group: Some("Amigos"),
      year: Some(None),
      note: Some(None),
      ..Default::default()
    }).unwrap();
    let b = db.get_birthday(id).unwrap();
    assert_eq!(b.group, "Amigos");
    assert_eq!(b.year, None);
    assert_eq!(b.note, None);
    assert_eq!(db.get_birthdays().unwrap().len(), 1);

    db.delete_birthday(id).unwrap();
    assert!(db.get_birthday(id).is_err());
    assert!(db.get_birthdays().unwrap().is_empty());
  }

  #[test]
  fn dailies_are_ordered_first_in_get_tasks() {
    let db = Database::open_in_memory().unwrap();
    let first = add(&db, "Comum 1", false);
    let daily_a = add(&db, "Diária A", true);
    let second = add(&db, "Comum 2", false);
    let daily_b = add(&db, "Diária B", true);

    let ids: Vec<i64> = db.get_tasks(TaskFilter::default()).unwrap().into_iter().map(|t| t.id).collect();
    assert_eq!(ids, vec![daily_a, daily_b, first, second]);
  }

  #[test]
  fn sorted_tasks_follow_the_device_choice() {
    let db = Database::open_in_memory().unwrap();
    // (título, criação, prazo, diária), na ordem dos ids: como chegariam pela sincronização.
    for (title, created, due, daily) in [
      ("nova", "2026-12-20", None, false),
      ("antiga", "2026-12-01", Some("2026-12-30"), false),
      ("meio-a", "2026-12-10", Some("2026-12-24"), false),
      ("meio-b", "2026-12-10", Some("2026-12-24"), false),
      ("diária", "2026-12-15", None, true),
    ] {
      let id = add(&db, title, daily);
      db.conn().execute(
        "UPDATE tasks SET created_at = ?1 || ' 09:00:00', due_date = ?2 WHERE task_id = ?3", params![created, due, id],
      ).unwrap();
    }
    let titles = |tasks: Vec<Task>| tasks.into_iter().map(|t| t.title).collect::<Vec<_>>();
    let sorted = || titles(db.get_tasks_sorted(TaskFilter::default()).unwrap());

    assert_eq!(db.task_sort().unwrap(), TaskSort::Oldest);
    let oldest = ["diária", "antiga", "meio-a", "meio-b", "nova"];
    assert_eq!(sorted(), oldest);
    db.set_task_sort(TaskSort::Newest).unwrap();
    assert_eq!(sorted(), ["diária", "nova", "meio-a", "meio-b", "antiga"]);
    db.set_task_sort(TaskSort::Due).unwrap();
    assert_eq!(sorted(), ["diária", "meio-a", "meio-b", "antiga", "nova"]);

    // A ordem fixa (MCP) ignora a escolha, e um valor inválido volta ao padrão.
    assert_eq!(titles(db.get_tasks(TaskFilter::default()).unwrap()), ["diária", "nova", "antiga", "meio-a", "meio-b"]);
    db.set_meta(META_TASK_SORT, "urgência").unwrap();
    assert_eq!(sorted(), oldest);
  }

  #[test]
  fn daily_streak_counts_consecutive_days_and_handles_edges() {
    let db = Database::open_in_memory().unwrap();
    let proj = db.add_project("saude", Policy::Own).unwrap();
    let daily = db.add_task(NewTask {
      title: "Correr", daily: true, status: Status::Cart, due_date: None, project_id: Some(proj), created_by: USER, ..Default::default()
    }).unwrap();
    let normal = add(&db, "Comum", false);
    let today = d("2026-12-19");

    let streak_of = |id: i64| -> u32 {
      let tasks = db.get_tasks(TaskFilter::default()).unwrap();
      db.daily_streaks(&tasks, today).unwrap().get(&id).copied().unwrap_or(0)
    };

    // Tarefa nova: 0. Não-diária: nunca tem streak.
    assert_eq!(streak_of(daily), 0);
    assert_eq!(streak_of(normal), 0);

    let task_uuid = db.get_task(daily).unwrap().uuid;
    let insert_hist = |title: &str, project_id: Option<i64>, date: &str, hist_uuid: &str| {
      db.conn().execute(
        "INSERT INTO task_history (task_history_title, task_history_is_daily, task_history_date,
            task_history_project_id, task_history_created_by, uuid)
          VALUES (?1, 1, ?2, ?3, 'user', ?4)",
        params![title, date, project_id, hist_uuid],
      ).unwrap();
    };

    // Ontem e anteontem no histórico via uuid determinístico (+ duplicata no mesmo dia).
    insert_hist("Correr", Some(proj), "2026-12-18 08:00:00", &format!("h:{task_uuid}:2026-12-18 08:00:00"));
    insert_hist("Correr", Some(proj), "2026-12-18 20:00:00", &format!("h:{task_uuid}:2026-12-18 20:00:00"));
    insert_hist("Correr", Some(proj), "2026-12-17 08:00:00", &format!("h:{task_uuid}:2026-12-17 08:00:00"));
    // Registro futuro deve ser ignorado.
    insert_hist("Correr", Some(proj), "2026-12-25 08:00:00", &format!("h:{task_uuid}:2026-12-25 08:00:00"));
    assert_eq!(streak_of(daily), 2);

    // Renomear a tarefa preserva a sequência via h:<uuid>:.
    db.edit_task(daily, TaskEdit { title: Some("Correr 5km"), ..Default::default() }).unwrap();
    assert_eq!(streak_of(daily), 2);

    // Concluir hoje incrementa para 3; reabrir volta para 2.
    set_done_at(&db, daily, "2026-12-19 09:00:00");
    assert_eq!(streak_of(daily), 3);
    db.change_task_status(daily, Status::Cart).unwrap();
    assert_eq!(streak_of(daily), 2);

    // Fallback legado (uuid sem prefixo `h:`) ligado por título e projeto.
    insert_hist("Correr 5km", Some(proj), "2026-12-16 07:30:00", "legacy-uuid-123");
    assert_eq!(streak_of(daily), 3);

    // Dia pulado quebra a sequência: só 2026-12-10 no histórico -> 0 pendente, 1 se concluir hoje.
    let gapped = db.add_task(NewTask {
      title: "Meditar", daily: true, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
    }).unwrap();
    let gapped_uuid = db.get_task(gapped).unwrap().uuid;
    insert_hist("Meditar", None, "2026-12-10 08:00:00", &format!("h:{gapped_uuid}:2026-12-10 08:00:00"));
    assert_eq!(streak_of(gapped), 0);
    set_done_at(&db, gapped, "2026-12-19 10:00:00");
    assert_eq!(streak_of(gapped), 1);
  }

  #[test]
  fn rollover_advances_periodic_tasks_on_anchor_grid() {
    let db = Database::open_in_memory().unwrap();
    let anchor = d("2026-12-05");

    // Concluída no dia exato (2026-12-05) -> volta com prazo 2026-12-20 (+15d).
    let on_time = db.add_task(NewTask {
      title: "Trocar filtro", status: Status::Cart, due_date: Some(anchor), created_by: USER,
      repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
    }).unwrap();
    set_done_at(&db, on_time, "2026-12-05 10:00:00");

    // Concluída adiantada (2026-12-02, prazo 2026-12-05) -> próximo ciclo é 2026-12-20 (não 2026-12-17).
    let early = db.add_task(NewTask {
      title: "Limpar caixa", status: Status::Cart, due_date: Some(anchor), created_by: USER,
      repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
    }).unwrap();
    set_done_at(&db, early, "2026-12-02 10:00:00");

    // Concluída atrasada pulando múltiplos ciclos (prazo 2026-12-05, concluída 2026-12-22) -> 2027-01-04 (anchor + 30d).
    let late = db.add_task(NewTask {
      title: "Backup offline", status: Status::Cart, due_date: Some(anchor), created_by: USER,
      repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
    }).unwrap();
    set_done_at(&db, late, "2026-12-22 18:00:00");

    // Conflito diária + periódica é recusado.
    assert!(db.add_task(NewTask {
      title: "Inválida", daily: true, created_by: USER, repeat_every_days: Some(7), ..Default::default()
    }).is_err());

    db.rollover_if_needed(d("2026-12-23")).unwrap();

    let t_on_time = db.get_task(on_time).unwrap();
    assert_eq!(t_on_time.status, Status::Cart);
    assert!(t_on_time.done_at.is_none());
    assert_eq!(t_on_time.due_date, Some(d("2026-12-20")));
    assert_eq!(t_on_time.repeat_anchor, Some(anchor));

    let t_early = db.get_task(early).unwrap();
    assert_eq!(t_early.due_date, Some(d("2026-12-20")));

    let t_late = db.get_task(late).unwrap();
    assert_eq!(t_late.due_date, Some(d("2027-01-04")));

    let history = db.get_history().unwrap();
    assert_eq!(history.len(), 3);
    assert!(history.iter().all(|h| h.repeat_every_days == Some(15)));
  }

  #[test]
  fn tracked_date_crud_works() {
    let db = Database::open_in_memory().unwrap();
    let proj = db.add_project("viagem", Policy::Own).unwrap();
    let id = db.add_tracked_date(NewTrackedDate {
      title: "Renovar passaporte",
      target_date: d("2026-12-10"),
      project_id: Some(proj),
      note: Some("agendar cedo"),
    }).unwrap();

    let item = db.get_tracked_date(id).unwrap();
    assert_eq!(item.title, "Renovar passaporte");
    assert_eq!(item.target_date, d("2026-12-10"));
    assert_eq!(item.project_id, Some(proj));
    assert_eq!(item.project_name.as_deref(), Some("viagem"));
    assert_eq!(item.note.as_deref(), Some("agendar cedo"));
    assert_eq!(db.get_tracked_dates(Some(proj)).unwrap().len(), 1);

    db.edit_tracked_date(id, TrackedDateEdit {
      title: Some("Passaporte"),
      target_date: Some(d("2026-12-15")),
      project_id: Some(None),
      note: Some(None),
    }).unwrap();
    let item = db.get_tracked_date(id).unwrap();
    assert_eq!(item.title, "Passaporte");
    assert_eq!(item.target_date, d("2026-12-15"));
    assert_eq!(item.project_id, None);
    assert_eq!(item.note, None);
    assert!(db.get_tracked_dates(Some(proj)).unwrap().is_empty());
    assert_eq!(db.get_tracked_dates(None).unwrap().len(), 1);

    db.delete_tracked_date(id).unwrap();
    assert!(db.get_tracked_date(id).is_err());
    assert!(db.get_tracked_dates(None).unwrap().is_empty());
  }

  #[test]
  fn project_private_and_global_default_round_trip() {
    let db = Database::open_in_memory().unwrap();
    assert!(!db.private_by_default().unwrap());
    assert_eq!(db.private_by_default_with_clock().unwrap(), (false, None));

    let pub_id = db.add_project("publico", Policy::Own).unwrap();
    let priv_id = db.add_project_with_privacy("sigilo", Policy::All, true).unwrap();
    assert!(!db.get_project(pub_id).unwrap().private);
    assert!(db.get_project(priv_id).unwrap().private);
    assert!(!db.is_project_private(Some(pub_id)).unwrap());
    assert!(db.is_project_private(Some(priv_id)).unwrap());
    assert!(!db.is_project_private(None).unwrap());

    let t_pub = db.add_task(NewTask { title: "A", project_id: Some(pub_id), created_by: USER, ..Default::default() }).unwrap();
    let t_priv = db.add_task(NewTask { title: "B", project_id: Some(priv_id), created_by: USER, ..Default::default() }).unwrap();
    let t_none = db.add_task(NewTask { title: "C", project_id: None, created_by: USER, ..Default::default() }).unwrap();
    assert!(!db.get_task(t_pub).unwrap().project_private);
    assert!(db.get_task(t_priv).unwrap().project_private);
    assert!(!db.get_task(t_none).unwrap().project_private);

    db.set_project_private(pub_id, true).unwrap();
    assert!(db.get_task(t_pub).unwrap().project_private);
    db.set_project_private(pub_id, false).unwrap();
    assert!(!db.get_task(t_pub).unwrap().project_private);

    db.set_private_by_default(true).unwrap();
    let (enabled, clock1) = db.private_by_default_with_clock().unwrap();
    assert!(enabled);
    assert!(clock1.is_some());
    db.set_private_by_default(false).unwrap();
    let (enabled2, clock2) = db.private_by_default_with_clock().unwrap();
    assert!(!enabled2);
    assert!(clock2 > clock1);
  }

  fn cart_task(db: &Database, title: &str, created_by: &str, daily: bool, every: Option<i64>, status: Status) -> i64 {
    db.add_task(NewTask { title, daily, status, created_by, repeat_every_days: every, ..Default::default() }).unwrap()
  }

  #[test]
  fn cart_limit_counts_only_the_users_plain_tasks() {
    let db = Database::open_in_memory().unwrap();
    cart_task(&db, "conta", USER, false, None, Status::Cart);
    cart_task(&db, "estante", USER, false, None, Status::Shelf);
    cart_task(&db, "feita", USER, false, None, Status::Done);
    cart_task(&db, "diária", USER, true, None, Status::Cart);
    cart_task(&db, "periódica", USER, false, Some(3), Status::Cart);
    cart_task(&db, "agente", "agent:claude", false, None, Status::Cart);
    assert_eq!(db.cart_usage().unwrap(), CartUsage { count: 1, limit: None });

    for bad in [0, 100, -1] {
      assert!(db.set_cart_limit(Some(bad)).is_err());
    }
    for good in [1, 99] {
      db.set_cart_limit(Some(good)).unwrap();
      assert_eq!(db.cart_limit().unwrap(), Some(good));
    }
    db.set_cart_limit(None).unwrap();
    assert_eq!(db.cart_limit().unwrap(), None);
  }

  #[test]
  fn cart_overflow_suggests_the_oldest_other_task() {
    let db = Database::open_in_memory().unwrap();
    let agent = cart_task(&db, "agente", "agent:claude", false, None, Status::Cart);
    let daily = cart_task(&db, "diária", USER, true, None, Status::Cart);
    let newer = cart_task(&db, "nova", USER, false, None, Status::Cart);
    let oldest = cart_task(&db, "antiga", USER, false, None, Status::Cart);
    db.conn().execute("UPDATE tasks SET created_at = '2020-01-01 10:00:00' WHERE task_id = ?1", params![oldest]).unwrap();

    assert_eq!(db.cart_overflow(newer).unwrap(), None, "sem limite");
    db.set_cart_limit(Some(2)).unwrap();
    assert_eq!(db.cart_overflow(newer).unwrap(), None, "no limite, ainda cabe");

    db.set_cart_limit(Some(1)).unwrap();
    let suggested = |id| db.cart_overflow(id).unwrap().map(|(usage, id, title)| (usage.count, id, title));
    assert_eq!(suggested(newer), Some((2, oldest, "antiga".into())));
    // Nunca sugere devolver a que acabou de entrar.
    assert_eq!(suggested(oldest), Some((2, newer, "nova".into())));
    // Com mais de uma candidata, vale a data de criação, não a ordem de id.
    let middle = cart_task(&db, "do meio", USER, false, None, Status::Cart);
    db.conn().execute("UPDATE tasks SET created_at = '2021-01-01 10:00:00' WHERE task_id = ?1", params![middle]).unwrap();
    assert_eq!(suggested(newer), Some((3, oldest, "antiga".into())));
    assert_eq!(suggested(oldest), Some((3, middle, "do meio".into())));
    // Diárias e tarefas de agentes não contam, então a entrada delas não avisa.
    assert_eq!((suggested(daily), suggested(agent)), (None, None));
  }

  fn carted(db: &Database, id: i64) -> Option<String> {
    db.get_task(id).unwrap().carted_at
  }

  fn set_carted(db: &Database, id: i64, value: Option<&str>) {
    db.conn().execute("UPDATE tasks SET carted_at = ?1 WHERE task_id = ?2", params![value, id]).unwrap();
  }

  fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, DATE_FORMAT).unwrap()
  }

  #[test]
  fn carted_at_changes_only_when_leaving_or_returning_to_the_shelf() {
    let db = Database::open_in_memory().unwrap();
    let old = "2020-01-01 10:00:00";
    let shelf = cart_task(&db, "estante", USER, false, None, Status::Shelf);
    assert_eq!(carted(&db, shelf), None);
    let id = cart_task(&db, "carrinho", USER, false, None, Status::Cart);
    assert!(carted(&db, id).is_some());

    set_carted(&db, id, Some(old));
    db.edit_task(id, TaskEdit { title: Some("outro"), due_date: Some(Some(day("2026-01-01"))), ..Default::default() }).unwrap();
    db.change_task_status(id, Status::Done).unwrap();
    db.change_task_status(id, Status::Cart).unwrap();
    db.change_task_status(id, Status::Cart).unwrap();
    assert_eq!(carted(&db, id).as_deref(), Some(old), "editar, concluir e reabrir não contam");

    db.change_task_status(id, Status::Shelf).unwrap();
    assert_eq!(carted(&db, id), None);
    db.change_task_status(id, Status::Cart).unwrap();
    assert!(carted(&db, id).unwrap().as_str() > old, "a volta da estante recomeça");

    // Concluir direto da estante e reabrir: a entrada é a conclusão, não a data da atualização.
    db.change_task_status(shelf, Status::Done).unwrap();
    db.change_task_status(shelf, Status::Cart).unwrap();
    assert!(carted(&db, shelf).is_some());
  }

  #[test]
  fn undo_restores_the_original_entry() {
    let db = Database::open_in_memory().unwrap();
    let id = cart_task(&db, "t", USER, false, None, Status::Cart);
    for original in [Some("2020-01-01 10:00:00"), None] {
      set_carted(&db, id, original);
      db.change_task_status(id, Status::Shelf).unwrap();
      db.restore_task_status(id, Status::Cart, original).unwrap();
      let task = db.get_task(id).unwrap();
      assert_eq!((task.status, task.carted_at.as_deref()), (Status::Cart, original));
    }
    db.restore_task_status(id, Status::Shelf, Some("2020-01-01 10:00:00")).unwrap();
    assert_eq!(carted(&db, id), None, "na estante não há data");
    assert!(db.restore_task_status(id, Status::Cart, Some("ontem")).is_err());
    assert_eq!(db.get_task(id).unwrap().status, Status::Shelf);
  }

  #[test]
  fn tasks_expire_by_calendar_days() {
    let db = Database::open_in_memory().unwrap();
    db.set_meta(META_CARTED_AT_SINCE, "2026-12-16").unwrap();
    let id = cart_task(&db, "t", USER, false, None, Status::Cart);
    let label = |today: &str| {
      db.cart_lifetime().unwrap().and_then(|l| l.expired_label(&db.get_task(id).unwrap(), day(today)))
    };
    // Entrou na segunda à noite; com 5 dias, vence no sábado.
    set_carted(&db, id, Some("2026-12-14 23:59:00"));
    assert_eq!(label("2027-12-14"), None, "desligado");
    db.set_cart_lifetime(Some(5)).unwrap();
    assert_eq!(label("2026-12-18"), None);
    assert_eq!(label("2026-12-19").as_deref(), Some("há 5 dias no carrinho"));
    // Quem já estava no carrinho conta a partir da atualização.
    set_carted(&db, id, None);
    assert_eq!(label("2026-12-20"), None);
    assert_eq!(label("2026-12-21").as_deref(), Some("há 5 dias no carrinho"));
    db.set_cart_lifetime(Some(1)).unwrap();
    assert_eq!(label("2026-12-17").as_deref(), Some("há 1 dia no carrinho"));
    for status in [Status::Shelf, Status::Done] {
      db.change_task_status(id, status).unwrap();
      set_carted(&db, id, Some("2020-01-01 10:00:00"));
      assert_eq!(label("2026-12-30"), None);
    }

    for bad in [0, 366] {
      assert!(db.set_cart_lifetime(Some(bad)).is_err());
    }
    db.set_cart_lifetime(Some(365)).unwrap();
    assert_eq!(db.cart_lifetime().unwrap().unwrap().days, 365);
  }

  #[test]
  fn keep_restarts_the_count_only_for_plain_cart_tasks() {
    let db = Database::open_in_memory().unwrap();
    let id = cart_task(&db, "t", USER, false, None, Status::Cart);
    set_carted(&db, id, Some("2020-01-01 10:00:00"));
    db.keep_in_cart(id).unwrap();
    assert!(carted(&db, id).unwrap().as_str() > "2026");
    for other in [
      cart_task(&db, "estante", USER, false, None, Status::Shelf),
      cart_task(&db, "diária", USER, true, None, Status::Cart),
      cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
    ] {
      assert!(db.keep_in_cart(other).is_err());
    }
  }

  #[test]
  fn auto_return_runs_at_rollover_only_when_enabled_and_unpaired() {
    let statuses = |auto: bool, lifetime: Option<i64>, paired: bool| {
      let db = Database::open_in_memory().unwrap();
      let expired = [
        cart_task(&db, "minha", USER, false, None, Status::Cart),
        cart_task(&db, "agente", "agent:claude", false, None, Status::Cart),
        cart_task(&db, "diária", USER, true, None, Status::Cart),
        cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
      ];
      for id in expired {
        set_carted(&db, id, Some("2020-01-01 10:00:00"));
      }
      let recent = cart_task(&db, "recente", USER, false, None, Status::Cart);
      set_carted(&db, recent, Some("2026-12-21 10:00:00"));
      db.set_cart_lifetime(lifetime).unwrap();
      db.set_cart_auto_return(auto).unwrap();
      if paired {
        crate::sync::save_peer(&db, "pc", "PC", "http://127.0.0.1:1", "t").unwrap();
      }
      assert!(db.rollover_if_needed(day("2026-12-22")).unwrap());
      let task = db.get_task(expired[0]).unwrap();
      assert_eq!(task.carted_at.is_none(), task.status == Status::Shelf);
      expired.iter().chain([&recent]).filter(|id| db.get_task(**id).unwrap().status == Status::Shelf).count()
    };
    assert_eq!(statuses(true, Some(5), false), 2, "a do usuário e a do agente");
    assert_eq!(statuses(false, Some(5), false), 0);
    assert_eq!(statuses(true, None, false), 0);
    assert_eq!(statuses(true, Some(5), true), 0);
  }

  /// Finge que a última mudança foi em `value`.
  fn set_updated(db: &Database, id: i64, value: &str) {
    db.conn().execute("UPDATE tasks SET updated_at = ?1 WHERE task_id = ?2", params![value, id]).unwrap();
  }

  #[test]
  fn review_lists_idle_shelf_tasks_oldest_first() {
    let db = Database::open_in_memory().unwrap();
    let today = day("2026-12-22");
    let newer = cart_task(&db, "nova", USER, false, None, Status::Shelf);
    let older = cart_task(&db, "velha", "agent:claude", false, None, Status::Shelf);
    let recent = cart_task(&db, "recente", USER, false, None, Status::Shelf);
    set_updated(&db, newer, "2026-11-24 23:59:00");
    set_updated(&db, older, "2026-01-01 10:00:00");
    set_updated(&db, recent, "2026-11-25 00:00:00");
    for (daily, every, status) in [
      (true, None, Status::Shelf),
      (false, Some(3), Status::Shelf),
      (false, None, Status::Cart),
      (false, None, Status::Done),
    ] {
      let id = cart_task(&db, "fora", USER, daily, every, status);
      set_updated(&db, id, "2026-01-01 10:00:00");
    }
    let ids = || db.review_tasks(today).unwrap().iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(), [older, newer], "28 dias entram, 27 não");
    db.set_review_weeks(5).unwrap();
    assert_eq!(ids(), [older]);
    db.set_review_weeks(1).unwrap();
    assert_eq!(ids(), [older, newer, recent]);
    for bad in [0, 53] {
      assert!(db.set_review_weeks(bad).is_err());
    }
    db.set_review_weeks(52).unwrap();
    assert_eq!(db.review_weeks().unwrap(), 52);

    db.set_review_weeks(4).unwrap();
    // Outro aparelho pode mandar `updated_at` nulo: vale a criação.
    db.conn().execute("UPDATE tasks SET updated_at = NULL, created_at = '2026-02-01 10:00:00' WHERE task_id = ?1", params![newer]).unwrap();
    assert_eq!(ids(), [older, newer]);
    db.keep_on_shelf(older).unwrap();
    assert_eq!(ids(), [newer], "manter tira da revisão");
    assert_eq!(db.get_task(older).unwrap().status, Status::Shelf);
    db.change_task_status(newer, Status::Cart).unwrap();
    assert!(db.keep_on_shelf(newer).is_err());
  }

  #[test]
  fn review_notice_waits_a_week_after_a_review_starts() {
    let db = Database::open_in_memory().unwrap();
    let today = day("2026-12-22");
    assert!(db.start_review(today).unwrap().is_empty());
    let id = cart_task(&db, "t", USER, false, None, Status::Shelf);
    set_updated(&db, id, "2026-01-01 10:00:00");
    assert_eq!(db.review_notice(today).unwrap(), 1, "abrir sem nada para rever não conta");
    assert_eq!(db.start_review(today).unwrap().len(), 1);
    assert_eq!(db.review_notice(today).unwrap(), 0);
    assert_eq!(db.review_notice(day("2026-12-29")).unwrap(), 0);
    assert_eq!(db.review_notice(day("2026-12-30")).unwrap(), 1);
    assert_eq!(db.review_notice(day("2026-12-21")).unwrap(), 1, "data no futuro não esconde");
    assert!(is_valid_setting(META_LAST_REVIEW, "2026-12-22") && !is_valid_setting(META_LAST_REVIEW, "ontem"));
    db.keep_on_shelf(id).unwrap();
    assert_eq!(db.review_notice(day("2026-12-30")).unwrap(), 0, "nada para rever");
  }

  #[test]
  fn notes_accept_lines_and_refuse_control_characters() {
    assert_eq!(clean_notes("\r\n  a\r\n\tb \n\n").unwrap().as_deref(), Some("  a\n\tb"));
    assert_eq!(clean_notes(" \n\t ").unwrap(), None);
    for bad in ["a\u{1b}[31m", "a\0", "a\u{9b}b", "a\u{7f}"] {
      assert!(clean_notes(bad).is_err(), "{bad:?}");
    }
    assert!(clean_notes(&"é".repeat(MAX_TASK_NOTES)).is_ok(), "conta caracteres, não bytes");
    assert!(clean_notes(&"é".repeat(MAX_TASK_NOTES + 1)).is_err());
  }

  #[test]
  fn rollover_keeps_notes_in_history_except_for_repeating_tasks() {
    let db = Database::open_in_memory().unwrap();
    let ids = [
      cart_task(&db, "simples", USER, false, None, Status::Cart),
      cart_task(&db, "diária", USER, true, None, Status::Cart),
      cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
    ];
    for id in ids {
      db.edit_task(id, TaskEdit { notes: Some(Some("a\nb")), ..Default::default() }).unwrap();
      db.edit_task(id, TaskEdit { title: Some("outro"), ..Default::default() }).unwrap();
      assert_eq!(db.get_task(id).unwrap().notes.as_deref(), Some("a\nb"), "editar o título mantém as notas");
      db.change_task_status(id, Status::Done).unwrap();
    }
    db.archive_done_before(crate::dates::today() + chrono::Duration::days(1)).unwrap();
    let history = db.get_history().unwrap();
    assert_eq!(history.len(), 3);
    for entry in &history {
      let repeats = entry.daily || entry.repeat_every_days.is_some();
      assert_eq!(entry.notes.as_deref(), (!repeats).then_some("a\nb"));
    }
    for id in &ids[1..] {
      assert_eq!(db.get_task(*id).unwrap().notes.as_deref(), Some("a\nb"), "a tarefa que volta mantém as notas");
    }
  }

  #[test]
  fn migration_20_makes_peers_sync_everything_again() {
    let mut conn = Connection::open_in_memory().unwrap();
    register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
    MIGRATIONS.to_version(&mut conn, 19).unwrap();
    conn.execute_batch(
      "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('d', 'PC', 'u', 't', '5', '6');",
    ).unwrap();
    MIGRATIONS.to_version(&mut conn, 20).unwrap();
    let cursors: (String, String) = conn.query_row(
      "SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(cursors, (String::new(), String::new()));
  }

  #[test]
  fn migration_19_does_not_touch_existing_tasks() {
    let mut conn = Connection::open_in_memory().unwrap();
    register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
    MIGRATIONS.to_version(&mut conn, 18).unwrap();
    conn.execute_batch(
      "INSERT INTO tasks (task_title, task_status, updated_at, uuid, sync_clock)
        VALUES ('t', 'CART', '2020-01-01 10:00:00', 'u', '0000000000001:00001:d');
      INSERT INTO sync_peers (peer_device, name, url, token, last_pulled) VALUES ('d', 'PC', 'u', 't', '5');",
    ).unwrap();
    MIGRATIONS.to_version(&mut conn, 19).unwrap();
    let row: (Option<String>, String, String) = conn.query_row(
      "SELECT carted_at, updated_at, sync_clock FROM tasks", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).unwrap();
    assert_eq!(row, (None, "2020-01-01 10:00:00".into(), "0000000000001:00001:d".into()));
    let (since, pulled): (String, String) = conn.query_row(
      "SELECT value, (SELECT last_pulled FROM sync_peers) FROM app_meta WHERE key = 'carted_at_since'", [],
      |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!((since, pulled), (crate::dates::today().to_string(), String::new()));
  }

  #[test]
  fn migration_18_makes_old_peers_pull_the_settings_again() {
    let mut conn = Connection::open_in_memory().unwrap();
    register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
    MIGRATIONS.to_version(&mut conn, 17).unwrap();
    conn.execute(
      "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('d', 'PC', 'u', 't', '5', '6')", [],
    ).unwrap();
    MIGRATIONS.to_version(&mut conn, 18).unwrap();
    let cursors: (String, String) = conn.query_row(
      "SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(cursors, (String::new(), String::new()));
  }

  #[test]
  fn migration_23_offers_everything_once_more() {
    let mut conn = Connection::open_in_memory().unwrap();
    register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new("d")))).unwrap();
    MIGRATIONS.to_version(&mut conn, 22).unwrap();
    // Um aparelho adiantado já entregou um cursor no futuro.
    let ahead = "9000000000000:00000:outro";
    conn.execute_batch(&format!(
      "INSERT INTO tasks (task_title, uuid, sync_clock) VALUES ('t', 'u', '0000000000001:00001:x');
      INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('task', 'v', '{ahead}');
      INSERT INTO app_meta (key, value) VALUES ('cart_lifetime_days_clock', '0000000000002:00001:x'), ('cart_limit', '7');",
    )).unwrap();
    MIGRATIONS.to_version(&mut conn, 23).unwrap();
    let mut stmt = conn.prepare("SELECT sync_clock, arrived_at FROM sync_arrivals ORDER BY 1").unwrap();
    let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
    assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["0000000000001:00001:x", "0000000000002:00001:x", ahead]);
    assert!(rows.iter().all(|r| r.1.as_str() > ahead), "{rows:?}");
  }

  #[test]
  fn the_task_links_migration_asks_for_everything_again() {
    let mut conn = Connection::open_in_memory().unwrap();
    register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new("d")))).unwrap();
    MIGRATIONS.to_version(&mut conn, 21).unwrap();
    conn.execute("INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('p', 'PC', 'u', 't', '5', '7')", []).unwrap();
    MIGRATIONS.to_version(&mut conn, 22).unwrap();
    let cursors: (String, String) = conn.query_row("SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(cursors, ("".into(), "7".into()));
  }

  #[test]
  fn task_link_clock_survives_reopening() {
    let dir = std::env::temp_dir().join(format!("arca-link-clock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("arca.db");
    let _ = std::fs::remove_file(&path);
    // Uma ligação de um aparelho com o relógio adiantado é a escrita mais nova do banco.
    let ahead = crate::clock::format(9_000_000_000_000, 0, "outro");
    let task = |db: &Database, title| db.add_task(NewTask { title, created_by: USER, ..Default::default() }).unwrap();
    {
      let db = Database::init(&path).unwrap();
      let (a, b) = (task(&db, "a"), task(&db, "b"));
      db.conn().execute("INSERT INTO task_links (task_id, blocker_id, created_by, uuid, sync_clock) VALUES (?1, ?2, 'user', 'u', ?3)", params![a, b, ahead]).unwrap();
    }
    let db = Database::init(&path).unwrap();
    let id = task(&db, "c");
    let clock: String = db.conn().query_row("SELECT sync_clock FROM tasks WHERE task_id = ?1", [id], |r| r.get(0)).unwrap();
    assert!(clock > ahead, "{clock}");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn cart_limit_clock_survives_reopening() {
    let dir = std::env::temp_dir().join(format!("arca-cart-limit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("arca.db");
    let db = Database::init(&path).unwrap();
    let ahead = "9999999999999:00001:outro";
    write_synced_setting(db.conn(), META_CART_LIMIT, "7", ahead).unwrap();
    drop(db);
    let db = Database::init(&path).unwrap();
    db.set_cart_limit(Some(8)).unwrap();
    let (value, clock) = db.synced_setting(META_CART_LIMIT).unwrap().unwrap();
    assert_eq!(value, "8");
    assert!(clock.as_str() > ahead, "{clock}");
    drop(db);
    std::fs::remove_dir_all(&dir).unwrap();
  }
}
