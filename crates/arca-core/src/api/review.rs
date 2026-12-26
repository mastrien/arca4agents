//! Revisão da estante e aviso de carrinho cheio.

use anyhow::Result;
use chrono::NaiveDate;
use serde::Serialize;

use crate::dates;
use crate::persistence::{Database, Task};
use super::tasks::{TaskView, task_view};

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

/// Aviso a mostrar depois que a tarefa `entered` entrou no carrinho; `None` se está dentro do limite.
pub fn cart_overflow(db: &Database, entered: i64) -> Result<Option<CartOverflow>> {
  Ok(db.cart_overflow(entered)?.map(|(usage, task_id, task_title)| CartOverflow {
    message: format!("Carrinho com {} tarefas, e o limite é {}.", usage.count, usage.limit.unwrap_or_default()),
    task_id,
    task_title,
  }))
}
