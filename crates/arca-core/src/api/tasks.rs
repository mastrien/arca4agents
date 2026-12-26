//! Tarefas: a visão mostrada nos apps, criação e edição.

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{dates, links};
use crate::links::Blocker;
use crate::recurrence::{ScheduleChange, ScheduleInput, reject_daily_and_periodic};
use crate::persistence::{CartLifetime, Database, NewTask, Session, Status, Task, TaskEdit, USER};
use super::format::{
  DueState, agent_of, due_state_of, format_short_date, optional_project, parse_project_edit,
};

#[derive(Debug, Clone, Serialize)]
pub struct TaskView {
  pub id: i64,
  pub title: String,
  /// `SHELF`, `CART` ou `DONE`.
  pub status: String,
  pub daily: bool,
  pub due_date: Option<String>,
  /// "em 3 dias", "hoje", "passou há 2 dias".
  pub due_label: Option<String>,
  pub due_state: Option<DueState>,
  pub project: Option<String>,
  pub created_by: String,
  /// Nome do agente que criou a tarefa, se não foi o usuário.
  pub agent: Option<String>,
  /// Agentes com sessão aberta trabalhando nesta tarefa agora.
  pub working_agents: Vec<String>,
  /// Hora da conclusão ("21:40"), só nas concluídas.
  pub done_time: Option<String>,
  /// Sequência atual de dias consecutivos concluídos (sempre 0 para não-diárias).
  pub streak: u32,
  /// Intervalo em dias (`>= 2`) para tarefas periódicas.
  pub repeat_every_days: Option<i64>,
  /// Data âncora (`AAAA-MM-DD`) usada no cálculo da grade periódica.
  pub repeat_anchor: Option<String>,
  /// "a cada 15 dias".
  pub repeat_label: Option<String>,
  /// Há quanto tempo a tarefa foi criada ("há 10 dias"). Ausente nas concluídas, diárias e periódicas.
  pub age_label: Option<String>,
  /// "há 6 dias no carrinho", só nas que passaram do tempo de vida.
  pub expired_label: Option<String>,
  /// Entrada no carrinho, para o "Desfazer" devolver a tarefa como estava (ver `restore_task`).
  pub carted_at: Option<String>,
  pub notes: Option<String>,
  /// Posição no carrinho do `arca list`, só na visão do usuário (nas outras a CLI usa ids).
  pub position: Option<usize>,
  /// Data exata da criação ("22/12/2026 14:30"), presente quando há `age_label`.
  pub created_label: Option<String>,
  /// Próxima ocorrência (`DD/MM` ou `DD/MM/AAAA`), preenchida quando `status == DONE` e periódica.
  pub next_repeat_date: Option<String>,
  /// Tarefas que bloqueiam esta, inclusive as já concluídas.
  pub blockers: Vec<Blocker>,
  /// "bloqueada por #12", só nas não concluídas com algum bloqueio aberto.
  pub blocked_label: Option<String>,
}

/// Quando uma tarefa periódica já concluída volta ao carrinho.
fn next_repeat_date(task: &Task, today: NaiveDate) -> Option<NaiveDate> {
  let interval = task.repeat_every_days.filter(|days| *days >= dates::MIN_REPEAT_DAYS)?;
  if task.status != Status::Done {
    return None;
  }
  let done_date = task.done_at.as_deref()
    .and_then(|s| s.get(..10))
    .and_then(|s| NaiveDate::parse_from_str(s, dates::DATE_FORMAT).ok())
    .unwrap_or(today);
  let anchor = task.repeat_anchor.or(task.due_date).unwrap_or(done_date);
  let after = task.due_date.map_or(done_date, |d| done_date.max(d));
  Some(dates::next_periodic_after(anchor, interval, after))
}

