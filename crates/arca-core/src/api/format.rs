//! Conversões que os outros módulos da API compartilham: rótulos de data e campos de edição.

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::dates;
use crate::persistence::{AGENT_PREFIX, Database, USER};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DueState {
  Overdue,
  Today,
  Upcoming,
}

pub(crate) fn agent_of(created_by: &str) -> Option<String> {
  (created_by != USER).then(|| created_by.strip_prefix(AGENT_PREFIX).unwrap_or(created_by).to_string())
}

pub(super) fn due_state_of(date: NaiveDate, today: NaiveDate) -> DueState {
  match date.cmp(&today) {
    std::cmp::Ordering::Less => DueState::Overdue,
    std::cmp::Ordering::Equal => DueState::Today,
    std::cmp::Ordering::Greater => DueState::Upcoming,
  }
}

pub(super) fn format_short_date(date: NaiveDate, today: NaiveDate) -> String {
  if date.year() == today.year() {
    format!("{:02}/{:02}", date.day(), date.month())
  } else {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
  }
}

pub(super) fn ago(datetime: &str, now: chrono::NaiveDateTime) -> String {
  dates::parse_datetime(datetime).map(|t| dates::humanize_ago(t, now)).unwrap_or_else(|| datetime.to_string())
}

pub(super) fn optional_project(db: &Database, name: Option<&str>) -> Result<Option<i64>> {
  name.filter(|n| !n.trim().is_empty()).map(|n| db.project_id(n)).transpose()
}

pub(super) fn parse_project_edit(db: &Database, value: Option<&str>) -> Result<Option<Option<i64>>> {
  match value.map(str::trim) {
    None => Ok(None),
    Some("") => Ok(Some(None)),
    Some(name) => Ok(Some(Some(db.project_id(name)?))),
  }
}

pub(super) fn parse_note_edit(value: Option<&str>) -> Option<Option<&str>> {
  match value.map(str::trim) {
    None => None,
    Some("") => Some(None),
    Some(note) => Some(Some(note)),
  }
}
