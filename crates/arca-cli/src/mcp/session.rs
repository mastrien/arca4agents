//! Atividade deste agente no painel do usuário.

use rmcp::{tool, tool_router};
use rmcp::handler::server::wrapper::Parameters;
use serde_json::json;
use std::sync::atomic::Ordering;

use crate::{dates, paths};
use crate::persistence::{Database, SessionState};
use super::ArcaServer;
use super::tasks::TaskSnapshot;
use super::params::{ReportActivityParams, SetWorkingTaskParams};
use super::text::{ToolResult, check_cwd, to_text};

impl ArcaServer {
  pub(super) fn current_cwd(&self) -> String {
    self.cwd.lock().map(|c| c.clone()).unwrap_or_default()
  }

  /// Guarda o diretório informado pelo agente, que é mais confiável que o do servidor.
  pub(super) fn remember_cwd(&self, cwd: &str) {
    if let (Ok(normalized), Ok(mut current)) = (paths::normalize(cwd), self.cwd.lock()) {
      *current = normalized;
    }
  }

  /// Sessão à qual a atividade deste servidor pertence: a sessão aberta dos hooks do mesmo
  /// agente na mesma pasta (ou, senão, no mesmo projeto); sem ela, a sessão própria do servidor.
  pub(super) fn activity_session(&self, db: &Database) -> anyhow::Result<String> {
    let cwd = self.current_cwd();
    if let Some(id) = db.find_open_session(&self.agent, &cwd)? {
      return Ok(id);
    }

    let project_id = db.project_for_path(&cwd)?;
    if let Some(session) = project_id.map(|id| self.open_session_in_project(db, id)).transpose()?.flatten() {
      return Ok(session);
    }

    if !self.reported.load(Ordering::Relaxed) {
      db.upsert_session(&self.session_id, &self.agent, project_id, &cwd, SessionState::Working)?;
      self.reported.store(true, Ordering::Relaxed);
    }
    Ok(self.session_id.clone())
  }

  /// Sessão de hooks aberta do mesmo agente em outra pasta do projeto. Um projeto privado não conta.
  fn open_session_in_project(&self, db: &Database, project_id: i64) -> anyhow::Result<Option<String>> {
    let project = db.get_project(project_id)?;
    if project.private {
      return Ok(None);
    }
    Ok(db.get_sessions()?.into_iter().find(|s| {
      s.agent == self.agent
        && s.state != SessionState::Ended
        && !s.session_id.starts_with("mcp:")
        && s.project_name.as_deref() == Some(project.name.as_str())
    }).map(|s| s.session_id))
  }

  /// Se o agente reportou atividade, a sessão termina junto com o servidor
  /// (senão ficaria "trabalhando" no painel até expirar a janela).
  pub(super) fn end_reported_session(&self) {
    if !self.reported.load(Ordering::Relaxed) {
      return;
    }
    if let Ok(db) = self.db.lock() {
      let _ = db.end_session(&self.session_id);
    }
  }
}

#[tool_router(router = session_router, vis = "pub(super)")]
impl ArcaServer {
  #[tool(description = "Registra o estado da sessão deste agente no painel de atividade. Só é necessário para agentes sem hooks.")]
  pub(super) fn report_activity(&self, Parameters(p): Parameters<ReportActivityParams>) -> ToolResult {
    let state: SessionState = p.state.into();
    if let Some(cwd) = p.cwd.as_deref() {
      check_cwd(cwd).map_err(|e| e.to_string())?;
      self.remember_cwd(cwd);
    }
    let value = self.with_db(|db| {
      let session = self.activity_session(db)?;
      let cwd = self.current_cwd();
      let project_id = db.project_for_path(&cwd)?;
      db.upsert_session(&session, &self.agent, project_id, &cwd, state)?;
      let project = match project_id {
        Some(id) => {
          let proj = db.get_project(id)?;
          (!proj.private).then_some(proj.name)
        }
        None => None,
      };
      Ok(json!({ "session_id": session, "state": state.as_str(), "project": project, "cwd": cwd }))
    })?;
    to_text(value)
  }

  #[tool(description = "Indica em qual tarefa esta sessão está trabalhando (aparece no painel do usuário). Omita id para limpar.")]
  pub(super) fn set_working_task(&self, Parameters(p): Parameters<SetWorkingTaskParams>) -> ToolResult {
    let today = dates::today();
    let value = self.with_db(|db| {
      let task = p.id.map(|id| Self::visible_task(db, id)).transpose()?;
      let streak = match task.as_ref() {
        Some(t) => db.daily_streaks(std::slice::from_ref(t), today)?.get(&t.id).copied().unwrap_or(0),
        None => 0,
      };
      let blocked_by = p.id.and_then(|id| Self::visible_blockers(db).ok()?.remove(&id)).unwrap_or_default();
      let session = self.activity_session(db)?;
      db.set_session_task(&session, p.id)?;
      Ok(json!({ "session_id": session, "task": task.map(|task| self.task_json(&TaskSnapshot { task, streak, blocked_by }, today)) }))
    })?;
    to_text(value)
  }
}
