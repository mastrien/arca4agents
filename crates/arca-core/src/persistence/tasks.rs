//! Leitura e escrita de tarefas.

use anyhow::{Context, bail};
use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Row, Transaction, TransactionBehavior, params};

use super::{Database, date_to_sql, parse_date_column};
use super::model::{Authors, NewTask, Policy, Status, Task, TaskEdit, TaskFilter, TaskSort, clean_notes};

const TASK_SELECT: &str = "SELECT t.task_id, t.task_title, t.task_status, t.task_is_daily, t.created_at,
    t.due_date, t.done_at, t.project_id, p.project_name, t.created_by, p.agent_policy, COALESCE(t.uuid, ''),
    t.repeat_every_days, t.repeat_anchor, COALESCE(p.private, 0), t.carted_at, NULLIF(t.notes, ''),
    COALESCE(t.updated_at, t.created_at, '')
  FROM tasks t LEFT JOIN projects p ON p.project_id = t.project_id";

fn task_from_row(row: &Row) -> rusqlite::Result<Task> {
  Ok(Task {
    id: row.get(0)?,
    title: row.get(1)?,
    status: Status::parse(&row.get::<_, String>(2)?)?,
    daily: row.get(3)?,
    created_at: row.get(4)?,
    due_date: parse_date_column(row.get(5)?),
    done_at: row.get(6)?,
    project_id: row.get(7)?,
    project_name: row.get(8)?,
    created_by: row.get(9)?,
    project_policy: row.get::<_, Option<String>>(10)?.map(|p| Policy::parse(&p)).transpose()?,
    uuid: row.get(11)?,
    repeat_every_days: row.get(12)?,
    repeat_anchor: parse_date_column(row.get(13)?),
    project_private: row.get(14)?,
    carted_at: row.get(15)?,
    notes: row.get(16)?,
    updated_at: row.get(17)?,
  })
}

/// O que a edição muda na repetição. `None` deixa a coluna como está; `Some(None)` apaga.
struct RepeatChange {
  days: Option<Option<i64>>,
  anchor: Option<Option<NaiveDate>>,
}

impl RepeatChange {
  fn resolve(current: &Task, edit: &TaskEdit) -> anyhow::Result<Self> {
    let days = edit.repeat_every_days.map(|days| days.map(crate::dates::validate_repeat_days).transpose()).transpose()?;
    let next_days = days.unwrap_or(current.repeat_every_days);
    if edit.daily.unwrap_or(current.daily) && next_days.is_some() {
      bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
    }
    let anchor = match edit.repeat_anchor {
      Some(value) => Some(value),
      None if days == Some(None) => Some(None),
      // A grade precisa de uma data de partida.
      None if next_days.is_some() && current.repeat_anchor.is_none() => {
        Some(current.due_date.or_else(|| Some(crate::dates::today())))
      }
      None => None,
    };
    Ok(Self { days, anchor })
  }
}

impl Database {
  /// Tarefas do filtro na ordem fixa: diárias no topo e, dentro de cada grupo, por id. Para as
  /// listas que o usuário vê, use `get_tasks_sorted`.
  pub fn get_tasks(&self, filter: TaskFilter) -> anyhow::Result<Vec<Task>> {
    self.query_tasks(filter, "t.task_id ASC")
  }

  /// Tarefas do filtro na ordem escolhida neste aparelho. As posições da CLI (`arca done N`) contam
  /// sobre este resultado, então toda lista numerada precisa vir daqui.
  pub fn get_tasks_sorted(&self, filter: TaskFilter) -> anyhow::Result<Vec<Task>> {
    self.query_tasks(filter, match self.task_sort()? {
      TaskSort::Oldest => "t.created_at ASC, t.task_id ASC",
      TaskSort::Newest => "t.created_at DESC, t.task_id ASC",
      TaskSort::Due => "t.due_date IS NULL, t.due_date ASC, t.task_id ASC",
    })
  }

