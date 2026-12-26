//! Projetos, pastas e privacidade.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::persistence::{Database, Policy, Project};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectView {
  pub id: i64,
  pub name: String,
  /// `NONE`, `OWN` ou `ALL`.
  pub policy: String,
  pub active_window: Option<i64>,
  pub folders: Vec<String>,
  pub shelf: u32,
  pub cart: u32,
  pub done: u32,
  /// Silenciado: os apps o tiram dos seletores e filtros de tarefas, mas ele segue no histórico,
  /// nas estatísticas e na lista de projetos.
  pub muted: bool,
  /// Privado: completamente invisível e inacessível via MCP.
  pub private: bool,
}

pub(super) fn project_view(project: &Project) -> ProjectView {
  ProjectView {
    id: project.id,
    name: project.name.clone(),
    policy: project.policy.as_str().to_string(),
    active_window: project.active_window,
    folders: project.folders.clone(),
    shelf: project.shelf,
    cart: project.cart,
    done: project.done,
    muted: project.muted,
    private: project.private,
  }
}

fn parse_policy(value: &str) -> Result<Policy> {
  match value {
    "NONE" => Ok(Policy::None),
    "OWN" => Ok(Policy::Own),
    "ALL" => Ok(Policy::All),
    other => anyhow::bail!("Política inválida: {other}"),
  }
}

pub fn add_project(db: &Database, name: &str, policy: &str) -> Result<i64> {
  add_project_with_privacy(db, name, policy, None)
}

pub fn add_project_with_privacy(db: &Database, name: &str, policy: &str, private: Option<bool>) -> Result<i64> {
  let name = name.trim();
  if name.is_empty() {
    anyhow::bail!("O projeto precisa de um nome");
  }
  let is_private = match private {
    Some(value) => value,
    None => db.private_by_default()?,
  };
  db.add_project_with_privacy(name, parse_policy(policy)?, is_private)
}

pub fn private_default(db: &Database) -> Result<bool> {
  db.private_by_default()
}

pub fn set_private_default(db: &Database, enabled: bool) -> Result<bool> {
  db.set_private_by_default(enabled)?;
  Ok(enabled)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectChanges {
  pub name: Option<String>,
  pub policy: Option<String>,
  /// Minutos; 0 volta a usar a janela global.
  pub active_window: Option<i64>,
  pub muted: Option<bool>,
  pub private: Option<bool>,
}

pub fn edit_project(db: &Database, id: i64, changes: &ProjectChanges) -> Result<()> {
  if let Some(name) = changes.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
    db.rename_project(id, name)?;
  }
  if let Some(policy) = changes.policy.as_deref() {
    db.set_project_policy(id, parse_policy(policy)?)?;
  }
  if let Some(minutes) = changes.active_window {
    db.set_project_window(id, (minutes > 0).then_some(minutes))?;
  }
  if let Some(muted) = changes.muted {
    db.set_project_muted(id, muted)?;
  }
  if let Some(private) = changes.private {
    db.set_project_private(id, private)?;
  }
  Ok(())
}

pub fn delete_project(db: &Database, id: i64) -> Result<()> {
  db.delete_project(id)
}

pub fn link_folder(db: &Database, project_id: i64, folder: &str) -> Result<()> {
  db.link_folder(project_id, &crate::paths::normalize(folder)?).map(|_| ())
}

pub fn unlink_folder(db: &Database, folder: &str) -> Result<()> {
  db.unlink_folder(folder)
}
