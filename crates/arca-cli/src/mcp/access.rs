//! O que este agente pode ver e alterar, e a trilha de auditoria.

use std::collections::{HashMap, HashSet};

use arca_core::decisions::Decision;
use arca_core::links::{self, CycleError};
use crate::policy;
use crate::persistence::{Authors, Database, Policy, Project, Task, TaskFilter};
use super::ArcaServer;
use super::text::shorten;

impl ArcaServer {
  /// Ids das tarefas que os agentes podem ver.
  fn visible_ids(db: &Database) -> anyhow::Result<HashSet<i64>> {
    let private_default = db.private_by_default()?;
    Ok(db.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?.iter()
      .filter(|t| !policy::is_task_hidden(t, private_default)).map(|t| t.id).collect())
  }

  /// A recusa de uma ligação, do jeito que o agente pode ler. Se o ciclo só existe por uma tarefa
  /// oculta, o motivo revelaria que ela existe.
  pub(super) fn link_refusal(db: &Database, error: anyhow::Error) -> anyhow::Error {
    let Some(&CycleError { task_id, blocker_id }) = error.downcast_ref() else { return error };
    let is_visible = Self::visible_ids(db)
      .and_then(|visible| Ok(links::depends_through(&db.blockers()?, &visible, blocker_id, task_id)));
    if is_visible.unwrap_or(false) { error } else { anyhow::anyhow!("Não foi possível ligar a tarefa #{task_id} à #{blocker_id}") }
  }

  /// Tarefas abertas que bloqueiam cada uma. As ocultas ficam de fora: a tarefa que só depende delas
  /// aparece como pronta, para não revelar que existe algo oculto.
  pub(super) fn visible_blockers(db: &Database) -> anyhow::Result<HashMap<i64, Vec<i64>>> {
    let visible = Self::visible_ids(db)?;
    Ok(db.blockers()?.into_iter()
      .map(|(id, blockers)| (id, blockers.iter().filter(|b| !b.done && visible.contains(&b.id)).map(|b| b.id).collect()))
      .collect())
  }

  /// Roda uma ferramenta que altera dados e registra o resultado na trilha de auditoria
  /// (`arca log`), inclusive as recusas. `summarize` devolve o id da tarefa e um resumo.
  pub(super) fn audited<T>(
    &self,
    tool: &str,
    task_id: Option<i64>,
    f: impl FnOnce(&Database) -> anyhow::Result<T>,
    summarize: impl FnOnce(&T) -> (Option<i64>, String),
  ) -> Result<T, String> {
    self.with_db(|db| match f(db) {
      Ok(value) => {
        let (id, summary) = summarize(&value);
        let _ = db.log_agent_action(&self.author, tool, id.or(task_id), &shorten(&summary, 300), true);
        Ok(value)
      }
      Err(error) => {
        let _ = db.log_agent_action(&self.author, tool, task_id, &shorten(&format!("{error:#}"), 300), false);
        Err(error)
      }
    })
  }

  /// Carrega uma tarefa visível via MCP. Tarefas de projetos privados (ou sem projeto quando o
  /// padrão global é privado) retornam o mesmo erro de tarefa inexistente para evitar enumeração.
  pub(super) fn visible_task(db: &Database, id: i64) -> anyhow::Result<Task> {
    let task = db.get_task(id)?;
    if policy::is_task_hidden(&task, db.private_by_default()?) {
      anyhow::bail!("Tarefa #{id} não encontrada");
    }
    Ok(task)
  }

  /// Resolve um projeto visível via MCP pelo nome. Projetos privados retornam o mesmo erro de
  /// projeto inexistente para evitar enumeração.
  pub(super) fn visible_project_by_name(db: &Database, name: &str) -> anyhow::Result<Project> {
    let id = db.project_id(name)?;
    let project = db.get_project(id)?;
    if project.private {
      anyhow::bail!("Projeto '{name}' não encontrado (veja `arca project list`)");
    }
    Ok(project)
  }

  /// Carrega uma decisão visível via MCP. Decisões privadas retornam o mesmo erro de inexistente.
  pub(super) fn visible_decision(db: &Database, id: i64) -> anyhow::Result<Decision> {
    let d = db.get_decision(id)?;
    if policy::is_decision_hidden(db, &d, db.private_by_default()?)? {
      anyhow::bail!("Decisão #{id} não encontrada.");
    }
    Ok(d)
  }

  /// Carrega a tarefa e confere se este agente pode alterá-la.
  pub(super) fn modifiable_task(&self, db: &Database, id: i64) -> anyhow::Result<Task> {
    let task = Self::visible_task(db, id)?;
    let policy = policy::effective(task.project_policy);
    policy::can_modify(policy, &self.author, &task).map_err(|reason| {
      if policy == Policy::Own {
        anyhow::anyhow!("{reason}. Use suggest_change para propor a mudança ao usuário.")
      } else {
        anyhow::Error::msg(reason)
      }
    })?;
    Ok(task)
  }

  /// Resolve um projeto de destino visível e confere se o agente pode criar tarefas nele.
  pub(super) fn writable_project(db: &Database, name: &str) -> anyhow::Result<i64> {
    let project = Self::visible_project_by_name(db, name)?;
    policy::can_create(project.policy, Some(&project.name)).map_err(anyhow::Error::msg)?;
    Ok(project.id)
  }

  /// Com o padrão global privado, uma tarefa sem projeto sumiria da vista do próprio agente.
  pub(super) fn reject_hidden_without_project(db: &Database) -> anyhow::Result<()> {
    if db.private_by_default()? {
      anyhow::bail!("Tarefas sem projeto estão configuradas como privadas; informe um projeto público.");
    }
    Ok(())
  }
}
