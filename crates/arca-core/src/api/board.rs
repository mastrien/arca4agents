//! O quadro: tudo o que a tela principal mostra.

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::{agents, dates, suggestions};
use crate::agents::{ActiveWindow, Activity};
use crate::decisions::DecisionState;
use crate::persistence::{Authors, Database, Session, Status, Suggestion, Task, TaskFilter};
use super::dates::{UPCOMING_SOON_DAYS, UpcomingItemView, collect_upcoming};
use super::decisions::{DecisionSummaryView, decision_summary_view};
use super::format::{agent_of, ago};
use super::projects::{ProjectView, project_view};
use super::tasks::{TaskView, task_view};

#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
  pub session_id: String,
  pub agent: String,
  pub project: Option<String>,
  pub cwd: String,
  pub activity: Activity,
  /// "trabalhando", "possivelmente parada", "esperando você", "encerrada".
  pub activity_label: String,
  /// "há 5 min".
  pub last_seen_label: String,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  /// Dica de onde a sessão veio, só quando ela não tem projeto ("app Claude · sessão lateral").
  pub origin: Option<String>,
  /// Link da sessão no controle remoto nativo do agente (Remote Control do Claude Code).
  pub remote_url: Option<String>,
  /// Verdadeiro se a sessão teve sinal há menos de 7 dias (visível por padrão em "Agentes").
  pub is_recent: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuggestionView {
  pub id: i64,
  pub task_id: i64,
  pub task_title: String,
  pub agent: String,
  /// "concluir", "mover para a estante", "editar (...)".
  pub summary: String,
  pub reason: Option<String>,
  /// Notas propostas, inteiras: precisam aparecer antes de aprovar.
  pub notes: Option<String>,
  /// Aprovar leva a tarefa ao carrinho: o app confere o limite depois.
  pub enters_cart: bool,
  pub created_label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Board {
  pub today: String,
  pub shelf: Vec<TaskView>,
  pub cart: Vec<TaskView>,
  pub done: Vec<TaskView>,
  pub sessions: Vec<SessionView>,
  pub suggestions: Vec<SuggestionView>,
  pub pending_decisions: Vec<DecisionSummaryView>,
  pub projects: Vec<ProjectView>,
  pub upcoming_soon: Vec<UpcomingItemView>,
  /// Minutos até "trabalhando" virar "possivelmente parada" (janela global).
  pub window_minutes: i64,
  /// Padrão global de privacidade (oculta tarefas sem projeto e faz novos projetos nascerem privados).
  pub private_default: bool,
  /// Ordem da estante e do carrinho neste aparelho: `oldest`, `newest` ou `due`.
  pub task_sort: String,
  /// Tarefas do usuário no carrinho inteiro, sem diárias nem periódicas; não segue o filtro.
  pub cart_count: i64,
  /// Limite do carrinho; `None` quando está desligado.
  pub cart_limit: Option<i64>,
  /// Dias que uma tarefa pode ficar no carrinho; `None` quando está desligado.
  pub cart_lifetime: Option<i64>,
  /// Se as vencidas voltam sozinhas à estante na virada do dia.
  pub cart_auto_return: bool,
  /// Tarefas do aviso de revisão da estante, no banco inteiro; zero esconde o aviso.
  pub review_count: usize,
  /// Semanas sem mudança para uma tarefa da estante entrar na revisão.
  pub review_weeks: i64,
}

/// Filtro do board: projeto (por nome) e quais autores mostrar.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BoardFilter {
  pub project: Option<String>,
  /// `user` (padrão), `all` ou `agents`.
  pub authors: Option<String>,
}

fn activity_label(activity: Activity) -> &'static str {
  match activity {
    Activity::Working => "trabalhando",
    Activity::PossiblyStopped => "possivelmente parada",
    Activity::Waiting => "esperando você",
    Activity::Ended => "encerrada",
  }
}

pub(super) fn session_view(session: &Session, now: chrono::NaiveDateTime, window: ActiveWindow) -> SessionView {
  let activity = agents::activity(session, now, window);
  SessionView {
    session_id: session.session_id.clone(),
    agent: session.agent.clone(),
    project: session.project_name.clone(),
    cwd: session.cwd.clone(),
    activity,
    activity_label: activity_label(activity).to_string(),
    last_seen_label: ago(&session.last_seen_at, now),
    task_id: session.task_id,
    task_title: session.task_title.clone(),
    origin: session.project_name.is_none().then(|| agents::origin(&session.session_id, &session.cwd)),
    remote_url: session.remote_url.clone(),
    is_recent: agents::is_within_recent_days(&session.last_seen_at, now),
  }
}

