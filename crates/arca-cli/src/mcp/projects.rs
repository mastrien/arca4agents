//! Ferramentas de projetos.

use rmcp::{tool, tool_router};
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};

use crate::paths;
use crate::persistence::{Policy, Project};
use super::ArcaServer;
use super::params::ProjectForCwdParams;
use super::text::{ToolResult, check_cwd, to_text};

fn project_json(project: &Project) -> Value {
  json!({
    "name": project.name,
    "policy": project.policy.as_str(),
    "folders": project.folders,
    "shelf": project.shelf,
    "cart": project.cart,
    "done": project.done,
    "active_window_minutes": project.active_window,
    "muted": project.muted,
  })
}

#[tool_router(router = projects_router, vis = "pub(super)")]
impl ArcaServer {
  #[tool(description = "Descobre o projeto de um diretório (pasta vinculada mais específica), a política de agentes e o resumo de tarefas.")]
  pub(super) fn project_for_cwd(&self, Parameters(p): Parameters<ProjectForCwdParams>) -> ToolResult {
    check_cwd(&p.cwd).map_err(|e| e.to_string())?;
    self.remember_cwd(&p.cwd);
    let value = self.with_db(|db| {
      let cwd = paths::normalize(&p.cwd)?;
      let visible_project = match db.project_for_path(&cwd)? {
        Some(id) => {
          let project = db.get_project(id)?;
          (!project.private).then_some(project)
        }
        None => None,
      };
      Ok(match visible_project {
        Some(project) => json!({ "cwd": cwd, "project": project_json(&project) }),
        None if db.private_by_default()? => json!({
          "cwd": cwd,
          "project": null,
          "policy": "PRIVATE",
          "note": "Nenhum projeto público vinculado a esta pasta; tarefas sem projeto estão configuradas como privadas (invisíveis via MCP).",
        }),
        None => json!({
          "cwd": cwd,
          "project": null,
          "policy": Policy::Own.as_str(),
          "note": "Nenhum projeto vinculado a esta pasta; tarefas sem projeto seguem a política OWN.",
        }),
      })
    })?;
    to_text(value)
  }

  #[tool(description = "Lista os projetos com política, pastas vinculadas e contagem de tarefas.")]
  pub(super) fn list_projects(&self) -> ToolResult {
    let projects = self.with_db(|db| {
      Ok(db.get_projects()?.into_iter().filter(|p| !p.private).collect::<Vec<_>>())
    })?;
    to_text(Value::Array(projects.iter().map(project_json).collect()))
  }
}
