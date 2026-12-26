//! Listas de tarefas, detalhes e histórico.

use chrono::NaiveDate;
use colored::{ColoredString, Colorize};
use std::io;
use std::collections::HashMap;
use std::io::Write;

use arca_core::links;
use arca_core::links::{Blocker, Blockers};
use crate::dates::humanize_due;
use crate::persistence::{CartLifetime, HistoryEntry, Status, Task};
use super::agents::agent_display;

/// O que mostrar em cada linha de uma listagem de tarefas.
pub struct ListStyle {
  /// `#id` em vez de `[posição]`.
  pub show_id: bool,
  /// Nome do projeto (desnecessário quando a listagem já é de um projeto).
  pub show_project: bool,
  /// Autor da tarefa (`--agents` / `--only-agents`).
  pub show_author: bool,
  pub today: NaiveDate,
  /// Tempo de vida no carrinho, para marcar as vencidas.
  pub lifetime: Option<CartLifetime>,
  /// Sequência de dias consecutivos concluídos por id de tarefa diária.
  pub streaks: HashMap<i64, u32>,
  pub blockers: Blockers,
}

pub(super) fn separator() -> ColoredString {
  "·".dimmed()
}

pub(super) fn join_tags(tags: Vec<ColoredString>) -> String {
  let sep = format!(" {} ", separator());
  tags.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(&sep)
}

fn due_tag(due: NaiveDate, today: NaiveDate) -> ColoredString {
  let text = humanize_due(due, today);
  if due < today {
    text.red()
  } else if due == today {
    text.yellow()
  } else {
    text.blue()
  }
}

/// Etiquetas de uma tarefa: daily, done, prazo, idade, projeto e autor (conforme o estilo).
pub(super) fn task_tags(task: &Task, style: &ListStyle, show_done: bool) -> Vec<ColoredString> {
  let mut tags = Vec::new();
  if task.daily {
    tags.push("daily".cyan());
    let streak = style.streaks.get(&task.id).copied().unwrap_or(0);
    tags.push(if streak > 0 {
      format!("🔥 {streak}").yellow().bold()
    } else {
      "🔥 0".dimmed()
    });
  } else if let Some(days) = task.repeat_every_days {
    tags.push(format!("a cada {days}d").cyan());
  }
  if show_done && task.status == Status::Done {
    tags.push("done".green());
  }
  if task.status != Status::Done
    && let Some(blocked) = style.blockers.get(&task.id).and_then(|b| links::blocked_label(b))
  {
    tags.push(blocked.yellow());
  }
  if let Some(due) = task.due_date {
    tags.push(due_tag(due, style.today));
  }
  if let Some(expired) = style.lifetime.and_then(|l| l.expired_label(task, style.today)) {
    tags.push(expired.red().bold());
  }
  if let Some(age) = task.age_label(style.today) {
    tags.push(format!("criada {age}").dimmed());
  }
  if style.show_project && let Some(project) = &task.project_name {
    tags.push(format!("@{project}").magenta());
  }
  if style.show_author && task.is_from_agent() {
    tags.push(task.created_by.as_str().yellow());
  }
  tags
}

fn render_list(tasks: &[Task], style: &ListStyle) {
  if tasks.is_empty() {
    println!("{}", "Empty".red());
    return;
  }

  let stdout = io::stdout();
  let mut handle = io::BufWriter::new(stdout.lock());

  for (index, task) in tasks.iter().enumerate() {
    let marker = if style.show_id { format!("#{}", task.id) } else { format!("[{index}]") };

    let tags = task_tags(task, style, true);

    let line = format!("{} {}  {}", marker.purple(), task.title, join_tags(tags));
    writeln!(handle, "{}", line.trim_end()).unwrap();
  }

  handle.flush().unwrap();
}

pub fn render_cart(tasks: &[Task], style: &ListStyle) {
  println!("Cart");
  render_list(tasks, style);
}

pub fn render_shelf(tasks: &[Task], style: &ListStyle) {
  println!("Shelf");
  render_list(tasks, style);
}

pub fn render_all(cart: &[Task], shelf: &[Task], style: &ListStyle) {
  render_cart(cart, style);
  println!();
  render_shelf(shelf, style);
}

/// Imprime um texto de várias linhas recuado, para não se confundir com a lista em volta.
pub(super) fn print_indented(text: &str) {
  for line in text.lines() {
    println!("    {line}");
  }
}

/// Uma tarefa com as notas inteiras e o que a bloqueia (`arca show`).
pub fn render_task(task: &Task, blockers: &[Blocker], today: NaiveDate) {
  let place = match task.status {
    Status::Shelf => "estante",
    Status::Cart => "carrinho",
    Status::Done => "concluída",
  };
  println!("{} {}", format!("#{}", task.id).purple(), task.title.bold());
  println!("  {} {place}", "onde:".dimmed());
  if let Some(project) = &task.project_name {
    println!("  {} {project}", "projeto:".dimmed());
  }
  if let Some(due) = task.due_date {
    println!("  {} {due} ({})", "prazo:".dimmed(), humanize_due(due, today));
  }
  if task.daily {
    println!("  {} diária", "repete:".dimmed());
  } else if let Some(days) = task.repeat_every_days {
    println!("  {} a cada {days} dias", "repete:".dimmed());
  }
  if task.created_by != crate::persistence::USER {
    println!("  {} {}", "criada por:".dimmed(), agent_display(&task.created_by));
  }
  for blocker in blockers {
    let done = if blocker.done { " (concluída)" } else { "" };
    println!("  {} #{} {}{}", "bloqueada por:".dimmed(), blocker.id, blocker.title, done.dimmed());
  }
  match &task.notes {
    Some(notes) => {
      println!("  {}", "notas:".dimmed());
      print_indented(notes);
    }
    None => println!("  {}", "sem notas".dimmed()),
  }
}

/// Uma tarefa da revisão da estante, com o que ajuda a decidir.
pub fn render_review_task(task: &Task, today: NaiveDate) {
  let mut tags = vec![arca_core::api::idle_label(task, today).dimmed()];
  if let Some(project) = &task.project_name {
    tags.push(format!("@{project}").magenta());
  }
  if let Some(due) = task.due_date {
    tags.push(format!("prazo {due}").blue());
  }
  if task.created_by != crate::persistence::USER {
    tags.push(agent_display(&task.created_by).yellow());
  }
  println!("{} {}  {}", format!("#{}", task.id).purple(), task.title, join_tags(tags));
  if let Some(notes) = &task.notes {
    print_indented(notes);
  }
}

pub fn render_history(entries: &[HistoryEntry]) {
  println!("History");
  if entries.is_empty() {
    println!("{}", "Empty".red());
    return;
  }

  for entry in entries {
    let mut tags = vec!["done".green()];
    if entry.daily {
      tags.insert(0, "daily".cyan());
    } else if let Some(days) = entry.repeat_every_days {
      tags.insert(0, format!("a cada {days}d").cyan());
    }
    if let Some(project) = &entry.project_name {
      tags.push(format!("@{project}").magenta());
    }
    if let Some(due) = entry.due_date {
      tags.push(format!("prazo {due}").blue());
    }
    if entry.created_by != crate::persistence::USER {
      tags.push(entry.created_by.as_str().yellow());
    }

    println!("{} {} {}  {}",
      format!("#{}", entry.id).purple(),
      format!("{}:", entry.date).yellow(),
      entry.title,
      join_tags(tags),
    );
    if let Some(notes) = &entry.notes {
      print_indented(notes);
    }
  }
}
