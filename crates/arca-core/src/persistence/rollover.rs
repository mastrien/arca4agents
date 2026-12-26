//! Virada do dia: arquiva o que foi concluído e reabre as tarefas que se repetem.

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

use crate::dates::DATE_FORMAT;
use super::{Database, date_to_sql, parse_date_column};
use super::settings::META_LAST_ROLLOVER;

/// Extrai o `task_uuid` do uuid determinístico `'h:<task_uuid>:<done_at>'`.
pub(super) fn history_task_uuid(history_uuid: &str) -> Option<&str> {
  let rest = history_uuid.strip_prefix("h:")?;
  let (task_uuid, _) = rest.split_once(':')?;
  (!task_uuid.is_empty()).then_some(task_uuid)
}

/// Uma tarefa periódica concluída, com o que é preciso para achar a próxima data.
struct PeriodicRow {
  task_id: i64,
  interval: i64,
  repeat_anchor: Option<NaiveDate>,
  due_date: Option<NaiveDate>,
  done_date: Option<NaiveDate>,
}

impl PeriodicRow {
  /// `finished` é a condição SQL das concluídas antes de `cutoff` (`?1`).
  fn finished(tx: &Transaction, finished: &str, cutoff: &str) -> rusqlite::Result<Vec<Self>> {
    let mut stmt = tx.prepare(&format!(
      "SELECT task_id, repeat_every_days, repeat_anchor, due_date, DATE(COALESCE(done_at, updated_at))
        FROM tasks WHERE task_is_daily = 0 AND repeat_every_days IS NOT NULL AND {finished}"
    ))?;
    stmt.query_map(params![cutoff], |r| {
      Ok(Self {
        task_id: r.get(0)?,
        interval: r.get(1)?,
        repeat_anchor: parse_date_column(r.get(2)?),
        due_date: parse_date_column(r.get(3)?),
        done_date: parse_date_column(r.get(4)?),
      })
    })?.collect()
  }

  fn next_due(&self) -> NaiveDate {
    let done_date = self.done_date.unwrap_or_else(crate::dates::today);
    let anchor = self.repeat_anchor.or(self.due_date).unwrap_or(done_date);
    let after = self.due_date.map_or(done_date, |due| done_date.max(due));
    crate::dates::next_periodic_after(anchor, self.interval, after)
  }
}

impl Database {
  /// Executa o rollover se ainda não rodou hoje. Retorna se rodou.
  pub fn rollover_if_needed(&self, today: NaiveDate) -> anyhow::Result<bool> {
    let today_str = today.format(DATE_FORMAT).to_string();
    if self.get_meta(META_LAST_ROLLOVER)?.as_deref() == Some(today_str.as_str()) {
      return Ok(false);
    }

    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    // Outro processo pode ter feito a virada enquanto esperávamos o lock.
    let current: Option<String> = tx.query_row(
      "SELECT value FROM app_meta WHERE key = ?1", params![META_LAST_ROLLOVER], |r| r.get(0),
    ).optional()?;
    if current.as_deref() == Some(today_str.as_str()) {
      return Ok(false);
    }

    Self::archive_done(&tx, today)?;
    self.return_expired(&tx, today)?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
        ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_LAST_ROLLOVER, today_str],
    )?;
    tx.commit()?;
    Ok(true)
  }

  /// Devolve à estante o que passou do tempo de vida, se o usuário ligou essa opção. Só no aparelho
  /// sem servidor pareado: um celular desatualizado desfaria um "mais dias" dado no PC.
  fn return_expired(&self, tx: &Transaction, today: NaiveDate) -> anyhow::Result<()> {
    let paired: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM sync_peers)", [], |r| r.get(0))?;
    if paired || !self.cart_auto_return()? {
      return Ok(());
    }
    for id in self.expired_tasks(today)? {
      tx.execute("UPDATE tasks SET task_status = 'SHELF', carted_at = NULL WHERE task_id = ?1", params![id])?;
    }
    Ok(())
  }

  /// Arquiva as tarefas concluídas antes de `cutoff`: todas vão para o histórico
  /// (com a data em que foram concluídas), as diárias voltam ao carrinho e as demais saem.
  /// Retorna quantas foram arquivadas.
  pub fn archive_done_before(&self, cutoff: NaiveDate) -> anyhow::Result<usize> {
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let archived = Self::archive_done(&tx, cutoff)?;
    tx.commit()?;
    Ok(archived)
  }

  fn archive_done(tx: &Transaction, cutoff: NaiveDate) -> anyhow::Result<usize> {
    let cutoff = cutoff.format(DATE_FORMAT).to_string();
    let finished = "task_status = 'DONE' AND DATE(COALESCE(done_at, updated_at)) < ?1";

    let archived = tx.execute(
      // uuid determinístico: dois aparelhos que fazem a mesma virada geram a mesma linha.
      &format!("INSERT OR IGNORE INTO task_history (task_history_title, task_history_is_daily, task_history_date,
          task_history_due_date, task_history_project_id, task_history_created_by, task_history_repeat_every_days, uuid,
          task_history_notes)
        SELECT task_title, task_is_daily, COALESCE(done_at, updated_at), due_date, project_id, created_by,
          repeat_every_days, 'h:' || uuid || ':' || COALESCE(done_at, updated_at),
          CASE WHEN task_is_daily = 0 AND repeat_every_days IS NULL THEN NULLIF(notes, '') END
        FROM tasks WHERE {finished} ORDER BY COALESCE(done_at, updated_at), task_id"),
      params![cutoff],
    )?;
    tx.execute(&format!("DELETE FROM tasks WHERE task_is_daily = 0 AND repeat_every_days IS NULL AND {finished}"), params![cutoff])?;
    tx.execute(
      &format!("UPDATE tasks SET task_status = 'CART', done_at = NULL WHERE task_is_daily = 1 AND {finished}"),
      params![cutoff],
    )?;

    Self::reopen_periodic(tx, finished, &cutoff)?;
    Ok(archived)
  }

  /// Tarefas periódicas voltam ao carrinho avançadas na grade `anchor + k * interval_days`.
  fn reopen_periodic(tx: &Transaction, finished: &str, cutoff: &str) -> anyhow::Result<()> {
    for row in PeriodicRow::finished(tx, finished, cutoff)? {
      if row.interval < crate::dates::MIN_REPEAT_DAYS {
        tx.execute("UPDATE tasks SET task_status = 'CART', done_at = NULL WHERE task_id = ?1", params![row.task_id])?;
        continue;
      }
      tx.execute(
        "UPDATE tasks SET task_status = 'CART', done_at = NULL, due_date = ?1 WHERE task_id = ?2",
        params![date_to_sql(Some(row.next_due())), row.task_id],
      )?;
    }
    Ok(())
  }
}
