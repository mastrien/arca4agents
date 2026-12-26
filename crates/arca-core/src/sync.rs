//! Sincronização entre dispositivos (spec-apps.md, seção 3), independente do transporte.
//!
//! Cada linha sincronizável tem `uuid` e `sync_clock` (HLC, ver `clock.rs`), carimbados pelos
//! triggers da migration 05. A regra é "a última escrita vence, por linha": uma mudança remota só
//! sobrescreve a local se o relógio dela for maior. Exclusões viajam como tombstones.
//!
//! Protocolo (cliente = celular, servidor = PC):
//! 1. push: o cliente envia `changes_since(cliente, last_pushed, Some(dispositivo do servidor))`
//!    e o servidor aplica com `apply`.
//! 2. pull: o servidor devolve `changes_since(servidor, last_pulled, Some(dispositivo do cliente))`
//!    com as sessões de agentes, e o cliente aplica.
//!
//! Os ids inteiros são locais: referências viajam como uuid e são traduzidas ao aplicar.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::clock;
use crate::dates;
use crate::decisions::{
  self, AttachmentKind, DecisionKind, DecisionOption, DecisionState, MAX_ATTACHMENTS, MAX_CONTEXT, MAX_IMAGE_BYTES,
  MAX_NOTES, MAX_OPTIONS, MAX_OPTION_DESC, MAX_OPTION_LABEL, MAX_TITLE,
};
use crate::persistence::{self, Database};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectRow {
  pub uuid: String,
  pub name: String,
  pub agent_policy: String,
  pub active_window_minutes: Option<i64>,
  pub created_at: Option<String>,
  pub sync_clock: String,
  /// Silenciado. `None` vem de versões anteriores, que não conhecem o campo: o valor local fica.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub muted: Option<bool>,
  /// Privado (invisível via MCP). `None` vem de versões anteriores: preserva o valor local.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub private: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncedBoolSetting {
  pub value: bool,
  pub sync_clock: String,
}

/// Uma das `persistence::SYNCED_SETTINGS`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingRow {
  pub key: String,
  pub value: String,
  pub sync_clock: String,
}

