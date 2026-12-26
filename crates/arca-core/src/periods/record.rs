//! Registro: cada sinal de vida estica, fecha ou abre um período.

use anyhow::Result;
use chrono::{Duration, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::{agents, dates};
use crate::dates::DATETIME_FORMAT;
use crate::persistence::{Database, new_uuid};
use super::{WORKING, prune};

const ENDED: &str = "ENDED";

const SILENCE: &str = "SILENCE";

/// Leva o estado atual da sessão para os períodos. Chamado depois de cada escrita em
/// `agent_sessions`, numa transação só. IMMEDIATE: hooks da mesma sessão rodam em paralelo.
pub fn record(db: &Database, session_id: &str, now: NaiveDateTime) -> Result<()> {
  let global_window = agents::global_window(db)?;
  let tx = Transaction::new_unchecked(db.conn(), TransactionBehavior::Immediate)?;
  let Some(session) = LiveSession::load(&tx, session_id)? else { return Ok(()) };
  let now_text = now.format(DATETIME_FORMAT).to_string();

  if let Some(open) = OpenPeriod::load(&tx, session_id)? {
    let window = Duration::minutes(session.window_minutes.unwrap_or(global_window));
    let silent = open.is_silent(now, window);
    if open.state == session.state && open.project_uuid == session.project_uuid && !silent {
      // A espera em aberto não muda até acabar; o trabalho cresce a cada sinal.
      if session.state == WORKING {
        tx.execute("UPDATE agent_periods SET ended_at = MAX(ended_at, ?1) WHERE uuid = ?2", params![now_text, open.uuid])?;
        tx.commit()?;
      }
      return Ok(());
    }
    let next = if silent { SILENCE } else { session.state.as_str() };
    tx.execute(
      "UPDATE agent_periods SET next_state = ?1, ended_at = CASE WHEN ?2 THEN ended_at ELSE MAX(ended_at, ?3) END WHERE uuid = ?4",
      params![next, silent, now_text, open.uuid],
    )?;
  }
  if session.state != ENDED {
    tx.execute(
      "INSERT INTO agent_periods (uuid, session_id, agent, project_uuid, project_name, state, started_at, ended_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
      params![new_uuid(), session_id, session.agent, session.project_uuid, session.project_name, session.state, now_text],
    )?;
    prune(&tx, now)?;
  }
  tx.commit()?;
  Ok(())
}

/// O que interessa da linha de `agent_sessions`.
struct LiveSession {
  agent: String,
  state: String,
  project_uuid: Option<String>,
  project_name: Option<String>,
  /// Janela de "ativo agora" do projeto; `None` usa a global.
  window_minutes: Option<i64>,
}

impl LiveSession {
  fn load(conn: &Connection, session_id: &str) -> rusqlite::Result<Option<Self>> {
    conn.query_row(
      "SELECT s.agent, s.state, p.uuid, p.project_name, p.active_window_minutes
        FROM agent_sessions s LEFT JOIN projects p ON p.project_id = s.project_id WHERE s.session_id = ?1",
      params![session_id],
      |r| Ok(Self {
        agent: r.get(0)?, state: r.get(1)?, project_uuid: r.get(2)?, project_name: r.get(3)?, window_minutes: r.get(4)?,
      }),
    ).optional()
  }
}

/// O período da sessão que ainda não acabou.
struct OpenPeriod {
  uuid: String,
  state: String,
  last_signal: String,
  project_uuid: Option<String>,
}

impl OpenPeriod {
  fn load(conn: &Connection, session_id: &str) -> rusqlite::Result<Option<Self>> {
    conn.query_row(
      "SELECT uuid, state, ended_at, project_uuid FROM agent_periods
        WHERE session_id = ?1 AND next_state IS NULL AND device = '' ORDER BY started_at DESC LIMIT 1",
      params![session_id],
      |r| Ok(Self { uuid: r.get(0)?, state: r.get(1)?, last_signal: r.get(2)?, project_uuid: r.get(3)? }),
    ).optional()
  }

  /// Trabalho sem sinal há mais tempo que a janela: provavelmente o computador dormiu.
  fn is_silent(&self, now: NaiveDateTime, window: Duration) -> bool {
    self.state == WORKING && dates::parse_datetime(&self.last_signal).is_some_and(|last| now - last > window)
  }
}
