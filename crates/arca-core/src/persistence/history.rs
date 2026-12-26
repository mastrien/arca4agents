//! Histórico, sequência das diárias e fotos diárias das colunas.

use anyhow::Context;
use chrono::NaiveDate;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

use crate::dates::DATE_FORMAT;
use super::{Database, parse_date_column};
use super::model::{HistoryEntry, Status, Task};
use super::rollover::history_task_uuid;

/// Dias em que as diárias foram concluídas. As linhas antigas do histórico não têm o uuid da
/// tarefa e só casam por título e projeto.
#[derive(Default)]
struct DailyHistory {
  by_uuid: HashMap<String, HashSet<NaiveDate>>,
  legacy_by_key: HashMap<(String, Option<i64>), HashSet<NaiveDate>>,
}

impl DailyHistory {
  fn load(conn: &Connection, today: NaiveDate) -> anyhow::Result<Self> {
    let mut stmt = conn.prepare(
      "SELECT COALESCE(uuid, ''), task_history_title, task_history_project_id, DATE(task_history_date)
        FROM task_history WHERE task_history_is_daily = 1"
    )?;
    let rows = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, Option<i64>>(2)?,
        parse_date_column(row.get(3)?),
      ))
    })?;

    let mut history = Self::default();
    for row in rows {
      let (hist_uuid, title, project_id, date) = row?;
      let Some(date) = date.filter(|d| *d <= today) else { continue };
      let days = match history_task_uuid(&hist_uuid) {
        Some(task_uuid) => history.by_uuid.entry(task_uuid.to_string()).or_default(),
        None => history.legacy_by_key.entry((title, project_id)).or_default(),
      };
      days.insert(date);
    }
    Ok(history)
  }

  /// Dias da tarefa, contando a conclusão que ainda não foi arquivada.
  fn dates_of(&self, task: &Task, today: NaiveDate) -> HashSet<NaiveDate> {
    let mut dates = HashSet::new();
    if !task.uuid.is_empty()
      && let Some(hist_dates) = self.by_uuid.get(&task.uuid)
    {
      dates.extend(hist_dates.iter().copied());
    }
    if let Some(legacy_dates) = self.legacy_by_key.get(&(task.title.clone(), task.project_id)) {
      dates.extend(legacy_dates.iter().copied());
    }
    if task.status == Status::Done
      && let Some(done_str) = task.done_at.as_deref()
      && let Some(done_date) = done_str.get(..10).and_then(|s| NaiveDate::parse_from_str(s, DATE_FORMAT).ok())
      && done_date <= today
    {
      dates.insert(done_date);
    }
    dates
  }
}

/// Conta quantos dias consecutivos (terminando em `today`, ou em `today - 1` se ainda não foi
/// feita hoje) estão presentes em `dates`.
pub fn compute_daily_streak(dates: &HashSet<NaiveDate>, today: NaiveDate) -> u32 {
  let mut cursor = if dates.contains(&today) {
    Some(today)
  } else if let Some(yesterday) = today.pred_opt()
    && dates.contains(&yesterday)
  {
    Some(yesterday)
  } else {
    None
  };

  let mut streak = 0u32;
  while let Some(day) = cursor {
    if !dates.contains(&day) {
      break;
    }
    streak += 1;
    cursor = day.pred_opt();
  }
  streak
}

impl Database {
  /// Calcula a sequência de dias consecutivos concluídos para cada tarefa diária em `tasks`.
  /// Usa o `uuid` determinístico do histórico (`h:<task_uuid>:<done_at>`) para sobreviver a
  /// renomeações e à sincronização, com fallback por `(título, project_id)` para registros legados.
  pub fn daily_streaks(&self, tasks: &[Task], today: NaiveDate) -> anyhow::Result<HashMap<i64, u32>> {
    if !tasks.iter().any(|t| t.daily) {
      return Ok(HashMap::new());
    }

    let history = DailyHistory::load(&self.conn, today)?;
    let mut streaks = HashMap::new();
    for task in tasks.iter().filter(|t| t.daily) {
      let dates = history.dates_of(task, today);
      streaks.insert(task.id, compute_daily_streak(&dates, today));
    }
    Ok(streaks)
  }

  pub fn get_history(&self) -> anyhow::Result<Vec<HistoryEntry>> {
    let mut stmt = self.conn.prepare(
      "SELECT h.task_history_id, h.task_history_title, h.task_history_is_daily, h.task_history_date,
          h.task_history_due_date, p.project_name, h.task_history_created_by, h.task_history_repeat_every_days,
          h.task_history_notes
        FROM task_history h LEFT JOIN projects p ON p.project_id = h.task_history_project_id
        ORDER BY h.task_history_date ASC, h.task_history_id ASC"
    ).context("Fail while preparing SQL query")?;

    let entries = stmt.query_map([], |row| {
      Ok(HistoryEntry {
        id: row.get(0)?,
        title: row.get(1)?,
        daily: row.get(2)?,
        date: row.get(3)?,
        due_date: parse_date_column(row.get(4)?),
        project_name: row.get(5)?,
        created_by: row.get(6)?,
        repeat_every_days: row.get(7)?,
        notes: row.get(8)?,
      })
    })?.collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(entries)
  }

  /// Fotos diárias de (data, estante, carrinho), em ordem de data. Gravadas pelos triggers da
  /// migration 06; um dia sem linha repete o último dia registrado antes dele.
  pub fn get_status_snapshots(&self) -> anyhow::Result<Vec<(String, u32, u32)>> {
    let mut stmt = self.conn.prepare("SELECT snapshot_date, shelf, cart FROM status_snapshots ORDER BY snapshot_date")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }
}
