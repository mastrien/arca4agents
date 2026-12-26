//! Tipos guardados no banco: linhas lidas, dados de escrita e os enums das colunas de texto.

use anyhow::bail;
use chrono::NaiveDate;

use crate::dates::DATE_FORMAT;

pub const USER: &str = "user";
pub const AGENT_PREFIX: &str = "agent:";
pub const DEFAULT_BIRTHDAY_GROUP: &str = "Geral";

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

  pub(super) fn parse(s: &str) -> rusqlite::Result<Self> {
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

  pub(super) fn parse(s: &str) -> rusqlite::Result<Self> {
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

  pub(super) fn parse(s: &str) -> rusqlite::Result<Self> {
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

  pub(super) fn parse(s: &str) -> rusqlite::Result<Self> {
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

  pub(super) fn parse(s: &str) -> rusqlite::Result<Self> {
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
