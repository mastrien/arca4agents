//! Datas acompanhadas e a lista do que vem pela frente.

use anyhow::Result;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::dates;
use crate::persistence::{
  Authors, Birthday, Database, NewTrackedDate, Status, Task, TaskFilter, TrackedDate, TrackedDateEdit,
};
use super::birthdays::{BirthdayView, birthday_view, birthdays_for};
use super::format::{
  DueState, due_state_of, format_short_date, optional_project, parse_note_edit, parse_project_edit,
};

pub const UPCOMING_SOON_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpcomingKind {
  Event,
  Task,
  Birthday,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpcomingItemView {
  pub id: i64,
  pub kind: UpcomingKind,
  pub title: String,
  /// AAAA-MM-DD (próxima ocorrência para aniversários; data alvo nos demais).
  pub date: String,
  /// DD/MM ou DD/MM/AAAA quando em outro ano.
  pub date_label: String,
  pub days_until: i64,
  pub due_label: String,
  pub due_state: DueState,
  pub project: Option<String>,
  pub group: Option<String>,
  pub note: Option<String>,
  pub task_status: Option<String>,
  pub turning_age: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DatesOverview {
  pub today: String,
  pub upcoming: Vec<UpcomingItemView>,
  pub birthdays: Vec<BirthdayView>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TrackedDateInput {
  pub title: String,
  /// AAAA-MM-DD, DD/MM/AAAA, hoje, amanhã, +3d.
  pub date: String,
  pub project: Option<String>,
  pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TrackedDateChanges {
  pub title: Option<String>,
  pub date: Option<String>,
  /// `""` remove o projeto.
  pub project: Option<String>,
  /// `""` limpa a nota.
  pub note: Option<String>,
}

pub(super) fn collect_upcoming(
  db: &Database,
  today: NaiveDate,
  project_id: Option<i64>,
  max_days: Option<i64>,
) -> Result<Vec<UpcomingItemView>> {
  let mut items: Vec<UpcomingItemView> = db.get_tracked_dates(project_id)?.into_iter().map(|d| event_item(d, today)).collect();
  items.extend(
    db.get_tasks(TaskFilter { project_id, authors: Authors::All })?.into_iter().filter_map(|t| task_item(t, today)),
  );
  // Aniversários não têm projeto.
  if project_id.is_none() {
    items.extend(db.get_birthdays()?.iter().map(|b| birthday_item(b, today)));
  }
  items.retain(|item| max_days.is_none_or(|limit| item.days_until <= limit));

  items.sort_by(|a, b| {
    a.days_until
      .cmp(&b.days_until)
      .then_with(|| a.kind.cmp(&b.kind))
      .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
      .then_with(|| a.id.cmp(&b.id))
  });
  Ok(items)
}

fn event_item(item: TrackedDate, today: NaiveDate) -> UpcomingItemView {
  UpcomingItemView {
    id: item.id,
    kind: UpcomingKind::Event,
    title: item.title,
    date: item.target_date.to_string(),
    date_label: format_short_date(item.target_date, today),
    days_until: (item.target_date - today).num_days(),
    due_label: dates::humanize_due(item.target_date, today),
    due_state: due_state_of(item.target_date, today),
    project: item.project_name,
    group: None,
    note: item.note,
    task_status: None,
    turning_age: None,
  }
}

/// `None` para tarefas concluídas ou sem prazo.
fn task_item(task: Task, today: NaiveDate) -> Option<UpcomingItemView> {
  let due = task.due_date.filter(|_| task.status != Status::Done)?;
  Some(UpcomingItemView {
    id: task.id,
    kind: UpcomingKind::Task,
    title: task.title,
    date: due.to_string(),
    date_label: format_short_date(due, today),
    days_until: (due - today).num_days(),
    due_label: dates::humanize_due(due, today),
    due_state: due_state_of(due, today),
    project: task.project_name,
    group: None,
    note: None,
    task_status: Some(task.status.as_str().to_string()),
    turning_age: None,
  })
}

fn birthday_item(birthday: &Birthday, today: NaiveDate) -> UpcomingItemView {
  let next = dates::next_birthday(birthday.month, birthday.day, today);
  let view = birthday_view(birthday, today);
  UpcomingItemView {
    id: view.id,
    kind: UpcomingKind::Birthday,
    title: view.name,
    date: view.next_date,
    date_label: format_short_date(next, today),
    days_until: (next - today).num_days(),
    due_label: view.due_label,
    due_state: view.due_state,
    project: None,
    group: Some(view.group),
    note: view.note,
    task_status: None,
    turning_age: view.turning_age,
  }
}

pub fn dates_overview(db: &Database, max_days: Option<i64>) -> Result<DatesOverview> {
  let today = dates::today();
  Ok(DatesOverview {
    today: today.to_string(),
    upcoming: collect_upcoming(db, today, None, max_days)?,
    birthdays: birthdays_for(db, today)?,
  })
}

pub fn add_tracked_date(db: &Database, input: &TrackedDateInput) -> Result<i64> {
  let title = input.title.trim();
  if title.is_empty() {
    anyhow::bail!("A data precisa de um título");
  }
  let raw_date = input.date.trim();
  if raw_date.is_empty() {
    anyhow::bail!("Informe uma data");
  }
  let target_date = dates::parse_due(raw_date, dates::today())?;
  let note = input.note.as_deref().map(str::trim).filter(|n| !n.is_empty());
  db.add_tracked_date(NewTrackedDate {
    title,
    target_date,
    project_id: optional_project(db, input.project.as_deref())?,
    note,
  })
}

pub fn edit_tracked_date(db: &Database, id: i64, changes: &TrackedDateChanges) -> Result<()> {
  let title = match changes.title.as_deref().map(str::trim) {
    Some("") => anyhow::bail!("A data precisa de um título"),
    Some(t) => Some(t),
    None => None,
  };
  let target_date = match changes.date.as_deref().map(str::trim) {
    None => None,
    Some("") => anyhow::bail!("Informe uma data"),
    Some(d) => Some(dates::parse_due(d, dates::today())?),
  };
  let project_id = parse_project_edit(db, changes.project.as_deref())?;
  let note = parse_note_edit(changes.note.as_deref());
  db.edit_tracked_date(id, TrackedDateEdit { title, target_date, project_id, note })
}

pub fn delete_tracked_date(db: &Database, id: i64) -> Result<()> {
  db.delete_tracked_date(id)
}
