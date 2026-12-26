//! API de dados para os apps (Tauri e Flutter). Cada função recebe tipos simples e devolve
//! estruturas serializáveis, já com os textos humanizados que a interface mostra.
//! As ações são sempre as do usuário (sem política de agentes).

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::agents::{self, Activity, ActiveWindow};
use crate::dates;
use crate::decisions::{self, Decision, DecisionAttachment, DecisionOption, DecisionResolution, DecisionState};
use crate::persistence::{
  Authors, Birthday, BirthdayEdit, CartLifetime, Database, HistoryEntry, NewBirthday, NewTask, NewTrackedDate, Policy,
  Project, Session, Status, Suggestion, Task, TaskEdit, TaskFilter, TaskSort, TrackedDateEdit, AGENT_PREFIX, DEFAULT_BIRTHDAY_GROUP,
  USER,
};
use crate::links::{self, Blocker};
use crate::suggestions;

pub const UPCOMING_SOON_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DueState {
  Overdue,
  Today,
  Upcoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpcomingKind {
  Event,
  Task,
  Birthday,
}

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
  pub created_label: String,
}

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

#[derive(Debug, Clone, Serialize)]
pub struct HistoryView {
  pub id: i64,
  pub title: String,
  pub daily: bool,
  pub date: String,
  pub due_date: Option<String>,
  pub project: Option<String>,
  pub agent: Option<String>,
  pub repeat_every_days: Option<i64>,
  pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpcomingItemView {
  pub id: i64,
  pub kind: UpcomingKind,
  pub title: String,
  /// AAAA-MM-DD (próxima ocorrência para aniversários; data alvo nos demais).
  pub date: String,
  /// DD/MM ou DD/MM/AAAA quando em outro ano.
  pub date_label: String,
  pub days_until: i64,
  pub due_label: String,
  pub due_state: DueState,
  pub project: Option<String>,
  pub group: Option<String>,
  pub note: Option<String>,
  pub task_status: Option<String>,
  pub turning_age: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DatesOverview {
  pub today: String,
  pub upcoming: Vec<UpcomingItemView>,
  pub birthdays: Vec<BirthdayView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionSummaryView {
  pub id: i64,
  pub title: String,
  pub kind: String,
  pub allow_multiple: bool,
  pub state: String,
  pub project: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub agent: Option<String>,
  pub created_by: String,
  pub created_label: String,
  pub decided_label: Option<String>,
  pub attachment_count: usize,
  pub has_mermaid: bool,
  pub has_image: bool,
  pub approved: Option<bool>,
  pub selected_count: usize,
  pub has_notes: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionAttachmentView {
  pub id: i64,
  pub kind: String,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub data_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionView {
  pub id: i64,
  pub title: String,
  pub context: Option<String>,
  pub kind: String,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub state: String,
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
  pub project: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub agent: Option<String>,
  pub created_by: String,
  pub created_label: String,
  pub decided_label: Option<String>,
  pub attachments: Vec<DecisionAttachmentView>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DecisionResolutionInput {
  #[serde(default)]
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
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

/// Uma tarefa da revisão da estante.
#[derive(Debug, Clone, Serialize)]
pub struct ReviewItem {
  pub task: TaskView,
  /// "sem mudança há 6 semanas".
  pub idle_label: String,
}

/// Aviso de carrinho acima do limite, com a tarefa sugerida para voltar à estante.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CartOverflow {
  /// "Carrinho com 8 tarefas, e o limite é 7."
  pub message: String,
  pub task_id: i64,
  pub task_title: String,
}

/// Filtro do board: projeto (por nome) e quais autores mostrar.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BoardFilter {
  pub project: Option<String>,
  /// `user` (padrão), `all` ou `agents`.
  pub authors: Option<String>,
}

pub(crate) fn agent_of(created_by: &str) -> Option<String> {
  (created_by != USER).then(|| created_by.strip_prefix(AGENT_PREFIX).unwrap_or(created_by).to_string())
}

fn due_state_of(date: NaiveDate, today: NaiveDate) -> DueState {
  match date.cmp(&today) {
    std::cmp::Ordering::Less => DueState::Overdue,
    std::cmp::Ordering::Equal => DueState::Today,
    std::cmp::Ordering::Greater => DueState::Upcoming,
  }
}

fn format_short_date(date: NaiveDate, today: NaiveDate) -> String {
  if date.year() == today.year() {
    format!("{:02}/{:02}", date.day(), date.month())
  } else {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
  }
}

fn task_view(task: &Task, today: NaiveDate, sessions: &[Session], streak: u32, lifetime: Option<CartLifetime>, blockers: &[Blocker]) -> TaskView {
  let due_state = task.due_date.map(|d| due_state_of(d, today));
  let repeat_label = task.repeat_every_days.map(dates::humanize_repeat);
  let next_repeat_date = if task.status == Status::Done
    && let Some(interval) = task.repeat_every_days
    && interval >= dates::MIN_REPEAT_DAYS
  {
    let done_date = task.done_at.as_deref()
      .and_then(|s| s.get(..10))
      .and_then(|s| NaiveDate::parse_from_str(s, dates::DATE_FORMAT).ok())
      .unwrap_or(today);
    let anchor = task.repeat_anchor.or(task.due_date).unwrap_or(done_date);
    let after = task.due_date.map(|d| done_date.max(d)).unwrap_or(done_date);
    Some(format_short_date(dates::next_periodic_after(anchor, interval, after), today))
  } else {
    None
  };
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
    next_repeat_date,
  }
}

fn activity_label(activity: Activity) -> &'static str {
  match activity {
    Activity::Working => "trabalhando",
    Activity::PossiblyStopped => "possivelmente parada",
    Activity::Waiting => "esperando você",
    Activity::Ended => "encerrada",
  }
}

fn ago(datetime: &str, now: chrono::NaiveDateTime) -> String {
  dates::parse_datetime(datetime).map(|t| dates::humanize_ago(t, now)).unwrap_or_else(|| datetime.to_string())
}

fn session_view(session: &Session, now: chrono::NaiveDateTime, window: ActiveWindow) -> SessionView {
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
    created_label: ago(&suggestion.created_at, now),
  }
}

fn project_view(project: &Project) -> ProjectView {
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

fn parse_authors(value: Option<&str>) -> Authors {
  match value {
    Some("all") => Authors::All,
    Some("agents") => Authors::Agents,
    _ => Authors::User,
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
  let streaks = db.daily_streaks(&tasks, today)?;

  let lifetime = db.cart_lifetime()?;
  let blockers = db.blockers()?;

  let (mut shelf, mut cart, mut done) = (Vec::new(), Vec::new(), Vec::new());
  // O carrinho do `arca list` conta também as concluídas.
  let mut position = 0;
  for task in tasks {
    let streak = streaks.get(&task.id).copied().unwrap_or(0);
    let mut view = task_view(&task, today, &all_sessions, streak, lifetime, blockers.get(&task.id).map_or(&[], Vec::as_slice));
    if task.status != Status::Shelf {
      view.position = (authors == Authors::User && task.status == Status::Cart).then_some(position);
      position += 1;
    }
    match task.status {
      Status::Shelf => shelf.push(view),
      Status::Cart => cart.push(view),
      Status::Done => done.push(view),
    }
  }
  // "Feito hoje" não segue a escolha: diárias no topo e ordem de id.
  done.sort_by_key(|t| (!t.daily, t.id));

  let project_name = project.map(|id| db.get_project(id)).transpose()?.map(|p| p.name);
  let sessions = all_sessions.iter()
    .filter(|s| project_name.is_none() || s.project_name == project_name)
    .map(|s| session_view(s, now, window))
    .collect();

  let cart_usage = db.cart_usage()?;
  Ok(Board {
    today: today.to_string(),
    shelf,
    cart,
    done,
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
    cart_lifetime: lifetime.map(|l| l.days),
    cart_auto_return: db.cart_auto_return()?,
    review_count: db.review_notice(today)?,
    review_weeks: db.review_weeks()?,
  })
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

fn optional_project(db: &Database, name: Option<&str>) -> Result<Option<i64>> {
  name.filter(|n| !n.trim().is_empty()).map(|n| db.project_id(n)).transpose()
}

fn parse_status(value: &str) -> Result<Status> {
  match value {
    "CART" => Ok(Status::Cart),
    "SHELF" => Ok(Status::Shelf),
    "DONE" => Ok(Status::Done),
    other => anyhow::bail!("Status inválido: {other}"),
  }
}

pub fn add_task(db: &Database, input: &TaskInput) -> Result<i64> {
  let title = input.title.trim();
  if title.is_empty() {
    anyhow::bail!("A tarefa precisa de um título");
  }
  let today = dates::today();
  let daily = input.daily.unwrap_or(false);
  if daily && input.repeat_every_days.is_some() {
    anyhow::bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
  }
  let (due_date, repeat_every_days, repeat_anchor) = match input.repeat_every_days {
    Some(days) => {
      let valid = dates::validate_repeat_days(days)?;
      let anchor = match input.repeat_anchor.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => dates::parse_due(s, today)?,
        None => today,
      };
      let next_due = dates::next_periodic_on_or_after(anchor, valid, today);
      (Some(next_due), Some(valid), Some(anchor))
    }
    None => {
      let due = input.due.as_deref().filter(|d| !d.trim().is_empty())
        .map(|d| dates::parse_due(d, today)).transpose()?;
      (due, None, None)
    }
  };
  db.add_task(NewTask {
    title,
    daily,
    status: parse_status(input.status.as_deref().unwrap_or("CART"))?,
    due_date,
    project_id: optional_project(db, input.project.as_deref())?,
    created_by: USER,
    repeat_every_days,
    repeat_anchor,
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

fn parse_project_edit(db: &Database, value: Option<&str>) -> Result<Option<Option<i64>>> {
  match value.map(str::trim) {
    None => Ok(None),
    Some("") => Ok(Some(None)),
    Some(name) => Ok(Some(Some(db.project_id(name)?))),
  }
}

fn parse_note_edit(value: Option<&str>) -> Option<Option<&str>> {
  match value.map(str::trim) {
    None => None,
    Some("") => Some(None),
    Some(note) => Some(Some(note)),
  }
}

pub fn edit_task(db: &Database, id: i64, changes: &TaskChanges) -> Result<()> {
  let current = db.get_task(id)?;
  let today = dates::today();

  if changes.daily == Some(true) && changes.repeat_every_days.is_some_and(|n| n != 0) {
    anyhow::bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
  }

  let mut daily = changes.daily;
  let mut due_date = match changes.due.as_deref().map(str::trim) {
    None => None,
    Some("") => Some(None),
    Some(d) => Some(Some(dates::parse_due(d, today)?)),
  };
  let mut repeat_every_days: Option<Option<i64>> = None;
  let mut repeat_anchor: Option<Option<NaiveDate>> = None;

  let parsed_anchor = match changes.repeat_anchor.as_deref().map(str::trim) {
    Some(s) if !s.is_empty() => Some(dates::parse_due(s, today)?),
    _ => None,
  };

  if changes.daily == Some(true) {
    repeat_every_days = Some(None);
    repeat_anchor = Some(None);
  } else if let Some(days) = changes.repeat_every_days {
    if days == 0 {
      repeat_every_days = Some(None);
      repeat_anchor = Some(None);
    } else {
      let valid = dates::validate_repeat_days(days)?;
      let anchor = parsed_anchor.or(current.repeat_anchor).unwrap_or(today);
      daily = Some(false);
      repeat_every_days = Some(Some(valid));
      repeat_anchor = Some(Some(anchor));
      due_date = Some(Some(dates::next_periodic_on_or_after(anchor, valid, today)));
    }
  } else if let Some(anchor) = parsed_anchor
    && let Some(interval) = current.repeat_every_days
  {
    repeat_anchor = Some(Some(anchor));
    due_date = Some(Some(dates::next_periodic_on_or_after(anchor, interval, today)));
  }

  let project_id = parse_project_edit(db, changes.project.as_deref())?;
  let linked: Vec<i64> = db.blockers()?.remove(&id).unwrap_or_default().iter().map(|b| b.id).collect();
  for blocker in changes.remove_blockers.iter().filter(|b| linked.contains(b)) {
    db.unlink_tasks(id, *blocker)?;
  }
  for blocker in changes.add_blockers.iter().filter(|b| !linked.contains(b)) {
    db.link_tasks(id, *blocker, USER)?;
  }
  db.edit_task(id, TaskEdit {
    title: changes.title.as_deref().map(str::trim).filter(|t| !t.is_empty()),
    daily,
    due_date,
    project_id,
    repeat_every_days,
    repeat_anchor,
    notes: changes.notes.as_deref().map(typed_notes).as_deref().map(Some),
  })
}

pub fn move_task(db: &Database, id: i64, status: &str) -> Result<()> {
  db.change_task_status(id, parse_status(status)?)
}

pub fn delete_task(db: &Database, id: i64) -> Result<()> {
  db.delete_task(id)
}

pub fn approve_suggestion(db: &Database, id: i64) -> Result<()> {
  suggestions::approve(db, id).map(|_| ())
}

/// `reason`: motivo opcional, que o agente lê em `list_suggestions`.
pub fn reject_suggestion(db: &Database, id: i64, reason: Option<&str>) -> Result<()> {
  suggestions::reject(db, id, reason).map(|_| ())
}

fn decision_summary_view(d: &Decision, now: chrono::NaiveDateTime) -> DecisionSummaryView {
  DecisionSummaryView {
    id: d.id,
    title: d.title.clone(),
    kind: d.kind.as_str().to_string(),
    allow_multiple: d.allow_multiple,
    state: d.state.as_str().to_string(),
    project: d.project_name.clone(),
    task_id: d.task_id,
    task_title: d.task_title.clone(),
    agent: agent_of(&d.created_by),
    created_by: d.created_by.clone(),
    created_label: ago(&d.created_at, now),
    decided_label: d.decided_at.as_deref().map(|t| ago(t, now)),
    attachment_count: d.attachment_count,
    has_mermaid: d.has_mermaid,
    has_image: d.has_image,
    approved: d.approved,
    selected_count: d.selected_options.len(),
    has_notes: d.notes.as_deref().is_some_and(|n| !n.trim().is_empty()),
  }
}

fn decision_attachment_view(a: DecisionAttachment) -> DecisionAttachmentView {
  DecisionAttachmentView {
    id: a.id,
    kind: a.kind.as_str().to_string(),
    label: a.label,
    mime_type: a.mime_type,
    content_text: a.content_text,
    data_base64: a.content_blob.as_deref().map(decisions::encode_base64),
  }
}

fn decision_view(d: Decision, attachments: Vec<DecisionAttachment>, now: chrono::NaiveDateTime) -> DecisionView {
  DecisionView {
    id: d.id,
    title: d.title,
    context: d.context,
    kind: d.kind.as_str().to_string(),
    allow_multiple: d.allow_multiple,
    options: d.options,
    state: d.state.as_str().to_string(),
    selected_options: d.selected_options,
    approved: d.approved,
    notes: d.notes,
    project: d.project_name,
    task_id: d.task_id,
    task_title: d.task_title,
    agent: agent_of(&d.created_by),
    created_by: d.created_by,
    created_label: ago(&d.created_at, now),
    decided_label: d.decided_at.as_deref().map(|t| ago(t, now)),
    attachments: attachments.into_iter().map(decision_attachment_view).collect(),
  }
}

pub fn decisions(db: &Database, project: Option<&str>, include_all: bool) -> Result<Vec<DecisionSummaryView>> {
  let project_id = optional_project(db, project)?;
  let state = (!include_all).then_some(DecisionState::Pending);
  let now = dates::now();
  Ok(db.list_decisions(project_id, state)?.iter().map(|d| decision_summary_view(d, now)).collect())
}

pub fn decision(db: &Database, id: i64) -> Result<DecisionView> {
  let d = db.get_decision(id)?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn resolve_decision(db: &Database, id: i64, input: &DecisionResolutionInput) -> Result<DecisionView> {
  let d = db.resolve_decision(id, &DecisionResolution {
    selected_options: input.selected_options.clone(),
    approved: input.approved,
    notes: input.notes.clone(),
  })?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn reopen_decision(db: &Database, id: i64) -> Result<DecisionView> {
  let d = db.reopen_decision(id)?;
  let attachments = db.get_decision_attachments(id)?;
  Ok(decision_view(d, attachments, dates::now()))
}

pub fn delete_decision(db: &Database, id: i64) -> Result<()> {
  db.delete_decision(id)
}

pub fn history(db: &Database) -> Result<Vec<HistoryView>> {
  let entries: Vec<HistoryEntry> = db.get_history()?;
  Ok(entries.into_iter().rev().map(|h| HistoryView {
    id: h.id,
    title: h.title,
    daily: h.daily,
    date: h.date,
    due_date: h.due_date.map(|d| d.to_string()),
    project: h.project_name,
    agent: agent_of(&h.created_by),
    repeat_every_days: h.repeat_every_days,
    notes: h.notes,
  }).collect())
}

/// Tamanho da estante e do carrinho no fim de um dia (só existem a partir da migration 06).
#[derive(Debug, Clone, Serialize)]
pub struct StatusSnapshotView {
  pub date: String,
  pub shelf: u32,
  pub cart: u32,
}

/// Fotos diárias em ordem de data. Um dia ausente repete o último dia anterior a ele.
pub fn status_snapshots(db: &Database) -> Result<Vec<StatusSnapshotView>> {
  Ok(db.get_status_snapshots()?.into_iter().map(|(date, shelf, cart)| StatusSnapshotView { date, shelf, cart }).collect())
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

#[derive(Debug, Clone, Serialize)]
pub struct BirthdayView {
  pub id: i64,
  pub name: String,
  pub group: String,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
  /// "15/03" ou "15/03/1995".
  pub date_label: String,
  /// Próxima ocorrência (AAAA-MM-DD).
  pub next_date: String,
  pub days_until: i64,
  /// "hoje", "amanhã", "em 12 dias".
  pub due_label: String,
  pub due_state: DueState,
  /// Idade que completa em `next_date`, quando `year` está preenchido.
  pub turning_age: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BirthdayInput {
  pub name: String,
  pub group: Option<String>,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BirthdayChanges {
  pub name: Option<String>,
  pub group: Option<String>,
  pub month: Option<u32>,
  pub day: Option<u32>,
  /// `0` limpa o ano de nascimento.
  pub year: Option<i32>,
  /// `""` limpa a nota.
  pub note: Option<String>,
}

fn birthday_view(b: &Birthday, today: NaiveDate) -> BirthdayView {
  let next = dates::next_birthday(b.month, b.day, today);
  let days_until = (next - today).num_days();
  BirthdayView {
    id: b.id,
    name: b.name.clone(),
    group: b.group.clone(),
    month: b.month,
    day: b.day,
    year: b.year,
    note: b.note.clone(),
    date_label: match b.year {
      Some(y) => format!("{:02}/{:02}/{y:04}", b.day, b.month),
      None => format!("{:02}/{:02}", b.day, b.month),
    },
    next_date: next.to_string(),
    days_until,
    due_label: dates::humanize_due(next, today),
    due_state: if days_until == 0 { DueState::Today } else { DueState::Upcoming },
    turning_age: dates::turning_age(b.year, next),
  }
}

fn birthdays_for(db: &Database, today: NaiveDate) -> Result<Vec<BirthdayView>> {
  let mut views: Vec<BirthdayView> = db.get_birthdays()?.iter().map(|b| birthday_view(b, today)).collect();
  views.sort_by(|a, b| {
    a.days_until
      .cmp(&b.days_until)
      .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
      .then_with(|| a.id.cmp(&b.id))
  });
  Ok(views)
}

pub fn birthdays(db: &Database) -> Result<Vec<BirthdayView>> {
  birthdays_for(db, dates::today())
}

pub fn add_birthday(db: &Database, input: &BirthdayInput) -> Result<i64> {
  let name = input.name.trim();
  if name.is_empty() {
    anyhow::bail!("A pessoa precisa de um nome");
  }
  dates::validate_birthday(input.month, input.day, input.year, dates::today())?;
  let group = input.group.as_deref().map(str::trim).filter(|g| !g.is_empty()).unwrap_or(DEFAULT_BIRTHDAY_GROUP);
  let note = input.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
  db.add_birthday(NewBirthday {
    name,
    group,
    month: input.month,
    day: input.day,
    year: input.year,
    note,
  })
}

pub fn edit_birthday(db: &Database, id: i64, changes: &BirthdayChanges) -> Result<()> {
  let current = db.get_birthday(id)?;
  let name = match changes.name.as_deref().map(str::trim) {
    Some("") => anyhow::bail!("A pessoa precisa de um nome"),
    Some(n) => Some(n),
    None => None,
  };
  let group = changes.group.as_deref().map(str::trim).map(|g| if g.is_empty() { DEFAULT_BIRTHDAY_GROUP } else { g });
  let month = changes.month.unwrap_or(current.month);
  let day = changes.day.unwrap_or(current.day);
  let resolved_year = match changes.year {
    None => current.year,
    Some(0) => None,
    Some(y) => Some(y),
  };
  dates::validate_birthday(month, day, resolved_year, dates::today())?;

  let year_edit = changes.year.map(|y| (y > 0).then_some(y));
  let note_edit = parse_note_edit(changes.note.as_deref());

  db.edit_birthday(id, BirthdayEdit {
    name,
    group,
    month: changes.month,
    day: changes.day,
    year: year_edit,
    note: note_edit,
  })
}

pub fn delete_birthday(db: &Database, id: i64) -> Result<()> {
  db.delete_birthday(id)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TrackedDateInput {
  pub title: String,
  /// AAAA-MM-DD, DD/MM/AAAA, hoje, amanhã, +3d.
  pub date: String,
  pub project: Option<String>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TrackedDateChanges {
  pub title: Option<String>,
  pub date: Option<String>,
  /// `""` remove o projeto.
  pub project: Option<String>,
  /// `""` limpa a nota.
  pub note: Option<String>,
}

fn collect_upcoming(
  db: &Database,
  today: NaiveDate,
  project_id: Option<i64>,
  max_days: Option<i64>,
) -> Result<Vec<UpcomingItemView>> {
  let within_limit = |days_until: i64| max_days.is_none_or(|limit| days_until <= limit);
  let mut items = Vec::new();

  for item in db.get_tracked_dates(project_id)? {
    let days_until = (item.target_date - today).num_days();
    if !within_limit(days_until) {
      continue;
    }
    items.push(UpcomingItemView {
      id: item.id,
      kind: UpcomingKind::Event,
      title: item.title,
      date: item.target_date.to_string(),
      date_label: format_short_date(item.target_date, today),
      days_until,
      due_label: dates::humanize_due(item.target_date, today),
      due_state: due_state_of(item.target_date, today),
      project: item.project_name,
      group: None,
      note: item.note,
      task_status: None,
      turning_age: None,
    });
  }

  for task in db.get_tasks(TaskFilter { project_id, authors: Authors::All })? {
    if task.status == Status::Done {
      continue;
    }
    let Some(due) = task.due_date else { continue };
    let days_until = (due - today).num_days();
    if !within_limit(days_until) {
      continue;
    }
    items.push(UpcomingItemView {
      id: task.id,
      kind: UpcomingKind::Task,
      title: task.title,
      date: due.to_string(),
      date_label: format_short_date(due, today),
      days_until,
      due_label: dates::humanize_due(due, today),
      due_state: due_state_of(due, today),
      project: task.project_name,
      group: None,
      note: None,
      task_status: Some(task.status.as_str().to_string()),
      turning_age: None,
    });
  }

  if project_id.is_none() {
    for b in db.get_birthdays()? {
      let next = dates::next_birthday(b.month, b.day, today);
      let days_until = (next - today).num_days();
      if !within_limit(days_until) {
        continue;
      }
      let view = birthday_view(&b, today);
      items.push(UpcomingItemView {
        id: view.id,
        kind: UpcomingKind::Birthday,
        title: view.name,
        date: view.next_date,
        date_label: format_short_date(next, today),
        days_until,
        due_label: view.due_label,
        due_state: view.due_state,
        project: None,
        group: Some(view.group),
        note: view.note,
        task_status: None,
        turning_age: view.turning_age,
      });
    }
  }

  items.sort_by(|a, b| {
    a.days_until
      .cmp(&b.days_until)
      .then_with(|| a.kind.cmp(&b.kind))
      .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
      .then_with(|| a.id.cmp(&b.id))
  });
  Ok(items)
}

pub fn dates_overview(db: &Database, max_days: Option<i64>) -> Result<DatesOverview> {
  let today = dates::today();
  Ok(DatesOverview {
    today: today.to_string(),
    upcoming: collect_upcoming(db, today, None, max_days)?,
    birthdays: birthdays_for(db, today)?,
  })
}

pub fn add_tracked_date(db: &Database, input: &TrackedDateInput) -> Result<i64> {
  let title = input.title.trim();
  if title.is_empty() {
    anyhow::bail!("A data precisa de um título");
  }
  let raw_date = input.date.trim();
  if raw_date.is_empty() {
    anyhow::bail!("Informe uma data");
  }
  let target_date = dates::parse_due(raw_date, dates::today())?;
  let note = input.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
  db.add_tracked_date(NewTrackedDate {
    title,
    target_date,
    project_id: optional_project(db, input.project.as_deref())?,
    note,
  })
}

pub fn edit_tracked_date(db: &Database, id: i64, changes: &TrackedDateChanges) -> Result<()> {
  let title = match changes.title.as_deref().map(str::trim) {
    Some("") => anyhow::bail!("A data precisa de um título"),
    Some(t) => Some(t),
    None => None,
  };
  let target_date = match changes.date.as_deref().map(str::trim) {
    None => None,
    Some("") => anyhow::bail!("Informe uma data"),
    Some(d) => Some(dates::parse_due(d, dates::today())?),
  };
  let project_id = parse_project_edit(db, changes.project.as_deref())?;
  let note = parse_note_edit(changes.note.as_deref());
  db.edit_tracked_date(id, TrackedDateEdit { title, target_date, project_id, note })
}

pub fn delete_tracked_date(db: &Database, id: i64) -> Result<()> {
  db.delete_tracked_date(id)
}

/// Chave local em `app_meta` (não sincronizada entre aparelhos) com o tema escolhido:
/// `system`, `light` ou `dark`.
pub const META_THEME_MODE: &str = "theme_mode";

/// Normaliza uma string de modo de tema (`system`, `light` ou `dark`).
pub fn parse_theme_mode(raw: &str) -> Option<&'static str> {
  match raw.trim().to_ascii_lowercase().as_str() {
    "system" => Some("system"),
    "light" => Some("light"),
    "dark" => Some("dark"),
    _ => None,
  }
}

/// Tema escolhido neste aparelho (`system` por padrão ou se houver valor inválido no banco).
pub fn theme_mode(db: &Database) -> Result<String> {
  Ok(
    db.get_meta(META_THEME_MODE)?
      .as_deref()
      .and_then(parse_theme_mode)
      .unwrap_or("system")
      .to_string(),
  )
}

/// Grava o tema escolhido neste aparelho (`system`, `light` ou `dark`).
pub fn set_theme_mode(db: &Database, mode: &str) -> Result<String> {
  let normalized = parse_theme_mode(mode)
    .ok_or_else(|| anyhow::anyhow!("Modo de tema inválido: {mode} (use system, light ou dark)"))?;
  db.set_meta(META_THEME_MODE, normalized)?;
  Ok(normalized.to_string())
}

/// Grava a ordem da estante e do carrinho neste aparelho (`oldest`, `newest` ou `due`).
pub fn set_task_sort(db: &Database, sort: &str) -> Result<String> {
  let sort = TaskSort::parse(sort)
    .ok_or_else(|| anyhow::anyhow!("Ordem inválida: {sort} (use oldest, newest ou due)"))?;
  db.set_task_sort(sort)?;
  Ok(sort.as_str().to_string())
}

/// Liga (1 a 99) ou desliga (`None`) o limite do carrinho, em todos os aparelhos.
pub fn set_cart_limit(db: &Database, limit: Option<i64>) -> Result<()> {
  db.set_cart_limit(limit)
}

/// Liga (1 a 365 dias) ou desliga (`None`) o tempo de vida no carrinho, em todos os aparelhos.
pub fn set_cart_lifetime(db: &Database, days: Option<i64>) -> Result<()> {
  db.set_cart_lifetime(days)
}

/// Liga ou desliga a devolução automática. Ao ligar, devolve o aviso de quantas já passaram do prazo.
pub fn set_cart_auto_return(db: &Database, enabled: bool) -> Result<Option<String>> {
  db.set_cart_auto_return(enabled)?;
  if !enabled {
    return Ok(None);
  }
  Ok(Some(match db.expired_tasks(dates::today())?.len() {
    0 => "Nenhuma tarefa passou do prazo por enquanto.".to_string(),
    1 => "1 tarefa já passou do prazo e volta à estante na próxima virada do dia.".to_string(),
    n => format!("{n} tarefas já passaram do prazo e voltam à estante na próxima virada do dia."),
  }))
}

/// "sem mudança há 6 semanas".
pub fn idle_label(task: &Task, today: NaiveDate) -> String {
  format!("sem mudança {}", dates::humanize_age(today - chrono::Duration::days(task.idle_days(today)), today))
}

/// Começa a revisão da estante: esconde o aviso por uma semana e devolve o que rever.
pub fn start_review(db: &Database) -> Result<Vec<ReviewItem>> {
  let today = dates::today();
  Ok(db.start_review(today)?.iter()
    .map(|t| ReviewItem { task: task_view(t, today, &[], 0, None, &[]), idle_label: idle_label(t, today) })
    .collect())
}

/// "Manter na estante": a tarefa sai da revisão por mais um prazo, em todos os aparelhos.
pub fn keep_on_shelf(db: &Database, id: i64) -> Result<()> {
  db.keep_on_shelf(id)
}

/// Prazo da revisão em todos os aparelhos: 1 a 52 semanas.
pub fn set_review_weeks(db: &Database, weeks: i64) -> Result<()> {
  db.set_review_weeks(weeks)
}

/// "Mais dias": recomeça a contagem do tempo de vida.
pub fn keep_task(db: &Database, id: i64) -> Result<()> {
  db.keep_in_cart(id)
}

/// Desfaz um `move_task`, com o `carted_at` que a tarefa tinha antes.
pub fn restore_task(db: &Database, id: i64, status: &str, carted_at: Option<&str>) -> Result<()> {
  db.restore_task_status(id, parse_status(status)?, carted_at)
}

/// Aviso a mostrar depois que a tarefa `entered` entrou no carrinho; `None` se está dentro do limite.
pub fn cart_overflow(db: &Database, entered: i64) -> Result<Option<CartOverflow>> {
  Ok(db.cart_overflow(entered)?.map(|(usage, task_id, task_title)| CartOverflow {
    message: format!("Carrinho com {} tarefas, e o limite é {}.", usage.count, usage.limit.unwrap_or_default()),
    task_id,
    task_title,
  }))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn muting_a_project_keeps_its_tasks_and_survives_other_edits() {
    let db = Database::open_in_memory().unwrap();
    let id = add_project(&db, "tcc", "OWN").unwrap();
    add_task(&db, &TaskInput { title: "Revisar".into(), project: Some("tcc".into()), ..Default::default() }).unwrap();
    edit_project(&db, id, &ProjectChanges { muted: Some(true), ..Default::default() }).unwrap();
    let board = board(&db, &BoardFilter::default()).unwrap();
    assert!(board.projects[0].muted);
    assert_eq!(board.cart[0].project.as_deref(), Some("tcc"));
    // Outras mudanças não mexem no silêncio.
    edit_project(&db, id, &ProjectChanges { policy: Some("ALL".into()), ..Default::default() }).unwrap();
    assert!(super::board(&db, &BoardFilter::default()).unwrap().projects[0].muted);
    edit_project(&db, id, &ProjectChanges { muted: Some(false), ..Default::default() }).unwrap();
    assert!(!super::board(&db, &BoardFilter::default()).unwrap().projects[0].muted);
  }

  #[test]
  fn board_groups_and_humanizes() {
    let db = Database::open_in_memory().unwrap();
    add_project(&db, "arca", "OWN").unwrap();
    add_task(&db, &TaskInput { title: "Hoje".into(), due: Some("hoje".into()), project: Some("arca".into()), ..Default::default() }).unwrap();
    let shelf = add_task(&db, &TaskInput { title: "Depois".into(), status: Some("SHELF".into()), ..Default::default() }).unwrap();
    assert!(add_task(&db, &TaskInput { title: "  ".into(), ..Default::default() }).is_err());

    move_task(&db, shelf, "DONE").unwrap();
    let board = board(&db, &BoardFilter::default()).unwrap();
    assert_eq!(board.cart[0].due_label.as_deref(), Some("hoje"));
    assert_eq!(board.cart[0].due_state, Some(DueState::Today));
    assert_eq!(board.done[0].title, "Depois");
    assert_eq!(board.projects[0].cart, 1);

    let only_arca = super::board(&db, &BoardFilter { project: Some("arca".into()), authors: None }).unwrap();
    assert!(only_arca.done.is_empty());
  }

  #[test]
  fn age_shows_only_where_it_helps_to_choose() {
    let db = Database::open_in_memory().unwrap();
    let add = |title: &str, input: TaskInput| add_task(&db, &TaskInput { title: title.into(), ..input }).unwrap();
    let cart = add("carrinho", TaskInput::default());
    let shelf = add("estante", TaskInput { status: Some("SHELF".into()), ..Default::default() });
    let done = add("feita", TaskInput { status: Some("DONE".into()), ..Default::default() });
    let daily = add("diária", TaskInput { daily: Some(true), ..Default::default() });
    let periodic = add("periódica", TaskInput { repeat_every_days: Some(15), ..Default::default() });
    let created = format!("{} 23:59:00", dates::today() - chrono::Duration::days(10));
    db.conn().execute("UPDATE tasks SET created_at = ?1", [&created]).unwrap();

    let board = board(&db, &BoardFilter::default()).unwrap();
    let find = |id: i64| board.shelf.iter().chain(&board.cart).chain(&board.done).find(|t| t.id == id).unwrap();
    for id in [cart, shelf] {
      assert_eq!(find(id).age_label.as_deref(), Some("há 10 dias"));
      let exact = find(id).created_label.as_deref().unwrap();
      assert!(exact.ends_with("23:59") && exact.len() == 16, "{exact}");
    }
    for id in [done, daily, periodic] {
      assert_eq!((&find(id).age_label, &find(id).created_label), (&None, &None), "#{id}");
    }
  }

  #[test]
  fn board_order_and_positions_follow_the_choice() {
    let db = Database::open_in_memory().unwrap();
    let add = |title: &str, day: u32, status: &str| {
      let id = add_task(&db, &TaskInput { title: title.into(), status: Some(status.into()), ..Default::default() }).unwrap();
      db.conn().execute("UPDATE tasks SET created_at = ?1 WHERE task_id = ?2", rusqlite::params![format!("2026-12-{day:02} 09:00:00"), id]).unwrap();
    };
    add("c", 3, "CART");
    add("feita 2", 2, "DONE");
    add("a", 1, "CART");
    add("feita 1", 1, "DONE");
    let view = |sort: &str, authors: Option<&str>| {
      assert_eq!(set_task_sort(&db, sort).unwrap(), sort);
      let b = board(&db, &BoardFilter { project: None, authors: authors.map(Into::into) }).unwrap();
      assert_eq!(b.task_sort, sort);
      assert_eq!(b.done.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["feita 2", "feita 1"]);
      b.cart.into_iter().map(|t| (t.title, t.position)).collect::<Vec<_>>()
    };
    // As concluídas ocupam posições no `arca list`.
    assert_eq!(view("oldest", None), [("a".to_string(), Some(0)), ("c".to_string(), Some(3))]);
    assert_eq!(view("newest", None), [("c".to_string(), Some(0)), ("a".to_string(), Some(2))]);
    assert_eq!(view("newest", Some("all")), [("c".to_string(), None), ("a".to_string(), None)]);
    assert!(set_task_sort(&db, "urgência").is_err());
  }

  #[test]
  fn board_marks_expired_tasks_and_auto_return_counts_them() {
    let db = Database::open_in_memory().unwrap();
    let id = db.add_task(NewTask { title: "t", status: Status::Cart, created_by: USER, ..Default::default() }).unwrap();
    db.conn().execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime', '-6 days')", []).unwrap();
    let marks = || {
      let b = board(&db, &BoardFilter::default()).unwrap();
      (b.cart[0].expired_label.clone(), b.cart_lifetime, b.cart_auto_return)
    };
    assert_eq!(marks(), (None, None, false));
    set_cart_lifetime(&db, Some(5)).unwrap();
    assert_eq!(set_cart_auto_return(&db, true).unwrap().unwrap(), "1 tarefa já passou do prazo e volta à estante na próxima virada do dia.");
    assert_eq!(marks(), (Some("há 6 dias no carrinho".into()), Some(5), true));
    keep_task(&db, id).unwrap();
    assert_eq!(set_cart_auto_return(&db, true).unwrap().unwrap(), "Nenhuma tarefa passou do prazo por enquanto.");
    assert_eq!(set_cart_auto_return(&db, false).unwrap(), None);
    assert_eq!(marks(), (None, Some(5), false));
  }

  #[test]
  fn board_cart_count_ignores_the_filters() {
    let db = Database::open_in_memory().unwrap();
    let project = add_project(&db, "arca", "OWN").unwrap();
    for project_id in [Some(project), None, None] {
      db.add_task(NewTask { title: "t", status: Status::Cart, created_by: USER, project_id, ..Default::default() }).unwrap();
    }
    let usage = |project: Option<&str>, authors: Option<&str>| {
      let b = board(&db, &BoardFilter { project: project.map(Into::into), authors: authors.map(Into::into) }).unwrap();
      (b.cart.len(), b.cart_count, b.cart_limit)
    };
    assert_eq!(usage(None, None), (3, 3, None));
    set_cart_limit(&db, Some(2)).unwrap();
    assert_eq!(usage(Some("arca"), None), (1, 3, Some(2)));
    assert_eq!(usage(None, Some("agents")), (0, 3, Some(2)));

    let entered = db.get_tasks(TaskFilter::default()).unwrap()[2].id;
    let overflow = cart_overflow(&db, entered).unwrap().unwrap();
    assert_eq!(overflow.message, "Carrinho com 3 tarefas, e o limite é 2.");
    assert_ne!(overflow.task_id, entered);
  }

  #[test]
  fn edits_with_empty_strings_clear() {
    let db = Database::open_in_memory().unwrap();
    add_project(&db, "arca", "ALL").unwrap();
    let id = add_task(&db, &TaskInput { title: "x".into(), due: Some("+3d".into()), project: Some("arca".into()), ..Default::default() }).unwrap();
    edit_task(&db, id, &TaskChanges { due: Some(String::new()), project: Some(String::new()), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!((task.due_date, task.project_id), (None, None));

    let project = db.project_id("arca").unwrap();
    edit_project(&db, project, &ProjectChanges { active_window: Some(15), policy: Some("NONE".into()), ..Default::default() }).unwrap();
    assert_eq!(db.get_project(project).unwrap().active_window, Some(15));
    edit_project(&db, project, &ProjectChanges { active_window: Some(0), ..Default::default() }).unwrap();
    assert_eq!(db.get_project(project).unwrap().active_window, None);
  }

  #[test]
  fn dates_overview_and_board_upcoming_combine_sources() {
    let db = Database::open_in_memory().unwrap();
    add_project(&db, "arca", "OWN").unwrap();
    let today = dates::today();

    let overdue_date = (today - chrono::Duration::days(2)).format(dates::DATE_FORMAT).to_string();
    let overdue_id = add_tracked_date(&db, &TrackedDateInput {
      title: "Entrega atrasada".into(),
      date: overdue_date,
      project: Some("arca".into()),
      note: Some("falar com cliente".into()),
    }).unwrap();
    add_tracked_date(&db, &TrackedDateInput {
      title: "Dentista".into(),
      date: "+5d".into(),
      ..Default::default()
    }).unwrap();
    let distant_id = add_tracked_date(&db, &TrackedDateInput {
      title: "Viagem".into(),
      date: "+20d".into(),
      ..Default::default()
    }).unwrap();

    add_task(&db, &TaskInput { title: "Subir build".into(), due: Some("+2d".into()), ..Default::default() }).unwrap();
    let done_task = add_task(&db, &TaskInput { title: "Já foi".into(), due: Some("+1d".into()), ..Default::default() }).unwrap();
    move_task(&db, done_task, "DONE").unwrap();

    let bday_date = today + chrono::Duration::days(3);
    let birth_year = if bday_date.month() == 2 && bday_date.day() == 29 { 1996 } else { bday_date.year() - 30 };
    let bday_id = add_birthday(&db, &BirthdayInput {
      name: "Ana".into(),
      group: None,
      month: bday_date.month(),
      day: bday_date.day(),
      year: Some(birth_year),
      note: Some("chocolate".into()),
    }).unwrap();
    assert_eq!(birthdays(&db).unwrap()[0].group, DEFAULT_BIRTHDAY_GROUP);
    edit_birthday(&db, bday_id, &BirthdayChanges { group: Some("Família".into()), ..Default::default() }).unwrap();
    let bdays = birthdays(&db).unwrap();
    assert_eq!(bdays.len(), 1);
    assert_eq!(bdays[0].group, "Família");
    assert_eq!(bdays[0].turning_age, Some((bday_date.year() - birth_year) as u32));

    assert!(edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(-5), ..Default::default() }).is_err());
    assert_eq!(db.get_birthday(bday_id).unwrap().year, Some(birth_year));
    edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(0), ..Default::default() }).unwrap();
    assert_eq!(db.get_birthday(bday_id).unwrap().year, None);
    edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(birth_year), ..Default::default() }).unwrap();

    let overview = dates_overview(&db, None).unwrap();
    let kinds: Vec<(UpcomingKind, &str)> = overview.upcoming.iter().map(|i| (i.kind, i.title.as_str())).collect();
    assert_eq!(kinds, vec![
      (UpcomingKind::Event, "Entrega atrasada"),
      (UpcomingKind::Task, "Subir build"),
      (UpcomingKind::Birthday, "Ana"),
      (UpcomingKind::Event, "Dentista"),
      (UpcomingKind::Event, "Viagem"),
    ]);
    assert_eq!(overview.upcoming[0].due_state, DueState::Overdue);
    assert_eq!(overview.upcoming[0].project.as_deref(), Some("arca"));
    assert_eq!(overview.upcoming[2].group.as_deref(), Some("Família"));

    let b = board(&db, &BoardFilter::default()).unwrap();
    let soon_titles: Vec<&str> = b.upcoming_soon.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(soon_titles, vec!["Entrega atrasada", "Subir build", "Ana", "Dentista"]);
    assert_eq!(b.upcoming_soon[0].due_state, DueState::Overdue);

    edit_tracked_date(&db, overdue_id, &TrackedDateChanges {
      title: Some("Entrega remarcada".into()),
      project: Some(String::new()),
      note: Some(String::new()),
      ..Default::default()
    }).unwrap();
    let edited = db.get_tracked_date(overdue_id).unwrap();
    assert_eq!((edited.title.as_str(), edited.project_id, edited.note), ("Entrega remarcada", None, None));

    delete_tracked_date(&db, overdue_id).unwrap();
    delete_tracked_date(&db, distant_id).unwrap();
    let b = board(&db, &BoardFilter::default()).unwrap();
    let soon_titles: Vec<&str> = b.upcoming_soon.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(soon_titles, vec!["Subir build", "Ana", "Dentista"]);
  }

  #[test]
  fn theme_mode_defaults_validates_and_persists() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(theme_mode(&db).unwrap(), "system");

    assert_eq!(set_theme_mode(&db, "dark").unwrap(), "dark");
    assert_eq!(theme_mode(&db).unwrap(), "dark");

    assert_eq!(set_theme_mode(&db, " LIGHT ").unwrap(), "light");
    assert_eq!(db.get_meta(META_THEME_MODE).unwrap().as_deref(), Some("light"));
    assert_eq!(theme_mode(&db).unwrap(), "light");

    assert!(set_theme_mode(&db, "sepia").is_err());
    assert_eq!(theme_mode(&db).unwrap(), "light");

    db.set_meta(META_THEME_MODE, "corrompido").unwrap();
    assert_eq!(theme_mode(&db).unwrap(), "system");
  }

  #[test]
  fn board_places_dailies_first_and_includes_streak() {
    let db = Database::open_in_memory().unwrap();
    let normal_cart = add_task(&db, &TaskInput { title: "Comum cart".into(), ..Default::default() }).unwrap();
    let daily_cart = add_task(&db, &TaskInput { title: "Diária cart".into(), daily: Some(true), ..Default::default() }).unwrap();
    let normal_shelf = add_task(&db, &TaskInput { title: "Comum shelf".into(), status: Some("SHELF".into()), ..Default::default() }).unwrap();
    let daily_shelf = add_task(&db, &TaskInput { title: "Diária shelf".into(), daily: Some(true), status: Some("SHELF".into()), ..Default::default() }).unwrap();
    let normal_done = add_task(&db, &TaskInput { title: "Comum done".into(), ..Default::default() }).unwrap();
    let daily_done = add_task(&db, &TaskInput { title: "Diária done".into(), daily: Some(true), ..Default::default() }).unwrap();
    move_task(&db, normal_done, "DONE").unwrap();
    move_task(&db, daily_done, "DONE").unwrap();

    let today = dates::today();
    let yesterday = (today - chrono::Duration::days(1)).format(dates::DATE_FORMAT).to_string();
    let daily_cart_uuid = db.get_task(daily_cart).unwrap().uuid;
    db.conn().execute(
      "INSERT INTO task_history (task_history_title, task_history_is_daily, task_history_date, task_history_created_by, uuid)
        VALUES ('Diária cart', 1, ?1, 'user', ?2)",
      rusqlite::params![format!("{yesterday} 09:00:00"), format!("h:{daily_cart_uuid}:{yesterday} 09:00:00")],
    ).unwrap();

    let b = board(&db, &BoardFilter::default()).unwrap();
    assert_eq!(b.cart.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_cart, normal_cart]);
    assert_eq!(b.shelf.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_shelf, normal_shelf]);
    assert_eq!(b.done.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_done, normal_done]);
    assert_eq!(b.cart[0].streak, 1);
    assert_eq!(b.cart[1].streak, 0);
    assert_eq!(b.done[0].streak, 1);
    assert_eq!(b.done[1].streak, 0);
  }

  #[test]
  fn periodic_tasks_lifecycle_and_next_repeat_date() {
    let db = Database::open_in_memory().unwrap();
    let today = dates::today();
    let start = today + chrono::Duration::days(4);

    // Conflito diária + periódica.
    assert!(add_task(&db, &TaskInput {
      title: "Conflito".into(),
      daily: Some(true),
      repeat_every_days: Some(15),
      ..Default::default()
    }).is_err());

    // Criação com intervalo 15 dias começando em today + 4.
    let id = add_task(&db, &TaskInput {
      title: "Trocar filtro".into(),
      repeat_every_days: Some(15),
      repeat_anchor: Some(start.to_string()),
      ..Default::default()
    }).unwrap();

    let b = board(&db, &BoardFilter::default()).unwrap();
    assert_eq!(b.cart[0].repeat_every_days, Some(15));
    assert_eq!(b.cart[0].repeat_anchor.as_deref(), Some(start.to_string().as_str()));
    assert_eq!(b.cart[0].repeat_label.as_deref(), Some("a cada 15 dias"));
    assert_eq!(b.cart[0].due_date.as_deref(), Some(start.to_string().as_str()));
    assert!(b.cart[0].next_repeat_date.is_none());
    // Também aparece em upcoming_soon quando está nos próximos 7 dias.
    assert!(b.upcoming_soon.iter().any(|i| i.kind == UpcomingKind::Task && i.id == id));

    // Editar título preserva periodicidade.
    edit_task(&db, id, &TaskChanges { title: Some("Trocar filtro da cozinha".into()), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!(task.repeat_every_days, Some(15));
    assert_eq!(task.repeat_anchor, Some(start));

    // Concluir hoje mostra next_repeat_date = start + 15 dias (ciclo seguinte ao vencimento futuro).
    move_task(&db, id, "DONE").unwrap();
    let b = board(&db, &BoardFilter::default()).unwrap();
    let expected_next = format_short_date(start + chrono::Duration::days(15), today);
    assert_eq!(b.done[0].next_repeat_date.as_deref(), Some(expected_next.as_str()));

    // Conflito na edição também é recusado.
    assert!(edit_task(&db, id, &TaskChanges { daily: Some(true), repeat_every_days: Some(7), ..Default::default() }).is_err());

    // Trocar para diária limpa periodicidade.
    edit_task(&db, id, &TaskChanges { daily: Some(true), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert!(task.daily);
    assert_eq!((task.repeat_every_days, task.repeat_anchor), (None, None));

    // Voltar para periódica desliga diária.
    edit_task(&db, id, &TaskChanges { repeat_every_days: Some(7), repeat_anchor: Some("+2d".into()), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert!(!task.daily);
    assert_eq!(task.repeat_every_days, Some(7));
    assert_eq!(task.repeat_anchor, Some(today + chrono::Duration::days(2)));

    // Desativar com 0 limpa periodicidade.
    edit_task(&db, id, &TaskChanges { repeat_every_days: Some(0), ..Default::default() }).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!((task.repeat_every_days, task.repeat_anchor), (None, None));
  }

  #[test]
  fn session_view_marks_recent_and_older_than_seven_days() {
    let db = Database::open_in_memory().unwrap();
    db.upsert_session("s1", "claude-code", None, "/x", crate::persistence::SessionState::Working).unwrap();
    let mut recent = db.get_sessions().unwrap().remove(0);
    recent.last_seen_at = "2026-03-31 12:00:00".into();

    let mut older = recent.clone();
    older.session_id = "s2".into();
    older.last_seen_at = "2026-03-20 12:00:00".into();

    let now = dates::parse_datetime("2026-04-01 12:00:00").unwrap();
    let window = ActiveWindow { forced: None, default: 10 };
    assert!(session_view(&recent, now, window).is_recent);
    assert!(!session_view(&older, now, window).is_recent);
  }

  #[test]
  fn decisions_api_board_resolve_reopen_and_delete() {
    use crate::decisions::{AttachmentKind, DecisionKind, DecisionOption, NewAttachment, NewDecision};
    let db = Database::open_in_memory().unwrap();
    let pid = db.add_project("arca", Policy::Own).unwrap();
    let id = db.create_decision(&NewDecision {
      title: "Usar Mermaid?",
      context: Some("Visualizar diagramas offline"),
      kind: DecisionKind::Approval,
      allow_multiple: false,
      options: vec![],
      project_id: Some(pid),
      task_id: None,
      created_by: "agent:claude",
      attachments: vec![NewAttachment {
        kind: AttachmentKind::Mermaid,
        label: Some("Diagrama".into()),
        mime_type: None,
        content_text: Some("graph TD; A-->B".into()),
        content_blob: None,
      }],
    }).unwrap();

    let b = board(&db, &BoardFilter::default()).unwrap();
    assert_eq!(b.pending_decisions.len(), 1);
    assert_eq!(b.pending_decisions[0].title, "Usar Mermaid?");
    assert!(b.pending_decisions[0].has_mermaid);

    let view = decision(&db, id).unwrap();
    assert_eq!(view.attachments.len(), 1);
    assert_eq!(view.attachments[0].content_text.as_deref(), Some("graph TD; A-->B"));

    let decided = resolve_decision(&db, id, &DecisionResolutionInput {
      selected_options: vec![],
      approved: Some(true),
      notes: Some("Sim, offline".into()),
    }).unwrap();
    assert_eq!(decided.state, "DECIDED");
    assert_eq!(decided.approved, Some(true));
    assert!(decisions(&db, None, false).unwrap().is_empty());
    assert_eq!(decisions(&db, None, true).unwrap().len(), 1);

    let reopened = reopen_decision(&db, id).unwrap();
    assert_eq!(reopened.state, "PENDING");
    assert_eq!(reopened.approved, None);

    delete_decision(&db, id).unwrap();
    assert!(decision(&db, id).is_err());

    let alt_id = db.create_decision(&NewDecision {
      title: "Cor",
      context: None,
      kind: DecisionKind::Alternatives,
      allow_multiple: true,
      options: vec![
        DecisionOption { id: "a".into(), label: "Azul".into(), description: None, recommended: true },
        DecisionOption { id: "b".into(), label: "Verde".into(), description: None, recommended: false },
      ],
      project_id: None,
      task_id: None,
      created_by: "agent:claude",
      attachments: vec![],
    }).unwrap();
    let alt_res = resolve_decision(&db, alt_id, &DecisionResolutionInput {
      selected_options: vec!["a".into(), "b".into()],
      approved: None,
      notes: None,
    }).unwrap();
    assert_eq!(alt_res.selected_options, vec!["a", "b"]);
  }

  #[test]
  fn private_projects_inherit_global_default_and_toggle_via_edit() {
    let db = Database::open_in_memory().unwrap();
    assert!(!private_default(&db).unwrap());
    assert!(!board(&db, &BoardFilter::default()).unwrap().private_default);

    let p_pub = add_project(&db, "aberto", "OWN").unwrap();
    assert!(!db.get_project(p_pub).unwrap().private);

    assert!(set_private_default(&db, true).unwrap());
    assert!(private_default(&db).unwrap());
    assert!(board(&db, &BoardFilter::default()).unwrap().private_default);

    // Novo projeto sem override herda private_default = true.
    let p_inherited = add_project(&db, "pessoal", "OWN").unwrap();
    assert!(db.get_project(p_inherited).unwrap().private);

    // Override explícito para público funciona mesmo com private_default = true.
    let p_override = add_project_with_privacy(&db, "publico-explicito", "OWN", Some(false)).unwrap();
    assert!(!db.get_project(p_override).unwrap().private);

    // Edição parcial preserva flag private; edição explícita alterna.
    edit_project(&db, p_inherited, &ProjectChanges { policy: Some("ALL".into()), ..Default::default() }).unwrap();
    assert!(db.get_project(p_inherited).unwrap().private);
    edit_project(&db, p_inherited, &ProjectChanges { private: Some(false), ..Default::default() }).unwrap();
    assert!(!db.get_project(p_inherited).unwrap().private);
  }

  #[test]
  fn board_suggestions_follow_the_project_filter() {
    let db = Database::open_in_memory().unwrap();
    let arca = db.add_project("arca", crate::persistence::Policy::Own).unwrap();
    db.add_project("outro", crate::persistence::Policy::Own).unwrap();
    let new = |title, project| db.add_task(crate::persistence::NewTask {
      title, daily: false, status: Status::Shelf, due_date: None, project_id: project, created_by: USER, ..Default::default()
    }).unwrap();
    let in_arca = new("na arca", Some(arca));
    let loose = new("sem projeto", None);
    for task in [in_arca, loose] {
      db.add_suggestion(task, "agent:claude", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), None).unwrap();
    }
    let titles = |project: Option<&str>| board(&db, &BoardFilter { project: project.map(str::to_string), authors: None }).unwrap()
      .suggestions.into_iter().map(|s| s.task_title).collect::<Vec<_>>();
    assert_eq!(titles(None), ["na arca", "sem projeto"]);
    assert_eq!(titles(Some("arca")), ["na arca"]);
    assert!(titles(Some("outro")).is_empty());
  }

  #[test]
  fn notes_reach_the_apps_through_board_suggestions_and_history() {
    let db = Database::open_in_memory().unwrap();
    // Um controle invisível colado pelo usuário sai do texto em vez de recusar tudo.
    let id = add_task(&db, &TaskInput { title: "t".into(), notes: Some("a\r\n\u{0}b".into()), ..Default::default() }).unwrap();
    let on_card = || board(&db, &BoardFilter::default()).unwrap().cart[0].notes.clone();
    assert_eq!(on_card().as_deref(), Some("a\nb"));
    edit_task(&db, id, &TaskChanges { title: Some("u".into()), ..Default::default() }).unwrap();
    assert_eq!(on_card().as_deref(), Some("a\nb"), "campo ausente não muda");
    edit_task(&db, id, &TaskChanges { notes: Some(String::new()), ..Default::default() }).unwrap();
    assert_eq!(on_card(), None);
    edit_task(&db, id, &TaskChanges { notes: Some("c\u{7}\nd".into()), ..Default::default() }).unwrap();
    assert_eq!(on_card().as_deref(), Some("c\nd"));

    let payload = serde_json::json!({ "notes": "proposta\ninteira" });
    db.add_suggestion(id, "agent:claude", crate::persistence::SuggestionAction::Edit, &payload, None).unwrap();
    let suggestion = board(&db, &BoardFilter::default()).unwrap().suggestions.remove(0);
    assert_eq!((suggestion.summary.as_str(), suggestion.notes.as_deref()), ("editar (notas novas)", Some("proposta\ninteira")));

    db.change_task_status(id, Status::Done).unwrap();
    db.archive_done_before(dates::today() + chrono::Duration::days(1)).unwrap();
    assert_eq!(history(&db).unwrap()[0].notes.as_deref(), Some("c\nd"));
  }

  #[test]
  fn review_shows_the_agent_and_hides_the_notice() {
    let db = Database::open_in_memory().unwrap();
    let id = db.add_task(NewTask { title: "t", status: Status::Shelf, created_by: "agent:claude", notes: Some("n"), ..Default::default() }).unwrap();
    let old = dates::now() - chrono::Duration::days(42);
    db.conn().execute("UPDATE tasks SET updated_at = ?1", [old.format("%Y-%m-%d %H:%M:%S").to_string()]).unwrap();
    let notice = || { let b = board(&db, &BoardFilter::default()).unwrap(); (b.review_count, b.review_weeks) };
    assert_eq!(notice(), (1, 4), "conta mesmo fora do filtro");
    let items = start_review(&db).unwrap();
    assert_eq!((items[0].task.id, items[0].task.agent.as_deref(), items[0].task.notes.as_deref()), (id, Some("claude"), Some("n")));
    assert_eq!(items[0].idle_label, "sem mudança há 6 semanas");
    assert_eq!(notice(), (0, 4));
    keep_on_shelf(&db, id).unwrap();
    assert!(start_review(&db).unwrap().is_empty());
  }

  #[test]
  fn edits_change_only_the_listed_blockers() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    let add = |title: &str, project_id| db.add_task(NewTask { title, status: Status::Cart, created_by: USER, project_id, ..Default::default() }).unwrap();
    let (a, b, c, d) = (add("a", Some(project)), add("b", None), add("c", Some(project)), add("d", None));
    let ids: Vec<i64> = blocker_options(&db, a).unwrap().iter().map(|o| o.id).collect();
    assert_eq!(ids, [c, b, d], "as do mesmo projeto vêm antes");

    edit_task(&db, a, &TaskChanges { add_blockers: vec![b, c], ..Default::default() }).unwrap();
    // Ligada por um agente enquanto a edição estava aberta: fica. Repetir ou tirar o que não há não é erro.
    db.link_tasks(a, d, "agent:codex").unwrap();
    edit_task(&db, a, &TaskChanges { add_blockers: vec![c], remove_blockers: vec![b], ..Default::default() }).unwrap();
    edit_task(&db, a, &TaskChanges { remove_blockers: vec![b], ..Default::default() }).unwrap();
    move_task(&db, c, "DONE").unwrap();

    let board = board(&db, &BoardFilter { project: Some("arca".into()), ..Default::default() }).unwrap();
    let view = &board.cart[0];
    assert_eq!(view.blockers.iter().map(|b| (b.id, b.done)).collect::<Vec<_>>(), [(c, true), (d, false)]);
    assert_eq!(view.blocked_label.as_deref(), Some(format!("bloqueada por #{d}").as_str()), "mesmo com {d} fora do filtro");

    // Uma ligação recusada não deixa a edição pela metade.
    let bad = TaskChanges { title: Some("novo".into()), add_blockers: vec![a], ..Default::default() };
    assert!(edit_task(&db, d, &bad).is_err());
    assert_eq!(db.get_task(d).unwrap().title, "d");
    move_task(&db, a, "DONE").unwrap();
    let done = super::board(&db, &BoardFilter::default()).unwrap().done;
    assert!(done.iter().all(|t| t.blocked_label.is_none()));
  }
}
