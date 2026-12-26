//! Linhas que viajam entre os aparelhos. Os campos `default` mantêm a compatibilidade com versões
//! anteriores do protocolo.

use serde::{Deserialize, Serialize};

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
  /// Linhas que quem recebe conta em `ApplyReport::applied` ou `skipped`. As lápides ficam de fora:
  /// elas entram em `deleted`.
  pub fn row_count(&self) -> usize {
    self.projects.len() + self.tasks.len() + self.history.len() + self.suggestions.len()
      + self.birthdays.len() + self.tracked_dates.len() + self.decisions.len() + self.decision_attachments.len()
      + self.task_links.len() + usize::from(self.private_default.is_some()) + self.settings.len()
  }

  pub fn is_empty(&self) -> bool {
    self.projects.is_empty() && self.tasks.is_empty() && self.history.is_empty()
      && self.suggestions.is_empty() && self.tombstones.is_empty() && self.sessions.is_empty()
      && self.usage.is_empty() && self.agent_periods.is_empty() && self.birthdays.is_empty() && self.tracked_dates.is_empty()
      && self.decisions.is_empty() && self.decision_attachments.is_empty() && self.task_links.is_empty()
      && self.private_default.is_none() && self.settings.is_empty()
  }
}
