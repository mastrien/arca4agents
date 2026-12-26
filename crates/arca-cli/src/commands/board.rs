//! O quadro no terminal.

use anyhow::Result;
use colored::Colorize;

use crate::{agents, dates};
use crate::agents::ActiveWindow;
use crate::persistence::{Authors, Database, Project, Status, TaskFilter};
use crate::render::{self, ListStyle};
use super::tasks::optional_project_id;

/// Largura do terminal: `--width`, senão a detectada, senão `COLUMNS`, senão 100.
fn terminal_width(explicit: Option<usize>) -> usize {
  explicit
    .or_else(|| terminal_size::terminal_size().map(|(w, _)| w.0 as usize))
    .or_else(|| std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()))
    .unwrap_or(100)
}

pub struct BoardOptions<'a> {
  pub project: Option<&'a str>,
  pub authors: Authors,
  pub width: Option<usize>,
  pub window: Option<i64>,
}

/// Visão geral: Estante | Carrinho | Feito (hoje) e, abaixo, o painel de agentes.
pub fn board(db: &Database, options: BoardOptions) -> Result<()> {
  let project = optional_project_id(db, options.project)?.map(|id| db.get_project(id)).transpose()?;
  if let Some(project) = &project {
    println!("{}\n", render::project_summary(project));
  }
  print_upcoming(db, project.as_ref())?;
  print_columns(db, project.as_ref(), &options)?;
  print_sessions(db, project.as_ref(), options.window)?;
  print_pending_suggestions(db)
}

/// Aniversários e datas próximas; com projeto escolhido, só as datas dele.
fn print_upcoming(db: &Database, project: Option<&Project>) -> Result<()> {
  let mut upcoming_soon = arca_core::api::dates_overview(db, Some(arca_core::api::UPCOMING_SOON_DAYS))?.upcoming;
  if let Some(project) = project {
    upcoming_soon.retain(|item| {
      item.project.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(&project.name))
    });
  }
  render::render_upcoming_strip(&upcoming_soon);
  Ok(())
}

fn print_columns(db: &Database, project: Option<&Project>, options: &BoardOptions) -> Result<()> {
  let (mut shelf, mut cart, mut done) = (Vec::new(), Vec::new(), Vec::new());
  let filter = TaskFilter { project_id: project.map(|p| p.id), authors: options.authors };
  let tasks = db.get_tasks_sorted(filter)?;
  let today = dates::today();
  let streaks = db.daily_streaks(&tasks, today)?;
  for task in tasks {
    match task.status {
      Status::Shelf => shelf.push(task),
      Status::Cart => cart.push(task),
      // Concluídas de dias anteriores já foram arquivadas pela virada do dia.
      Status::Done => done.push(task),
    }
  }
  // "Feito hoje" não segue a ordem escolhida.
  done.sort_by_key(|t| (!t.daily, t.id));

  let style = ListStyle {
    show_id: true,
    show_project: project.is_none(),
    show_author: options.authors != Authors::User,
    today,
    streaks,
    lifetime: db.cart_lifetime()?,
    blockers: db.blockers()?,
  };
  render::render_board(&shelf, &cart, &done, db.cart_usage()?, &style, terminal_width(options.width));
  Ok(())
}

fn print_sessions(db: &Database, project: Option<&Project>, window: Option<i64>) -> Result<()> {
  let window = ActiveWindow::load(db, window)?;
  let now = dates::now();
  let sessions: Vec<_> = agents::recent_sessions(db, false, now)?.into_iter()
    .filter(|s| project.is_none_or(|p| s.project_name.as_deref() == Some(p.name.as_str())))
    .collect();
  if !sessions.is_empty() {
    println!("\n{}", "Agentes".bold());
    render::render_sessions(&sessions, now, window);
  }
  Ok(())
}

fn print_pending_suggestions(db: &Database) -> Result<()> {
  let pending = db.get_suggestions(true)?;
  if !pending.is_empty() {
    println!("\n{}", format!("Sugestões pendentes ({})", pending.len()).bold());
    render::render_suggestions(&pending, dates::now());
    println!("{}", "arca approve <n> / arca reject <n> [-m motivo]".dimmed());
  }
  Ok(())
}
