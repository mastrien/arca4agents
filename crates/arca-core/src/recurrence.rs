//! Prazo e repetição de uma tarefa (diária, periódica ou nenhuma), com a mesma regra para a CLI, os
//! apps, o MCP e as sugestões. Cada entrada lê os campos do seu jeito e entrega aqui já convertidos.

use anyhow::{bail, Result};
use chrono::NaiveDate;

use crate::dates;
use crate::persistence::{Task, TaskEdit};

/// Prazo e repetição de uma tarefa nova, como o usuário ou o agente digitou.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScheduleInput<'a> {
  pub daily: bool,
  /// Intervalo em dias.
  pub every: Option<i64>,
  /// Primeiro dia da repetição; sem ele, hoje. Ignorado sem `every`.
  pub start: Option<&'a str>,
  /// Ignorado com `every`: o prazo sai da repetição.
  pub due: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Schedule {
  pub due_date: Option<NaiveDate>,
  pub repeat_every_days: Option<i64>,
  pub repeat_anchor: Option<NaiveDate>,
}

impl ScheduleInput<'_> {
  /// `every: Some(7), start: Some("2026-12-01")` em 2026-12-10 dá o prazo 2026-12-15.
  pub fn resolve(self, today: NaiveDate) -> Result<Schedule> {
    reject_daily_and_periodic(self.daily, self.every.is_some())?;
    let Some(days) = self.every else {
      let due_date = self.due.map(|d| dates::parse_due(d, today)).transpose()?;
      return Ok(Schedule { due_date, ..Default::default() });
    };
    let interval = dates::validate_repeat_days(days)?;
    let anchor = self.start.map(|s| dates::parse_due(s, today)).transpose()?.unwrap_or(today);
    Ok(Schedule {
      due_date: Some(dates::next_periodic_on_or_after(anchor, interval, today)),
      repeat_every_days: Some(interval),
      repeat_anchor: Some(anchor),
    })
  }
}

/// Mudança de prazo e repetição. `None` não mexe no campo; `Some(None)` limpa.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScheduleChange {
  pub daily: Option<bool>,
  pub every: Option<Option<i64>>,
  pub start: Option<NaiveDate>,
  pub due: Option<Option<NaiveDate>>,
}

impl ScheduleChange {
  /// Os campos de prazo e repetição da edição de `current`; quem chama completa os outros com `..`.
  pub fn resolve(self, current: &Task, today: NaiveDate) -> Result<TaskEdit<'static>> {
    reject_daily_and_periodic(self.daily == Some(true), matches!(self.every, Some(Some(_))))?;
    let unchanged = TaskEdit { daily: self.daily, due_date: self.due, ..Default::default() };
    let without_repeat = TaskEdit { repeat_every_days: Some(None), repeat_anchor: Some(None), ..unchanged };
    if self.daily == Some(true) {
      return Ok(without_repeat);
    }
    match (self.every, self.start, current.repeat_every_days) {
      (Some(None), ..) => Ok(without_repeat),
      (Some(Some(days)), start, _) => {
        let interval = dates::validate_repeat_days(days)?;
        let anchor = start.or(current.repeat_anchor).unwrap_or(today);
        Ok(TaskEdit {
          daily: Some(false),
          due_date: Some(Some(dates::next_periodic_on_or_after(anchor, interval, today))),
          repeat_every_days: Some(Some(interval)),
          repeat_anchor: Some(Some(anchor)),
          ..Default::default()
        })
      }
      // Só o começo mudou: a grade anda, o intervalo fica.
      (None, Some(anchor), Some(interval)) => Ok(TaskEdit {
        due_date: Some(Some(dates::next_periodic_on_or_after(anchor, interval, today))),
        repeat_anchor: Some(Some(anchor)),
        ..unchanged
      }),
      (None, ..) => Ok(unchanged),
    }
  }
}

pub fn reject_daily_and_periodic(daily: bool, periodic: bool) -> Result<()> {
  if daily && periodic {
    bail!("Uma tarefa não pode ser diária e periódica ao mesmo tempo");
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::persistence::{Database, NewTask};

  fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, dates::DATE_FORMAT).unwrap()
  }

  fn task(repeat_every_days: Option<i64>, repeat_anchor: Option<NaiveDate>) -> Task {
    let db = Database::open_in_memory().unwrap();
    let id = db.add_task(NewTask { title: "t", repeat_every_days, repeat_anchor, ..Default::default() }).unwrap();
    db.get_task(id).unwrap()
  }

  #[test]
  fn a_new_periodic_task_is_due_on_the_grid() {
    let today = day("2026-12-10");
    let schedule = ScheduleInput { every: Some(7), start: Some("2026-12-01"), due: Some("2027-01-01"), ..Default::default() };
    assert_eq!(schedule.resolve(today).unwrap(), Schedule {
      due_date: Some(day("2026-12-15")), repeat_every_days: Some(7), repeat_anchor: Some(day("2026-12-01")),
    });
    let without_start = ScheduleInput { every: Some(7), ..Default::default() }.resolve(today).unwrap();
    assert_eq!((without_start.due_date, without_start.repeat_anchor), (Some(today), Some(today)));
  }

  #[test]
  fn daily_and_periodic_exclude_each_other() {
    let today = day("2026-12-10");
    assert!(ScheduleInput { daily: true, every: Some(7), ..Default::default() }.resolve(today).is_err());
    let change = ScheduleChange { daily: Some(true), every: Some(Some(7)), ..Default::default() };
    assert!(change.resolve(&task(None, None), today).is_err());

    // Virar diária limpa a repetição; ganhar um intervalo deixa de ser diária.
    let to_daily = ScheduleChange { daily: Some(true), ..Default::default() }.resolve(&task(Some(7), Some(today)), today).unwrap();
    assert_eq!((to_daily.repeat_every_days, to_daily.repeat_anchor), (Some(None), Some(None)));
    let to_periodic = ScheduleChange { every: Some(Some(7)), ..Default::default() }.resolve(&task(None, None), today).unwrap();
    assert_eq!((to_periodic.daily, to_periodic.due_date), (Some(false), Some(Some(today))));
  }

  #[test]
  fn a_new_start_moves_only_tasks_that_repeat() {
    let today = day("2026-12-10");
    let change = ScheduleChange { start: Some(day("2026-12-05")), ..Default::default() };
    let moved = change.resolve(&task(Some(7), Some(day("2026-12-01"))), today).unwrap();
    assert_eq!((moved.due_date, moved.repeat_every_days), (Some(Some(day("2026-12-12"))), None));
    let single = change.resolve(&task(None, None), today).unwrap();
    assert_eq!((single.due_date, single.repeat_anchor), (None, None));
  }
}
