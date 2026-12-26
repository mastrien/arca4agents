//! Sincronização de tarefas.

use anyhow::Result;
use chrono::NaiveDate;
use rusqlite::{Transaction, params};

use crate::dates;
use crate::persistence::{Database, clean_notes};

use super::collect::Collector;
use super::rows::TaskRow;
use super::tables::{LocalRow, PROJECTS, TASKS, local_id, local_row};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<TaskRow>> {
  collector.rows(
    "SELECT t.uuid, t.task_title, t.task_status, t.task_is_daily, t.created_at, t.updated_at, t.due_date,
        t.done_at, p.uuid, t.created_by, t.sync_clock, t.repeat_every_days, t.repeat_anchor, t.carted_at, t.notes
      FROM tasks t LEFT JOIN projects p ON p.project_id = t.project_id",
    "t.sync_clock",
    |row: &TaskRow| &row.sync_clock,
    |r| Ok(TaskRow {
      uuid: r.get(0)?, title: r.get(1)?, status: r.get(2)?, daily: r.get(3)?, created_at: r.get(4)?,
      updated_at: r.get(5)?, due_date: r.get(6)?, done_at: r.get(7)?, project_uuid: r.get(8)?,
      created_by: r.get(9)?, sync_clock: r.get(10)?,
      repeat_every_days: Some(r.get(11)?),
      repeat_anchor: Some(r.get(12)?),
      carted_at: Some(r.get(13)?),
      notes: r.get::<_, Option<String>>(14)?.map(|n| Some(n).filter(|n| !n.is_empty())),
    }),
  )
}

/// Linha recebida depois de validada, com os campos de versões anteriores já interpretados.
struct RemoteTask<'a> {
  row: &'a TaskRow,
  project_id: Option<i64>,
  /// `None`: o campo não veio, e o valor local fica. `Some(None)`: limpa.
  repeat_days: Option<Option<i64>>,
  repeat_anchor: Option<Option<&'a str>>,
  /// Entrada no carrinho enviada pelo outro lado; sempre `None` na estante.
  carted_at: Option<&'a str>,
  /// Apagadas viram texto vazio; notas inválidas contam como ausentes.
  notes: Option<String>,
}

impl<'a> RemoteTask<'a> {
  fn read(tx: &Transaction, row: &'a TaskRow) -> Result<Self> {
    // Uma diária nunca tem repetição, mesmo que a versão que a mandou não conheça os campos.
    let cleared_by_daily = row.daily.then_some(None);
    Ok(RemoteTask {
      row,
      project_id: local_id(tx, &PROJECTS, row.project_uuid.as_deref())?,
      repeat_days: row.repeat_every_days.or(cleared_by_daily),
      repeat_anchor: row.repeat_anchor.as_ref().map(|v| v.as_deref()).or(row.daily.then_some(None)),
      carted_at: row.carted_at.as_ref().and_then(|v| v.as_deref())
        .filter(|s| !is_shelved(row) && dates::parse_datetime(s).is_some()),
      notes: match &row.notes {
        None => None,
        Some(None) => Some(String::new()),
        Some(Some(text)) => clean_notes(text).ok().flatten(),
      },
    })
  }
}

fn is_shelved(row: &TaskRow) -> bool {
  row.status == "SHELF"
}

fn has_valid_recurrence(row: &TaskRow) -> bool {
  let days = row.repeat_every_days.flatten();
  let anchor = row.repeat_anchor.as_ref().and_then(|v| v.as_deref());
  days.is_none_or(|days| !row.daily && dates::validate_repeat_days(days).is_ok())
    && anchor.is_none_or(|anchor| NaiveDate::parse_from_str(anchor, dates::DATE_FORMAT).is_ok())
}

pub(super) fn apply(db: &Database, tx: &Transaction, row: &TaskRow) -> Result<bool> {
  if !has_valid_recurrence(row) {
    return Ok(false);
  }
  let task = RemoteTask::read(tx, row)?;
  match local_row(tx, &TASKS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Deleted => Ok(false),
    LocalRow::Same(id) => fill_missing_fields(tx, id, &task),
    LocalRow::Older(id) => update(db, tx, id, &task).map(|()| true),
    LocalRow::Missing => insert(tx, &task).map(|()| true),
  }
}

/// Este aparelho recebeu a mesma versão antes de atualizar, sem a data nem as notas: completa agora.
/// O relógio passa por NULL para não disparar os triggers (ver `projects::apply`).
fn fill_missing_fields(tx: &Transaction, id: i64, task: &RemoteTask) -> Result<bool> {
  let rows = tx.execute(
    "UPDATE tasks SET carted_at = COALESCE(carted_at, ?1), notes = COALESCE(notes, ?3), sync_clock = NULL
      WHERE task_id = ?2
        AND ((carted_at IS NULL AND ?1 IS NOT NULL) OR (notes IS NULL AND ?3 IS NOT NULL))",
    params![task.carted_at, id, task.notes],
  )?;
  if rows > 0 {
    tx.execute("UPDATE tasks SET sync_clock = ?1 WHERE task_id = ?2", params![task.row.sync_clock, id])?;
  }
  Ok(rows > 0)
}

fn update(db: &Database, tx: &Transaction, id: i64, task: &RemoteTask) -> Result<()> {
  let row = task.row;
  let (local_status, local_carted_at, has_notes): (String, Option<String>, bool) = tx.query_row(
    "SELECT task_status, carted_at, COALESCE(notes, '') <> '' FROM tasks WHERE task_id = ?1", params![id],
    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
  )?;
  // Sem data (versão antiga, ou tarefa anterior à migration 19), vale a que já temos. Se aqui ela
  // estava na estante, a entrada foi essa mudança.
  let carted_at = match task.carted_at {
    _ if is_shelved(row) => None,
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
    params![row.title, row.status, row.daily, row.updated_at, row.due_date, row.done_at, task.project_id,
      row.created_by, row.sync_clock, task.repeat_days.is_some(), task.repeat_days.flatten(),
      task.repeat_anchor.is_some(), task.repeat_anchor.flatten(), id, carted_at, task.notes],
  )?;
  // O outro aparelho já entende os campos (manda `carted_at`) e está sem a data ou sem as notas que
  // temos: um relógio novo as manda de volta.
  let lacks_date = row.carted_at == Some(None) && carted_at.is_some();
  let lacks_notes = row.carted_at.is_some() && row.notes.is_none() && has_notes;
  if lacks_date || lacks_notes {
    db.observe_clock(&row.sync_clock);
    tx.execute("UPDATE tasks SET sync_clock = arca_clock() WHERE task_id = ?1", params![id])?;
  }
  Ok(())
}

fn insert(tx: &Transaction, task: &RemoteTask) -> Result<()> {
  let row = task.row;
  let carted_at = match (task.carted_at, &row.carted_at) {
    (Some(sent), _) => Some(sent),
    (None, None) if !is_shelved(row) => row.updated_at.as_deref(),
    _ => None,
  };
  tx.execute(
    "INSERT INTO tasks (task_title, task_status, task_is_daily, created_at, updated_at, due_date, done_at,
        project_id, created_by, uuid, sync_clock, repeat_every_days, repeat_anchor, carted_at, notes)
      VALUES (?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), COALESCE(?5, DATETIME('now', 'localtime')),
        ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
    params![row.title, row.status, row.daily, row.created_at, row.updated_at, row.due_date, row.done_at,
      task.project_id, row.created_by, row.uuid, row.sync_clock, task.repeat_days.flatten(),
      task.repeat_anchor.flatten(), carted_at, task.notes],
  )?;
  Ok(())
}
