//! Aniversários.

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::dates;
use crate::persistence::{Birthday, BirthdayEdit, DEFAULT_BIRTHDAY_GROUP, Database, NewBirthday};
use super::format::{DueState, parse_note_edit};

#[derive(Debug, Clone, Serialize)]
pub struct BirthdayView {
  pub id: i64,
  pub name: String,
  pub group: String,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
  /// "15/03" ou "15/03/1995".
  pub date_label: String,
  /// Próxima ocorrência (AAAA-MM-DD).
  pub next_date: String,
  pub days_until: i64,
  /// "hoje", "amanhã", "em 12 dias".
  pub due_label: String,
  pub due_state: DueState,
  /// Idade que completa em `next_date`, quando `year` está preenchido.
  pub turning_age: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BirthdayInput {
  pub name: String,
  pub group: Option<String>,
  pub month: u32,
  pub day: u32,
  pub year: Option<i32>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BirthdayChanges {
  pub name: Option<String>,
  pub group: Option<String>,
  pub month: Option<u32>,
  pub day: Option<u32>,
  /// `0` limpa o ano de nascimento.
  pub year: Option<i32>,
  /// `""` limpa a nota.
  pub note: Option<String>,
}

pub(super) fn birthday_view(b: &Birthday, today: NaiveDate) -> BirthdayView {
  let next = dates::next_birthday(b.month, b.day, today);
  let days_until = (next - today).num_days();
  BirthdayView {
    id: b.id,
    name: b.name.clone(),
    group: b.group.clone(),
    month: b.month,
    day: b.day,
    year: b.year,
    note: b.note.clone(),
    date_label: match b.year {
      Some(y) => format!("{:02}/{:02}/{y:04}", b.day, b.month),
      None => format!("{:02}/{:02}", b.day, b.month),
    },
    next_date: next.to_string(),
    days_until,
    due_label: dates::humanize_due(next, today),
    due_state: if days_until == 0 { DueState::Today } else { DueState::Upcoming },
    turning_age: dates::turning_age(b.year, next),
  }
}

pub(super) fn birthdays_for(db: &Database, today: NaiveDate) -> Result<Vec<BirthdayView>> {
  let mut views: Vec<BirthdayView> = db.get_birthdays()?.iter().map(|b| birthday_view(b, today)).collect();
  views.sort_by(|a, b| {
    a.days_until
      .cmp(&b.days_until)
      .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
      .then_with(|| a.id.cmp(&b.id))
  });
  Ok(views)
}

pub fn birthdays(db: &Database) -> Result<Vec<BirthdayView>> {
  birthdays_for(db, dates::today())
}

pub fn add_birthday(db: &Database, input: &BirthdayInput) -> Result<i64> {
  let name = input.name.trim();
  if name.is_empty() {
    anyhow::bail!("A pessoa precisa de um nome");
  }
  dates::validate_birthday(input.month, input.day, input.year, dates::today())?;
  let group = input.group.as_deref().map(str::trim).filter(|g| !g.is_empty()).unwrap_or(DEFAULT_BIRTHDAY_GROUP);
  let note = input.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
  db.add_birthday(NewBirthday {
    name,
    group,
    month: input.month,
    day: input.day,
    year: input.year,
    note,
  })
}

pub fn edit_birthday(db: &Database, id: i64, changes: &BirthdayChanges) -> Result<()> {
  let current = db.get_birthday(id)?;
  let name = match changes.name.as_deref().map(str::trim) {
    Some("") => anyhow::bail!("A pessoa precisa de um nome"),
    Some(n) => Some(n),
    None => None,
  };
  let group = changes.group.as_deref().map(str::trim).map(|g| if g.is_empty() { DEFAULT_BIRTHDAY_GROUP } else { g });
  let month = changes.month.unwrap_or(current.month);
  let day = changes.day.unwrap_or(current.day);
  let resolved_year = match changes.year {
    None => current.year,
    Some(0) => None,
    Some(y) => Some(y),
  };
  dates::validate_birthday(month, day, resolved_year, dates::today())?;

  let year_edit = changes.year.map(|y| (y > 0).then_some(y));
  let note_edit = parse_note_edit(changes.note.as_deref());

  db.edit_birthday(id, BirthdayEdit {
    name,
    group,
    month: changes.month,
    day: changes.day,
    year: year_edit,
    note: note_edit,
  })
}

pub fn delete_birthday(db: &Database, id: i64) -> Result<()> {
  db.delete_birthday(id)
}
