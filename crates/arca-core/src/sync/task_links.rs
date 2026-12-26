//! Sincronização das ligações "bloqueia" entre tarefas.

use anyhow::Result;
use rusqlite::{Transaction, params};

use super::collect::Collector;
use super::rows::TaskLinkRow;
use super::tables::{TASK_LINKS, TASKS, deleted_after, local_clock, local_id};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<TaskLinkRow>> {
  collector.rows(
    "SELECT l.uuid, t.uuid, b.uuid, l.created_by, l.created_at, l.sync_clock
      FROM task_links l JOIN tasks t ON t.task_id = l.task_id JOIN tasks b ON b.task_id = l.blocker_id",
    "l.sync_clock",
    |row: &TaskLinkRow| &row.sync_clock,
    |r| Ok(TaskLinkRow {
      uuid: r.get(0)?, task_uuid: r.get(1)?, blocker_uuid: r.get(2)?, created_by: r.get(3)?, created_at: r.get(4)?,
      sync_clock: r.get(5)?,
    }),
  )
}

pub(super) fn apply(tx: &Transaction, row: &TaskLinkRow) -> Result<bool> {
  let ids = (
    local_id(tx, &TASKS, Some(&row.task_uuid))?,
    local_id(tx, &TASKS, Some(&row.blocker_uuid))?,
  );
  let (Some(task_id), Some(blocker_id)) = ids else {
    return Ok(false);
  };
  let known = local_clock(tx, &TASK_LINKS, &row.uuid)?.is_some()
    || deleted_after(tx, &TASK_LINKS, &row.uuid, &row.sync_clock)?;
  // Aqui a tarefa que bloqueia virou diária ou periódica: o outro lado descarta a ligação ao receber a tarefa.
  Ok(!known && task_id != blocker_id && tx.execute(
    "INSERT INTO task_links (task_id, blocker_id, created_by, created_at, uuid, sync_clock)
      SELECT ?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), ?5, ?6
        FROM tasks WHERE task_id = ?2 AND task_is_daily = 0 AND repeat_every_days IS NULL",
    params![task_id, blocker_id, row.created_by, row.created_at, row.uuid, row.sync_clock],
  )? > 0)
}
