//! Datas acompanhadas.

use anyhow::{Context, bail};
use rusqlite::{OptionalExtension, Row, params};

use super::{Database, date_to_sql, parse_date_column};
use super::model::{NewTrackedDate, TrackedDate, TrackedDateEdit};

const TRACKED_DATE_SELECT: &str = "SELECT d.date_id, d.title, d.target_date, d.project_id, p.project_name, d.note, d.created_at
  FROM tracked_dates d LEFT JOIN projects p ON p.project_id = d.project_id";

fn tracked_date_from_row(row: &Row) -> rusqlite::Result<TrackedDate> {
  let raw_date: String = row.get(2)?;
  let target_date = parse_date_column(Some(raw_date))
    .ok_or_else(|| rusqlite::Error::InvalidColumnType(2, "target_date".into(), rusqlite::types::Type::Text))?;
  Ok(TrackedDate {
    id: row.get(0)?,
    title: row.get(1)?,
    target_date,
    project_id: row.get(3)?,
    project_name: row.get(4)?,
    note: row.get(5)?,
    created_at: row.get(6)?,
  })
}

impl Database {
  pub fn get_tracked_dates(&self, project_id: Option<i64>) -> anyhow::Result<Vec<TrackedDate>> {
    let sql = format!(
      "{TRACKED_DATE_SELECT} WHERE (?1 IS NULL OR d.project_id = ?1) ORDER BY d.target_date ASC, d.title ASC, d.date_id ASC"
    );
    let mut stmt = self.conn.prepare(&sql)?;
    let rows = stmt.query_map(params![project_id], tracked_date_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }

  pub fn get_tracked_date(&self, id: i64) -> anyhow::Result<TrackedDate> {
    self.conn.query_row(
      &format!("{TRACKED_DATE_SELECT} WHERE d.date_id = ?1"),
      params![id],
      tracked_date_from_row,
    )
    .optional()?
    .with_context(|| format!("Data #{id} não encontrada"))
  }

  pub fn add_tracked_date(&self, item: NewTrackedDate) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO tracked_dates (title, target_date, project_id, note) VALUES (?1, ?2, ?3, ?4)",
      params![item.title, date_to_sql(Some(item.target_date)), item.project_id, item.note],
    ).context("Fail to insert tracked date")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_tracked_date(&self, id: i64, edit: TrackedDateEdit) -> anyhow::Result<()> {
    let (set_project, project) = match edit.project_id {
      Some(value) => (true, value),
      None => (false, None),
    };
    let (set_note, note) = match edit.note {
      Some(value) => (true, value),
      None => (false, None),
    };
    let rows = self.conn.execute(
      "UPDATE tracked_dates SET
        title = COALESCE(?1, title),
        target_date = COALESCE(?2, target_date),
        project_id = CASE WHEN ?3 THEN ?4 ELSE project_id END,
        note = CASE WHEN ?5 THEN ?6 ELSE note END
      WHERE date_id = ?7",
      params![
        edit.title,
        date_to_sql(edit.target_date),
        set_project,
        project,
        set_note,
        note,
        id,
      ],
    ).context("Fail to update tracked date")?;
    if rows == 0 {
      bail!("Data #{id} não encontrada");
    }
    Ok(())
  }

  pub fn delete_tracked_date(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM tracked_dates WHERE date_id = ?1", params![id])
      .context("Fail to delete tracked date")?;
    if rows == 0 {
      bail!("Data #{id} não encontrada");
    }
    Ok(())
  }
}
