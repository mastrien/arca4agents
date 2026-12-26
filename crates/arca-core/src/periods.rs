//! Tempo dos agentes: períodos em que cada sessão trabalhou ou esperou o usuário, e as contas que
//! os gráficos mostram.
//!
//! Só o PC registra, a cada sinal de vida; o celular recebe pela sincronização. Trocas de estado não
//! bastam: um computador suspenso com a sessão em WORKING contaria a noite inteira. Por isso um
//! período de trabalho termina no último sinal quando o silêncio passa da janela de "ativo agora".

mod agent_time;
mod record;
mod sync;
#[cfg(test)]
mod tests;

use chrono::{Duration, NaiveDateTime};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::dates::DATETIME_FORMAT;

pub use agent_time::{AgentTime, AgentTimeCell, AgentTimeSeries, agent_time};
pub use record::record;
pub use sync::{for_sync, import, latest_end};

/// Períodos mais velhos são apagados.
const KEEP_DAYS: i64 = 400;

const WORKING: &str = "WORKING";
const WAITING: &str = "WAITING";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Period {
  pub uuid: String,
  pub session_id: String,
  pub agent: String,
  pub project_uuid: Option<String>,
  pub project_name: Option<String>,
  pub state: String,
  pub started_at: String,
  pub ended_at: String,
  pub next_state: Option<String>,
}

const COLUMNS: &str = "a.uuid, a.session_id, a.agent, a.project_uuid, COALESCE(p.project_name, a.project_name), a.state,
  a.started_at, a.ended_at, a.next_state";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Period> {
  Ok(Period {
    uuid: r.get(0)?, session_id: r.get(1)?, agent: r.get(2)?, project_uuid: r.get(3)?, project_name: r.get(4)?,
    state: r.get(5)?, started_at: r.get(6)?, ended_at: r.get(7)?, next_state: r.get(8)?,
  })
}

fn prune(conn: &Connection, now: NaiveDateTime) -> rusqlite::Result<usize> {
  let cutoff = (now - Duration::days(KEEP_DAYS)).format(DATETIME_FORMAT).to_string();
  conn.execute("DELETE FROM agent_periods WHERE ended_at < ?1", params![cutoff])
}
