//! Tarefas: listar, criar, editar e mover.

use anyhow::{Context, Result, bail};
use chrono::Duration;
use colored::Colorize;

use crate::dates;
use crate::persistence::{Authors, Database, NewTask, Status, Task, TaskEdit, TaskFilter, USER};
use crate::recurrence::{ScheduleChange, ScheduleInput};
use crate::render::{self, ListStyle};

/// Como o usuário aponta para uma tarefa: posição na listagem ou id.
#[derive(Clone, Copy)]
pub enum Target {
  Position(usize),
  Id(i64),
}

/// Em qual lista a posição é contada.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
  /// Carrinho (inclui as concluídas, como no `list`).
  Cart,
  Shelf,
}

pub(super) fn in_place(task: &Task, place: Place) -> bool {
  match place {
    Place::Shelf => task.status == Status::Shelf,
    Place::Cart => task.status != Status::Shelf,
  }
}

pub(super) fn optional_project_id(db: &Database, project: Option<&str>) -> Result<Option<i64>> {
  project.map(|name| db.project_id(name)).transpose()
}

/// Resolve a tarefa apontada. Posições seguem a mesma ordem e o mesmo filtro do `list`.
pub(super) fn resolve(db: &Database, target: Target, place: Place, project: Option<&str>) -> Result<Task> {
  match target {
    Target::Id(id) => db.get_task(id),
    Target::Position(position) => {
      let filter = TaskFilter { project_id: optional_project_id(db, project)?, authors: Authors::User };
      let tasks: Vec<Task> = db.get_tasks_sorted(filter)?.into_iter().filter(|t| in_place(t, place)).collect();
      let name = if place == Place::Shelf { "da estante" } else { "do carrinho" };
      tasks.get(position).cloned().with_context(|| {
        format!("Não há tarefa na posição [{position}] {name} ({} tarefa(s)). Veja `arca list`.", tasks.len())
      })
    }
  }
}

/// `"none"` limpa o valor; qualquer outra coisa é interpretada por `parse`.
pub(super) fn clearable<T>(value: Option<&str>, parse: impl FnOnce(&str) -> Result<T>) -> Result<Option<Option<T>>> {
  match value {
    None => Ok(None),
    Some(v) if v.eq_ignore_ascii_case("none") => Ok(Some(None)),
    Some(v) => Ok(Some(Some(parse(v)?))),
  }
}

pub struct ListOptions<'a> {
  pub shelf: bool,
  pub cart: bool,
  pub id: bool,
  pub project: Option<&'a str>,
  pub authors: Authors,
}

pub fn list(db: &Database, options: ListOptions) -> Result<()> {
  let project_id = optional_project_id(db, options.project)?;
  if let Some(id) = project_id {
    println!("{}\n", render::project_summary(&db.get_project(id)?));
  }

  let tasks = db.get_tasks_sorted(TaskFilter { project_id, authors: options.authors })?;
  let today = dates::today();
  let streaks = db.daily_streaks(&tasks, today)?;
  let (shelf, cart): (Vec<Task>, Vec<Task>) = tasks.into_iter().partition(|t| t.status == Status::Shelf);

  let style = ListStyle {
    // Posições só valem para a visão do usuário; nas visões com agentes mostramos ids.
    show_id: options.id || options.authors != Authors::User,
    show_project: project_id.is_none(),
    show_author: options.authors != Authors::User,
    today,
    streaks,
    lifetime: db.cart_lifetime()?,
    blockers: db.blockers()?,
  };

  // Sem flags (ou com as duas) mostra tudo, como no Arca original.
  match (options.cart, options.shelf) {
    (true, false) => render::render_cart(&cart, &style),
    (false, true) => render::render_shelf(&shelf, &style),
    _ => render::render_all(&cart, &shelf, &style),
  }
  print_pending_hint(db)?;
  Ok(())
}

/// Lembrete discreto quando há sugestões ou decisões esperando o usuário.
fn print_pending_hint(db: &Database) -> Result<()> {
  let pending = db.count_pending_suggestions()?;
  if pending > 0 {
    let text = if pending == 1 { "1 sugestão de agente pendente".to_string() } else { format!("{pending} sugestões de agentes pendentes") };
    println!("\n{}", format!("{text}: arca suggestions").yellow());
  }
  let pending_decisions = db.count_pending_decisions()?;
  if pending_decisions > 0 {
    let text = if pending_decisions == 1 { "1 decisão pendente".to_string() } else { format!("{pending_decisions} decisões pendentes") };
    println!("\n{}", format!("{text}: arca decisions").yellow());
  }
  let review = db.review_notice(dates::today())?;
  if review > 0 {
    let text = if review == 1 { "1 tarefa parada na estante".to_string() } else { format!("{review} tarefas paradas na estante") };
    println!("\n{}", format!("{text}: arca review").dimmed());
  }
  Ok(())
}

pub struct AddOptions<'a> {
  pub title: &'a str,
  pub daily: bool,
  pub shelf: bool,
  pub due: Option<&'a str>,
  pub project: Option<&'a str>,
  pub every: Option<i64>,
  pub start: Option<&'a str>,
  pub notes: Option<&'a str>,
}

