//! Projetos, privacidade e pastas ligadas.

use anyhow::{Context, bail};
use rusqlite::{OptionalExtension, params};

use super::Database;
use super::model::{Policy, Project};

impl Database {
  pub fn add_project(&self, name: &str, policy: Policy) -> anyhow::Result<i64> {
    self.add_project_with_privacy(name, policy, false)
  }

  pub fn add_project_with_privacy(&self, name: &str, policy: Policy, private: bool) -> anyhow::Result<i64> {
    if self.find_project_id(name)?.is_some() {
      bail!("Já existe um projeto chamado '{name}'");
    }
    self.conn.execute(
      "INSERT INTO projects (project_name, agent_policy, private) VALUES (?1, ?2, ?3)",
      params![name, policy.as_str(), private],
    ).context("Fail to insert project")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn find_project_id(&self, name: &str) -> anyhow::Result<Option<i64>> {
    Ok(self.conn.query_row(
      "SELECT project_id FROM projects WHERE project_name = ?1 COLLATE NOCASE",
      params![name], |r| r.get(0),
    ).optional()?)
  }

  pub fn project_id(&self, name: &str) -> anyhow::Result<i64> {
    self.find_project_id(name)?
      .with_context(|| format!("Projeto '{name}' não encontrado (veja `arca project list`)"))
  }

  pub fn get_projects(&self) -> anyhow::Result<Vec<Project>> {
    let mut stmt = self.conn.prepare(
      "SELECT p.project_id, p.project_name, p.agent_policy,
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'SHELF'),
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'CART'),
          (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.project_id AND t.task_status = 'DONE')
            + (SELECT COUNT(*) FROM task_history h WHERE h.task_history_project_id = p.project_id),
          p.active_window_minutes, p.muted, p.private
        FROM projects p ORDER BY p.project_name COLLATE NOCASE"
    )?;
    let mut projects = stmt.query_map([], |row| {
      Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        policy: Policy::parse(&row.get::<_, String>(2)?)?,
        folders: Vec::new(),
        shelf: row.get(3)?,
        cart: row.get(4)?,
        done: row.get(5)?,
        active_window: row.get(6)?,
        muted: row.get(7)?,
        private: row.get(8)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;

    let folders = self.get_folders()?;
    for project in &mut projects {
      project.folders = folders.iter()
        .filter(|(_, id)| *id == project.id)
        .map(|(path, _)| path.clone())
        .collect();
    }
    Ok(projects)
  }

  pub fn get_project(&self, id: i64) -> anyhow::Result<Project> {
    self.get_projects()?.into_iter().find(|p| p.id == id)
      .with_context(|| format!("Projeto #{id} não encontrado"))
  }

  pub fn rename_project(&self, id: i64, new_name: &str) -> anyhow::Result<()> {
    if let Some(other) = self.find_project_id(new_name)?
      && other != id {
        bail!("Já existe um projeto chamado '{new_name}'");
      }
    self.conn.execute("UPDATE projects SET project_name = ?1 WHERE project_id = ?2", params![new_name, id])?;
    Ok(())
  }

  pub fn set_project_policy(&self, id: i64, policy: Policy) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET agent_policy = ?1 WHERE project_id = ?2", params![policy.as_str(), id])?;
    Ok(())
  }

  pub fn set_project_window(&self, id: i64, minutes: Option<i64>) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET active_window_minutes = ?1 WHERE project_id = ?2", params![minutes, id])?;
    Ok(())
  }

  pub fn set_project_muted(&self, id: i64, muted: bool) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET muted = ?1 WHERE project_id = ?2", params![muted, id])?;
    Ok(())
  }

  pub fn set_project_private(&self, id: i64, private: bool) -> anyhow::Result<()> {
    self.conn.execute("UPDATE projects SET private = ?1 WHERE project_id = ?2", params![private, id])?;
    Ok(())
  }

  pub fn is_project_private(&self, project_id: Option<i64>) -> anyhow::Result<bool> {
    let Some(id) = project_id else { return Ok(false) };
    Ok(self.conn.query_row(
      "SELECT private FROM projects WHERE project_id = ?1",
      params![id],
      |r| r.get::<_, bool>(0),
    ).optional()?.unwrap_or(false))
  }

  /// Apaga o projeto; as tarefas ficam sem projeto (ON DELETE SET NULL) e as pastas são desvinculadas.
  pub fn delete_project(&self, id: i64) -> anyhow::Result<()> {
    self.conn.execute("DELETE FROM projects WHERE project_id = ?1", params![id])?;
    Ok(())
  }

  /// Vincula uma pasta (já normalizada). Retorna `false` se ela já era deste projeto.
  pub fn link_folder(&self, project_id: i64, folder: &str) -> anyhow::Result<bool> {
    let owner: Option<(i64, String)> = self.conn.query_row(
      "SELECT f.project_id, p.project_name FROM project_folders f
        JOIN projects p ON p.project_id = f.project_id WHERE f.folder_path = ?1",
      params![folder], |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional()?;

    match owner {
      Some((id, _)) if id == project_id => Ok(false),
      Some((_, name)) => bail!("A pasta '{folder}' já está vinculada ao projeto '{name}'"),
      None => {
        self.conn.execute(
          "INSERT INTO project_folders (project_id, folder_path) VALUES (?1, ?2)",
          params![project_id, folder],
        )?;
        // Sessões sem projeto que já rodavam nessa pasta passam a ser do projeto.
        self.conn.execute(
          "UPDATE agent_sessions SET project_id = ?1
            WHERE project_id IS NULL AND (cwd = ?2 OR substr(cwd, 1, length(?2) + 1) = ?2 || '/')",
          params![project_id, folder],
        )?;
        Ok(true)
      }
    }
  }

  pub fn unlink_folder(&self, folder: &str) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM project_folders WHERE folder_path = ?1", params![folder])?;
    if rows == 0 {
      bail!("A pasta '{folder}' não está vinculada a nenhum projeto");
    }
    Ok(())
  }

  /// Todas as pastas vinculadas: (caminho normalizado, project_id).
  pub fn get_folders(&self) -> anyhow::Result<Vec<(String, i64)>> {
    let mut stmt = self.conn.prepare("SELECT folder_path, project_id FROM project_folders ORDER BY folder_path")?;
    let folders = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(folders)
  }

  /// Projeto da pasta vinculada mais específica que contém `cwd` (já normalizado).
  pub fn project_for_path(&self, cwd: &str) -> anyhow::Result<Option<i64>> {
    Ok(crate::paths::most_specific(cwd, &self.get_folders()?).copied())
  }
}