pub(super) fn task_view(task: &Task, today: NaiveDate, sessions: &[Session], streak: u32, lifetime: Option<CartLifetime>, blockers: &[Blocker]) -> TaskView {
  let due_state = task.due_date.map(|d| due_state_of(d, today));
  let repeat_label = task.repeat_every_days.map(dates::humanize_repeat);
  let age_label = task.age_label(today);
  let created_label = age_label.as_ref()
    .and_then(|_| dates::parse_datetime(&task.created_at))
    .map(|t| t.format("%d/%m/%Y %H:%M").to_string());
  TaskView {
    id: task.id,
    title: task.title.clone(),
    status: task.status.as_str().to_string(),
    daily: task.daily,
    due_date: task.due_date.map(|d| d.to_string()),
    due_label: task.due_date.map(|d| dates::humanize_due(d, today)),
    due_state,
    project: task.project_name.clone(),
    created_by: task.created_by.clone(),
    agent: agent_of(&task.created_by),
    working_agents: sessions.iter()
      .filter(|s| s.task_id == Some(task.id) && s.state != crate::persistence::SessionState::Ended)
      .map(|s| s.agent.clone())
      .collect(),
    done_time: task.done_at.as_deref().and_then(dates::parse_datetime).map(|t| t.format("%H:%M").to_string()),
    streak,
    repeat_every_days: task.repeat_every_days,
    repeat_anchor: task.repeat_anchor.map(|d| d.to_string()),
    repeat_label,
    age_label,
    created_label,
    expired_label: lifetime.and_then(|l| l.expired_label(task, today)),
    carted_at: task.carted_at.clone(),
    notes: task.notes.clone(),
    blockers: blockers.to_vec(),
    blocked_label: (task.status != Status::Done).then(|| links::blocked_label(blockers)).flatten(),
    position: None,
    next_repeat_date: next_repeat_date(task, today).map(|d| format_short_date(d, today)),
  }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TaskInput {
  pub title: String,
  /// AAAA-MM-DD, hoje, amanhã, +3d.
  pub due: Option<String>,
  pub project: Option<String>,
  pub daily: Option<bool>,
  /// `SHELF` ou `CART` (padrão).
  pub status: Option<String>,
  /// Intervalo em dias (`>= 2`) para tarefas periódicas.
  pub repeat_every_days: Option<i64>,
  /// Data inicial escolhida para a tarefa periódica (AAAA-MM-DD, hoje, amanhã, +Nd).
  pub repeat_anchor: Option<String>,
  pub notes: Option<String>,
}

/// Notas digitadas ou coladas pelo usuário: um caractere de controle invisível sai do texto em vez de
/// virar erro.
pub fn typed_notes(value: &str) -> String {
  value.replace("\r\n", "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

fn parse_status(value: &str) -> Result<Status> {
  match value {
    "CART" => Ok(Status::Cart),
    "SHELF" => Ok(Status::Shelf),
    "DONE" => Ok(Status::Done),
    other => anyhow::bail!("Status inválido: {other}"),
  }
}

fn filled(value: Option<&str>) -> Option<&str> {
  value.map(str::trim).filter(|v| !v.is_empty())
}

pub fn add_task(db: &Database, input: &TaskInput) -> Result<i64> {
  let title = input.title.trim();
  if title.is_empty() {
    anyhow::bail!("A tarefa precisa de um título");
  }
  let today = dates::today();
  let daily = input.daily.unwrap_or(false);
  let schedule = ScheduleInput {
    daily,
    every: input.repeat_every_days,
    start: filled(input.repeat_anchor.as_deref()),
    due: filled(input.due.as_deref()),
  }.resolve(today)?;
  db.add_task(NewTask {
    title,
    daily,
    status: parse_status(input.status.as_deref().unwrap_or("CART"))?,
    due_date: schedule.due_date,
    project_id: optional_project(db, input.project.as_deref())?,
    created_by: USER,
    repeat_every_days: schedule.repeat_every_days,
    repeat_anchor: schedule.repeat_anchor,
    notes: input.notes.as_deref().map(typed_notes).as_deref(),
  })
}

/// Edição: campos ausentes não mudam; `due`/`project` vazios removem; `repeat_every_days = 0` desativa.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TaskChanges {
  pub title: Option<String>,
  pub due: Option<String>,
  pub project: Option<String>,
  pub daily: Option<bool>,
  pub repeat_every_days: Option<i64>,
  pub repeat_anchor: Option<String>,
  /// `""` apaga as notas.
  pub notes: Option<String>,
  /// Ids das tarefas que passam a bloquear esta e das que deixam de bloquear. Só as diferenças, para
  /// não desfazer uma ligação criada enquanto a edição estava aberta.
  #[serde(default)]
  pub add_blockers: Vec<i64>,
  #[serde(default)]
  pub remove_blockers: Vec<i64>,
}

/// Uma tarefa que pode bloquear outra, para escolher na edição.
#[derive(Debug, Clone, Serialize)]
pub struct BlockerOption {
  pub id: i64,
  pub title: String,
  pub project: Option<String>,
}

/// Tarefas que podem bloquear `id`; as do mesmo projeto vêm antes.
pub fn blocker_options(db: &Database, id: i64) -> Result<Vec<BlockerOption>> {
  let project_id = db.get_task(id)?.project_id;
  let mut tasks = db.blocker_candidates(id)?;
  tasks.sort_by_key(|t| t.project_id != project_id);
  Ok(tasks.into_iter().map(|t| BlockerOption { id: t.id, title: t.title, project: t.project_name }).collect())
}

pub fn edit_task(db: &Database, id: i64, changes: &TaskChanges) -> Result<()> {
  let current = db.get_task(id)?;
  let today = dates::today();
  let every = changes.repeat_every_days.map(|days| (days != 0).then_some(days));
  reject_daily_and_periodic(changes.daily == Some(true), every.flatten().is_some())?;
  let due = match changes.due.as_deref().map(str::trim) {
    None => None,
    Some("") => Some(None),
    Some(d) => Some(Some(dates::parse_due(d, today)?)),
  };
  let start = filled(changes.repeat_anchor.as_deref()).map(|s| dates::parse_due(s, today)).transpose()?;
  let schedule = ScheduleChange { daily: changes.daily, every, start, due }.resolve(&current, today)?;
  let project_id = parse_project_edit(db, changes.project.as_deref())?;
  change_blockers(db, id, changes)?;
  db.edit_task(id, TaskEdit {
    title: filled(changes.title.as_deref()),
    project_id,
    notes: changes.notes.as_deref().map(typed_notes).as_deref().map(Some),
    ..schedule
  })
}

fn change_blockers(db: &Database, id: i64, changes: &TaskChanges) -> Result<()> {
  let linked: Vec<i64> = db.blockers()?.remove(&id).unwrap_or_default().iter().map(|b| b.id).collect();
  for blocker in changes.remove_blockers.iter().filter(|b| linked.contains(b)) {
    db.unlink_tasks(id, *blocker)?;
  }
  for blocker in changes.add_blockers.iter().filter(|b| !linked.contains(b)) {
    db.link_tasks(id, *blocker, USER)?;
  }
  Ok(())
}

pub fn move_task(db: &Database, id: i64, status: &str) -> Result<()> {
  db.change_task_status(id, parse_status(status)?)
}

pub fn delete_task(db: &Database, id: i64) -> Result<()> {
  db.delete_task(id)
}

/// "Mais dias": recomeça a contagem do tempo de vida.
pub fn keep_task(db: &Database, id: i64) -> Result<()> {
  db.keep_in_cart(id)
}

/// Desfaz um `move_task`, com o `carted_at` que a tarefa tinha antes.
pub fn restore_task(db: &Database, id: i64, status: &str, carted_at: Option<&str>) -> Result<()> {
  db.restore_task_status(id, parse_status(status)?, carted_at)
}
