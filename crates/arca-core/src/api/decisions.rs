//! Decisões pedidas pelos agentes.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::dates;
use crate::decisions::{self, Decision, DecisionAttachment, DecisionOption, DecisionResolution, DecisionState};
use crate::persistence::Database;
use super::format::{agent_of, ago, optional_project};

#[derive(Debug, Clone, Serialize)]
pub struct DecisionSummaryView {
  pub id: i64,
  pub title: String,
  pub kind: String,
  pub allow_multiple: bool,
  pub state: String,
  pub project: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub agent: Option<String>,
  pub created_by: String,
  pub created_label: String,
  pub decided_label: Option<String>,
  pub attachment_count: usize,
  pub has_mermaid: bool,
  pub has_image: bool,
  pub approved: Option<bool>,
  pub selected_count: usize,
  pub has_notes: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionAttachmentView {
  pub id: i64,
  pub kind: String,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub data_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionView {
  pub id: i64,
  pub title: String,
  pub context: Option<String>,
  pub kind: String,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub state: String,
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
  pub project: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub agent: Option<String>,
  pub created_by: String,
  pub created_label: String,
  pub decided_label: Option<String>,
  pub attachments: Vec<DecisionAttachmentView>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DecisionResolutionInput {
  #[serde(default)]
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
}

pub(super) fn decision_summary_view(d: &Decision, now: chrono::NaiveDateTime) -> DecisionSummaryView {
  DecisionSummaryView {
    id: d.id,
    title: d.title.clone(),
    kind: d.kind.as_str().to_string(),
    allow_multiple: d.allow_multiple,
    state: d.state.as_str().to_string(),
    project: d.project_name.clone(),
    task_id: d.task_id,
    task_title: d.task_title.clone(),
    agent: agent_of(&d.created_by),
    created_by: d.created_by.clone(),
    created_label: ago(&d.created_at, now),
    decided_label: d.decided_at.as_deref().map(|t| ago(t, now)),
    attachment_count: d.attachment_count,
    has_mermaid: d.has_mermaid,
    has_image: d.has_image,
    approved: d.approved,
    selected_count: d.selected_options.len(),
    has_notes: d.notes.as_deref().is_some_and(|n| !n.trim().is_empty()),
  }
}

fn decision_attachment_view(a: DecisionAttachment) -> DecisionAttachmentView {
  DecisionAttachmentView {
    id: a.id,
    kind: a.kind.as_str().to_string(),
    label: a.label,
    mime_type: a.mime_type,
    content_text: a.content_text,
    data_base64: a.content_blob.as_deref().map(decisions::encode_base64),
  }
}

fn decision_view(d: Decision, attachments: Vec<DecisionAttachment>, now: chrono::NaiveDateTime) -> DecisionView {
  DecisionView {
    id: d.id,
    title: d.title,
    context: d.context,
    kind: d.kind.as_str().to_string(),
    allow_multiple: d.allow_multiple,
    options: d.options,
    state: d.state.as_str().to_string(),
    selected_options: d.selected_options,
    approved: d.approved,
    notes: d.notes,
    project: d.project_name,
    task_id: d.task_id,
    task_title: d.task_title,
    agent: agent_of(&d.created_by),
    created_by: d.created_by,
    created_label: ago(&d.created_at, now),
    decided_label: d.decided_at.as_deref().map(|t| ago(t, now)),
    attachments: attachments.into_iter().map(decision_attachment_view).collect(),
  }
}

pub fn decisions(db: &Database, project: Option<&str>, include_all: bool) -> Result<Vec<DecisionSummaryView>> {
  let project_id = optional_project(db, project)?;
  let state = (!include_all).then_some(DecisionState::Pending);
  let now = dates::now();
  Ok(db.list_decisions(project_id, state)?.iter().map(|d| decision_summary_view(d, now)).collect())
}

pub fn decision(db: &Database, id: i64) -> Result<DecisionView> {
  let d = db.get_decision(id)?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn resolve_decision(db: &Database, id: i64, input: &DecisionResolutionInput) -> Result<DecisionView> {
  let d = db.resolve_decision(id, &DecisionResolution {
    selected_options: input.selected_options.clone(),
    approved: input.approved,
    notes: input.notes.clone(),
  })?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn reopen_decision(db: &Database, id: i64) -> Result<DecisionView> {
  let d = db.reopen_decision(id)?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn delete_decision(db: &Database, id: i64) -> Result<()> {
  db.delete_decision(id)
}
