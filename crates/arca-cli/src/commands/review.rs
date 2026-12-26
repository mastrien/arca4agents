//! Revisão da estante, uma tarefa por vez.

use anyhow::Result;
use colored::Colorize;
use std::io::{BufRead, IsTerminal, Write};
use std::ops::ControlFlow;

use crate::dates;
use crate::render;
use crate::persistence::{Database, Status, Task};
use super::tasks::warn_cart_overflow;

/// Revisão da estante. Sem terminal interativo só lista, e isso não conta como revisão.
pub fn review(db: &Database) -> Result<()> {
  let stdin = std::io::stdin();
  if stdin.is_terminal() && std::io::stdout().is_terminal() {
    return review_with(db, &mut stdin.lock());
  }
  let today = dates::today();
  let tasks = db.review_tasks(today)?;
  if tasks.is_empty() {
    println!("{NOTHING_TO_REVIEW}");
  }
  for task in &tasks {
    render::render_review_task(task, today);
  }
  Ok(())
}

const NOTHING_TO_REVIEW: &str = "Nada para rever na estante.";

/// Uma tarefa por vez, lendo as respostas de `input`. O fim da entrada para a revisão.
pub(super) fn review_with(db: &Database, input: &mut impl BufRead) -> Result<()> {
  let today = dates::today();
  let tasks = db.start_review(today)?;
  if tasks.is_empty() {
    println!("{NOTHING_TO_REVIEW}");
    return Ok(());
  }
  for (index, task) in tasks.iter().enumerate() {
    println!("\n{}", format!("{} de {}", index + 1, tasks.len()).dimmed());
    render::render_review_task(task, today);
    if review_task(db, task, input)?.is_break() {
      return Ok(());
    }
  }
  println!("\nRevisão concluída.");
  Ok(())
}

/// Pergunta até ter uma resposta válida para a tarefa. `Break` encerra a revisão.
fn review_task(db: &Database, task: &Task, input: &mut impl BufRead) -> Result<ControlFlow<()>> {
  loop {
    let Some(answer) = ask(input, "[m]anter, [c]arrinho, [a]pagar, [p]ular, [s]air:")? else { return Ok(ControlFlow::Break(())) };
    match answer.as_str() {
      "m" | "manter" => db.keep_on_shelf(task.id)?,
      "c" | "carrinho" => {
        db.change_task_status(task.id, Status::Cart)?;
        warn_cart_overflow(db, task.id)?;
      }
      "a" | "apagar" => {
        let Some(sure) = ask(input, &format!("Apagar '{}'? Não dá para desfazer. [s/N]", task.title))? else {
          return Ok(ControlFlow::Break(()));
        };
        if !matches!(sure.as_str(), "s" | "sim") {
          continue;
        }
        db.delete_task(task.id)?;
      }
      "p" | "pular" => {}
      "s" | "sair" => return Ok(ControlFlow::Break(())),
      _ => continue,
    }
    return Ok(ControlFlow::Continue(()));
  }
}

/// Resposta em minúsculas, ou `None` quando a entrada acabou.
fn ask(input: &mut impl BufRead, question: &str) -> Result<Option<String>> {
  print!("{question} ");
  std::io::stdout().flush()?;
  let mut line = String::new();
  Ok((input.read_line(&mut line)? > 0).then(|| line.trim().to_lowercase()))
}
