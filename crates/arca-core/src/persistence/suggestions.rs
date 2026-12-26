//! Sugestões que os agentes enviam ao usuário.

use anyhow::Context;
use rusqlite::params;

use super::Database;
use super::model::{Suggestion, SuggestionAction, SuggestionState};

impl Database {
  /// Sugestões deste agente ainda sem resposta do usuário.
  pub fn count_pending_suggestions_by(&self, created_by: &str) -> anyhow::Result<i64> {
    Ok(self.conn.query_row(
      "SELECT COUNT(*) FROM suggestions WHERE created_by = ?1 AND state = 'PENDING'",
      params![created_by], |r| r.get(0),
    )?)
  }

  pub fn add_suggestion(
    &self,
    task_id: i64,
    created_by: &str,
    action: SuggestionAction,
    payload: &serde_json::Value,
    reason: Option<&str>,
  ) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO suggestions (task_id, created_by, action, payload, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![task_id, created_by, action.as_str(), payload.to_string(), reason],
    ).context("Fail to insert suggestion")?;
    Ok(self.conn.last_insert_rowid())
  }

  /// Sugestões, das mais antigas para as mais novas; `only_pending` esconde as já resolvidas.
  pub fn get_suggestions(&self, only_pending: bool) -> anyhow::Result<Vec<Suggestion>> {
    let mut stmt = self.conn.prepare(
      "SELECT s.suggestion_id, s.task_id, t.task_title, s.created_by, s.action, s.payload, s.reason,
          s.state, s.created_at, t.project_id, s.rejection_reason
        FROM suggestions s JOIN tasks t ON t.task_id = s.task_id
        WHERE (?1 = 0 OR s.state = 'PENDING')
        ORDER BY s.suggestion_id ASC"
    )?;
    let suggestions = stmt.query_map(params![only_pending], |row| {
      Ok(Suggestion {
        id: row.get(0)?,
        task_id: row.get(1)?,
        task_title: row.get(2)?,
        created_by: row.get(3)?,
        action: SuggestionAction::parse(&row.get::<_, String>(4)?)?,
        payload: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or(serde_json::Value::Null),
        reason: row.get(6)?,
        state: SuggestionState::parse(&row.get::<_, String>(7)?)?,
        created_at: row.get(8)?,
        project_id: row.get(9)?,
        rejection_reason: row.get(10)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(suggestions)
  }

  pub fn get_suggestion(&self, id: i64) -> anyhow::Result<Suggestion> {
    self.get_suggestions(false)?.into_iter().find(|s| s.id == id)
      .with_context(|| format!("Sugestão #{id} não encontrada (veja `arca suggestions`)"))
  }

  /// `rejection_reason` só faz sentido com `Rejected`; nas outras fica `None`.
  pub fn resolve_suggestion(&self, id: i64, state: SuggestionState, rejection_reason: Option<&str>) -> anyhow::Result<()> {
    self.conn.execute(
      "UPDATE suggestions SET state = ?1, resolved_at = DATETIME('now', 'localtime'), rejection_reason = ?3
        WHERE suggestion_id = ?2",
      params![state.as_str(), id, rejection_reason],
    )?;
    Ok(())
  }

  pub fn count_pending_suggestions(&self) -> anyhow::Result<u32> {
    Ok(self.conn.query_row("SELECT COUNT(*) FROM suggestions WHERE state = 'PENDING'", [], |r| r.get(0))?)
  }
}
