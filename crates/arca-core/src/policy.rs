//! Regras do que um agente pode fazer com as tarefas (seção 3.3 do spec).
//! Aplicadas no servidor MCP, não só nas instruções do prompt.

use crate::decisions::Decision;
use crate::persistence::{Database, Policy, Task};

/// Política efetiva de uma tarefa ou projeto: sem projeto vale `OWN`.
pub fn effective(project_policy: Option<Policy>) -> Policy {
  project_policy.unwrap_or(Policy::Own)
}

/// O agente pode criar uma tarefa num projeto com esta política?
pub fn can_create(policy: Policy, project_name: Option<&str>) -> Result<(), String> {
  match policy {
    Policy::None => Err(format!(
      "{}: política NONE, agentes só leem as tarefas deste projeto",
      describe_project(project_name),
    )),
    Policy::Own | Policy::All => Ok(()),
  }
}

/// O agente `agent_author` (ex.: `agent:claude-code`) pode alterar, mover, concluir ou apagar `task`?
pub fn can_modify(policy: Policy, agent_author: &str, task: &Task) -> Result<(), String> {
  match policy {
    Policy::All => Ok(()),
    Policy::None => Err(format!(
      "Tarefa #{} ({}): política NONE, agentes só leem",
      task.id, describe_project(task.project_name.as_deref()),
    )),
    Policy::Own if task.created_by == agent_author => Ok(()),
    Policy::Own => Err(format!(
      "Tarefa #{} criada {}; política OWN ({}): o agente só altera as tarefas que ele mesmo criou",
      task.id, describe_author(&task.created_by), describe_project(task.project_name.as_deref()),
    )),
  }
}

/// O agente pode apagar `task`? Apagar é irreversível, então mesmo em `ALL` só vale para as
/// tarefas que o próprio agente criou; nas do usuário, ele propõe com `suggest_change`.
pub fn can_delete(policy: Policy, agent_author: &str, task: &Task) -> Result<(), String> {
  can_modify(policy, agent_author, task)?;
  if task.created_by == agent_author {
    return Ok(());
  }
  Err(format!(
    "Tarefa #{} criada {} ({}): o agente só apaga as tarefas que ele mesmo criou, mesmo na política ALL",
    task.id, describe_author(&task.created_by), describe_project(task.project_name.as_deref()),
  ))
}

/// A tarefa é invisível para os agentes? Vale para projeto privado e, com o padrão privado ligado,
/// para tarefa sem projeto.
pub fn is_task_hidden(task: &Task, private_default: bool) -> bool {
  if task.project_id.is_some() { task.project_private } else { private_default }
}

/// A decisão é invisível para os agentes? Mesma regra das tarefas, e também some a que está ligada
/// a uma tarefa oculta.
pub fn is_decision_hidden(db: &Database, d: &Decision, private_default: bool) -> anyhow::Result<bool> {
  if d.project_id.is_some() && db.is_project_private(d.project_id)? {
    return Ok(true);
  }
  if d.project_id.is_none() && private_default {
    return Ok(true);
  }
  Ok(d.task_id.and_then(|id| db.get_task(id).ok()).is_some_and(|task| is_task_hidden(&task, private_default)))
}

fn describe_project(name: Option<&str>) -> String {
  match name {
    Some(name) => format!("projeto '{name}'"),
    None => "sem projeto".to_string(),
  }
}

fn describe_author(created_by: &str) -> String {
  if created_by == crate::persistence::USER { "pelo usuário".to_string() } else { format!("por {created_by}") }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::persistence::{Status, USER};

  fn task(created_by: &str) -> Task {
    Task {
      id: 7,
      uuid: String::new(),
      title: "x".into(),
      daily: false,
      status: Status::Shelf,
      created_at: String::new(),
      due_date: None,
      done_at: None,
      project_id: Some(1),
      project_name: Some("arca".into()),
      project_policy: Some(Policy::Own),
      project_private: false,
      created_by: created_by.into(),
      repeat_every_days: None,
      repeat_anchor: None,
      carted_at: None,
      notes: None,
      updated_at: String::new(),
    }
  }

  const ME: &str = "agent:claude-code";

  #[test]
  fn own_only_touches_own_tasks() {
    assert!(can_modify(Policy::Own, ME, &task(ME)).is_ok());
    let err = can_modify(Policy::Own, ME, &task(USER)).unwrap_err();
    assert!(err.starts_with("Tarefa #7 criada pelo usuário; política OWN"), "{err}");
    assert!(err.contains("OWN"));
    assert!(can_modify(Policy::Own, ME, &task("agent:antigravity")).is_err());
  }

  #[test]
  fn none_is_read_only() {
    assert!(can_modify(Policy::None, ME, &task(ME)).is_err());
    assert!(can_create(Policy::None, Some("arca")).is_err());
  }

  #[test]
  fn all_allows_everything() {
    assert!(can_modify(Policy::All, ME, &task(USER)).is_ok());
    assert!(can_create(Policy::All, None).is_ok());
  }

  #[test]
  fn delete_is_limited_to_own_tasks_even_with_all() {
    assert!(can_delete(Policy::All, ME, &task(ME)).is_ok());
    let err = can_delete(Policy::All, ME, &task(USER)).unwrap_err();
    assert!(err.contains("só apaga as tarefas que ele mesmo criou"), "{err}");
    assert!(can_delete(Policy::Own, ME, &task(USER)).is_err());
    assert!(can_delete(Policy::None, ME, &task(ME)).is_err());
  }

  #[test]
  fn no_project_means_own() {
    assert_eq!(effective(None), Policy::Own);
    assert_eq!(effective(Some(Policy::All)), Policy::All);
  }
}
