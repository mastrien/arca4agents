//! Monta o conjunto de mudanças que este aparelho manda a outro.

use anyhow::Result;
use rusqlite::{Connection, Row, params};

use crate::clock;
use crate::persistence::Database;

use super::rows::ChangeSet;
use super::{dates, decisions, history, projects, sessions, settings, suggestions, task_links, tasks, tombstones};

/// Escolhe as linhas novas para o destino e guarda o maior relógio visto.
pub(super) struct Collector<'a> {
  conn: &'a Connection,
  since: &'a str,
  exclude_device: Option<&'a str>,
  cursor: String,
}

impl<'a> Collector<'a> {
  fn new(conn: &'a Connection, since: &'a str, exclude_device: Option<&'a str>) -> Result<Self> {
    // Cobre também o que chegou e não vai, por ser do próprio destino.
    let cursor = conn.query_row(
      "SELECT MAX(?1, COALESCE(MAX(arrived_at), '')) FROM sync_arrivals", params![since], |r| r.get(0),
    )?;
    Ok(Collector { conn, since, exclude_device, cursor })
  }

  /// Linhas de `select` escritas ou recebidas depois do cursor. `clock_column` é a coluna do relógio
  /// como aparece em `select` (`t.sync_clock`, por exemplo).
  pub(super) fn rows<T>(
    &mut self,
    select: &str,
    clock_column: &str,
    clock_of: impl Fn(&T) -> &str,
    read: impl FnMut(&Row) -> rusqlite::Result<T>,
  ) -> Result<Vec<T>> {
    let mut stmt = self.conn.prepare(&format!(
      "{select}
        WHERE ({clock_column} > ?1 OR {clock_column} IN (SELECT sync_clock FROM sync_arrivals WHERE arrived_at > ?1))
        ORDER BY {clock_column}",
    ))?;
    let mut kept = Vec::new();
    for row in stmt.query_map(params![self.since], read)? {
      let row = row?;
      if self.keep(clock_of(&row)) {
        kept.push(row);
      }
    }
    Ok(kept)
  }

  /// O mesmo filtro de `rows`, para um valor que não é linha de tabela (as configurações).
  pub(super) fn is_wanted(&mut self, clock: &str) -> Result<bool> {
    let is_new = clock > self.since || self.conn.query_row(
      "SELECT EXISTS(SELECT 1 FROM sync_arrivals WHERE sync_clock = ?1 AND arrived_at > ?2)",
      params![clock, self.since], |r| r.get(0),
    )?;
    Ok(is_new && self.keep(clock))
  }

  /// Avança o cursor e diz se a escrita interessa ao destino, que já tem as que ele mesmo fez.
  fn keep(&mut self, clock: &str) -> bool {
    if clock > self.cursor.as_str() {
      self.cursor = clock.to_string();
    }
    self.exclude_device.is_none_or(|d| clock::device_of(clock) != Some(d))
  }
}

/// Linhas com relógio maior que `since`, sem as escritas feitas por `exclude_device`
/// (que já as tem). `include_sessions` acrescenta as sessões de agentes recentes.
pub fn changes_since(db: &Database, since: &str, exclude_device: Option<&str>, include_sessions: bool) -> Result<ChangeSet> {
  // Uma leitura só: uma escrita de outro processo entre duas consultas ficaria fora do conjunto e atrás do cursor.
  let conn = db.conn().unchecked_transaction()?;
  let collector = &mut Collector::new(&conn, since, exclude_device)?;
  let mut set = ChangeSet {
    device: db.device_id(),
    projects: projects::collect(collector)?,
    tasks: tasks::collect(collector)?,
    history: history::collect(collector)?,
    suggestions: suggestions::collect(collector)?,
    task_links: task_links::collect(collector)?,
    birthdays: dates::collect_birthdays(collector)?,
    tracked_dates: dates::collect_tracked_dates(collector)?,
    decisions: decisions::collect(collector)?,
    decision_attachments: decisions::collect_attachments(collector)?,
    tombstones: tombstones::collect(collector)?,
    private_default: settings::collect_private_default(db, collector)?,
    settings: settings::collect(db, collector)?,
    ..Default::default()
  };
  if include_sessions {
    set.sessions = sessions::collect(&conn)?;
  }
  set.cursor = std::mem::take(&mut collector.cursor);
  Ok(set)
}
