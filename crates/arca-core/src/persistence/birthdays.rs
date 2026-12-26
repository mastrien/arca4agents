//! Aniversários.

use anyhow::{Context, bail};
use rusqlite::{OptionalExtension, Row, params};

use super::Database;
use super::model::{Birthday, BirthdayEdit, NewBirthday};

const BIRTHDAY_SELECT: &str = "SELECT birthday_id, person_name, group_name, birth_month, birth_day, birth_year, note, created_at
  FROM birthdays";

fn birthday_from_row(row: &Row) -> rusqlite::Result<Birthday> {
  Ok(Birthday {
    id: row.get(0)?,
    name: row.get(1)?,
    group: row.get(2)?,
    month: row.get(3)?,
    day: row.get(4)?,
    year: row.get(5)?,
    note: row.get(6)?,
    created_at: row.get(7)?,
  })
}

impl Database {
  pub fn get_birthdays(&self) -> anyhow::Result<Vec<Birthday>> {
    let mut stmt = self.conn.prepare(
      &format!("{BIRTHDAY_SELECT} ORDER BY birth_month ASC, birth_day ASC, person_name ASC, birthday_id ASC"),
    )?;
    let rows = stmt.query_map([], birthday_from_row)?
      .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
  }

  pub fn get_birthday(&self, id: i64) -> anyhow::Result<Birthday> {
    self.conn.query_row(
      &format!("{BIRTHDAY_SELECT} WHERE birthday_id = ?1"),
      params![id],
      birthday_from_row,
    )
    .optional()?
    .with_context(|| format!("Aniversário #{id} não encontrado"))
  }

  pub fn add_birthday(&self, b: NewBirthday) -> anyhow::Result<i64> {
    self.conn.execute(
      "INSERT INTO birthdays (person_name, group_name, birth_month, birth_day, birth_year, note)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![b.name, b.group, b.month, b.day, b.year, b.note],
    ).context("Fail to insert birthday")?;
    Ok(self.conn.last_insert_rowid())
  }

  pub fn edit_birthday(&self, id: i64, edit: BirthdayEdit) -> anyhow::Result<()> {
    let (set_year, year) = match edit.year {
      Some(value) => (true, value),
      None => (false, None),
    };
    let (set_note, note) = match edit.note {
      Some(value) => (true, value),
      None => (false, None),
    };
    let rows = self.conn.execute(
      "UPDATE birthdays SET
        person_name = COALESCE(?1, person_name),
        group_name = COALESCE(?2, group_name),
        birth_month = COALESCE(?3, birth_month),
        birth_day = COALESCE(?4, birth_day),
        birth_year = CASE WHEN ?5 THEN ?6 ELSE birth_year END,
        note = CASE WHEN ?7 THEN ?8 ELSE note END
      WHERE birthday_id = ?9",
      params![edit.name, edit.group, edit.month, edit.day, set_year, year, set_note, note, id],
    ).context("Fail to update birthday")?;
    if rows == 0 {
      bail!("Aniversário #{id} não encontrado");
    }
    Ok(())
  }

  pub fn delete_birthday(&self, id: i64) -> anyhow::Result<()> {
    let rows = self.conn.execute("DELETE FROM birthdays WHERE birthday_id = ?1", params![id])
      .context("Fail to delete birthday")?;
    if rows == 0 {
      bail!("Aniversário #{id} não encontrado");
    }
    Ok(())
  }
}