pub fn add(db: &Database, options: AddOptions) -> Result<()> {
  let today = dates::today();
  let schedule = ScheduleInput {
    daily: options.daily, every: options.every, start: options.start, due: options.due,
  }.resolve(today)?;
  let project_id = optional_project_id(db, options.project)?;
  let id = db.add_task(NewTask {
    title: options.title,
    daily: options.daily,
    status: if options.shelf { Status::Shelf } else { Status::Cart },
    due_date: schedule.due_date,
    project_id,
    created_by: USER,
    repeat_every_days: schedule.repeat_every_days,
    repeat_anchor: schedule.repeat_anchor,
    notes: options.notes,
  })?;
  println!("Tarefa #{id} adicionada {}.", if options.shelf { "à estante" } else { "ao carrinho" });
  if !options.shelf {
    warn_cart_overflow(db, id)?;
  }
  Ok(())
}

/// Aviso depois que uma tarefa entra no carrinho. Só avisa: a tarefa fica onde o usuário pôs.
pub(super) fn warn_cart_overflow(db: &Database, entered: i64) -> Result<()> {
  if let Some(overflow) = arca_core::api::cart_overflow(db, entered)? {
    println!("{}", overflow.message.yellow());
    println!("A mais antiga é \"{}\". Para devolver à estante: arca put-back --id {}", overflow.task_title, overflow.task_id);
  }
  Ok(())
}

pub fn done(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.change_task_status(task.id, Status::Done)?;
  println!("{} {}", "Feita:".green(), task.title);
  Ok(())
}

pub struct EditOptions<'a> {
  pub title: Option<&'a str>,
  pub daily: Option<bool>,
  pub due: Option<&'a str>,
  pub project: Option<&'a str>,
  pub every: Option<&'a str>,
  pub start: Option<&'a str>,
  pub notes: Option<&'a str>,
}

pub fn edit(db: &Database, id: i64, options: EditOptions) -> Result<()> {
  let today = dates::today();
  let current = db.get_task(id)?;
  let due = clearable(options.due, |d| dates::parse_due(d, today))?;
  let every = clearable(options.every, |v| {
    let days: i64 = v.parse().map_err(|_| anyhow::anyhow!("Intervalo inválido: '{v}'. Use um número entre 2 e 3650 ou none"))?;
    dates::validate_repeat_days(days)
  })?;
  let start = options.start.map(|s| dates::parse_due(s, today)).transpose()?;
  let repeats = options.daily == Some(true) || every.is_some() || current.repeat_every_days.is_some();
  if start.is_some() && !repeats {
    bail!("--start só pode ser usado em tarefas periódicas (informe --every <dias>)");
  }
  let schedule = ScheduleChange { daily: options.daily, every, start, due }.resolve(&current, today)?;
  let edit = TaskEdit {
    title: options.title,
    project_id: clearable(options.project, |p| db.project_id(p))?,
    notes: options.notes.map(|n| (!n.eq_ignore_ascii_case("none")).then_some(n)),
    ..schedule
  };
  db.edit_task(id, edit)?;
  println!("Tarefa #{id} atualizada.");
  Ok(())
}

pub fn delete(db: &Database, id: i64) -> Result<()> {
  let task = db.get_task(id)?;
  db.delete_task(id)?;
  println!("Apagada: {}", task.title);
  Ok(())
}

pub fn take(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Shelf, project)?;
  db.change_task_status(task.id, Status::Cart)?;
  println!("No carrinho: {}", task.title);
  warn_cart_overflow(db, task.id)
}

pub fn putback(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.change_task_status(task.id, Status::Shelf)?;
  println!("De volta à estante: {}", task.title);
  Ok(())
}

pub fn keep(db: &Database, target: Target, project: Option<&str>) -> Result<()> {
  let task = resolve(db, target, Place::Cart, project)?;
  db.keep_in_cart(task.id)?;
  println!("Contagem recomeçada: {}", task.title);
  Ok(())
}

/// Legado: a virada do dia agora é automática. `check` força o arquivamento imediato
/// de tudo que está concluído, inclusive o que foi concluído hoje (comportamento original).
pub fn check(db: &Database) -> Result<()> {
  let archived = db.archive_done_before(dates::today() + Duration::days(1))?;
  println!("Cart checked ({archived} archived).");
  eprintln!("{}", "`arca check` é legado: a virada do dia agora acontece sozinha no primeiro comando do dia.".dimmed());
  Ok(())
}

pub fn show(db: &Database, id: i64) -> Result<()> {
  let task = db.get_task(id)?;
  render::render_task(&task, &db.blockers()?.remove(&id).unwrap_or_default(), dates::today());
  Ok(())
}

pub fn block(db: &Database, id: i64, by: i64) -> Result<()> {
  db.link_tasks(id, by, USER)?;
  println!("Tarefa #{id} bloqueada por #{by}");
  Ok(())
}

pub fn unblock(db: &Database, id: i64, by: i64) -> Result<()> {
  db.unlink_tasks(id, by)?;
  println!("Tarefa #{id} não está mais bloqueada por #{by}");
  Ok(())
}

pub fn history(db: &Database) -> Result<()> {
  render::render_history(&db.get_history()?);
  Ok(())
}
