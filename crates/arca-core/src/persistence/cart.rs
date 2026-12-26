//! Limite e tempo de vida do carrinho.

use anyhow::bail;
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};

use crate::dates::DATE_FORMAT;
use super::Database;
use super::model::{Authors, Status, Task, TaskFilter};

/// Tempo de vida das tarefas no carrinho, com o que é preciso para dizer quais já venceram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CartLifetime {
  pub days: i64,
  /// Entrada de quem já estava no carrinho antes de `carted_at` existir.
  pub(super) since: NaiveDate,
}

impl CartLifetime {
  /// Dias de calendário que `task` está no carrinho, se já passou do tempo de vida. Diárias,
  /// periódicas e tarefas fora do carrinho nunca vencem.
  pub fn expired_days(self, task: &Task, today: NaiveDate) -> Option<i64> {
    if task.status != Status::Cart || task.daily || task.repeat_every_days.is_some() {
      return None;
    }
    let entered = task.carted_at.as_deref()
      .and_then(|s| NaiveDate::parse_from_str(s.get(..10)?, DATE_FORMAT).ok())
      .unwrap_or(self.since);
    let days = (today - entered).num_days();
    (days >= self.days).then_some(days)
  }

  /// "há 6 dias no carrinho", só nas vencidas.
  pub fn expired_label(self, task: &Task, today: NaiveDate) -> Option<String> {
    let days = self.expired_days(task, today)?;
    Some(format!("há {days} {} no carrinho", if days == 1 { "dia" } else { "dias" }))
  }
}

/// Quantas tarefas o usuário tem no carrinho inteiro (sem diárias nem periódicas) e o limite escolhido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CartUsage {
  pub count: i64,
  pub limit: Option<i64>,
}

impl CartUsage {
  pub fn is_over(self) -> bool {
    self.limit.is_some_and(|limit| self.count > limit)
  }
}

/// O que conta para o limite do carrinho.
const COUNTS_IN_CART: &str =
  "task_status = 'CART' AND created_by = 'user' AND task_is_daily = 0 AND repeat_every_days IS NULL";

impl Database {
  /// "Mais dias": recomeça a contagem do tempo de vida no carrinho.
  pub fn keep_in_cart(&self, id: i64) -> anyhow::Result<()> {
    let task = self.get_task(id)?;
    if task.status != Status::Cart {
      bail!("Tarefa #{id} não está no carrinho");
    }
    if task.daily || task.repeat_every_days.is_some() {
      bail!("Tarefa #{id} se repete, então não tem tempo de vida no carrinho");
    }
    self.conn.execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime') WHERE task_id = ?1", params![id])?;
    Ok(())
  }

  /// Ids das tarefas que passaram do tempo de vida, de qualquer autor.
  pub fn expired_tasks(&self, today: NaiveDate) -> anyhow::Result<Vec<i64>> {
    let Some(lifetime) = self.cart_lifetime()? else { return Ok(Vec::new()) };
    let tasks = self.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?;
    Ok(tasks.iter().filter(|t| lifetime.expired_days(t, today).is_some()).map(|t| t.id).collect())
  }

  pub fn cart_usage(&self) -> anyhow::Result<CartUsage> {
    let count = self.conn.query_row(
      &format!("SELECT COUNT(*) FROM tasks WHERE {COUNTS_IN_CART}"), [], |r| r.get(0),
    )?;
    Ok(CartUsage { count, limit: self.cart_limit()? })
  }

  /// A tarefa mais antiga (id e título) que pode voltar à estante para abrir espaço para `entered`, que
  /// acabou de entrar no carrinho. `None` se o carrinho cabe no limite ou se `entered` não conta para ele.
  pub fn cart_overflow(&self, entered: i64) -> anyhow::Result<Option<(CartUsage, i64, String)>> {
    let usage = self.cart_usage()?;
    if !usage.is_over() {
      return Ok(None);
    }
    Ok(self.conn.query_row(
      &format!(
        "SELECT task_id, task_title FROM tasks WHERE {COUNTS_IN_CART} AND task_id <> ?1
          AND EXISTS (SELECT 1 FROM tasks WHERE {COUNTS_IN_CART} AND task_id = ?1)
          ORDER BY created_at ASC, task_id ASC LIMIT 1"
      ),
      params![entered], |r| Ok((usage, r.get(0)?, r.get(1)?)),
    ).optional()?)
  }
}
