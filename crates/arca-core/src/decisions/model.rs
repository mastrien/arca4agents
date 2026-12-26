//! Tipos das decisões e dos anexos.

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionKind {
  Alternatives,
  Approval,
}

impl DecisionKind {
  pub fn as_str(self) -> &'static str {
    match self {
      DecisionKind::Alternatives => "ALTERNATIVES",
      DecisionKind::Approval => "APPROVAL",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "ALTERNATIVES" => Ok(DecisionKind::Alternatives),
      "APPROVAL" => Ok(DecisionKind::Approval),
      other => bail!("Tipo de decisão inválido: {other}. Use ALTERNATIVES ou APPROVAL."),
    }
  }

  pub(super) fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionState {
  Pending,
  Decided,
  Cancelled,
}

impl DecisionState {
  pub fn as_str(self) -> &'static str {
    match self {
      DecisionState::Pending => "PENDING",
      DecisionState::Decided => "DECIDED",
      DecisionState::Cancelled => "CANCELLED",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "PENDING" => Ok(DecisionState::Pending),
      "DECIDED" => Ok(DecisionState::Decided),
      "CANCELLED" => Ok(DecisionState::Cancelled),
      other => bail!("Estado de decisão inválido: {other}. Use PENDING, DECIDED ou CANCELLED."),
    }
  }

  pub(super) fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttachmentKind {
  Mermaid,
  Image,
}

impl AttachmentKind {
  pub fn as_str(self) -> &'static str {
    match self {
      AttachmentKind::Mermaid => "MERMAID",
      AttachmentKind::Image => "IMAGE",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "MERMAID" => Ok(AttachmentKind::Mermaid),
      "IMAGE" => Ok(AttachmentKind::Image),
      other => bail!("Tipo de anexo inválido: {other}. Use MERMAID ou IMAGE."),
    }
  }

  pub(super) fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionOption {
  pub id: String,
  pub label: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  #[serde(default)]
  pub recommended: bool,
}

#[derive(Clone, Debug)]
pub struct Decision {
  pub id: i64,
  pub uuid: String,
  pub title: String,
  pub context: Option<String>,
  pub kind: DecisionKind,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub state: DecisionState,
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
  pub project_id: Option<i64>,
  pub project_name: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub created_by: String,
  pub created_at: String,
  pub updated_at: String,
  pub decided_at: Option<String>,
  pub attachment_count: usize,
  pub has_mermaid: bool,
  pub has_image: bool,
}

#[derive(Clone, Debug)]
pub struct DecisionAttachment {
  pub id: i64,
  pub uuid: String,
  pub decision_id: i64,
  pub kind: AttachmentKind,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub content_blob: Option<Vec<u8>>,
  pub sort_order: i64,
  pub created_at: String,
}

#[derive(Clone, Debug)]
pub struct NewAttachment {
  pub kind: AttachmentKind,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub content_blob: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct NewDecision<'a> {
  pub title: &'a str,
  pub context: Option<&'a str>,
  pub kind: DecisionKind,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub project_id: Option<i64>,
  pub task_id: Option<i64>,
  pub created_by: &'a str,
  pub attachments: Vec<NewAttachment>,
}

#[derive(Clone, Debug, Default)]
pub struct DecisionResolution {
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
}
