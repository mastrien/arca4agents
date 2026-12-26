//! Sincronização, só do PC para o celular.

use anyhow::Result;
use chrono::NaiveDateTime;
use rusqlite::{Connection, params};

use crate::persistence::Database;
use super::{COLUMNS, Period, from_row, prune};

/// Limite de períodos por resposta da sincronização; o resto vem nas próximas.
const SYNC_MAX_ROWS: i64 = 5000;

/// Fim do período mais recente já recebido de um PC; o celular manda para receber só os novos.
pub fn latest_end(db: &Database, device: &str) -> Result<Option<String>> {
  Ok(db.conn().query_row("SELECT MAX(ended_at) FROM agent_periods WHERE device = ?1", params![device], |r| r.get(0))?)
}

/// Períodos deste PC que terminaram ou cresceram desde `since` (inclusive: o celular troca os
/// repetidos). O corte é pelo fim porque um período aberto cresce depois de enviado.
pub fn for_sync(db: &Database, since: Option<&str>) -> Result<Vec<Period>> {
  let mut stmt = db.conn().prepare(&format!(
    "SELECT {COLUMNS} FROM agent_periods a LEFT JOIN projects p ON p.uuid = a.project_uuid
      WHERE a.device = '' AND a.ended_at >= ?1 ORDER BY a.ended_at, a.uuid LIMIT ?2"
  ))?;
  let rows = stmt.query_map(params![since.unwrap_or_default(), SYNC_MAX_ROWS], from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}

/// Grava os períodos recebidos de um PC.
pub fn import(conn: &Connection, device: &str, periods: &[Period], now: NaiveDateTime) -> Result<()> {
  for p in periods {
    conn.execute(
      "INSERT INTO agent_periods (uuid, device, session_id, agent, project_uuid, project_name, state, started_at, ended_at, next_state)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(uuid) DO UPDATE SET project_name = excluded.project_name, ended_at = excluded.ended_at,
          next_state = excluded.next_state WHERE device = excluded.device",
      params![p.uuid, device, p.session_id, p.agent, p.project_uuid, p.project_name, p.state, p.started_at, p.ended_at, p.next_state],
    )?;
  }
  if !periods.is_empty() {
    prune(conn, now)?;
  }
  Ok(())
}
