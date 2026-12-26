//! Sincronização de aniversários e datas acompanhadas.

use anyhow::Result;
use chrono::NaiveDate;
use rusqlite::{Transaction, params};

use crate::dates;
use crate::persistence::DEFAULT_BIRTHDAY_GROUP;

use super::collect::Collector;
use super::rows::{BirthdayRow, TrackedDateRow};
use super::tables::{BIRTHDAYS, LocalRow, PROJECTS, TRACKED_DATES, local_id, local_row};

pub(super) fn collect_birthdays(collector: &mut Collector) -> Result<Vec<BirthdayRow>> {
  collector.rows(
    "SELECT uuid, person_name, group_name, birth_month, birth_day, birth_year, note, created_at, sync_clock
      FROM birthdays",
    "sync_clock",
    |row: &BirthdayRow| &row.sync_clock,
    |r| Ok(BirthdayRow {
      uuid: r.get(0)?, name: r.get(1)?, group: r.get(2)?, month: r.get(3)?, day: r.get(4)?,
      year: r.get(5)?, note: r.get(6)?, created_at: r.get(7)?, sync_clock: r.get(8)?,
    }),
  )
}

pub(super) fn apply_birthday(tx: &Transaction, row: &BirthdayRow) -> Result<bool> {
  let name = row.name.trim();
  if name.is_empty()
    || dates::validate_birthday(row.month, row.day, row.year, dates::today()).is_err()
  {
    return Ok(false);
  }
  let group = match row.group.trim() {
    "" => DEFAULT_BIRTHDAY_GROUP,
    other => other,
  };
  match local_row(tx, &BIRTHDAYS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Same(_) | LocalRow::Deleted => Ok(false),
    LocalRow::Older(id) => {
      tx.execute(
        "UPDATE birthdays SET person_name = ?1, group_name = ?2, birth_month = ?3, birth_day = ?4,
            birth_year = ?5, note = ?6, sync_clock = ?7
          WHERE birthday_id = ?8",
        params![name, group, row.month, row.day, row.year, row.note, row.sync_clock, id],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      tx.execute(
        "INSERT INTO birthdays (person_name, group_name, birth_month, birth_day, birth_year, note, created_at, uuid, sync_clock)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, DATETIME('now', 'localtime')), ?8, ?9)",
        params![name, group, row.month, row.day, row.year, row.note, row.created_at, row.uuid, row.sync_clock],
      )?;
      Ok(true)
    }
  }
}

pub(super) fn collect_tracked_dates(collector: &mut Collector) -> Result<Vec<TrackedDateRow>> {
  collector.rows(
    "SELECT d.uuid, d.title, d.target_date, p.uuid, d.note, d.created_at, d.sync_clock
      FROM tracked_dates d LEFT JOIN projects p ON p.project_id = d.project_id",
    "d.sync_clock",
    |row: &TrackedDateRow| &row.sync_clock,
    |r| Ok(TrackedDateRow {
      uuid: r.get(0)?, title: r.get(1)?, target_date: r.get(2)?, project_uuid: r.get(3)?,
      note: r.get(4)?, created_at: r.get(5)?, sync_clock: r.get(6)?,
    }),
  )
}

pub(super) fn apply_tracked_date(tx: &Transaction, row: &TrackedDateRow) -> Result<bool> {
  let title = row.title.trim();
  if title.is_empty()
    || NaiveDate::parse_from_str(&row.target_date, dates::DATE_FORMAT).is_err()
  {
    return Ok(false);
  }
  let project_id = local_id(tx, &PROJECTS, row.project_uuid.as_deref())?;
  match local_row(tx, &TRACKED_DATES, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Same(_) | LocalRow::Deleted => Ok(false),
    LocalRow::Older(id) => {
      tx.execute(
        "UPDATE tracked_dates SET title = ?1, target_date = ?2, project_id = ?3, note = ?4, sync_clock = ?5
          WHERE date_id = ?6",
        params![title, row.target_date, project_id, row.note, row.sync_clock, id],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      tx.execute(
        "INSERT INTO tracked_dates (title, target_date, project_id, note, created_at, uuid, sync_clock)
          VALUES (?1, ?2, ?3, ?4, COALESCE(?5, DATETIME('now', 'localtime')), ?6, ?7)",
        params![title, row.target_date, project_id, row.note, row.created_at, row.uuid, row.sync_clock],
      )?;
      Ok(true)
    }
  }
}