  fn query_tasks(&self, filter: TaskFilter, order: &str) -> anyhow::Result<Vec<Task>> {
    let authors = match filter.authors {
      Authors::User => "t.created_by = 'user'",
      Authors::All => "1",
      Authors::Agents => "t.created_by <> 'user'",
    };
    let sql = format!(
      "{TASK_SELECT} WHERE {authors} AND (?1 IS NULL OR t.project_id = ?1) ORDER BY t.task_is_daily DESC, {order}"
    );
    let mut stmt = self.conn.prepare(&sql).context("Fail while preparing SQL query")?;
    let tasks = stmt.query_map(params![filter.project_id], task_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(tasks)
  }

  pub fn get_task(&self, id: i64) -> anyhow::Result<Task> {
    self.conn.query_row(&format!("{TASK_SELECT} WHERE t.task_id = ?1"), params![id], task_from_row)
      .optional()?
      .with_context(|| format!("Tarefa #{id} não encontrada"))
  }

  pub fn add_task(&self, task: NewTask) -> anyhow::Result<i64> {
    if task.daily && task.repeat_every_days.is_some() {
      bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
    }
    let (repeat_every_days, repeat_anchor) = match task.repeat_every_days {
      Some(days) => {
        let valid = crate::dates::validate_repeat_days(days)?;
        let anchor = task.repeat_anchor.or(task.due_date).unwrap_or_else(crate::dates::today);
        (Some(valid), Some(anchor))
      }
      None => (None, None),
    };
    let notes = task.notes.map(clean_notes).transpose()?.flatten();
    self.conn.execute(
      "INSERT INTO tasks (task_title, task_is_daily, task_status, due_date, project_id, created_by, done_at,
          repeat_every_days, repeat_anchor, carted_at, notes)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, CASE WHEN ?3 = 'DONE' THEN DATETIME('now', 'localtime') END, ?7, ?8,
          CASE WHEN ?3 <> 'SHELF' THEN DATETIME('now', 'localtime') END, ?9)",
      params![
        task.title,
        task.daily,
        task.status.as_str(),
        date_to_sql(task.due_date),
        task.project_id,
        task.created_by,
        repeat_every_days,
        date_to_sql(repeat_anchor),
        notes,
      ],
    ).context("Fail to insert task")?;

    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_task(&self, id: i64, edit: TaskEdit) -> anyhow::Result<()> {
    let current = self.get_task(id)?;
    let repeat = RepeatChange::resolve(&current, &edit)?;
    let (set_due, due) = match edit.due_date {
      Some(value) => (true, date_to_sql(value)),
      None => (false, None),
    };
    let (set_project, project) = match edit.project_id {
      Some(value) => (true, value),
      None => (false, None),
    };

    // Apagar as notas grava vazio, não NULL (ver a migration 20).
    let notes = match edit.notes {
      Some(value) => Some(value.map(clean_notes).transpose()?.flatten().unwrap_or_default()),
      None => None,
    };

    let rows = self.conn.execute(
      "UPDATE tasks SET
        task_title = COALESCE(?1, task_title),
        task_is_daily = COALESCE(?2, task_is_daily),
        due_date = CASE WHEN ?3 THEN ?4 ELSE due_date END,
        project_id = CASE WHEN ?5 THEN ?6 ELSE project_id END,
        repeat_every_days = CASE WHEN ?7 THEN ?8 ELSE repeat_every_days END,
        repeat_anchor = CASE WHEN ?9 THEN ?10 ELSE repeat_anchor END,
        notes = COALESCE(?12, notes)
      WHERE task_id = ?11",
      params![
        edit.title,
        edit.daily,
        set_due,
        due,
        set_project,
        project,
        repeat.days.is_some(),
        repeat.days.flatten(),
        repeat.anchor.is_some(),
        repeat.anchor.flatten().and_then(|day| date_to_sql(Some(day))),
        id,
        notes,
      ],
    ).context("Fail to update task")?;

    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }

  /// Muda o status mantendo `done_at` coerente: preenchido ao concluir, limpo ao reabrir.
  pub fn change_task_status(&self, id: i64, status: Status) -> anyhow::Result<()> {
    let rows = self.conn.execute(
      "UPDATE tasks SET
        task_status = ?1,
        done_at = CASE
          WHEN ?1 <> 'DONE' THEN NULL
          WHEN task_status = 'DONE' THEN done_at
          ELSE DATETIME('now', 'localtime')
        END,
        carted_at = CASE
          WHEN ?1 = 'SHELF' THEN NULL
          WHEN task_status = 'SHELF' THEN DATETIME('now', 'localtime')
          ELSE carted_at
        END
      WHERE task_id = ?2",
      params![status.as_str(), id],
    ).context("Fail to change task status")?;

    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }

  /// Desfaz uma mudança de status: a tarefa volta com a data de entrada que tinha antes.
  pub fn restore_task_status(&self, id: i64, status: Status, carted_at: Option<&str>) -> anyhow::Result<()> {
    if carted_at.is_some_and(|s| crate::dates::parse_datetime(s).is_none()) {
      bail!("Data de entrada no carrinho inválida");
    }
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    self.change_task_status(id, status)?;
    if status != Status::Shelf {
      tx.execute("UPDATE tasks SET carted_at = ?1 WHERE task_id = ?2", params![carted_at, id])?;
    }
    tx.commit()?;
    Ok(())
  }

  pub fn delete_task(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM tasks WHERE task_id = ?1", params![id])
      .context("Fail to delete task")?;
    if rows == 0 {
      bail!("Tarefa #{id} não encontrada");
    }
    Ok(())
  }
}
