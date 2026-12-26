//! Sincronização de sugestões dos agentes.

use anyhow::Result;
use rusqlite::{Transaction, params};

use super::collect::Collector;
use super::rows::SuggestionRow;
use super::tables::{LocalRow, SUGGESTIONS, TASKS, local_id, local_row};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<SuggestionRow>> {
  collector.rows(
    "SELECT s.uuid, t.uuid, s.created_by, s.action, s.payload, s.reason, s.state, s.created_at, s.resolved_at, s.sync_clock,
        s.rejection_reason
      FROM suggestions s JOIN tasks t ON t.task_id = s.task_id",
    "s.sync_clock",
    |row: &SuggestionRow| &row.sync_clock,
    |r| Ok(SuggestionRow {
      uuid: r.get(0)?, task_uuid: r.get(1)?, created_by: r.get(2)?, action: r.get(3)?, payload: r.get(4)?,
      reason: r.get(5)?, state: r.get(6)?, created_at: r.get(7)?, resolved_at: r.get(8)?, sync_clock: r.get(9)?,
      rejection_reason: r.get(10)?,
    }),
  )
}

pub(super) fn apply(tx: &Transaction, row: &SuggestionRow) -> Result<bool> {
  let Some(task_id) = local_id(tx, &TASKS, Some(&row.task_uuid))? else {
    return Ok(false);
  };
  match local_row(tx, &SUGGESTIONS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Same(_) | LocalRow::Deleted => Ok(false),
    LocalRow::Older(id) => {
      tx.execute(
        "UPDATE suggestions SET task_id = ?1, created_by = ?2, action = ?3, payload = ?4, reason = ?5, state = ?6,
            resolved_at = ?7, sync_clock = ?8, rejection_reason = ?10
          WHERE suggestion_id = ?9",
        params![task_id, row.created_by, row.action, row.payload, row.reason, row.state, row.resolved_at,
          row.sync_clock, id, row.rejection_reason],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      tx.execute(
        "INSERT INTO suggestions (task_id, created_by, action, payload, reason, state, created_at, resolved_at, uuid, sync_clock,
            rejection_reason)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, DATETIME('now', 'localtime')), ?8, ?9, ?10, ?11)",
        params![task_id, row.created_by, row.action, row.payload, row.reason, row.state, row.created_at,
          row.resolved_at, row.uuid, row.sync_clock, row.rejection_reason],
      )?;
      Ok(true)
    }
  }
}
