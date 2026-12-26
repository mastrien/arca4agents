//! Aplica o conjunto de mudanças recebido de outro aparelho.

use anyhow::Result;
use rusqlite::{Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::dates::{now, today};
use crate::persistence::Database;

use super::rows::ChangeSet;
use super::{dates, decisions, history, projects, sessions, settings, suggestions, task_links, tasks, tombstones};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyReport {
  /// Linhas criadas ou atualizadas.
  pub applied: usize,
  /// Linhas ignoradas porque a versão local era mais nova (ou a referência não existia).
  pub skipped: usize,
  pub deleted: usize,
  /// Tarefas arquivadas pela virada do dia depois de aplicar.
  pub archived: usize,
}

/// Conta as linhas recebidas e guarda os relógios das que mudaram algo aqui, que seguem aos outros
/// aparelhos.
#[derive(Default)]
struct Tally<'a> {
  report: ApplyReport,
  arrived: Vec<&'a str>,
}

impl<'a> Tally<'a> {
  fn count(&mut self, applied: bool, clock: &'a str) {
    if applied {
      self.report.applied += 1;
      self.arrived.push(clock);
    } else {
      self.report.skipped += 1;
    }
  }
}

/// Aplica um conjunto de mudanças vindo de outro dispositivo. Sessões só são aceitas com
/// `accept_sessions` (no celular). Depois arquiva o que estiver concluído antes de hoje.
pub fn apply(db: &Database, set: &ChangeSet, accept_sessions: bool) -> Result<ApplyReport> {
  if !set.cursor.is_empty() {
    db.observe_clock(&set.cursor);
  }

  let tx = Transaction::new_unchecked(db.conn(), TransactionBehavior::Immediate)?;
  let mut tally = Tally::default();
  apply_rows(db, &tx, set, &mut tally)?;
  apply_settings(&tx, set, &mut tally)?;
  apply_tombstones(&tx, set, &mut tally)?;
  if !set.task_links.is_empty() {
    // Os ciclos saem com as lápides já aplicadas.
    crate::links::settle(&tx)?;
  }
  if accept_sessions {
    apply_agent_activity(&tx, set)?;
  }
  record_arrivals(&tx, &tally.arrived)?;
  tx.commit()?;

  // Uma tarefa concluída no outro aparelho num dia anterior entra no histórico agora.
  let archived = db.archive_done_before(today())?;
  Ok(ApplyReport { archived, ..tally.report })
}

/// A ordem importa: cada linha aponta por uuid para outras que precisam já existir aqui.
fn apply_rows<'a>(db: &Database, tx: &Transaction, set: &'a ChangeSet, tally: &mut Tally<'a>) -> Result<()> {
  for row in &set.projects {
    tally.count(projects::apply(tx, row)?, &row.sync_clock);
  }
  for row in &set.tasks {
    tally.count(tasks::apply(db, tx, row)?, &row.sync_clock);
  }
  for row in &set.history {
    tally.count(history::apply(tx, row)?, &row.sync_clock);
  }
  for row in &set.suggestions {
    tally.count(suggestions::apply(tx, row)?, &row.sync_clock);
  }
  for row in &set.task_links {
    tally.count(task_links::apply(tx, row)?, &row.sync_clock);
  }
  for row in &set.birthdays {
    tally.count(dates::apply_birthday(tx, row)?, &row.sync_clock);
  }
  for row in &set.tracked_dates {
    tally.count(dates::apply_tracked_date(tx, row)?, &row.sync_clock);
  }
  for row in &set.decisions {
    tally.count(decisions::apply(tx, row)?, &row.sync_clock);
  }
  for row in &set.decision_attachments {
    tally.count(decisions::apply_attachment(tx, row)?, &row.sync_clock);
  }
  Ok(())
}

fn apply_settings<'a>(tx: &Transaction, set: &'a ChangeSet, tally: &mut Tally<'a>) -> Result<()> {
  if let Some(setting) = &set.private_default {
    tally.count(settings::apply_private_default(tx, setting)?, &setting.sync_clock);
  }
  for row in set.settings.iter().filter(|row| settings::is_known(row)) {
    tally.count(settings::apply(tx, row)?, &row.sync_clock);
  }
  Ok(())
}

fn apply_tombstones<'a>(tx: &Transaction, set: &'a ChangeSet, tally: &mut Tally<'a>) -> Result<()> {
  for tombstone in &set.tombstones {
    let effect = tombstones::apply(tx, tombstone)?;
    tally.report.deleted += usize::from(effect.deleted);
    if effect.is_news {
      tally.arrived.push(&tombstone.sync_clock);
    }
  }
  Ok(())
}

fn apply_agent_activity(tx: &Transaction, set: &ChangeSet) -> Result<()> {
  for row in &set.sessions {
    sessions::apply(tx, row)?;
  }
  crate::usage::import(tx, &set.usage, now())?;
  crate::periods::import(tx, &set.device, &set.agent_periods, now())?;
  Ok(())
}

/// Um relógio só para tudo, depois de aplicar: maior que qualquer cursor já entregue.
fn record_arrivals(tx: &Transaction, arrived: &[&str]) -> Result<()> {
  if arrived.is_empty() {
    return Ok(());
  }
  let now: String = tx.query_row("SELECT arca_clock()", [], |r| r.get(0))?;
  let mut stmt = tx.prepare(
    "INSERT INTO sync_arrivals (sync_clock, arrived_at) VALUES (?1, ?2)
      ON CONFLICT(sync_clock) DO UPDATE SET arrived_at = excluded.arrived_at",
  )?;
  for clock in arrived {
    stmt.execute(params![clock, now])?;
  }
  Ok(())
}
