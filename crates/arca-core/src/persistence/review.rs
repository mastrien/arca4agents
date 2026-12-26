//! Revisão da estante: tarefas paradas há muitas semanas.

use anyhow::bail;
use chrono::NaiveDate;
use rusqlite::params;

use crate::dates::DATE_FORMAT;
use super::Database;
use super::model::{Authors, Status, Task, TaskFilter};
use super::settings::{META_LAST_REVIEW, REVIEW_NOTICE_DAYS};

impl Database {
  /// Tarefas da estante sem mudança há `review_weeks` semanas, de qualquer autor, da mais antiga para
  /// a mais nova. Diárias e periódicas ficam de fora.
  pub fn review_tasks(&self, today: NaiveDate) -> anyhow::Result<Vec<Task>> {
    let min_days = self.review_weeks()? * 7;
    let mut tasks = self.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?;
    tasks.retain(|t| {
      t.status == Status::Shelf && !t.daily && t.repeat_every_days.is_none() && t.idle_days(today) >= min_days
    });
    tasks.sort_by(|a, b| (&a.updated_at, a.id).cmp(&(&b.updated_at, b.id)));
    Ok(tasks)
  }

  /// Quantas tarefas o aviso de revisão anuncia: zero se a última começou há 7 dias ou menos. Uma data
  /// no futuro (relógio errado em outro aparelho) não esconde o aviso.
  pub fn review_notice(&self, today: NaiveDate) -> anyhow::Result<usize> {
    let recent = self.get_meta(META_LAST_REVIEW)?
      .and_then(|s| NaiveDate::parse_from_str(&s, DATE_FORMAT).ok())
      .is_some_and(|last| (0..=REVIEW_NOTICE_DAYS).contains(&(today - last).num_days()));
    if recent { Ok(0) } else { Ok(self.review_tasks(today)?.len()) }
  }

  /// Começa uma revisão e devolve o que rever. Sem nada para rever, não conta como revisão.
  pub fn start_review(&self, today: NaiveDate) -> anyhow::Result<Vec<Task>> {
    let tasks = self.review_tasks(today)?;
    if !tasks.is_empty() {
      self.set_synced_setting(META_LAST_REVIEW, &today.format(DATE_FORMAT).to_string())?;
    }
    Ok(tasks)
  }

  /// "Manter na estante": conta como mudança, então a tarefa sai da revisão também no outro aparelho.
  pub fn keep_on_shelf(&self, id: i64) -> anyhow::Result<()> {
    if self.get_task(id)?.status != Status::Shelf {
      bail!("Tarefa #{id} não está na estante");
    }
    self.conn.execute("UPDATE tasks SET updated_at = DATETIME('now', 'localtime') WHERE task_id = ?1", params![id])?;
    Ok(())
  }
}