/// Desserializa um campo opcional com 3 estados para compatibilidade reversa no sync:
/// - ausente no JSON (versão anterior) → `None` (mantém o valor local)
/// - `null` explícito (versão nova limpou) → `Some(None)` (limpa no banco)
/// - valor presente → `Some(Some(v))` (atualiza)
fn deserialize_double_option<'de, T, D>(deserializer: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
  T: Deserialize<'de>,
  D: serde::Deserializer<'de>,
{
  Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskRow {
  pub uuid: String,
  pub title: String,
  pub status: String,
  pub daily: bool,
  pub created_at: Option<String>,
  pub updated_at: Option<String>,
  pub due_date: Option<String>,
  pub done_at: Option<String>,
  pub project_uuid: Option<String>,
  pub created_by: String,
  pub sync_clock: String,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub repeat_every_days: Option<Option<i64>>,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub repeat_anchor: Option<Option<String>>,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub carted_at: Option<Option<String>>,
  /// Ausente: versão anterior, ou aparelho que nunca viu notas nesta tarefa; as locais ficam.
  /// `null`: o usuário apagou as notas.
  #[serde(default, deserialize_with = "deserialize_double_option", skip_serializing_if = "Option::is_none")]
  pub notes: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryRow {
  pub uuid: String,
  pub title: String,
  pub daily: bool,
  pub date: Option<String>,
  pub due_date: Option<String>,
  pub project_uuid: Option<String>,
  pub created_by: String,
  pub sync_clock: String,
  #[serde(default)]
  pub repeat_every_days: Option<i64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuggestionRow {
  pub uuid: String,
  pub task_uuid: String,
  pub created_by: String,
  pub action: String,
  pub payload: String,
  pub reason: Option<String>,
  pub state: String,
  pub created_at: Option<String>,
  pub resolved_at: Option<String>,
  pub sync_clock: String,
  /// Motivo da rejeição. Ausente para quem ainda não conhece o campo (migration 24).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub rejection_reason: Option<String>,
}

/// Uma tarefa que bloqueia outra (ver `links.rs`). Nunca muda depois de criada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskLinkRow {
  pub uuid: String,
  pub task_uuid: String,
  pub blocker_uuid: String,
  pub created_by: String,
  pub created_at: Option<String>,
  pub sync_clock: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tombstone {
  pub entity: String,
  pub uuid: String,
  pub sync_clock: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BirthdayRow {
  pub uuid: String,
  pub name: String,
  pub group: String,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
  pub created_at: Option<String>,
  pub sync_clock: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackedDateRow {
  pub uuid: String,
  pub title: String,
  pub target_date: String,
  pub project_uuid: Option<String>,
  pub note: Option<String>,
  pub created_at: Option<String>,
  pub sync_clock: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionRow {
  pub uuid: String,
  pub title: String,
  pub context: Option<String>,
  pub kind: String,
  pub allow_multiple: bool,
  pub options_json: String,
  pub state: String,
  pub selected_options_json: Option<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
  pub project_uuid: Option<String>,
  pub task_uuid: Option<String>,
  pub created_by: String,
  pub created_at: Option<String>,
  pub updated_at: Option<String>,
  pub decided_at: Option<String>,
  pub sync_clock: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionAttachmentRow {
  pub uuid: String,
  pub decision_uuid: String,
  pub kind: String,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub content_base64: Option<String>,
  pub sort_order: i64,
  pub created_at: Option<String>,
  pub sync_clock: String,
}

/// Sessões de agentes viajam só do PC para o celular, para leitura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRow {
  pub session_id: String,
  pub agent: String,
  pub project_uuid: Option<String>,
  pub cwd: String,
  pub state: String,
  pub started_at: Option<String>,
  pub last_seen_at: Option<String>,
  pub task_uuid: Option<String>,
  /// `default`: versões anteriores não mandam o campo.
  #[serde(default)]
  pub remote_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChangeSet {
  /// Dispositivo que gerou o conjunto.
  pub device: String,
  /// Maior relógio considerado; o próximo pedido usa este valor como `since`.
  pub cursor: String,
  pub projects: Vec<ProjectRow>,
  pub tasks: Vec<TaskRow>,
  pub history: Vec<HistoryRow>,
  pub suggestions: Vec<SuggestionRow>,
  pub tombstones: Vec<Tombstone>,
  pub sessions: Vec<SessionRow>,
  /// Leituras de cota dos agentes, só do PC para o celular (ver `usage::samples_for_sync`).
  /// `default`: versões anteriores não mandam o campo.
  #[serde(default)]
  pub usage: Vec<crate::usage::UsageSample>,
  /// Tempo dos agentes, só do PC para o celular (ver `periods::for_sync`).
  /// `default`: versões anteriores não mandam nem leem o campo.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub agent_periods: Vec<crate::periods::Period>,
  #[serde(default)]
  pub birthdays: Vec<BirthdayRow>,
  #[serde(default)]
  pub tracked_dates: Vec<TrackedDateRow>,
  #[serde(default)]
  pub decisions: Vec<DecisionRow>,
  #[serde(default)]
  pub decision_attachments: Vec<DecisionAttachmentRow>,
  /// `default`: versões anteriores não mandam nem leem o campo.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub task_links: Vec<TaskLinkRow>,
  /// Padrão global de privacidade sincronizado via LWW.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub private_default: Option<SyncedBoolSetting>,
  /// `default`: versões anteriores não mandam nem leem o campo.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub settings: Vec<SettingRow>,
}

impl ChangeSet {
  pub fn is_empty(&self) -> bool {
    self.projects.is_empty() && self.tasks.is_empty() && self.history.is_empty()
      && self.suggestions.is_empty() && self.tombstones.is_empty() && self.sessions.is_empty()
      && self.usage.is_empty() && self.agent_periods.is_empty() && self.birthdays.is_empty() && self.tracked_dates.is_empty()
      && self.decisions.is_empty() && self.decision_attachments.is_empty() && self.task_links.is_empty()
      && self.private_default.is_none() && self.settings.is_empty()
  }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyReport {
  /// Linhas criadas ou atualizadas.
  pub applied: usize,
  /// Linhas ignoradas porque a versão local era mais nova (ou a referência não existia).
  pub skipped: usize,
  pub deleted: usize,
  /// Tarefas arquivadas pela virada do dia depois de aplicar.
  pub archived: usize,
}

/// Linhas com relógio maior que `since`, sem as escritas feitas por `exclude_device`
/// (que já as tem). `include_sessions` acrescenta as sessões de agentes recentes.
pub fn changes_since(db: &Database, since: &str, exclude_device: Option<&str>, include_sessions: bool) -> Result<ChangeSet> {
  // Uma leitura só: uma escrita de outro processo entre duas consultas ficaria fora do conjunto e atrás do cursor.
  let conn = db.conn().unchecked_transaction()?;
  // Cobre também o que chegou e não vai, por ser do próprio destino.
  let mut cursor: String = conn.query_row("SELECT MAX(?1, COALESCE(MAX(arrived_at), '')) FROM sync_arrivals", params![since], |r| r.get(0))?;
  let is_new = |clock: &str| -> Result<bool> {
    Ok(clock > since || conn.query_row(
      "SELECT EXISTS(SELECT 1 FROM sync_arrivals WHERE sync_clock = ?1 AND arrived_at > ?2)", params![clock, since], |r| r.get(0),
    )?)
  };
  let mut keep = |clock: &str| {
    if clock > cursor.as_str() {
      cursor = clock.to_string();
    }
    exclude_device.is_none_or(|d| clock::device_of(clock) != Some(d))
  };

  let mut set = ChangeSet { device: db.device_id(), ..Default::default() };

  let mut stmt = conn.prepare(
    "SELECT uuid, project_name, agent_policy, active_window_minutes, created_at, sync_clock, muted, private
      FROM projects WHERE (sync_clock > ?1 OR sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(ProjectRow {
    uuid: r.get(0)?, name: r.get(1)?, agent_policy: r.get(2)?, active_window_minutes: r.get(3)?,
    created_at: r.get(4)?, sync_clock: r.get(5)?, muted: Some(r.get(6)?), private: Some(r.get(7)?),
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.projects.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT t.uuid, t.task_title, t.task_status, t.task_is_daily, t.created_at, t.updated_at, t.due_date,
        t.done_at, p.uuid, t.created_by, t.sync_clock, t.repeat_every_days, t.repeat_anchor, t.carted_at, t.notes
      FROM tasks t LEFT JOIN projects p ON p.project_id = t.project_id
      WHERE (t.sync_clock > ?1 OR t.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY t.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(TaskRow {
    uuid: r.get(0)?, title: r.get(1)?, status: r.get(2)?, daily: r.get(3)?, created_at: r.get(4)?,
    updated_at: r.get(5)?, due_date: r.get(6)?, done_at: r.get(7)?, project_uuid: r.get(8)?,
    created_by: r.get(9)?, sync_clock: r.get(10)?,
    repeat_every_days: Some(r.get(11)?),
    repeat_anchor: Some(r.get(12)?),
    carted_at: Some(r.get(13)?),
    notes: r.get::<_, Option<String>>(14)?.map(|n| Some(n).filter(|n| !n.is_empty())),
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.tasks.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT h.uuid, h.task_history_title, h.task_history_is_daily, h.task_history_date, h.task_history_due_date,
        p.uuid, h.task_history_created_by, h.sync_clock, h.task_history_repeat_every_days, h.task_history_notes
      FROM task_history h LEFT JOIN projects p ON p.project_id = h.task_history_project_id
      WHERE (h.sync_clock > ?1 OR h.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY h.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(HistoryRow {
    uuid: r.get(0)?, title: r.get(1)?, daily: r.get(2)?, date: r.get(3)?, due_date: r.get(4)?,
    project_uuid: r.get(5)?, created_by: r.get(6)?, sync_clock: r.get(7)?,
    repeat_every_days: r.get(8)?, notes: r.get(9)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.history.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT s.uuid, t.uuid, s.created_by, s.action, s.payload, s.reason, s.state, s.created_at, s.resolved_at, s.sync_clock,
        s.rejection_reason
      FROM suggestions s JOIN tasks t ON t.task_id = s.task_id
      WHERE (s.sync_clock > ?1 OR s.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY s.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(SuggestionRow {
    uuid: r.get(0)?, task_uuid: r.get(1)?, created_by: r.get(2)?, action: r.get(3)?, payload: r.get(4)?,
    reason: r.get(5)?, state: r.get(6)?, created_at: r.get(7)?, resolved_at: r.get(8)?, sync_clock: r.get(9)?,
    rejection_reason: r.get(10)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.suggestions.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT l.uuid, t.uuid, b.uuid, l.created_by, l.created_at, l.sync_clock
      FROM task_links l JOIN tasks t ON t.task_id = l.task_id JOIN tasks b ON b.task_id = l.blocker_id
      WHERE (l.sync_clock > ?1 OR l.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY l.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(TaskLinkRow {
    uuid: r.get(0)?, task_uuid: r.get(1)?, blocker_uuid: r.get(2)?, created_by: r.get(3)?, created_at: r.get(4)?,
    sync_clock: r.get(5)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.task_links.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT uuid, person_name, group_name, birth_month, birth_day, birth_year, note, created_at, sync_clock
      FROM birthdays WHERE (sync_clock > ?1 OR sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(BirthdayRow {
    uuid: r.get(0)?, name: r.get(1)?, group: r.get(2)?, month: r.get(3)?, day: r.get(4)?,
    year: r.get(5)?, note: r.get(6)?, created_at: r.get(7)?, sync_clock: r.get(8)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.birthdays.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT d.uuid, d.title, d.target_date, p.uuid, d.note, d.created_at, d.sync_clock
      FROM tracked_dates d LEFT JOIN projects p ON p.project_id = d.project_id
      WHERE (d.sync_clock > ?1 OR d.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY d.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(TrackedDateRow {
    uuid: r.get(0)?, title: r.get(1)?, target_date: r.get(2)?, project_uuid: r.get(3)?,
    note: r.get(4)?, created_at: r.get(5)?, sync_clock: r.get(6)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.tracked_dates.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT d.uuid, d.title, d.context, d.kind, d.allow_multiple, d.options_json, d.state,
        d.selected_options_json, d.approved, d.notes, p.uuid, t.uuid, d.created_by,
        d.created_at, d.updated_at, d.decided_at, d.sync_clock
      FROM decisions d
        LEFT JOIN projects p ON p.project_id = d.project_id
        LEFT JOIN tasks t ON t.task_id = d.task_id
      WHERE (d.sync_clock > ?1 OR d.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY d.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(DecisionRow {
    uuid: r.get(0)?,
    title: r.get(1)?,
    context: r.get(2)?,
    kind: r.get(3)?,
    allow_multiple: r.get::<_, i64>(4)? != 0,
    options_json: r.get(5)?,
    state: r.get(6)?,
    selected_options_json: r.get(7)?,
    approved: r.get::<_, Option<i64>>(8)?.map(|v| v != 0),
    notes: r.get(9)?,
    project_uuid: r.get(10)?,
    task_uuid: r.get(11)?,
    created_by: r.get(12)?,
    created_at: r.get(13)?,
    updated_at: r.get(14)?,
    decided_at: r.get(15)?,
    sync_clock: r.get(16)?,
  }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.decisions.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT a.uuid, d.uuid, a.kind, a.label, a.mime_type, a.content_text, a.content_blob,
        a.sort_order, a.created_at, a.sync_clock
      FROM decision_attachments a JOIN decisions d ON d.decision_id = a.decision_id
      WHERE (a.sync_clock > ?1 OR a.sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY a.sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| {
    let blob: Option<Vec<u8>> = r.get(6)?;
    Ok(DecisionAttachmentRow {
      uuid: r.get(0)?,
      decision_uuid: r.get(1)?,
      kind: r.get(2)?,
      label: r.get(3)?,
      mime_type: r.get(4)?,
      content_text: r.get(5)?,
      content_base64: blob.as_deref().map(decisions::encode_base64),
      sort_order: r.get(7)?,
      created_at: r.get(8)?,
      sync_clock: r.get(9)?,
    })
  })? {
    let row = row?;
    if keep(&row.sync_clock) { set.decision_attachments.push(row); }
  }

  let mut stmt = conn.prepare(
    "SELECT entity, uuid, sync_clock FROM sync_tombstones WHERE (sync_clock > ?1 OR sync_clock IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1)) ORDER BY sync_clock",
  )?;
  for row in stmt.query_map(params![since], |r| Ok(Tombstone { entity: r.get(0)?, uuid: r.get(1)?, sync_clock: r.get(2)? }))? {
    let row = row?;
    if keep(&row.sync_clock) { set.tombstones.push(row); }
  }

  if let (val, Some(clock)) = db.private_by_default_with_clock()?
    && is_new(&clock)?
    && keep(&clock)
  {
    set.private_default = Some(SyncedBoolSetting { value: val, sync_clock: clock });
  }

  for key in persistence::SYNCED_SETTINGS {
    if let Some((value, sync_clock)) = db.synced_setting(key)?
      && is_new(&sync_clock)?
      && keep(&sync_clock)
    {
      set.settings.push(SettingRow { key: key.to_string(), value, sync_clock });
    }
  }

  if include_sessions {
    let mut stmt = conn.prepare(
      "SELECT s.session_id, s.agent, p.uuid, s.cwd, s.state, s.started_at, s.last_seen_at, t.uuid, s.remote_url
        FROM agent_sessions s
          LEFT JOIN projects p ON p.project_id = s.project_id
          LEFT JOIN tasks t ON t.task_id = s.task_id
        WHERE s.state <> 'ENDED' OR s.last_seen_at > DATETIME('now', 'localtime', '-1 day')",
    )?;
    set.sessions = stmt.query_map([], |r| Ok(SessionRow {
      session_id: r.get(0)?, agent: r.get(1)?, project_uuid: r.get(2)?, cwd: r.get(3)?, state: r.get(4)?,
      started_at: r.get(5)?, last_seen_at: r.get(6)?, task_uuid: r.get(7)?, remote_url: r.get(8)?,
    }))?.collect::<rusqlite::Result<Vec<_>>>()?;
  }

  set.cursor = cursor;
  Ok(set)
}

fn local_clock(conn: &Connection, table: &str, uuid: &str) -> Result<Option<(i64, String)>> {
  let pk = match table {
    "projects" => "project_id",
    "tasks" => "task_id",
    "task_history" => "task_history_id",
    "suggestions" => "suggestion_id",
    "task_links" => "link_id",
    "birthdays" => "birthday_id",
    "tracked_dates" => "date_id",
    "decisions" => "decision_id",
    "decision_attachments" => "attachment_id",
    other => anyhow::bail!("tabela desconhecida: {other}"),
  };
  Ok(conn.query_row(
    &format!("SELECT {pk}, sync_clock FROM {table} WHERE uuid = ?1"),
    params![uuid], |r| Ok((r.get(0)?, r.get(1)?)),
  ).optional()?)
}

/// A linha foi apagada (em algum dispositivo) depois do relógio `clock`?
fn deleted_after(conn: &Connection, entity: &str, uuid: &str, clock: &str) -> Result<bool> {
  let tombstone: Option<String> = conn.query_row(
    "SELECT sync_clock FROM sync_tombstones WHERE entity = ?1 AND uuid = ?2",
    params![entity, uuid], |r| r.get(0),
  ).optional()?;
  Ok(tombstone.is_some_and(|t| t.as_str() >= clock))
}

fn local_id(conn: &Connection, table: &str, pk: &str, uuid: Option<&str>) -> Result<Option<i64>> {
  let Some(uuid) = uuid else { return Ok(None) };
  Ok(conn.query_row(&format!("SELECT {pk} FROM {table} WHERE uuid = ?1"), params![uuid], |r| r.get(0)).optional()?)
}

/// Nome de projeto livre: dois aparelhos podem ter criado projetos diferentes com o mesmo nome.
fn free_project_name(conn: &Connection, name: &str, except_id: Option<i64>) -> Result<String> {
  let mut candidate = name.to_string();
  let mut n = 2;
  loop {
    let taken: Option<i64> = conn.query_row(
      "SELECT project_id FROM projects WHERE project_name = ?1", params![candidate], |r| r.get(0),
    ).optional()?;
    match taken {
      Some(id) if Some(id) != except_id => {
        candidate = format!("{name} ({n})");
        n += 1;
      }
      _ => return Ok(candidate),
    }
  }
}

/// Conta uma linha recebida. A que mudou algo aqui entra em `arrived`, para seguir aos outros aparelhos.
fn count<'a>(report: &mut ApplyReport, arrived: &mut Vec<&'a str>, applied: bool, clock: &'a str) {
  if applied {
    report.applied += 1;
    arrived.push(clock);
  } else {
    report.skipped += 1;
  }
}

/// Aplica um conjunto de mudanças vindo de outro dispositivo. Sessões só são aceitas com
/// `accept_sessions` (no celular). Depois arquiva o que estiver concluído antes de hoje.
pub fn apply(db: &Database, set: &ChangeSet, accept_sessions: bool) -> Result<ApplyReport> {
  let mut report = ApplyReport::default();
  if !set.cursor.is_empty() {
    db.observe_clock(&set.cursor);
  }

  let tx = Transaction::new_unchecked(db.conn(), TransactionBehavior::Immediate)?;
  let mut arrived: Vec<&str> = Vec::new();

  for row in &set.projects {
    let applied = match local_clock(&tx, "projects", &row.uuid)? {
      Some((_, clock)) if clock > row.sync_clock => false,
      Some((id, clock)) if clock == row.sync_clock => {
        // Backfill seguro após upgrade de par legado que recebeu esta mesma versão sem `private`:
        // passa por `sync_clock = NULL` -> `row.sync_clock` dentro da transação para não disparar
        // `projects_sync_update` (`WHEN NEW.sync_clock IS OLD.sync_clock`) e preservar o relógio remoto.
        if row.private == Some(true) {
          let rows = tx.execute(
            "UPDATE projects SET private = 1, sync_clock = NULL WHERE project_id = ?1 AND private = 0",
            params![id],
          )?;
          if rows > 0 {
            tx.execute(
              "UPDATE projects SET sync_clock = ?1 WHERE project_id = ?2",
              params![row.sync_clock, id],
            )?;
          }
          rows > 0
        } else {
          false
        }
      }
      Some((id, _)) => {
        let name = free_project_name(&tx, &row.name, Some(id))?;
        tx.execute(
          "UPDATE projects SET project_name = ?1, agent_policy = ?2, active_window_minutes = ?3, sync_clock = ?4,
              muted = COALESCE(?6, muted), private = COALESCE(?7, private)
            WHERE project_id = ?5",
          params![name, row.agent_policy, row.active_window_minutes, row.sync_clock, id, row.muted, row.private],
        )?;
        true
      }
      None if deleted_after(&tx, "project", &row.uuid, &row.sync_clock)? => false,
      None => {
        let name = free_project_name(&tx, &row.name, None)?;
        tx.execute(
          "INSERT INTO projects (project_name, agent_policy, active_window_minutes, created_at, uuid, sync_clock, muted, private)
            VALUES (?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), ?5, ?6, COALESCE(?7, 0), COALESCE(?8, 0))",
          params![name, row.agent_policy, row.active_window_minutes, row.created_at, row.uuid, row.sync_clock, row.muted, row.private],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.tasks {
    let invalid_repeat = matches!(row.repeat_every_days, Some(Some(days)) if dates::validate_repeat_days(days).is_err());
    let invalid_anchor = matches!(
      row.repeat_anchor.as_ref(),
      Some(Some(anchor)) if chrono::NaiveDate::parse_from_str(anchor, dates::DATE_FORMAT).is_err()
    );
    let conflicting_repeat = row.daily && matches!(row.repeat_every_days, Some(Some(_)));
    if invalid_repeat || invalid_anchor || conflicting_repeat {
      report.skipped += 1;
      continue;
    }
    let (set_repeat_days, repeat_days) = match row.repeat_every_days {
      Some(v) => (true, v),
      None if row.daily => (true, None),
      None => (false, None),
    };
    let (set_repeat_anchor, repeat_anchor) = match &row.repeat_anchor {
      Some(v) => (true, v.as_deref()),
      None if row.daily => (true, None),
      None => (false, None),
    };
    let project_id = local_id(&tx, "projects", "project_id", row.project_uuid.as_deref())?;
    let shelved = row.status == "SHELF";
    let sent_carted_at = row.carted_at.as_ref().and_then(|v| v.as_deref())
      .filter(|s| !shelved && dates::parse_datetime(s).is_some());
    // Apagadas viram texto vazio; notas inválidas contam como ausentes.
    let sent_notes = match &row.notes {
      None => None,
      Some(None) => Some(String::new()),
      Some(Some(text)) => persistence::clean_notes(text).ok().flatten(),
    };
    let applied = match local_clock(&tx, "tasks", &row.uuid)? {
      Some((_, clock)) if clock > row.sync_clock => false,
      Some((id, clock)) if clock == row.sync_clock => {
        // Este aparelho recebeu a mesma versão antes de atualizar, sem a data nem as notas: completa
        // agora. O relógio passa por NULL para não disparar os triggers (ver `projects.private`, acima).
        let rows = tx.execute(
          "UPDATE tasks SET carted_at = COALESCE(carted_at, ?1), notes = COALESCE(notes, ?3), sync_clock = NULL
            WHERE task_id = ?2
              AND ((carted_at IS NULL AND ?1 IS NOT NULL) OR (notes IS NULL AND ?3 IS NOT NULL))",
          params![sent_carted_at, id, sent_notes],
        )?;
        if rows > 0 {
          tx.execute("UPDATE tasks SET sync_clock = ?1 WHERE task_id = ?2", params![row.sync_clock, id])?;
        }
        rows > 0
      }
      Some((id, _)) => {
        let (local_status, local_carted_at, has_notes): (String, Option<String>, bool) = tx.query_row(
          "SELECT task_status, carted_at, COALESCE(notes, '') <> '' FROM tasks WHERE task_id = ?1", params![id],
          |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        // Sem data (versão antiga, ou tarefa anterior à migration 19), vale a que já temos. Se aqui ela
        // estava na estante, a entrada foi essa mudança.
        let carted_at = match sent_carted_at {
          _ if shelved => None,
          Some(sent) => Some(sent.to_string()),
          None if local_status == "SHELF" => row.updated_at.clone(),
          None => local_carted_at,
        };
        tx.execute(
          "UPDATE tasks SET task_title = ?1, task_status = ?2, task_is_daily = ?3, updated_at = ?4, due_date = ?5,
              done_at = ?6, project_id = ?7, created_by = ?8, sync_clock = ?9,
              repeat_every_days = CASE WHEN ?10 THEN ?11 ELSE repeat_every_days END,
              repeat_anchor = CASE WHEN ?12 THEN ?13 ELSE repeat_anchor END, carted_at = ?15,
              notes = COALESCE(?16, notes)
            WHERE task_id = ?14",
          params![row.title, row.status, row.daily, row.updated_at, row.due_date, row.done_at, project_id,
            row.created_by, row.sync_clock, set_repeat_days, repeat_days, set_repeat_anchor, repeat_anchor, id, carted_at, sent_notes],
        )?;
        // O outro aparelho já entende os campos (manda `carted_at`) e está sem a data ou sem as notas que
        // temos: um relógio novo as manda de volta.
        let lacks_date = row.carted_at == Some(None) && carted_at.is_some();
        let lacks_notes = row.carted_at.is_some() && row.notes.is_none() && has_notes;
        if lacks_date || lacks_notes {
          db.observe_clock(&row.sync_clock);
          tx.execute("UPDATE tasks SET sync_clock = arca_clock() WHERE task_id = ?1", params![id])?;
        }
        true
      }
      None if deleted_after(&tx, "task", &row.uuid, &row.sync_clock)? => false,
      None => {
        let carted_at = match (sent_carted_at, &row.carted_at) {
          (Some(sent), _) => Some(sent),
          (None, None) if !shelved => row.updated_at.as_deref(),
          _ => None,
        };
        tx.execute(
          "INSERT INTO tasks (task_title, task_status, task_is_daily, created_at, updated_at, due_date, done_at,
              project_id, created_by, uuid, sync_clock, repeat_every_days, repeat_anchor, carted_at, notes)
            VALUES (?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), COALESCE(?5, DATETIME('now', 'localtime')),
              ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
          params![row.title, row.status, row.daily, row.created_at, row.updated_at, row.due_date, row.done_at,
            project_id, row.created_by, row.uuid, row.sync_clock, repeat_days, repeat_anchor, carted_at, sent_notes],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  // O histórico só cresce: uma linha que já existe não muda, a não ser para completar as notas que uma
  // versão anterior ignorou.
  for row in &set.history {
    let notes = row.notes.as_deref().and_then(|n| persistence::clean_notes(n).ok().flatten());
    let applied = if let Some((id, clock)) = local_clock(&tx, "task_history", &row.uuid)? {
      let rows = tx.execute(
        "UPDATE task_history SET task_history_notes = ?1, sync_clock = NULL
          WHERE task_history_id = ?2 AND task_history_notes IS NULL AND ?1 IS NOT NULL",
        params![notes, id],
      )?;
      if rows > 0 {
        tx.execute("UPDATE task_history SET sync_clock = ?1 WHERE task_history_id = ?2", params![clock, id])?;
      }
      rows > 0
    } else if deleted_after(&tx, "history", &row.uuid, &row.sync_clock)? {
      false
    } else {
      let project_id = local_id(&tx, "projects", "project_id", row.project_uuid.as_deref())?;
      tx.execute(
        "INSERT INTO task_history (task_history_title, task_history_is_daily, task_history_date, task_history_due_date,
            task_history_project_id, task_history_created_by, task_history_repeat_every_days, uuid, sync_clock,
            task_history_notes)
          -- Uma versão anterior arquiva sem as notas; a tarefa daqui, que sai logo depois, ainda as tem.
          VALUES (?1, ?2, COALESCE(?3, DATETIME('now', 'localtime')), ?4, ?5, ?6, ?7, ?8, ?9,
            COALESCE(?10, (SELECT NULLIF(notes, '') FROM tasks
              WHERE task_is_daily = 0 AND repeat_every_days IS NULL AND substr(?8, 1, length(uuid) + 3) = 'h:' || uuid || ':')))",
        params![row.title, row.daily, row.date, row.due_date, project_id, row.created_by, row.repeat_every_days, row.uuid, row.sync_clock, notes],
      )?;
      true
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.suggestions {
    let Some(task_id) = local_id(&tx, "tasks", "task_id", Some(&row.task_uuid))? else {
      report.skipped += 1;
      continue;
    };
    let applied = match local_clock(&tx, "suggestions", &row.uuid)? {
      Some((_, clock)) if clock >= row.sync_clock => false,
      Some((id, _)) => {
        tx.execute(
          "UPDATE suggestions SET task_id = ?1, created_by = ?2, action = ?3, payload = ?4, reason = ?5, state = ?6,
              resolved_at = ?7, sync_clock = ?8, rejection_reason = ?10
            WHERE suggestion_id = ?9",
          params![task_id, row.created_by, row.action, row.payload, row.reason, row.state, row.resolved_at,
            row.sync_clock, id, row.rejection_reason],
        )?;
        true
      }
      None if deleted_after(&tx, "suggestion", &row.uuid, &row.sync_clock)? => false,
      None => {
        tx.execute(
          "INSERT INTO suggestions (task_id, created_by, action, payload, reason, state, created_at, resolved_at, uuid, sync_clock,
              rejection_reason)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, DATETIME('now', 'localtime')), ?8, ?9, ?10, ?11)",
          params![task_id, row.created_by, row.action, row.payload, row.reason, row.state, row.created_at,
            row.resolved_at, row.uuid, row.sync_clock, row.rejection_reason],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  // Depois das tarefas: a ligação precisa das duas. Os ciclos saem no fim, com as lápides aplicadas.
  for row in &set.task_links {
    let ids = (
      local_id(&tx, "tasks", "task_id", Some(&row.task_uuid))?,
      local_id(&tx, "tasks", "task_id", Some(&row.blocker_uuid))?,
    );
    let (Some(task_id), Some(blocker_id)) = ids else {
      report.skipped += 1;
      continue;
    };
    let known = local_clock(&tx, "task_links", &row.uuid)?.is_some()
      || deleted_after(&tx, "task_link", &row.uuid, &row.sync_clock)?;
    // Aqui a tarefa que bloqueia virou diária ou periódica: o outro lado descarta a ligação ao receber a tarefa.
    let applied = !known && task_id != blocker_id && tx.execute(
      "INSERT INTO task_links (task_id, blocker_id, created_by, created_at, uuid, sync_clock)
        SELECT ?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), ?5, ?6
          FROM tasks WHERE task_id = ?2 AND task_is_daily = 0 AND repeat_every_days IS NULL",
      params![task_id, blocker_id, row.created_by, row.created_at, row.uuid, row.sync_clock],
    )? > 0;
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.birthdays {
    let name = row.name.trim();
    if name.is_empty()
      || dates::validate_birthday(row.month, row.day, row.year, dates::today()).is_err()
    {
      report.skipped += 1;
      continue;
    }
    let group = match row.group.trim() {
      "" => crate::persistence::DEFAULT_BIRTHDAY_GROUP,
      other => other,
    };
    let applied = match local_clock(&tx, "birthdays", &row.uuid)? {
      Some((_, clock)) if clock >= row.sync_clock => false,
      Some((id, _)) => {
        tx.execute(
          "UPDATE birthdays SET person_name = ?1, group_name = ?2, birth_month = ?3, birth_day = ?4,
              birth_year = ?5, note = ?6, sync_clock = ?7
            WHERE birthday_id = ?8",
          params![name, group, row.month, row.day, row.year, row.note, row.sync_clock, id],
        )?;
        true
      }
      None if deleted_after(&tx, "birthday", &row.uuid, &row.sync_clock)? => false,
      None => {
        tx.execute(
          "INSERT INTO birthdays (person_name, group_name, birth_month, birth_day, birth_year, note, created_at, uuid, sync_clock)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, DATETIME('now', 'localtime')), ?8, ?9)",
          params![name, group, row.month, row.day, row.year, row.note, row.created_at, row.uuid, row.sync_clock],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.tracked_dates {
    let title = row.title.trim();
    if title.is_empty()
      || chrono::NaiveDate::parse_from_str(&row.target_date, dates::DATE_FORMAT).is_err()
    {
      report.skipped += 1;
      continue;
    }
    let project_id = local_id(&tx, "projects", "project_id", row.project_uuid.as_deref())?;
    let applied = match local_clock(&tx, "tracked_dates", &row.uuid)? {
      Some((_, clock)) if clock >= row.sync_clock => false,
      Some((id, _)) => {
        tx.execute(
          "UPDATE tracked_dates SET title = ?1, target_date = ?2, project_id = ?3, note = ?4, sync_clock = ?5
            WHERE date_id = ?6",
          params![title, row.target_date, project_id, row.note, row.sync_clock, id],
        )?;
        true
      }
      None if deleted_after(&tx, "tracked_date", &row.uuid, &row.sync_clock)? => false,
      None => {
        tx.execute(
          "INSERT INTO tracked_dates (title, target_date, project_id, note, created_at, uuid, sync_clock)
            VALUES (?1, ?2, ?3, ?4, COALESCE(?5, DATETIME('now', 'localtime')), ?6, ?7)",
          params![title, row.target_date, project_id, row.note, row.created_at, row.uuid, row.sync_clock],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.decisions {
    let title = row.title.trim();
    let kind_ok = DecisionKind::parse_str(&row.kind).ok();
    let state_ok = DecisionState::parse_str(&row.state).ok();
    let options_ok = serde_json::from_str::<Vec<DecisionOption>>(&row.options_json).is_ok_and(|opts| {
      opts.len() <= MAX_OPTIONS
        && opts.iter().all(|o| {
          !o.label.trim().is_empty()
            && o.label.chars().count() <= MAX_OPTION_LABEL
            && o.description.as_deref().is_none_or(|d| d.chars().count() <= MAX_OPTION_DESC)
        })
    });
    let selected_ok = row.selected_options_json.as_deref()
      .is_none_or(|s| serde_json::from_str::<Vec<String>>(s).is_ok_and(|sel| sel.len() <= MAX_OPTIONS));
    let context_ok = row.context.as_deref().is_none_or(|c| c.chars().count() <= MAX_CONTEXT);
    let notes_ok = row.notes.as_deref().is_none_or(|n| n.chars().count() <= MAX_NOTES);
    let (Some(kind), Some(state)) = (kind_ok, state_ok) else {
      report.skipped += 1;
      continue;
    };
    if title.is_empty() || title.chars().count() > MAX_TITLE || !options_ok || !selected_ok || !context_ok || !notes_ok {
      report.skipped += 1;
      continue;
    }
    let project_id = local_id(&tx, "projects", "project_id", row.project_uuid.as_deref())?;
    let task_id = local_id(&tx, "tasks", "task_id", row.task_uuid.as_deref())?;
    let allow_multiple = i64::from(row.allow_multiple && kind == DecisionKind::Alternatives);
    let approved = row.approved.map(i64::from);
    let applied = match local_clock(&tx, "decisions", &row.uuid)? {
      Some((_, clock)) if clock >= row.sync_clock => false,
      Some((id, _)) => {
        tx.execute(
          "UPDATE decisions SET title = ?1, context = ?2, kind = ?3, allow_multiple = ?4, options_json = ?5,
              state = ?6, selected_options_json = ?7, approved = ?8, notes = ?9, project_id = ?10, task_id = ?11,
              created_by = ?12, updated_at = COALESCE(?13, updated_at), decided_at = ?14, sync_clock = ?15
            WHERE decision_id = ?16",
          params![title, row.context, kind.as_str(), allow_multiple, row.options_json, state.as_str(),
            row.selected_options_json, approved, row.notes, project_id, task_id, row.created_by,
            row.updated_at, row.decided_at, row.sync_clock, id],
        )?;
        true
      }
      None if deleted_after(&tx, "decision", &row.uuid, &row.sync_clock)? => false,
      None => {
        tx.execute(
          "INSERT INTO decisions (title, context, kind, allow_multiple, options_json, state, selected_options_json,
              approved, notes, project_id, task_id, created_by, created_at, updated_at, decided_at, uuid, sync_clock)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
              COALESCE(?13, DATETIME('now', 'localtime')), COALESCE(?14, DATETIME('now', 'localtime')),
              ?15, ?16, ?17)",
          params![title, row.context, kind.as_str(), allow_multiple, row.options_json, state.as_str(),
            row.selected_options_json, approved, row.notes, project_id, task_id, row.created_by,
            row.created_at, row.updated_at, row.decided_at, row.uuid, row.sync_clock],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  for row in &set.decision_attachments {
    let Some(decision_id) = local_id(&tx, "decisions", "decision_id", Some(&row.decision_uuid))? else {
      report.skipped += 1;
      continue;
    };
    let label_ok = row.label.as_deref().is_none_or(|l| l.chars().count() <= MAX_OPTION_LABEL);
    let Ok(kind) = AttachmentKind::parse_str(&row.kind) else {
      report.skipped += 1;
      continue;
    };
    if !label_ok {
      report.skipped += 1;
      continue;
    }
    let (mime_type, content_text, content_blob): (Option<String>, Option<String>, Option<Vec<u8>>) = match kind {
      AttachmentKind::Mermaid => {
        let Some(raw) = row.content_text.as_deref() else {
          report.skipped += 1;
          continue;
        };
        let Ok(text) = decisions::validate_mermaid_text(raw) else {
          report.skipped += 1;
          continue;
        };
        (Some("text/vnd.mermaid".to_string()), Some(text), None)
      }
      AttachmentKind::Image => {
        let Some(b64) = row.content_base64.as_deref() else {
          report.skipped += 1;
          continue;
        };
        let Ok(bytes) = decisions::decode_base64_bounded(b64, MAX_IMAGE_BYTES) else {
          report.skipped += 1;
          continue;
        };
        let Ok(mime) = decisions::validate_image_bytes(&bytes) else {
          report.skipped += 1;
          continue;
        };
        (Some(mime.to_string()), None, Some(bytes))
      }
    };
    let applied = match local_clock(&tx, "decision_attachments", &row.uuid)? {
      Some((_, clock)) if clock >= row.sync_clock => false,
      Some((id, _)) => {
        tx.execute(
          "UPDATE decision_attachments SET decision_id = ?1, kind = ?2, label = ?3, mime_type = ?4,
              content_text = ?5, content_blob = ?6, sort_order = ?7, sync_clock = ?8
            WHERE attachment_id = ?9",
          params![decision_id, kind.as_str(), row.label, mime_type, content_text, content_blob,
            row.sort_order, row.sync_clock, id],
        )?;
        true
      }
      None if deleted_after(&tx, "decision_attachment", &row.uuid, &row.sync_clock)? => false,
      None => {
        let existing_count: i64 = tx.query_row(
          "SELECT COUNT(*) FROM decision_attachments WHERE decision_id = ?1",
          params![decision_id],
          |r| r.get(0),
        )?;
        if existing_count >= MAX_ATTACHMENTS as i64 {
          report.skipped += 1;
          continue;
        }
        tx.execute(
          "INSERT INTO decision_attachments (decision_id, kind, label, mime_type, content_text, content_blob,
              sort_order, created_at, uuid, sync_clock)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, COALESCE(?8, DATETIME('now', 'localtime')), ?9, ?10)",
          params![decision_id, kind.as_str(), row.label, mime_type, content_text, content_blob,
            row.sort_order, row.created_at, row.uuid, row.sync_clock],
        )?;
        true
      }
    };
    count(&mut report, &mut arrived, applied, &row.sync_clock);
  }

  if let Some(setting) = &set.private_default {
    if setting.sync_clock.trim().is_empty() {
      report.skipped += 1;
    } else {
      let local_clock: Option<String> = tx.query_row(
        "SELECT value FROM app_meta WHERE key = ?1",
        params![crate::persistence::META_PRIVATE_DEFAULT_CLOCK],
        |r| r.get(0),
      ).optional()?;
      let applied = match local_clock.as_deref() {
        Some(clock) if clock >= setting.sync_clock.as_str() => false,
        _ => {
          let val = if setting.value { "1" } else { "0" };
          tx.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![crate::persistence::META_PRIVATE_DEFAULT, val],
          )?;
          tx.execute(
            "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![crate::persistence::META_PRIVATE_DEFAULT_CLOCK, setting.sync_clock],
          )?;
          true
        }
      };
      count(&mut report, &mut arrived, applied, &setting.sync_clock);
    }
  }

  for row in &set.settings {
    // Chave de uma versão mais nova: fora da contagem, para o cliente segurar o cursor e mandar de novo
    // quando este aparelho atualizar.
    if !persistence::SYNCED_SETTINGS.contains(&row.key.as_str()) {
      continue;
    }
    if row.sync_clock.trim().is_empty() || !persistence::is_valid_setting(&row.key, &row.value) {
      report.skipped += 1;
      continue;
    }
    let local_clock: Option<String> = tx.query_row(
      "SELECT value FROM app_meta WHERE key = ?1", params![persistence::setting_clock_key(&row.key)], |r| r.get(0),
    ).optional()?;
    let newer = local_clock.is_none_or(|clock| clock < row.sync_clock);
    if newer {
      persistence::write_synced_setting(&tx, &row.key, &row.value, &row.sync_clock)?;
    }
    count(&mut report, &mut arrived, newer, &row.sync_clock);
  }

  for tombstone in &set.tombstones {
    let table = match tombstone.entity.as_str() {
      "project" => "projects",
      "task" => "tasks",
      "history" => "task_history",
      "suggestion" => "suggestions",
      "task_link" => "task_links",
      "birthday" => "birthdays",
      "tracked_date" => "tracked_dates",
      "decision" => "decisions",
      "decision_attachment" => "decision_attachments",
      _ => continue,
    };
    // Uma edição local depois da exclusão remota vence: a linha fica (e volta para o outro lado).
    if let Some((id, clock)) = local_clock(&tx, table, &tombstone.uuid)?
      && clock < tombstone.sync_clock {
        let pk = match table {
          "projects" => "project_id",
          "tasks" => "task_id",
          "task_history" => "task_history_id",
          "task_links" => "link_id",
          "birthdays" => "birthday_id",
          "tracked_dates" => "date_id",
          "decisions" => "decision_id",
          "decision_attachments" => "attachment_id",
          _ => "suggestion_id",
        };
        tx.execute(&format!("DELETE FROM {table} WHERE {pk} = ?1"), params![id])?;
        report.deleted += 1;
      }
    let new = tx.execute(
      "INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES (?1, ?2, ?3)
        ON CONFLICT(entity, uuid) DO UPDATE SET sync_clock = excluded.sync_clock WHERE excluded.sync_clock > sync_clock",
      params![tombstone.entity, tombstone.uuid, tombstone.sync_clock],
    )? > 0;
    if new {
      arrived.push(&tombstone.sync_clock);
    }
  }

  if !set.task_links.is_empty() {
    crate::links::settle(&tx)?;
  }

  if accept_sessions {
    for row in &set.sessions {
      let project_id = local_id(&tx, "projects", "project_id", row.project_uuid.as_deref())?;
      let task_id = local_id(&tx, "tasks", "task_id", row.task_uuid.as_deref())?;
      tx.execute(
        "INSERT INTO agent_sessions (session_id, agent, project_id, cwd, state, started_at, last_seen_at, task_id, remote_url)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
          ON CONFLICT(session_id) DO UPDATE SET agent = excluded.agent, project_id = excluded.project_id,
            cwd = excluded.cwd, state = excluded.state, last_seen_at = excluded.last_seen_at, task_id = excluded.task_id,
            remote_url = excluded.remote_url
          WHERE excluded.last_seen_at >= agent_sessions.last_seen_at",
        params![row.session_id, row.agent, project_id, row.cwd, row.state, row.started_at, row.last_seen_at, task_id, row.remote_url],
      )?;
    }
  }

  if accept_sessions {
    crate::usage::import(&tx, &set.usage, dates::now())?;
    crate::periods::import(&tx, &set.device, &set.agent_periods, dates::now())?;
  }

  // Um relógio só para tudo, depois de aplicar: maior que qualquer cursor já entregue.
  if !arrived.is_empty() {
    let now: String = tx.query_row("SELECT arca_clock()", [], |r| r.get(0))?;
    let mut stmt = tx.prepare(
      "INSERT INTO sync_arrivals (sync_clock, arrived_at) VALUES (?1, ?2)
        ON CONFLICT(sync_clock) DO UPDATE SET arrived_at = excluded.arrived_at",
    )?;
    for clock in arrived {
      stmt.execute(params![clock, now])?;
    }
  }

  tx.commit()?;

  // Uma tarefa concluída no outro aparelho num dia anterior entra no histórico agora.
  report.archived = db.archive_done_before(dates::today())?;
  Ok(report)
}

// ---------- Pares (lado cliente) e token (lado servidor) ----------

pub const META_SYNC_TOKEN: &str = "sync_token";

/// Token que os clientes pareados precisam enviar. Criado na primeira vez.
pub fn server_token(db: &Database) -> Result<String> {
  if let Some(token) = db.get_meta(META_SYNC_TOKEN)? {
    return Ok(token);
  }
  let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
  db.set_meta(META_SYNC_TOKEN, &token)?;
  Ok(token)
}

/// Troca o token, desfazendo todos os pareamentos.
pub fn rotate_server_token(db: &Database) -> Result<String> {
  db.conn().execute("DELETE FROM app_meta WHERE key = ?1", params![META_SYNC_TOKEN])?;
  server_token(db)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peer {
  pub device: String,
  pub name: String,
  pub url: String,
  pub token: String,
  pub last_pulled: String,
  pub last_pushed: String,
  pub last_synced_at: Option<String>,
}

pub fn save_peer(db: &Database, device: &str, name: &str, url: &str, token: &str) -> Result<()> {
  db.conn().execute(
    "INSERT INTO sync_peers (peer_device, name, url, token) VALUES (?1, ?2, ?3, ?4)
      ON CONFLICT(peer_device) DO UPDATE SET name = excluded.name, url = excluded.url, token = excluded.token",
    params![device, name, url, token],
  )?;
  Ok(())
}

pub fn peers(db: &Database) -> Result<Vec<Peer>> {
  let mut stmt = db.conn().prepare(
    "SELECT peer_device, name, url, token, last_pulled, last_pushed, last_synced_at FROM sync_peers ORDER BY name",
  )?;
  let peers = stmt.query_map([], |r| Ok(Peer {
    device: r.get(0)?, name: r.get(1)?, url: r.get(2)?, token: r.get(3)?, last_pulled: r.get(4)?,
    last_pushed: r.get(5)?, last_synced_at: r.get(6)?,
  }))?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(peers)
}

pub fn remove_peer(db: &Database, device: &str) -> Result<()> {
  db.conn().execute("DELETE FROM sync_peers WHERE peer_device = ?1", params![device])?;
  Ok(())
}

pub fn update_peer_cursors(db: &Database, device: &str, last_pulled: &str, last_pushed: &str) -> Result<()> {
  let rows = db.conn().execute(
    "UPDATE sync_peers SET last_pulled = ?1, last_pushed = ?2, last_synced_at = DATETIME('now', 'localtime')
      WHERE peer_device = ?3",
    params![last_pulled, last_pushed, device],
  ).context("Fail to update peer")?;
  if rows == 0 {
    anyhow::bail!("Servidor pareado '{device}' não encontrado");
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::persistence::{NewTask, Policy, SessionState, Status, TaskEdit, USER};

  /// Cursores de um cliente em relação a um servidor, como o `sync_peers` guardaria.
  #[derive(Default)]
  struct Cursors {
    pulled: String,
    pushed: String,
  }

  fn sync(client: &Database, server: &Database, cursors: &mut Cursors) -> (ApplyReport, ApplyReport) {
    let push = changes_since(client, &cursors.pushed, Some(&server.device_id()), false).unwrap();
    let on_server = apply(server, &push, false).unwrap();
    cursors.pushed = push.cursor;

    let pull = changes_since(server, &cursors.pulled, Some(&client.device_id()), true).unwrap();
    let on_client = apply(client, &pull, true).unwrap();
    cursors.pulled = pull.cursor;
    (on_server, on_client)
  }

  fn add(db: &Database, title: &str, project_id: Option<i64>) -> i64 {
    db.add_task(NewTask { title, daily: false, status: Status::Shelf, due_date: None, project_id, created_by: USER, ..Default::default() }).unwrap()
  }

  fn titles(db: &Database) -> Vec<(String, String, Option<String>)> {
    let mut tasks: Vec<_> = db.get_tasks(crate::persistence::TaskFilter { project_id: None, authors: crate::persistence::Authors::All })
      .unwrap().into_iter().map(|t| (t.title, t.status.as_str().to_string(), t.project_name)).collect();
    tasks.sort();
    tasks
  }

  fn uuid_of(db: &Database, id: i64) -> String {
    db.conn().query_row("SELECT uuid FROM tasks WHERE task_id = ?1", params![id], |r| r.get(0)).unwrap()
  }

  fn id_of(db: &Database, uuid: &str) -> i64 {
    db.conn().query_row("SELECT task_id FROM tasks WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap()
  }

  #[test]
  fn writes_are_stamped_by_triggers() {
    let db = Database::open_in_memory().unwrap();
    let id = add(&db, "x", None);
    let read = |db: &Database| -> (String, String) {
      db.conn().query_row("SELECT uuid, sync_clock FROM tasks WHERE task_id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    let (uuid, first) = read(&db);
    assert_eq!(uuid.len(), 36);
    assert_eq!(clock::device_of(&first), Some(db.device_id().as_str()));

    db.change_task_status(id, Status::Cart).unwrap();
    let (_, second) = read(&db);
    assert!(second > first);

    db.delete_task(id).unwrap();
    let tomb: String = db.conn().query_row("SELECT sync_clock FROM sync_tombstones WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap();
    assert!(tomb > second);
  }

  #[test]
  fn two_devices_converge() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();

    let project = pc.add_project("arca", Policy::Own).unwrap();
    let readme = add(&pc, "README", Some(project));
    pc.upsert_session("s1", "claude-code", Some(project), "c:/x", SessionState::Working).unwrap();
    pc.set_session_task("s1", Some(readme)).unwrap();

    sync(&phone, &pc, &mut cursors);
    assert_eq!(titles(&phone), titles(&pc));
    let phone_session = phone.get_sessions().unwrap().remove(0);
    assert_eq!(phone_session.task_title.as_deref(), Some("README"));
    assert_eq!(phone_session.project_name.as_deref(), Some("arca"));

    // Celular fora de casa: edita e cria; PC também cria.
    let on_phone = id_of(&phone, &uuid_of(&pc, readme));
    phone.change_task_status(on_phone, Status::Cart).unwrap();
    add(&phone, "Ideia no ônibus", None);
    add(&pc, "Do PC", Some(project));

    let (on_server, _) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_server.applied, 2);
    assert_eq!(titles(&phone), titles(&pc));
    assert!(titles(&pc).contains(&("README".into(), "CART".into(), Some("arca".into()))));

    // Sem mudanças, nada viaja (as linhas recebidas não voltam).
    let (again_server, again_client) = sync(&phone, &pc, &mut cursors);
    assert_eq!((again_server.applied, again_client.applied), (0, 0));
  }

  #[test]
  fn last_write_wins_and_deletes_propagate() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let id = add(&pc, "Original", None);
    let gone = add(&pc, "Vai sumir", None);
    sync(&phone, &pc, &mut cursors);

    let phone_id = id_of(&phone, &uuid_of(&pc, id));
    pc.edit_task(id, TaskEdit { title: Some("Do PC"), ..Default::default() }).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    phone.edit_task(phone_id, TaskEdit { title: Some("Do celular, depois"), ..Default::default() }).unwrap();
    phone.delete_task(id_of(&phone, &uuid_of(&pc, gone))).unwrap();

    sync(&phone, &pc, &mut cursors);
    assert_eq!(titles(&pc), vec![("Do celular, depois".into(), "SHELF".into(), None)]);
    assert_eq!(titles(&phone), titles(&pc));
  }

  #[test]
  fn both_rollovers_do_not_duplicate_history() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let id = add(&pc, "Feita ontem", None);
    pc.conn().execute("UPDATE tasks SET task_status = 'DONE', done_at = '2026-10-28 10:00:00' WHERE task_id = ?1", params![id]).unwrap();

    // O celular recebe a tarefa concluída e, ao aplicar, já faz a virada.
    let pull = changes_since(&pc, "", Some(&phone.device_id()), true).unwrap();
    assert_eq!(apply(&phone, &pull, true).unwrap().archived, 1);
    // O PC faz a mesma virada por conta própria, antes de saber do celular.
    assert_eq!(pc.archive_done_before(dates::today()).unwrap(), 1);

    sync(&phone, &pc, &mut cursors);
    assert_eq!(pc.get_history().unwrap().len(), 1);
    assert_eq!(phone.get_history().unwrap().len(), 1);
    assert!(titles(&pc).is_empty() && titles(&phone).is_empty());
  }

  #[test]
  fn project_name_clash_is_renamed() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    pc.add_project("mestrado", Policy::Own).unwrap();
    phone.add_project("mestrado", Policy::All).unwrap();
    sync(&phone, &pc, &mut Cursors::default());
    let mut names: Vec<_> = pc.get_projects().unwrap().into_iter().map(|p| p.name).collect();
    names.sort();
    assert_eq!(names, vec!["mestrado", "mestrado (2)"]);
  }

  #[test]
  fn muted_project_syncs_and_old_peers_keep_it() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let id = pc.add_project("tcc", Policy::Own).unwrap();
    pc.set_project_muted(id, true).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert!(phone.get_projects().unwrap()[0].muted);

    // Uma versão anterior não manda o campo: a mudança dela entra, o silêncio fica.
    let mut set = changes_since(&pc, "", None, false).unwrap();
    let row = &mut set.projects[0];
    row.muted = None;
    row.agent_policy = "ALL".into();
    row.sync_clock = format!("9{}", row.sync_clock);
    let json = serde_json::to_value(&set).unwrap();
    assert!(json["projects"][0].get("muted").is_none());
    let old: ChangeSet = serde_json::from_value(json).unwrap();
    apply(&phone, &old, false).unwrap();
    let project = phone.get_projects().unwrap().remove(0);
    assert_eq!(project.policy, Policy::All);
    assert!(project.muted);

    // Dessilenciar também viaja.
    let phone_id = project.id;
    phone.set_project_muted(phone_id, false).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert!(!pc.get_projects().unwrap()[0].muted);
  }

  #[test]
  fn suggestions_sync_both_ways() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let id = add(&pc, "Tarefa", None);
    let s = pc.add_suggestion(id, "agent:claude-code", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), Some("pronto")).unwrap();
    sync(&phone, &pc, &mut cursors);

    let on_phone = phone.get_suggestions(true).unwrap().remove(0);
    assert_eq!(on_phone.reason.as_deref(), Some("pronto"));
    crate::suggestions::approve(&phone, on_phone.id).unwrap();

    sync(&phone, &pc, &mut cursors);
    assert_eq!(pc.get_suggestion(s).unwrap().state, crate::persistence::SuggestionState::Approved);
    assert_eq!(pc.get_task(id).unwrap().status, Status::Done);
  }

  #[test]
  fn rejection_reason_syncs_and_old_peers_still_parse() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let id = add(&pc, "Tarefa", None);
    let s = pc.add_suggestion(id, "agent:codex", crate::persistence::SuggestionAction::Delete, &serde_json::json!({}), None).unwrap();
    sync(&phone, &pc, &mut cursors);

    let on_phone = phone.get_suggestions(true).unwrap().remove(0);
    crate::suggestions::reject(&phone, on_phone.id, Some("ainda vou usar")).unwrap();
    sync(&phone, &pc, &mut cursors);
    let on_pc = pc.get_suggestion(s).unwrap();
    assert_eq!(on_pc.state, crate::persistence::SuggestionState::Rejected);
    assert_eq!(on_pc.rejection_reason.as_deref(), Some("ainda vou usar"));

    // Rejeitada antes de chegar ao outro aparelho: o motivo vai junto na primeira cópia (INSERT).
    let late = pc.add_suggestion(id, "agent:codex", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), None).unwrap();
    crate::suggestions::reject(&pc, late, Some("não está pronta")).unwrap();
    sync(&phone, &pc, &mut cursors);
    let copy = phone.get_suggestions(false).unwrap().into_iter().find(|x| x.rejection_reason.as_deref() == Some("não está pronta"));
    assert_eq!(copy.map(|x| x.state), Some(crate::persistence::SuggestionState::Rejected));

    // Sem motivo, o campo não vai no JSON; e um JSON sem ele (versão anterior) ainda é lido.
    let row: SuggestionRow = serde_json::from_str(r#"{"uuid":"u","task_uuid":"t","created_by":"agent:x","action":"DONE","payload":"{}",
      "reason":null,"state":"REJECTED","created_at":null,"resolved_at":null,"sync_clock":"c"}"#).unwrap();
    assert_eq!(row.rejection_reason, None);
    assert!(!serde_json::to_string(&row).unwrap().contains("rejection_reason"));
  }

  #[test]
  fn peers_and_token() {
    let db = Database::open_in_memory().unwrap();
    let token = server_token(&db).unwrap();
    assert_eq!(token.len(), 64);
    assert_eq!(server_token(&db).unwrap(), token);
    assert_ne!(rotate_server_token(&db).unwrap(), token);

    save_peer(&db, "pc-1", "PC", "http://192.168.0.10:7377", "t").unwrap();
    update_peer_cursors(&db, "pc-1", "a", "b").unwrap();
    let peer = peers(&db).unwrap().remove(0);
    assert_eq!((peer.last_pulled.as_str(), peer.last_pushed.as_str()), ("a", "b"));
    assert!(update_peer_cursors(&db, "outro", "a", "b").is_err());
  }

  #[test]
  fn birthdays_and_tracked_dates_sync_both_ways() {
    use crate::persistence::{BirthdayEdit, NewBirthday, NewTrackedDate, TrackedDateEdit};
    use chrono::NaiveDate;

    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();

    let proj = pc.add_project("viagem", Policy::Own).unwrap();
    let b_id = pc.add_birthday(NewBirthday {
      name: "Ana",
      group: "Família",
      month: 4,
      day: 12,
      year: Some(1992),
      note: Some("bolo de chocolate"),
    }).unwrap();
    let d_id = pc.add_tracked_date(NewTrackedDate {
      title: "Passaporte",
      target_date: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
      project_id: Some(proj),
      note: None,
    }).unwrap();

    sync(&phone, &pc, &mut cursors);
    let phone_b = phone.get_birthdays().unwrap();
    let phone_d = phone.get_tracked_dates(None).unwrap();
    assert_eq!(phone_b.len(), 1);
    assert_eq!(phone_b[0].group, "Família");
    assert_eq!(phone_d.len(), 1);
    assert_eq!(phone_d[0].project_name.as_deref(), Some("viagem"));

    // Edição no celular e exclusão no PC convergem.
    phone.edit_birthday(phone_b[0].id, BirthdayEdit {
      group: Some("Trabalho"),
      note: Some(Some("alergia a nozes")),
      ..Default::default()
    }).unwrap();
    phone.edit_tracked_date(phone_d[0].id, TrackedDateEdit {
      title: Some("Renovar passaporte"),
      ..Default::default()
    }).unwrap();
    pc.delete_birthday(b_id).unwrap();

    sync(&phone, &pc, &mut cursors);
    // Edição no celular é posterior à exclusão no PC ou ambas passam pelo cursor; verifica convergência dos dois lados.
    assert_eq!(pc.get_birthdays().unwrap().len(), phone.get_birthdays().unwrap().len());
    assert_eq!(pc.get_tracked_date(d_id).unwrap().title, "Renovar passaporte");

    phone.delete_tracked_date(phone_d[0].id).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert!(pc.get_tracked_dates(None).unwrap().is_empty());
    assert!(phone.get_tracked_dates(None).unwrap().is_empty());
  }

  #[test]
  fn malformed_birthdays_and_tracked_dates_are_skipped() {
    let db = Database::open_in_memory().unwrap();
    let set = ChangeSet {
      device: "remote".into(),
      cursor: "000010-remote".into(),
      birthdays: vec![
        BirthdayRow {
          uuid: "b-bad-month".into(), name: "Mes".into(), group: "Amigos".into(),
          month: 13, day: 1, year: None, note: None, created_at: None, sync_clock: "000001-remote".into(),
        },
        BirthdayRow {
          uuid: "b-bad-day".into(), name: "Fev".into(), group: "Amigos".into(),
          month: 2, day: 30, year: None, note: None, created_at: None, sync_clock: "000002-remote".into(),
        },
        BirthdayRow {
          uuid: "b-bad-leap-year".into(), name: "AnoNaoBissexto".into(), group: "Amigos".into(),
          month: 2, day: 29, year: Some(2023), note: None, created_at: None, sync_clock: "000002b-remote".into(),
        },
        BirthdayRow {
          uuid: "b-blank-name".into(), name: "   ".into(), group: "Amigos".into(),
          month: 5, day: 10, year: None, note: None, created_at: None, sync_clock: "000003-remote".into(),
        },
        BirthdayRow {
          uuid: "b-ok".into(), name: "  Joao ".into(), group: "   ".into(),
          month: 2, day: 29, year: Some(1996), note: None, created_at: None, sync_clock: "000004-remote".into(),
        },
      ],
      tracked_dates: vec![
        TrackedDateRow {
          uuid: "d-bad-date".into(), title: "Invalida".into(), target_date: "2026-99-99".into(),
          project_uuid: None, note: None, created_at: None, sync_clock: "000005-remote".into(),
        },
        TrackedDateRow {
          uuid: "d-blank-title".into(), title: "  ".into(), target_date: "2026-12-20".into(),
          project_uuid: None, note: None, created_at: None, sync_clock: "000006-remote".into(),
        },
        TrackedDateRow {
          uuid: "d-ok".into(), title: " Entrega ".into(), target_date: "2026-12-20".into(),
          project_uuid: None, note: None, created_at: None, sync_clock: "000007-remote".into(),
        },
      ],
      ..Default::default()
    };

    let report = apply(&db, &set, false).unwrap();
    assert_eq!(report.applied, 2);
    assert_eq!(report.skipped, 6);

    let birthdays = db.get_birthdays().unwrap();
    assert_eq!(birthdays.len(), 1);
    assert_eq!(birthdays[0].name, "Joao");
    assert_eq!(birthdays[0].group, crate::persistence::DEFAULT_BIRTHDAY_GROUP);

    let tracked = db.get_tracked_dates(None).unwrap();
    assert_eq!(tracked.len(), 1);
    assert_eq!(tracked[0].title, "Entrega");
  }

  #[test]
  fn legacy_changeset_and_migration_11_upgrade_work() {
    let legacy_json = serde_json::json!({
      "device": "old-pc",
      "cursor": "000005-old-pc",
      "projects": [],
      "tasks": [{
        "uuid": "t-legacy",
        "title": "Da versao antiga",
        "status": "CART",
        "daily": false,
        "created_at": null,
        "updated_at": null,
        "due_date": null,
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "000005-old-pc"
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let set: ChangeSet = serde_json::from_str(&legacy_json).unwrap();
    let mem = Database::open_in_memory().unwrap();
    let report = apply(&mem, &set, false).unwrap();
    assert_eq!(report.applied, 1);
    assert_eq!(mem.get_tasks(Default::default()).unwrap()[0].title, "Da versao antiga");

    let dir = std::env::temp_dir().join(format!("arca-m11-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("upgrade.db");
    let _ = std::fs::remove_file(&db_path);

    {
      static MIGRATIONS_DIR: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/migrations");
      let migrations = rusqlite_migration::Migrations::from_directory(&MIGRATIONS_DIR).unwrap();
      let mut conn = rusqlite::Connection::open(&db_path).unwrap();
      let flags = rusqlite::functions::FunctionFlags::SQLITE_UTF8;
      conn.create_scalar_function("arca_uuid", 0, flags, |_| Ok(uuid::Uuid::new_v4().to_string())).unwrap();
      conn.create_scalar_function("arca_clock", 0, flags, |_| Ok("000001-test".to_string())).unwrap();
      migrations.to_version(&mut conn, 9).unwrap();
      conn.execute(
        "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed)
          VALUES ('peer-1', 'Celular', 'http://127.0.0.1:7377', 'tok', '000010-peer', '000020-local')",
        [],
      ).unwrap();
    }

    let upgraded = Database::init(&db_path).unwrap();
    let peer = peers(&upgraded).unwrap().remove(0);
    assert_eq!(peer.last_pulled, "");
    assert_eq!(peer.last_pushed, "");
    drop(upgraded);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn periodic_task_syncs_clears_and_preserves_for_legacy_peer() {
    use chrono::NaiveDate;

    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();

    let anchor = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
    let id = pc.add_task(NewTask {
      title: "Trocar filtro",
      status: Status::Cart,
      due_date: Some(anchor),
      created_by: USER,
      repeat_every_days: Some(15),
      repeat_anchor: Some(anchor),
      ..Default::default()
    }).unwrap();
    let task_uuid = uuid_of(&pc, id);

    // PC -> celular leva intervalo e âncora.
    sync(&phone, &pc, &mut cursors);
    let on_phone = phone.get_tasks(Default::default()).unwrap().remove(0);
    assert_eq!(on_phone.repeat_every_days, Some(15));
    assert_eq!(on_phone.repeat_anchor, Some(anchor));

    // Payload legado (sem os campos novos) com relógio mais novo preserva a periodicidade local.
    let legacy_json = serde_json::json!({
      "device": "old-pc",
      "cursor": "9999999999999:0001:old-pc",
      "projects": [],
      "tasks": [{
        "uuid": task_uuid,
        "title": "Trocar filtro (editado antigo)",
        "status": "CART",
        "daily": false,
        "created_at": null,
        "updated_at": null,
        "due_date": "2026-12-22",
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "9999999999999:0001:old-pc"
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let legacy_set: ChangeSet = serde_json::from_str(&legacy_json).unwrap();
    assert_eq!(apply(&phone, &legacy_set, false).unwrap().applied, 1);
    let preserved = phone.get_task(on_phone.id).unwrap();
    assert_eq!(preserved.title, "Trocar filtro (editado antigo)");
    assert_eq!(preserved.repeat_every_days, Some(15));
    assert_eq!(preserved.repeat_anchor, Some(anchor));

    // Dispositivo novo limpando periodicidade (null explícito) propaga a limpeza.
    let clear_json = serde_json::json!({
      "device": "new-pc",
      "cursor": "9999999999999:0002:new-pc",
      "projects": [],
      "tasks": [{
        "uuid": task_uuid,
        "title": "Trocar filtro (única)",
        "status": "CART",
        "daily": false,
        "created_at": null,
        "updated_at": null,
        "due_date": null,
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "9999999999999:0002:new-pc",
        "repeat_every_days": null,
        "repeat_anchor": null
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let clear_set: ChangeSet = serde_json::from_str(&clear_json).unwrap();
    assert_eq!(apply(&phone, &clear_set, false).unwrap().applied, 1);
    let cleared = phone.get_task(on_phone.id).unwrap();
    assert_eq!(cleared.repeat_every_days, None);
    assert_eq!(cleared.repeat_anchor, None);

    // Valor inválido de intervalo vindo do sync é ignorado sem gravar lixo.
    let bad_json = serde_json::json!({
      "device": "bad-pc",
      "cursor": "9999999999999:0003:bad-pc",
      "projects": [],
      "tasks": [{
        "uuid": "t-bad-repeat",
        "title": "Inválida",
        "status": "CART",
        "daily": false,
        "created_at": null,
        "updated_at": null,
        "due_date": null,
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "9999999999999:0003:bad-pc",
        "repeat_every_days": 1,
        "repeat_anchor": null
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let bad_set: ChangeSet = serde_json::from_str(&bad_json).unwrap();
    let report = apply(&phone, &bad_set, false).unwrap();
    assert_eq!(report.skipped, 1);

    // Tarefa simultaneamente diária e periódica vinda do sync também é ignorada.
    let conflict_json = serde_json::json!({
      "device": "bad-pc",
      "cursor": "9999999999999:0004:bad-pc",
      "projects": [],
      "tasks": [{
        "uuid": "t-conflict-repeat",
        "title": "Conflito",
        "status": "CART",
        "daily": true,
        "created_at": null,
        "updated_at": null,
        "due_date": null,
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "9999999999999:0004:bad-pc",
        "repeat_every_days": 7,
        "repeat_anchor": "2026-12-22"
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let conflict_set: ChangeSet = serde_json::from_str(&conflict_json).unwrap();
    let report = apply(&phone, &conflict_set, false).unwrap();
    assert_eq!(report.skipped, 1);

    // Peer legado (sem campos novos) marcando uma tarefa periódica como daily=true limpa periodicidade
    // para não deixar o banco em estado inconsistente (daily=true + repeat_every_days=Some).
    let legacy_daily_id = pc.add_task(NewTask {
      title: "Era periódica",
      status: Status::Cart,
      due_date: Some(anchor),
      created_by: USER,
      repeat_every_days: Some(15),
      repeat_anchor: Some(anchor),
      ..Default::default()
    }).unwrap();
    let legacy_daily_uuid = uuid_of(&pc, legacy_daily_id);
    let legacy_daily_json = serde_json::json!({
      "device": "old-pc",
      "cursor": "9999999999999:0005:old-pc",
      "projects": [],
      "tasks": [{
        "uuid": legacy_daily_uuid,
        "title": "Virou diária no legado",
        "status": "CART",
        "daily": true,
        "created_at": null,
        "updated_at": null,
        "due_date": "2026-12-22",
        "done_at": null,
        "project_uuid": null,
        "created_by": "user",
        "sync_clock": "9999999999999:0005:old-pc"
      }],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let legacy_daily_set: ChangeSet = serde_json::from_str(&legacy_daily_json).unwrap();
    assert_eq!(apply(&pc, &legacy_daily_set, false).unwrap().applied, 1);
    let converted = pc.get_task(legacy_daily_id).unwrap();
    assert!(converted.daily);
    assert_eq!(converted.repeat_every_days, None);
    assert_eq!(converted.repeat_anchor, None);
    // Edição posterior continua funcionando e o resync para outro peer novo aplica normalmente.
    pc.edit_task(legacy_daily_id, TaskEdit { title: Some("Editada após legado"), ..Default::default() }).unwrap();
    let mut other_cursors = Cursors::default();
    let third = Database::open_in_memory().unwrap();
    let (_, on_third) = sync(&third, &pc, &mut other_cursors);
    assert!(on_third.applied >= 1);
    let on_third_task = third.get_tasks(Default::default()).unwrap().into_iter().find(|t| t.uuid == legacy_daily_uuid).unwrap();
    assert!(on_third_task.daily);
    assert_eq!(on_third_task.repeat_every_days, None);
  }

  #[test]
  fn decisions_sync_bidirectional_with_attachments_and_tombstones() {
    use crate::decisions::{
      AttachmentKind, DecisionKind, DecisionOption, DecisionResolution, DecisionState, NewAttachment, NewDecision,
    };
    let png: &[u8] = &[
      0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
      0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
      0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
      0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
      0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();

    let pid = pc.add_project("arca", Policy::Own).unwrap();
    let tid = pc.add_task(NewTask { title: "task", project_id: Some(pid), created_by: USER, ..Default::default() }).unwrap();
    let did = pc.create_decision(&NewDecision {
      title: "Banco de dados",
      context: Some("Qual usar?"),
      kind: DecisionKind::Alternatives,
      allow_multiple: false,
      options: vec![
        DecisionOption { id: "sqlite".into(), label: "SQLite".into(), description: None, recommended: true },
        DecisionOption { id: "pg".into(), label: "Postgres".into(), description: None, recommended: false },
      ],
      project_id: Some(pid),
      task_id: Some(tid),
      created_by: "agent:claude",
      attachments: vec![
        NewAttachment { kind: AttachmentKind::Mermaid, label: Some("Arquitetura".into()), mime_type: None, content_text: Some("graph TD; A-->B".into()), content_blob: None },
        NewAttachment { kind: AttachmentKind::Image, label: Some("Tela".into()), mime_type: None, content_text: None, content_blob: Some(png.to_vec()) },
      ],
    }).unwrap();

    // PC -> phone
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert!(on_phone.applied >= 5); // project, task, decision, 2 attachments
    let phone_d = phone.list_decisions(None, None).unwrap();
    assert_eq!(phone_d.len(), 1);
    assert_eq!(phone_d[0].title, "Banco de dados");
    assert_eq!(phone_d[0].attachment_count, 2);
    let phone_atts = phone.get_decision_attachments(phone_d[0].id).unwrap();
    assert_eq!(phone_atts[0].content_text.as_deref(), Some("graph TD; A-->B"));
    assert_eq!(phone_atts[1].content_blob.as_deref(), Some(png));

    // Phone resolves -> PC receives answer
    phone.resolve_decision(phone_d[0].id, &DecisionResolution {
      selected_options: vec!["sqlite".into()],
      approved: None,
      notes: Some("Simples e local".into()),
    }).unwrap();
    sync(&phone, &pc, &mut cursors);
    let pc_d = pc.get_decision(did).unwrap();
    assert_eq!(pc_d.state, DecisionState::Decided);
    assert_eq!(pc_d.selected_options, vec!["sqlite"]);
    assert_eq!(pc_d.notes.as_deref(), Some("Simples e local"));

    // PC reopens -> phone sees PENDING
    pc.reopen_decision(did).unwrap();
    sync(&phone, &pc, &mut cursors);
    let phone_reopened = phone.get_decision(phone_d[0].id).unwrap();
    assert_eq!(phone_reopened.state, DecisionState::Pending);
    assert!(phone_reopened.notes.is_none());

    // Invalid attachment skipped cleanly
    let bad_set = ChangeSet {
      device: "bad".into(),
      cursor: "9999999999999:0001:bad".into(),
      decision_attachments: vec![DecisionAttachmentRow {
        uuid: "bad-att".into(),
        decision_uuid: pc_d.uuid.clone(),
        kind: "IMAGE".into(),
        label: None,
        mime_type: Some("image/svg+xml".into()),
        content_text: None,
        content_base64: Some(decisions::encode_base64(b"<svg/>")),
        sort_order: 9,
        created_at: None,
        sync_clock: "9999999999999:0001:bad".into(),
      }],
      ..Default::default()
    };
    let rep = apply(&pc, &bad_set, false).unwrap();
    assert_eq!(rep.skipped, 1);

    // Delete propagates via tombstone
    pc.delete_decision(did).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert!(phone.list_decisions(None, None).unwrap().is_empty());

    // Legacy ChangeSet JSON without decisions keys deserializes cleanly
    let legacy: ChangeSet = serde_json::from_str(r#"{"device":"x","cursor":"","projects":[],"tasks":[],"history":[],"suggestions":[],"tombstones":[],"sessions":[]}"#).unwrap();
    assert!(legacy.is_empty());
  }

  #[test]
  fn private_projects_and_private_default_sync_with_legacy_compat() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();

    let pid = pc.add_project_with_privacy("pessoal", Policy::Own, true).unwrap();
    pc.set_private_by_default(true).unwrap();

    // PC -> phone
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_phone.applied, 2); // 1 project + 1 private_default
    assert!(phone.get_projects().unwrap()[0].private);
    assert!(phone.private_by_default().unwrap());

    // Segunda sincronização sem mudanças não reenvia nada.
    let (s2, c2) = sync(&phone, &pc, &mut cursors);
    assert_eq!((s2.applied, c2.applied), (0, 0));

    // Phone muda ambos -> PC converge (LWW).
    std::thread::sleep(std::time::Duration::from_millis(5));
    let phone_pid = phone.get_projects().unwrap()[0].id;
    phone.set_project_private(phone_pid, false).unwrap();
    phone.set_private_by_default(false).unwrap();
    let (on_pc, _) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_pc.applied, 2);
    assert!(!pc.get_project(pid).unwrap().private);
    assert!(!pc.private_by_default().unwrap());

    // Peer legado (sem campo `private` no JSON) atualizando o projeto preserva `private = true` local.
    pc.set_project_private(pid, true).unwrap();
    let proj_uuid: String = pc.conn().query_row(
      "SELECT uuid FROM projects WHERE project_id = ?1",
      params![pid],
      |r| r.get(0),
    ).unwrap();
    let legacy_proj_json = serde_json::json!({
      "device": "old-phone",
      "cursor": "9999999999999:0001:old-phone",
      "projects": [{
        "uuid": proj_uuid,
        "name": "pessoal-renomeado",
        "agent_policy": "NONE",
        "active_window_minutes": null,
        "created_at": null,
        "sync_clock": "9999999999999:0001:old-phone"
      }],
      "tasks": [],
      "history": [],
      "suggestions": [],
      "tombstones": [],
      "sessions": []
    }).to_string();
    let legacy_set: ChangeSet = serde_json::from_str(&legacy_proj_json).unwrap();
    assert_eq!(apply(&pc, &legacy_set, false).unwrap().applied, 1);
    let updated = pc.get_project(pid).unwrap();
    assert_eq!(updated.name, "pessoal-renomeado");
    assert!(updated.private, "peer legado não deve apagar flag private local");

    // Relógio mais antigo para private_default é ignorado (skipped).
    let stale_set = ChangeSet {
      device: "old".into(),
      cursor: "0000000000001:0001:old".into(),
      private_default: Some(SyncedBoolSetting {
        value: true,
        sync_clock: "0000000000001:0001:old".into(),
      }),
      ..Default::default()
    };
    let stale_rep = apply(&pc, &stale_set, false).unwrap();
    assert_eq!(stale_rep.skipped, 1);
    assert!(!pc.private_by_default().unwrap());
  }

  #[test]
  fn cart_limit_syncs_both_ways_and_last_change_wins() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();
    let mut cursors = Cursors::default();
    let pause = || std::thread::sleep(std::time::Duration::from_millis(5));

    pc.set_cart_limit(Some(7)).unwrap();
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_phone.applied, 1);
    assert_eq!(phone.cart_limit().unwrap(), Some(7));
    // Sem mudança, nada volta.
    let (on_pc, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!((on_pc, on_phone), Default::default());

    // Desligar também viaja.
    pause();
    phone.set_cart_limit(None).unwrap();
    let (on_pc, _) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_pc.applied, 1);
    assert_eq!(pc.cart_limit().unwrap(), None);

    // Mudança nos dois lados: vale a última, mesmo que a mais antiga chegue depois.
    pause();
    phone.set_cart_limit(Some(3)).unwrap();
    pause();
    pc.set_cart_limit(Some(9)).unwrap();
    let (on_pc, _) = sync(&phone, &pc, &mut cursors);
    assert_eq!((on_pc.applied, on_pc.skipped), (0, 1));
    assert_eq!((pc.cart_limit().unwrap(), phone.cart_limit().unwrap()), (Some(9), Some(9)));
  }

  fn carted(db: &Database, uuid: &str) -> Option<String> {
    db.conn().query_row("SELECT carted_at FROM tasks WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap()
  }

  fn row_of(db: &Database, uuid: &str) -> TaskRow {
    changes_since(db, "", None, false).unwrap().tasks.into_iter().find(|t| t.uuid == uuid).unwrap()
  }

  #[test]
  fn carted_at_and_lifetime_sync_both_ways() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let mut cursors = Cursors::default();
    let id = add(&pc, "t", None);
    let uuid = uuid_of(&pc, id);
    pc.change_task_status(id, Status::Cart).unwrap();
    pc.conn().execute("UPDATE tasks SET carted_at = '2020-01-01 10:00:00'", []).unwrap();
    pc.set_cart_lifetime(Some(5)).unwrap();
    pc.set_cart_auto_return(true).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!(carted(&phone, &uuid).as_deref(), Some("2020-01-01 10:00:00"));
    assert_eq!(phone.cart_lifetime().unwrap().unwrap().days, 5);
    assert!(phone.cart_auto_return().unwrap());

    std::thread::sleep(std::time::Duration::from_millis(5));
    let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
    phone.keep_in_cart(on_phone).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!(carted(&pc, &uuid), carted(&phone, &uuid));
    assert_ne!(carted(&pc, &uuid).as_deref(), Some("2020-01-01 10:00:00"));

    std::thread::sleep(std::time::Duration::from_millis(5));
    phone.change_task_status(on_phone, Status::Shelf).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!(carted(&pc, &uuid), None);
  }

  #[test]
  fn carted_at_from_an_old_peer_uses_its_updated_at() {
    let pc = Database::open_in_memory().unwrap();
    let id = add(&pc, "t", None);
    let uuid = uuid_of(&pc, id);
    let mut row = serde_json::to_value(row_of(&pc, &uuid)).unwrap();
    row.as_object_mut().unwrap().remove("carted_at");
    let mut minute = 0;
    let mut push = |uuid: &str, status: &str| {
      minute += 1;
      row["uuid"] = uuid.into();
      row["status"] = status.into();
      row["updated_at"] = format!("2026-12-01 10:{minute:02}:00").into();
      row["sync_clock"] = format!("9999999999999:{minute:05}:old").into();
      let task: TaskRow = serde_json::from_value(row.clone()).unwrap();
      assert_eq!(task.carted_at, None);
      let clock = task.sync_clock.clone();
      apply(&pc, &ChangeSet { cursor: clock.clone(), tasks: vec![task], ..Default::default() }, false).unwrap();
      assert_eq!(row_of(&pc, uuid).sync_clock, clock, "nada volta para um par antigo");
      carted(&pc, uuid)
    };
    assert_eq!(push(&uuid, "CART").as_deref(), Some("2026-12-01 10:01:00"));
    assert_eq!(push(&uuid, "CART").as_deref(), Some("2026-12-01 10:01:00"), "editar não recomeça");
    assert_eq!(push(&uuid, "SHELF"), None);
    assert_eq!(push("nova", "CART").as_deref(), Some("2026-12-01 10:04:00"));
    assert_eq!(push("outra", "SHELF"), None);
  }

  #[test]
  fn carted_at_is_completed_after_upgrade_without_echo() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let id = add(&pc, "t", None);
    let uuid = uuid_of(&pc, id);
    pc.change_task_status(id, Status::Cart).unwrap();
    sync(&phone, &pc, &mut Cursors::default());
    let entered = carted(&pc, &uuid);
    let forget = || {
      // Estado de quem recebeu a tarefa numa versão anterior: mesmo relógio, sem a data.
      let clock = row_of(&phone, &uuid).sync_clock;
      phone.conn().execute("UPDATE tasks SET carted_at = NULL, sync_clock = NULL", []).unwrap();
      phone.conn().execute("UPDATE tasks SET sync_clock = ?1", params![clock]).unwrap();
    };

    // Relógio igual: a data chega e a linha não muda de versão.
    forget();
    let mut cursors = Cursors::default();
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_phone.applied, 1);
    assert_eq!(carted(&phone, &uuid), entered);
    assert_eq!(row_of(&phone, &uuid).sync_clock, row_of(&pc, &uuid).sync_clock);
    let (a, b) = sync(&phone, &pc, &mut cursors);
    assert_eq!((a.applied, b.applied), (0, 0));
    // Reenvio da mesma versão: a data que já está aqui não é regravada.
    assert_eq!(apply(&phone, &changes_since(&pc, "", None, false).unwrap(), false).unwrap().applied, 0);

    // Editada no celular antes de receber a data: o PC mantém a dele e a manda de volta.
    forget();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
    phone.edit_task(on_phone, TaskEdit { title: Some("editada"), ..Default::default() }).unwrap();
    sync(&phone, &pc, &mut cursors);
    for db in [&pc, &phone] {
      assert_eq!(carted(db, &uuid), entered);
      assert_eq!(titles(db)[0].0, "editada");
    }
    let (a, b) = sync(&phone, &pc, &mut cursors);
    assert_eq!((a.applied, b.applied), (0, 0));
  }

  fn notes_of(db: &Database) -> Option<String> {
    db.get_tasks(Default::default()).unwrap()[0].notes.clone()
  }

  fn set_notes(db: &Database, notes: Option<&str>) {
    std::thread::sleep(std::time::Duration::from_millis(5));
    let id = db.get_tasks(Default::default()).unwrap()[0].id;
    db.edit_task(id, TaskEdit { notes: Some(notes), ..Default::default() }).unwrap();
  }

  #[test]
  fn keeping_a_shelf_task_and_the_review_date_sync() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let today = dates::today();
    let mut cursors = Cursors::default();
    let id = add(&pc, "t", None);
    pc.change_task_status(id, Status::Shelf).unwrap();
    pc.conn().execute("UPDATE tasks SET updated_at = '2020-01-01 10:00:00'", []).unwrap();
    pc.set_review_weeks(2).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!((phone.review_notice(today).unwrap(), phone.review_weeks().unwrap()), (1, 2));

    std::thread::sleep(std::time::Duration::from_millis(5));
    let on_phone = phone.start_review(today).unwrap()[0].id;
    sync(&phone, &pc, &mut cursors);
    assert_eq!(pc.review_notice(today).unwrap(), 0, "a revisão começou no celular");
    assert_eq!(pc.review_tasks(today).unwrap().len(), 1);
    phone.keep_on_shelf(on_phone).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert!(pc.review_tasks(today).unwrap().is_empty());
  }

  #[test]
  fn notes_sync_edit_and_clear() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let mut cursors = Cursors::default();
    add(&pc, "t", None);
    set_notes(&pc, Some("linha 1\nlinha 2"));
    sync(&phone, &pc, &mut cursors);
    assert_eq!(notes_of(&phone).as_deref(), Some("linha 1\nlinha 2"));
    set_notes(&phone, None);
    sync(&phone, &pc, &mut cursors);
    assert_eq!((notes_of(&pc), notes_of(&phone)), (None, None));
    let (a, b) = sync(&phone, &pc, &mut cursors);
    assert_eq!((a.applied, b.applied), (0, 0));
  }

  #[test]
  fn an_old_peer_does_not_erase_notes() {
    let pc = Database::open_in_memory().unwrap();
    let id = add(&pc, "t", None);
    let uuid = uuid_of(&pc, id);
    set_notes(&pc, Some("contexto"));
    let mut json = serde_json::to_value(row_of(&pc, &uuid)).unwrap();
    json["title"] = "editada".into();
    json["sync_clock"] = "9999999999999:0001:old".into();
    for field in ["carted_at", "notes"] {
      json.as_object_mut().unwrap().remove(field);
    }
    let push = |json: &serde_json::Value| {
      apply(&pc, &ChangeSet { tasks: vec![serde_json::from_value(json.clone()).unwrap()], ..Default::default() }, false).unwrap()
    };
    assert_eq!(push(&json).applied, 1);
    assert_eq!(titles(&pc)[0].0, "editada");
    assert_eq!(notes_of(&pc).as_deref(), Some("contexto"));
    assert_eq!(row_of(&pc, &uuid).sync_clock, "9999999999999:0001:old", "nada volta para um par antigo");

    // Notas inválidas de outro aparelho contam como ausentes; o resto da linha vale.
    json["sync_clock"] = "9999999999999:0002:old".into();
    json["title"] = "de novo".into();
    json["notes"] = "\u{1b}[31m".into();
    push(&json);
    assert_eq!((titles(&pc)[0].0.as_str(), notes_of(&pc).as_deref()), ("de novo", Some("contexto")));
  }

  #[test]
  fn an_upgraded_peer_receives_the_notes_it_ignored() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let id = add(&pc, "t", None);
    let uuid = uuid_of(&pc, id);
    set_notes(&pc, Some("contexto"));
    sync(&phone, &pc, &mut Cursors::default());
    let forget = || {
      let clock = row_of(&phone, &uuid).sync_clock;
      phone.conn().execute("UPDATE tasks SET notes = NULL, sync_clock = NULL", []).unwrap();
      phone.conn().execute("UPDATE tasks SET sync_clock = ?1", params![clock]).unwrap();
    };

    forget();
    let mut cursors = Cursors::default();
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!((on_phone.applied, notes_of(&phone).as_deref()), (1, Some("contexto")));
    assert_eq!(row_of(&phone, &uuid).sync_clock, row_of(&pc, &uuid).sync_clock);
    let (a, b) = sync(&phone, &pc, &mut cursors);
    assert_eq!((a.applied, b.applied), (0, 0));
    // Reenvio da mesma versão: as notas que já estão aqui não são regravadas.
    assert_eq!(apply(&phone, &changes_since(&pc, "", None, false).unwrap(), false).unwrap().applied, 0);

    // Editada antes de receber as notas: o PC as mantém e manda de volta.
    forget();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
    phone.edit_task(on_phone, TaskEdit { title: Some("editada"), ..Default::default() }).unwrap();
    sync(&phone, &pc, &mut cursors);
    for db in [&pc, &phone] {
      assert_eq!((titles(db)[0].0.as_str(), notes_of(db).as_deref()), ("editada", Some("contexto")));
    }
    let (a, b) = sync(&phone, &pc, &mut cursors);
    assert_eq!((a.applied, b.applied), (0, 0));
  }

  #[test]
  fn history_notes_survive_an_old_peer_and_an_upgrade() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let id = add(&pc, "t", None);
    set_notes(&pc, Some("contexto"));
    sync(&phone, &pc, &mut Cursors::default());
    pc.change_task_status(id, Status::Done).unwrap();
    pc.archive_done_before(crate::dates::today() + chrono::Duration::days(1)).unwrap();
    let history = |db: &Database| db.get_history().unwrap()[0].notes.clone();
    assert_eq!(history(&pc).as_deref(), Some("contexto"));

    // O conjunto de um par antigo não traz as notas do histórico: a tarefa daqui ainda as tem.
    let mut set = changes_since(&pc, "", None, false).unwrap();
    set.history[0].notes = None;
    apply(&phone, &set, false).unwrap();
    assert_eq!(history(&phone).as_deref(), Some("contexto"));

    let clock = |db: &Database| changes_since(db, "", None, false).unwrap().history[0].sync_clock.clone();
    let before = clock(&phone);
    phone.conn().execute("UPDATE task_history SET task_history_notes = NULL, sync_clock = NULL", []).unwrap();
    phone.conn().execute("UPDATE task_history SET sync_clock = ?1", params![before]).unwrap();
    let set = changes_since(&pc, "", None, false).unwrap();
    apply(&phone, &set, false).unwrap();
    assert_eq!((history(&phone).as_deref(), clock(&phone)), (Some("contexto"), before));
    assert_eq!(apply(&phone, &set, false).unwrap().applied, 0);
  }

  #[test]
  fn settings_from_other_versions_are_ignored_safely() {
    let db = Database::open_in_memory().unwrap();
    db.set_cart_limit(Some(5)).unwrap();

    // Par antigo: o conjunto dele não tem o campo, e o resto continua sincronizando.
    let mut json = serde_json::to_value(ChangeSet { device: "old".into(), ..Default::default() }).unwrap();
    assert!(json.get("settings").is_none(), "vazio não aparece no JSON");
    json["tombstones"] = serde_json::json!([{ "entity": "task", "uuid": "x", "sync_clock": "9999999999999:0001:old" }]);
    apply(&db, &serde_json::from_value(json).unwrap(), false).unwrap();
    assert_eq!(db.cart_limit().unwrap(), Some(5));

    let push = |key: &str, value: &str, clock: &str| {
      let row = SettingRow { key: key.into(), value: value.into(), sync_clock: clock.into() };
      let r = apply(&db, &ChangeSet { settings: vec![row], ..Default::default() }, false).unwrap();
      (r.applied, r.skipped)
    };
    let future = "9999999999999:0002:new";
    // Chave desconhecida fica fora da contagem e do banco: nem uma chave interna pode ser gravada assim.
    assert_eq!(push("device_id", "invasor", future), (0, 0));
    assert_ne!(db.get_meta("device_id").unwrap().as_deref(), Some("invasor"));
    for bad in ["0", "100", "", "sete"] {
      assert_eq!(push("cart_limit", bad, future), (0, 1), "{bad}");
    }
    assert_eq!(db.cart_limit().unwrap(), Some(5));
    // Sem relógio não há como comparar, nem num aparelho que nunca mudou a configuração.
    let fresh = Database::open_in_memory().unwrap();
    let row = SettingRow { key: "cart_limit".into(), value: "8".into(), sync_clock: String::new() };
    let r = apply(&fresh, &ChangeSet { settings: vec![row], ..Default::default() }, false).unwrap();
    assert_eq!((r.skipped, fresh.cart_limit().unwrap()), (1, None));
    assert_eq!(push("cart_limit", "8", future), (1, 0));
    assert_eq!(db.cart_limit().unwrap(), Some(8));
  }

  #[test]
  fn legacy_phone_upgrade_backfills_private_flag_and_does_not_expose_project() {
    let pc = Database::open_in_memory().unwrap();
    let phone = Database::open_in_memory().unwrap();

    let pc_pid = pc.add_project_with_privacy("sigilo", Policy::Own, true).unwrap();
    pc.set_project_muted(pc_pid, true).unwrap();
    pc.set_private_by_default(true).unwrap();

    let pc_clock_before: String = pc.conn().query_row(
      "SELECT sync_clock FROM projects WHERE project_id = ?1",
      params![pc_pid],
      |r| r.get(0),
    ).unwrap();

    // 1. Simula sync inicial enquanto o celular ainda rodava versão legada:
    //    descarta `private`, `muted` e `private_default`, mas avança `last_pulled` para o cursor do PC.
    let initial_pull = changes_since(&pc, "", Some(&phone.device_id()), true).unwrap();
    let mut legacy_pull = initial_pull.clone();
    legacy_pull.private_default = None;
    for proj in &mut legacy_pull.projects {
      proj.private = None;
      proj.muted = None;
    }
    apply(&phone, &legacy_pull, true).unwrap();
    save_peer(&phone, &pc.device_id(), "PC", "http://127.0.0.1:1", "tok").unwrap();
    update_peer_cursors(&phone, &pc.device_id(), &initial_pull.cursor, "").unwrap();

    assert!(!phone.get_projects().unwrap()[0].private);
    assert!(!phone.private_by_default().unwrap());

    // 2. Celular atualiza (migration 16 reseta cursores de sync_peers) e sincroniza de novo.
    phone.conn().execute("UPDATE sync_peers SET last_pulled = '', last_pushed = ''", []).unwrap();
    let peer = peers(&phone).unwrap().remove(0);
    let mut cursors = Cursors { pulled: peer.last_pulled, pushed: peer.last_pushed };
    let (_, on_phone) = sync(&phone, &pc, &mut cursors);
    assert_eq!(on_phone.applied, 2, "deve aplicar backfill de project.private e private_default");
    let phone_pid = phone.get_projects().unwrap()[0].id;
    assert!(phone.get_project(phone_pid).unwrap().private);
    assert!(phone.private_by_default().unwrap());

    // O backfill preserva o sync_clock remoto (não dispara projects_sync_update) e converge sem eco.
    let phone_clock_after: String = phone.conn().query_row(
      "SELECT sync_clock FROM projects WHERE project_id = ?1",
      params![phone_pid],
      |r| r.get(0),
    ).unwrap();
    assert_eq!(phone_clock_after, pc_clock_before, "backfill não pode gerar sync_clock local novo");
    let (s_immediate, c_immediate) = sync(&phone, &pc, &mut cursors);
    assert_eq!((s_immediate.applied, c_immediate.applied), (0, 0), "não pode haver eco espúrio após backfill");
    assert!(pc.get_project(pc_pid).unwrap().muted, "backfill não pode sobrescrever muted no PC");

    // 3. Celular edita outro campo do projeto e envia push: o projeto continua privado no PC.
    phone.set_project_policy(phone_pid, Policy::All).unwrap();
    sync(&phone, &pc, &mut cursors);
    let pc_proj = pc.get_project(pc_pid).unwrap();
    assert_eq!(pc_proj.policy, Policy::All);
    assert!(pc_proj.private, "edição no celular após upgrade não pode expor projeto privado no PC");

    // 4. Novo sync sem mudanças converge sem loop.
    let (s_idle, c_idle) = sync(&phone, &pc, &mut cursors);
    assert_eq!((s_idle.applied, c_idle.applied), (0, 0));
  }
}

#[cfg(test)]
mod late_tests {
  use super::*;
  use crate::clock;
  use crate::persistence::{NewTask, USER};

  /// Um aparelho que sincroniza com o PC, com os cursores dele.
  struct Phone { db: Database, pulled: String, pushed: String }

  impl Phone {
    fn new() -> Self {
      Phone { db: Database::open_in_memory().unwrap(), pulled: String::new(), pushed: String::new() }
    }

    /// Devolve quantas linhas foram e vieram.
    fn sync(&mut self, pc: &Database) -> (u32, u32) {
      let push = changes_since(&self.db, &self.pushed, Some(&pc.device_id()), false).unwrap();
      let sent = apply(pc, &push, false).unwrap();
      let pull = changes_since(pc, &self.pulled, Some(&self.db.device_id()), true).unwrap();
      let got = apply(&self.db, &pull, true).unwrap();
      (self.pushed, self.pulled) = (push.cursor, pull.cursor);
      ((sent.applied + sent.skipped) as u32, (got.applied + got.skipped) as u32)
    }
  }

  fn add(db: &Database, title: &str) -> i64 {
    std::thread::sleep(std::time::Duration::from_millis(3));
    db.add_task(NewTask { title, created_by: USER, ..Default::default() }).unwrap()
  }

  fn titles(db: &Database) -> Vec<String> {
    let mut titles: Vec<String> = db.get_tasks(Default::default()).unwrap().into_iter().map(|t| t.title).collect();
    titles.sort();
    titles
  }

  #[test]
  fn a_change_that_reaches_the_pc_late_still_reaches_the_third_device() {
    let pc = Database::open_in_memory().unwrap();
    let (mut a, mut b) = (Phone::new(), Phone::new());
    add(&a.db, "de A, sem rede");
    add(&pc, "do PC");
    b.sync(&pc);
    a.sync(&pc);
    b.sync(&pc);
    assert_eq!(titles(&b.db), ["de A, sem rede", "do PC"]);
  }

  #[test]
  fn late_changes_of_every_kind_arrive_once_and_never_go_back_to_the_author() {
    let pc = Database::open_in_memory().unwrap();
    let (mut a, mut b) = (Phone::new(), Phone::new());
    let id = add(&pc, "apagada por A");
    a.sync(&pc);
    b.sync(&pc);
    // A, sem rede: apaga, configura e edita. Depois o PC escreve e B sincroniza.
    let on_a = a.db.get_tasks(Default::default()).unwrap()[0].id;
    a.db.delete_task(on_a).unwrap();
    a.db.set_cart_limit(Some(7)).unwrap();
    a.db.set_private_by_default(true).unwrap();
    a.db.add_project("de A", crate::persistence::Policy::Own).unwrap();
    add(&pc, "do PC");
    b.sync(&pc);
    a.sync(&pc);
    b.sync(&pc);
    assert!(pc.get_task(id).is_err());
    assert_eq!(titles(&b.db), ["do PC"]);
    assert_eq!((b.db.cart_limit().unwrap(), b.db.private_by_default().unwrap()), (Some(7), true));
    assert!(b.db.project_id("de A").is_ok());

    // B devolve ao PC, uma vez, o que não é do PC; depois disso, silêncio.
    b.sync(&pc);
    for _ in 0..2 {
      assert_eq!((a.sync(&pc), b.sync(&pc)), ((0, 0), (0, 0)));
    }
    let to_a = changes_since(&pc, "", Some(&a.db.device_id()), false).unwrap();
    assert_eq!((to_a.projects.len(), to_a.settings.len(), to_a.private_default.is_none()), (0, 0, true));
  }

  #[test]
  fn a_tombstone_of_something_the_pc_never_saw_is_passed_on() {
    let pc = Database::open_in_memory().unwrap();
    let (mut a, mut b) = (Phone::new(), Phone::new());
    let id = add(&a.db, "nasceu e morreu em A");
    let direct = changes_since(&a.db, "", None, false).unwrap();
    apply(&b.db, &direct, false).unwrap();
    a.db.delete_task(id).unwrap();
    // O PC não conhece a tarefa, e B a recebeu por outro caminho.
    add(&pc, "do PC");
    let pull = changes_since(&pc, "", Some(&b.db.device_id()), true).unwrap();
    apply(&b.db, &pull, true).unwrap();
    b.pulled = pull.cursor;
    a.sync(&pc);
    let pull = changes_since(&pc, &b.pulled, Some(&b.db.device_id()), true).unwrap();
    apply(&b.db, &pull, true).unwrap();
    assert_eq!(titles(&b.db), ["do PC"]);
  }

  #[test]
  fn repeated_or_older_tombstones_change_nothing() {
    let db = Database::open_in_memory().unwrap();
    let receive = |clock: &str| {
      let tombstones = vec![Tombstone { entity: "task".into(), uuid: "u".into(), sync_clock: clock.into() }];
      apply(&db, &ChangeSet { tombstones, ..Default::default() }, false).unwrap();
      let stored = changes_since(&db, "", None, false).unwrap();
      (stored.tombstones[0].sync_clock.clone(), stored.cursor)
    };
    let first = receive("0000000000002:00000:a");
    assert_eq!(first.0, "0000000000002:00000:a");
    assert_eq!(receive("0000000000002:00000:a"), first);
    assert_eq!(receive("0000000000001:00000:a"), first);
    let newer = receive("0000000000003:00000:a");
    assert_eq!(newer.0, "0000000000003:00000:a");
    assert!(newer.1 > first.1);
  }

  #[test]
  fn every_table_sends_what_arrived_late() {
    let db = Database::open_in_memory().unwrap();
    db.conn().execute_batch(
      "INSERT INTO projects (project_name) VALUES ('p');
      INSERT INTO tasks (task_title) VALUES ('a'), ('b');
      INSERT INTO task_links (task_id, blocker_id, created_by) VALUES (1, 2, 'user');
      INSERT INTO task_history (task_history_title, task_history_date) VALUES ('h', '2026-12-01 10:00:00');
      INSERT INTO suggestions (task_id, created_by, action) VALUES (1, 'agent:x', 'DONE');
      INSERT INTO birthdays (person_name, birth_month, birth_day) VALUES ('n', 1, 2);
      INSERT INTO tracked_dates (title, target_date) VALUES ('d', '2026-12-01');
      INSERT INTO decisions (title, kind, created_by) VALUES ('q', 'APPROVAL', 'agent:x');
      INSERT INTO decision_attachments (decision_id, kind, content_text) VALUES (1, 'MERMAID', 'graph');
      INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('task', 'u', arca_clock());",
    ).unwrap();
    db.set_cart_limit(Some(7)).unwrap();
    db.set_private_by_default(true).unwrap();
    let all = changes_since(&db, "", None, false).unwrap();
    assert!(changes_since(&db, &all.cursor, None, false).unwrap().is_empty());

    // Tudo chega de novo, depois do cursor.
    let clocks = "SELECT sync_clock AS c FROM projects UNION SELECT sync_clock FROM tasks UNION SELECT sync_clock FROM task_links
      UNION SELECT sync_clock FROM task_history UNION SELECT sync_clock FROM suggestions UNION SELECT sync_clock FROM birthdays
      UNION SELECT sync_clock FROM tracked_dates UNION SELECT sync_clock FROM decisions UNION SELECT sync_clock FROM decision_attachments
      UNION SELECT sync_clock FROM sync_tombstones UNION SELECT value FROM app_meta WHERE key LIKE '%\\_clock' ESCAPE '\\'";
    db.conn().execute(&format!("INSERT INTO sync_arrivals SELECT c, (SELECT arca_clock()) FROM ({clocks})"), []).unwrap();
    let mut late = changes_since(&db, &all.cursor, None, false).unwrap();
    assert!(late.cursor > all.cursor);
    late.cursor = all.cursor.clone();
    assert_eq!(serde_json::to_value(&late).unwrap(), serde_json::to_value(&all).unwrap());
    let sizes = [all.projects.len(), all.tasks.len(), all.task_links.len(), all.history.len(), all.suggestions.len(), all.birthdays.len(),
      all.tracked_dates.len(), all.decisions.len(), all.decision_attachments.len(), all.tombstones.len(), all.settings.len()];
    assert_eq!(sizes, [1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    assert!(all.private_default.is_some());
  }

  #[test]
  fn a_phone_carries_late_changes_from_one_pc_to_another() {
    let (home, work) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let mut phone = Phone::new();
    add(&home, "de casa");
    add(&phone.db, "do celular");
    // Primeiro com o trabalho, e o cursor de envio passa do relógio da tarefa de casa.
    let push = changes_since(&phone.db, "", Some(&work.device_id()), false).unwrap();
    apply(&work, &push, false).unwrap();
    phone.sync(&home);
    let push = changes_since(&phone.db, &push.cursor, Some(&work.device_id()), false).unwrap();
    apply(&work, &push, false).unwrap();
    assert_eq!(titles(&work), ["de casa", "do celular"]);
  }

  #[test]
  fn a_newer_version_of_a_late_row_wins() {
    let pc = Database::open_in_memory().unwrap();
    let (mut a, mut b) = (Phone::new(), Phone::new());
    let id = add(&pc, "original");
    a.sync(&pc);
    b.sync(&pc);
    let edit = |db: &Database, title: &str| {
      std::thread::sleep(std::time::Duration::from_millis(3));
      let id = db.get_tasks(Default::default()).unwrap()[0].id;
      db.edit_task(id, crate::persistence::TaskEdit { title: Some(title), ..Default::default() }).unwrap();
    };
    edit(&a.db, "antiga, de A");
    edit(&b.db, "nova, de B");
    b.sync(&pc);
    a.sync(&pc);
    b.sync(&pc);
    a.sync(&pc);
    assert_eq!(pc.get_task(id).unwrap().title, "nova, de B");
    assert_eq!((titles(&a.db), titles(&b.db)), (vec!["nova, de B".to_string()], vec!["nova, de B".to_string()]));
  }

  #[test]
  fn another_process_of_the_pc_never_writes_behind_a_cursor() {
    let dir = std::env::temp_dir().join(format!("arca-late-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("arca.db");
    let _ = std::fs::remove_file(&path);
    // O app, que atende a sincronização, e o `arca mcp`, já aberto antes de o celular falar.
    let (app, mcp) = (Database::init(&path).unwrap(), Database::init(&path).unwrap());
    let mut phone = Phone::new();
    // Celular com o relógio adiantado.
    phone.db.observe_clock(&clock::format(9_000_000_000_000, 0, "x"));
    add(&phone.db, "do celular");
    phone.sync(&app);
    add(&mcp, "do agente");
    phone.sync(&app);
    assert_eq!(titles(&phone.db), ["do agente", "do celular"]);
    // Configurações também, e os dois processos nunca repetem um relógio.
    mcp.set_cart_limit(Some(3)).unwrap();
    add(&app, "do app");
    mcp.set_private_by_default(true).unwrap();
    phone.sync(&app);
    assert_eq!((phone.db.cart_limit().unwrap(), phone.db.private_by_default().unwrap()), (Some(3), true));
    assert_eq!(titles(&phone.db).len(), 3);
    let repeated: i64 = app.conn().query_row(
      "SELECT COUNT(*) - COUNT(DISTINCT c) FROM (SELECT sync_clock AS c FROM tasks
        UNION ALL SELECT value FROM app_meta WHERE key LIKE '%\\_clock' ESCAPE '\\')", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(repeated, 0);
    drop((app, mcp));
    let _ = std::fs::remove_dir_all(&dir);
  }
}