fn suggestion_view(suggestion: &Suggestion, now: chrono::NaiveDateTime) -> SuggestionView {
  SuggestionView {
    id: suggestion.id,
    task_id: suggestion.task_id,
    task_title: suggestion.task_title.clone(),
    agent: agent_of(&suggestion.created_by).unwrap_or_else(|| suggestion.created_by.clone()),
    summary: suggestions::describe(suggestion),
    reason: suggestion.reason.clone(),
    notes: suggestions::proposed_notes(suggestion).map(str::to_string),
    enters_cart: suggestions::enters_cart(suggestion),
    created_label: ago(&suggestion.created_at, now),
  }
}

fn parse_authors(value: Option<&str>) -> Authors {
  match value {
    Some("all") => Authors::All,
    Some("agents") => Authors::Agents,
    _ => Authors::User,
  }
}

#[derive(Default)]
struct Columns {
  shelf: Vec<TaskView>,
  cart: Vec<TaskView>,
  done: Vec<TaskView>,
}

impl Columns {
  /// Separa as tarefas (já ordenadas) por coluna e numera como o `arca list` faz.
  fn build(db: &Database, tasks: Vec<Task>, sessions: &[Session], authors: Authors, today: NaiveDate) -> Result<Self> {
    let streaks = db.daily_streaks(&tasks, today)?;
    let lifetime = db.cart_lifetime()?;
    let blockers = db.blockers()?;

    let mut columns = Self::default();
    // O carrinho do `arca list` conta também as concluídas.
    let mut position = 0;
    for task in tasks {
      let streak = streaks.get(&task.id).copied().unwrap_or(0);
      let mut view = task_view(&task, today, sessions, streak, lifetime, blockers.get(&task.id).map_or(&[], Vec::as_slice));
      if task.status != Status::Shelf {
        view.position = (authors == Authors::User && task.status == Status::Cart).then_some(position);
        position += 1;
      }
      match task.status {
        Status::Shelf => columns.shelf.push(view),
        Status::Cart => columns.cart.push(view),
        Status::Done => columns.done.push(view),
      }
    }
    // "Feito hoje" não segue a escolha: diárias no topo e ordem de id.
    columns.done.sort_by_key(|t| (!t.daily, t.id));
    Ok(columns)
  }
}

/// Tudo o que a tela principal mostra. Faz a virada do dia antes, se for preciso.
pub fn board(db: &Database, filter: &BoardFilter) -> Result<Board> {
  let today = dates::today();
  db.rollover_if_needed(today)?;
  let now = dates::now();

  let project = filter.project.as_deref().filter(|p| !p.is_empty()).map(|name| db.project_id(name)).transpose()?;
  let window = ActiveWindow::load(db, None)?;
  let all_sessions = agents::recent_sessions(db, false, now)?;

  let authors = parse_authors(filter.authors.as_deref());
  let tasks = db.get_tasks_sorted(TaskFilter { project_id: project, authors })?;
  let columns = Columns::build(db, tasks, &all_sessions, authors, today)?;

  let project_name = project.map(|id| db.get_project(id)).transpose()?.map(|p| p.name);
  let sessions = all_sessions.iter()
    .filter(|s| project_name.is_none() || s.project_name == project_name)
    .map(|s| session_view(s, now, window))
    .collect();

  let cart_usage = db.cart_usage()?;
  Ok(Board {
    today: today.to_string(),
    shelf: columns.shelf,
    cart: columns.cart,
    done: columns.done,
    sessions,
    // Com um projeto escolhido, só as sugestões das tarefas dele.
    suggestions: db.get_suggestions(true)?.iter()
      .filter(|s| project.is_none() || s.project_id == project)
      .map(|s| suggestion_view(s, now))
      .collect(),
    pending_decisions: db.list_decisions(None, Some(DecisionState::Pending))?.iter().map(|d| decision_summary_view(d, now)).collect(),
    projects: db.get_projects()?.iter().map(project_view).collect(),
    upcoming_soon: collect_upcoming(db, today, project, Some(UPCOMING_SOON_DAYS))?,
    window_minutes: window.default,
    private_default: db.private_by_default()?,
    task_sort: db.task_sort()?.as_str().to_string(),
    cart_count: cart_usage.count,
    cart_limit: cart_usage.limit,
    cart_lifetime: db.cart_lifetime()?.map(|l| l.days),
    cart_auto_return: db.cart_auto_return()?,
    review_count: db.review_notice(today)?,
    review_weeks: db.review_weeks()?,
  })
}

pub fn approve_suggestion(db: &Database, id: i64) -> Result<()> {
  suggestions::approve(db, id).map(|_| ())
}

/// `reason`: motivo opcional, que o agente lê em `list_suggestions`.
pub fn reject_suggestion(db: &Database, id: i64, reason: Option<&str>) -> Result<()> {
  suggestions::reject(db, id, reason).map(|_| ())
}
