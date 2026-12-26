//! Auditoria das ações dos agentes feitas pelo MCP.

use anyhow::Context;
use rusqlite::params;

use super::Database;
use super::model::AgentAction;

/// Quanto tempo a trilha de auditoria dos agentes é mantida.
pub const AUDIT_RETENTION_DAYS: i64 = 90;

impl Database {
  /// Registra uma chamada de ferramenta do MCP que altera (ou tentou alterar) dados.
  /// Também apaga o que passou de `AUDIT_RETENTION_DAYS`.
  pub fn log_agent_action(&self, agent: &str, tool: &str, task_id: Option<i64>, summary: &str, ok: bool) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO agent_actions (agent, tool, task_id, summary, ok) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![agent, tool, task_id, summary, ok],
    ).context("Fail to log agent action")?;
    self.conn.execute(
      "DELETE FROM agent_actions WHERE at < DATETIME('now', 'localtime', ?1)",
      params![format!("-{AUDIT_RETENTION_DAYS} days")],
    )?;
    Ok(())
  }

  /// Ações mais recentes primeiro. `agent` é o nome do autor (ex.: `agent:claude-code`).
  pub fn get_agent_actions(&self, agent: Option<&str>, limit: i64) -> anyhow::Result<Vec<AgentAction>> {
    let mut stmt = self.conn.prepare(
      "SELECT agent_action_id, at, agent, tool, task_id, summary, ok FROM agent_actions
        WHERE (?1 IS NULL OR agent = ?1)
        ORDER BY agent_action_id DESC LIMIT ?2"
    )?;
    let rows = stmt.query_map(params![agent, limit], |row| {
      Ok(AgentAction {
        id: row.get(0)?, at: row.get(1)?, agent: row.get(2)?, tool: row.get(3)?,
        task_id: row.get(4)?, summary: row.get(5)?, ok: row.get(6)?,
      })
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
  }

  /// Quantas chamadas bem-sucedidas de `tool` o agente fez na última hora (limite de uso).
  pub fn count_recent_agent_actions(&self, agent: &str, tool: &str) -> anyhow::Result<i64> {
    Ok(self.conn.query_row(
      "SELECT COUNT(*) FROM agent_actions
        WHERE agent = ?1 AND tool = ?2 AND ok = 1 AND at >= DATETIME('now', 'localtime', '-1 hour')",
      params![agent, tool], |r| r.get(0),
    )?)
  }
}
