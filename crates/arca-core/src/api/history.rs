//! Histórico e fotos diárias das colunas.

use anyhow::Result;
use serde::Serialize;

use crate::persistence::{Database, HistoryEntry};
use super::format::agent_of;

#[derive(Debug, Clone, Serialize)]
pub struct HistoryView {
  pub id: i64,
  pub title: String,
  pub daily: bool,
  pub date: String,
  pub due_date: Option<String>,
  pub project: Option<String>,
  pub agent: Option<String>,
  pub repeat_every_days: Option<i64>,
  pub notes: Option<String>,
}

pub fn history(db: &Database) -> Result<Vec<HistoryView>> {
  let entries: Vec<HistoryEntry> = db.get_history()?;
  Ok(entries.into_iter().rev().map(|h| HistoryView {
    id: h.id,
    title: h.title,
    daily: h.daily,
    date: h.date,
    due_date: h.due_date.map(|d| d.to_string()),
    project: h.project_name,
    agent: agent_of(&h.created_by),
    repeat_every_days: h.repeat_every_days,
    notes: h.notes,
  }).collect())
}

/// Tamanho da estante e do carrinho no fim de um dia (só existem a partir da migration 06).
#[derive(Debug, Clone, Serialize)]
pub struct StatusSnapshotView {
  pub date: String,
  pub shelf: u32,
  pub cart: u32,
}

/// Fotos diárias em ordem de data. Um dia ausente repete o último dia anterior a ele.
pub fn status_snapshots(db: &Database) -> Result<Vec<StatusSnapshotView>> {
  Ok(db.get_status_snapshots()?.into_iter().map(|(date, shelf, cart)| StatusSnapshotView { date, shelf, cart }).collect())
}
