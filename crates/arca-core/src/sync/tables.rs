//! Tabelas que sincronizam e a comparação entre a linha recebida e a local.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

pub(super) struct SyncedTable {
  /// Nome usado nas lápides (`sync_tombstones.entity`).
  pub entity: &'static str,
  pub table: &'static str,
  pub primary_key: &'static str,
}

const fn synced(entity: &'static str, table: &'static str, primary_key: &'static str) -> SyncedTable {
  SyncedTable { entity, table, primary_key }
}

pub(super) static PROJECTS: SyncedTable = synced("project", "projects", "project_id");
pub(super) static TASKS: SyncedTable = synced("task", "tasks", "task_id");
pub(super) static HISTORY: SyncedTable = synced("history", "task_history", "task_history_id");
pub(super) static SUGGESTIONS: SyncedTable = synced("suggestion", "suggestions", "suggestion_id");
pub(super) static TASK_LINKS: SyncedTable = synced("task_link", "task_links", "link_id");
pub(super) static BIRTHDAYS: SyncedTable = synced("birthday", "birthdays", "birthday_id");
pub(super) static TRACKED_DATES: SyncedTable = synced("tracked_date", "tracked_dates", "date_id");
pub(super) static DECISIONS: SyncedTable = synced("decision", "decisions", "decision_id");
pub(super) static DECISION_ATTACHMENTS: SyncedTable =
  synced("decision_attachment", "decision_attachments", "attachment_id");

static ALL: [&SyncedTable; 9] = [
  &PROJECTS, &TASKS, &HISTORY, &SUGGESTIONS, &TASK_LINKS, &BIRTHDAYS, &TRACKED_DATES, &DECISIONS, &DECISION_ATTACHMENTS,
];

impl SyncedTable {
  /// `None`: entidade de uma versão mais nova.
  pub(super) fn of_entity(entity: &str) -> Option<&'static SyncedTable> {
    ALL.into_iter().find(|t| t.entity == entity)
  }
}

/// Situação local de uma linha recebida. O id é o local.
pub(super) enum LocalRow {
  /// A versão local é mais nova: fica.
  Newer,
  /// A mesma versão já está aqui.
  Same(i64),
  Older(i64),
  /// Não existe, porque foi apagada depois do relógio recebido.
  Deleted,
  Missing,
}

pub(super) fn local_row(conn: &Connection, table: &SyncedTable, uuid: &str, remote_clock: &str) -> Result<LocalRow> {
  if let Some((id, clock)) = local_clock(conn, table, uuid)? {
    return Ok(match clock.as_str().cmp(remote_clock) {
      std::cmp::Ordering::Greater => LocalRow::Newer,
      std::cmp::Ordering::Equal => LocalRow::Same(id),
      std::cmp::Ordering::Less => LocalRow::Older(id),
    });
  }
  Ok(if deleted_after(conn, table, uuid, remote_clock)? { LocalRow::Deleted } else { LocalRow::Missing })
}

pub(super) fn local_clock(conn: &Connection, table: &SyncedTable, uuid: &str) -> Result<Option<(i64, String)>> {
  let SyncedTable { table, primary_key, .. } = table;
  Ok(conn.query_row(
    &format!("SELECT {primary_key}, sync_clock FROM {table} WHERE uuid = ?1"),
    params![uuid], |r| Ok((r.get(0)?, r.get(1)?)),
  ).optional()?)
}

/// A linha foi apagada (em algum dispositivo) depois do relógio `clock`?
pub(super) fn deleted_after(conn: &Connection, table: &SyncedTable, uuid: &str, clock: &str) -> Result<bool> {
  let tombstone: Option<String> = conn.query_row(
    "SELECT sync_clock FROM sync_tombstones WHERE entity = ?1 AND uuid = ?2",
    params![table.entity, uuid], |r| r.get(0),
  ).optional()?;
  Ok(tombstone.is_some_and(|t| t.as_str() >= clock))
}

/// Traduz a referência recebida (uuid) para o id local.
pub(super) fn local_id(conn: &Connection, table: &SyncedTable, uuid: Option<&str>) -> Result<Option<i64>> {
  let Some(uuid) = uuid else { return Ok(None) };
  let SyncedTable { table, primary_key, .. } = table;
  Ok(conn.query_row(&format!("SELECT {primary_key} FROM {table} WHERE uuid = ?1"), params![uuid], |r| r.get(0)).optional()?)
}
