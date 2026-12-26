//! Sincronização do histórico de tarefas concluídas.

use anyhow::Result;
use rusqlite::{Transaction, params};

use crate::persistence::clean_notes;

use super::collect::Collector;
use super::rows::HistoryRow;
use super::tables::{HISTORY, PROJECTS, deleted_after, local_clock, local_id};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<HistoryRow>> {
  collector.rows(
    "SELECT h.uuid, h.task_history_title, h.task_history_is_daily, h.task_history_date, h.task_history_due_date,
        p.uuid, h.task_history_created_by, h.sync_clock, h.task_history_repeat_every_days, h.task_history_notes
      FROM task_history h LEFT JOIN projects p ON p.project_id = h.task_history_project_id",
    "h.sync_clock",
    |row: &HistoryRow| &row.sync_clock,
    |r| Ok(HistoryRow {
      uuid: r.get(0)?, title: r.get(1)?, daily: r.get(2)?, date: r.get(3)?, due_date: r.get(4)?,
      project_uuid: r.get(5)?, created_by: r.get(6)?, sync_clock: r.get(7)?,
      repeat_every_days: r.get(8)?, notes: r.get(9)?,
    }),
  )
}

/// O histórico só cresce: uma linha que já existe não muda, a não ser para completar as notas que uma
/// versão anterior ignorou.
pub(super) fn apply(tx: &Transaction, row: &HistoryRow) -> Result<bool> {
  let notes = row.notes.as_deref().and_then(|n| clean_notes(n).ok().flatten());
  if let Some((id, clock)) = local_clock(tx, &HISTORY, &row.uuid)? {
    return fill_missing_notes(tx, id, &clock, notes.as_deref());
  }
  if deleted_after(tx, &HISTORY, &row.uuid, &row.sync_clock)? {
    return Ok(false);
  }
  let project_id = local_id(tx, &PROJECTS, row.project_uuid.as_deref())?;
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
  Ok(true)
}

fn fill_missing_notes(tx: &Transaction, id: i64, clock: &str, notes: Option<&str>) -> Result<bool> {
  let rows = tx.execute(
    "UPDATE task_history SET task_history_notes = ?1, sync_clock = NULL
      WHERE task_history_id = ?2 AND task_history_notes IS NULL AND ?1 IS NOT NULL",
    params![notes, id],
  )?;
  if rows > 0 {
    tx.execute("UPDATE task_history SET sync_clock = ?1 WHERE task_history_id = ?2", params![clock, id])?;
  }
  Ok(rows > 0)
}
