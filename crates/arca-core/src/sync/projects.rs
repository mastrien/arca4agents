//! Sincronização de projetos.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::collect::Collector;
use super::rows::ProjectRow;
use super::tables::{LocalRow, PROJECTS, local_row};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<ProjectRow>> {
  collector.rows(
    "SELECT uuid, project_name, agent_policy, active_window_minutes, created_at, sync_clock, muted, private
      FROM projects",
    "sync_clock",
    |row: &ProjectRow| &row.sync_clock,
    |r| Ok(ProjectRow {
      uuid: r.get(0)?, name: r.get(1)?, agent_policy: r.get(2)?, active_window_minutes: r.get(3)?,
      created_at: r.get(4)?, sync_clock: r.get(5)?, muted: Some(r.get(6)?), private: Some(r.get(7)?),
    }),
  )
}

pub(super) fn apply(tx: &Transaction, row: &ProjectRow) -> Result<bool> {
  match local_row(tx, &PROJECTS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Deleted => Ok(false),
    LocalRow::Same(id) => {
      // Backfill seguro após upgrade de par legado que recebeu esta mesma versão sem `private`:
      // passa por `sync_clock = NULL` -> `row.sync_clock` dentro da transação para não disparar
      // `projects_sync_update` (`WHEN NEW.sync_clock IS OLD.sync_clock`) e preservar o relógio remoto.
      if row.private != Some(true) {
        return Ok(false);
      }
      let rows = tx.execute(
        "UPDATE projects SET private = 1, sync_clock = NULL WHERE project_id = ?1 AND private = 0",
        params![id],
      )?;
      if rows > 0 {
        tx.execute(
          "UPDATE projects SET sync_clock = ?1 WHERE project_id = ?2",
          params![row.sync_clock, id],
        )?;
      }
      Ok(rows > 0)
    }
    LocalRow::Older(id) => {
      let name = free_project_name(tx, &row.name, Some(id))?;
      tx.execute(
        "UPDATE projects SET project_name = ?1, agent_policy = ?2, active_window_minutes = ?3, sync_clock = ?4,
            muted = COALESCE(?6, muted), private = COALESCE(?7, private)
          WHERE project_id = ?5",
        params![name, row.agent_policy, row.active_window_minutes, row.sync_clock, id, row.muted, row.private],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      let name = free_project_name(tx, &row.name, None)?;
      tx.execute(
        "INSERT INTO projects (project_name, agent_policy, active_window_minutes, created_at, uuid, sync_clock, muted, private)
          VALUES (?1, ?2, ?3, COALESCE(?4, DATETIME('now', 'localtime')), ?5, ?6, COALESCE(?7, 0), COALESCE(?8, 0))",
        params![name, row.agent_policy, row.active_window_minutes, row.created_at, row.uuid, row.sync_clock, row.muted, row.private],
      )?;
      Ok(true)
    }
  }
}

/// Nome de projeto livre: dois aparelhos podem ter criado projetos diferentes com o mesmo nome.
fn free_project_name(conn: &Connection, name: &str, except_id: Option<i64>) -> Result<String> {
  let mut candidate = name.to_string();
  let mut n = 2;
  loop {
    let taken: Option<i64> = conn.query_row(
      "SELECT project_id FROM projects WHERE project_name = ?1", params![candidate], |r| r.get(0),
    ).optional()?;
    match taken {
      Some(id) if Some(id) != except_id => {
        candidate = format!("{name} ({n})");
        n += 1;
      }
      _ => return Ok(candidate),
    }
  }
}
