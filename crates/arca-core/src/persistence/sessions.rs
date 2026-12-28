//! Sessões de agentes.

use anyhow::bail;
use rusqlite::{OptionalExtension, params};

use super::Database;
use super::model::{Session, SessionState};

impl Database {
  pub fn upsert_session(
    &self,
    session_id: &str,
    agent: &str,
    project_id: Option<i64>,
    cwd: &str,
    state: SessionState,
  ) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO agent_sessions (session_id, agent, project_id, cwd, state) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(session_id) DO UPDATE SET
          agent = excluded.agent,
          project_id = excluded.project_id,
          cwd = excluded.cwd,
          state = excluded.state,
          last_seen_at = DATETIME('now', 'localtime')",
      params![session_id, agent, project_id, cwd, state.as_str()],
    )?;
    self.record_period(session_id);
    Ok(())
  }

  /// Tempo dos agentes nos gráficos. Uma falha aqui não impede o registro da sessão.
  fn record_period(&self, session_id: &str) {
    let _ = crate::periods::record(self, session_id, crate::dates::now());
  }

  pub fn end_session(&self, session_id: &str) -> anyhow::Result<()> {
    self.set_session_state(session_id, SessionState::Ended)
  }

  pub fn session_started_at(&self, session_id: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row(
      "SELECT started_at FROM agent_sessions WHERE session_id = ?1", params![session_id], |r| r.get(0),
    ).optional()?.flatten())
  }

  /// Esta sessão já recebeu esta versão da resposta (`decided_at`)?
  pub fn was_decision_delivered(&self, session_id: &str, decision_id: i64, decided_at: &str) -> anyhow::Result<bool> {
    Ok(self.conn.query_row(
      "SELECT EXISTS(SELECT 1 FROM decision_deliveries WHERE session_id = ?1 AND decision_id = ?2 AND decided_at = ?3)",
      params![session_id, decision_id, decided_at], |r| r.get(0),
    )?)
  }

  /// Remove sessões encerradas há mais de `days` dias, para a tabela não crescer sem limite, e com
  /// elas o registro das respostas entregues.
  pub fn prune_sessions(&self, days: u32) -> anyhow::Result<()> {
    self.conn.execute(
      "DELETE FROM agent_sessions WHERE state = 'ENDED'
        AND last_seen_at < DATETIME('now', 'localtime', ?1)",
      params![format!("-{days} days")],
    )?;
    // O prazo também protege a sessão que o `ping` ainda não registrou.
    self.conn.execute(
      "DELETE FROM decision_deliveries WHERE delivered_at < DATETIME('now', 'localtime', ?1)
        AND session_id NOT IN (SELECT session_id FROM agent_sessions)",
      params![format!("-{days} days")],
    )?;
    Ok(())
  }

  /// Sessões da mais recente para a mais antiga.
  pub fn get_sessions(&self) -> anyhow::Result<Vec<Session>> {
    let mut stmt = self.conn.prepare(
      "SELECT s.session_id, s.agent, p.project_name, s.cwd, s.state, s.started_at, s.last_seen_at,
          s.task_id, t.task_title, p.active_window_minutes, s.remote_url
        FROM agent_sessions s
          LEFT JOIN projects p ON p.project_id = s.project_id
          LEFT JOIN tasks t ON t.task_id = s.task_id
        ORDER BY s.last_seen_at DESC"
    )?;
    let sessions = stmt.query_map([], |row| {
      Ok(Session {
        session_id: row.get(0)?,
        agent: row.get(1)?,
        project_name: row.get(2)?,
        cwd: row.get(3)?,
        state: SessionState::parse(&row.get::<_, String>(4)?)?,
        started_at: row.get(5)?,
        last_seen_at: row.get(6)?,
        task_id: row.get(7)?,
        task_title: row.get(8)?,
        project_window: row.get(9)?,
        remote_url: row.get(10)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(sessions)
  }

  /// Sessão aberta (não encerrada) mais recente de um agente numa pasta, ignorando as
  /// sessões próprias dos servidores MCP. Usada para o MCP achar a sessão registrada pelos hooks.
  pub fn find_open_session(&self, agent: &str, cwd: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row(
      "SELECT session_id FROM agent_sessions
        WHERE agent = ?1 AND cwd = ?2 AND state <> 'ENDED' AND session_id NOT LIKE 'mcp:%'
        ORDER BY last_seen_at DESC LIMIT 1",
      params![agent, cwd], |r| r.get(0),
    ).optional()?)
  }

  /// Sinal de vida implícito (ex.: uma chamada MCP): marca a sessão como trabalhando agora.
  pub fn touch_session(&self, session_id: &str) -> anyhow::Result<()> {
    self.set_session_state(session_id, SessionState::Working)
  }

  /// Muda o estado de uma sessão já registrada.
  pub fn set_session_state(&self, session_id: &str, state: SessionState) -> anyhow::Result<()> {
    self.conn.execute(
      "UPDATE agent_sessions SET state = ?2, last_seen_at = DATETIME('now', 'localtime') WHERE session_id = ?1",
      params![session_id, state.as_str()],
    )?;
    self.record_period(session_id);
    Ok(())
  }

  /// Guarda o link da sessão no controle remoto nativo do agente.
  pub fn set_session_remote_url(&self, session_id: &str, url: Option<&str>) -> anyhow::Result<()> {
    self.conn.execute("UPDATE agent_sessions SET remote_url = ?1 WHERE session_id = ?2", params![url, session_id])?;
    Ok(())
  }

  /// Liga (ou desliga, com `None`) a sessão à tarefa em que ela está trabalhando.
  pub fn set_session_task(&self, session_id: &str, task_id: Option<i64>) -> anyhow::Result<()> {
    let rows = self.conn.execute(
      "UPDATE agent_sessions SET task_id = ?1 WHERE session_id = ?2",
      params![task_id, session_id],
    )?;
    if rows == 0 {
      bail!("Sessão '{session_id}' não encontrada");
    }
    Ok(())
  }
}
