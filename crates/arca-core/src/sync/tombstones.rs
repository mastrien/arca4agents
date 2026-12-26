//! Sincronização de exclusões.

use anyhow::Result;
use rusqlite::{Transaction, params};

use super::collect::Collector;
use super::rows::Tombstone;
use super::tables::{SyncedTable, local_clock};

/// O que uma lápide recebida mudou aqui.
pub(super) struct TombstoneEffect {
  pub deleted: bool,
  /// A lápide é nova para este aparelho e precisa seguir aos outros.
  pub is_news: bool,
}

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<Tombstone>> {
  collector.rows(
    "SELECT entity, uuid, sync_clock FROM sync_tombstones",
    "sync_clock",
    |row: &Tombstone| &row.sync_clock,
    |r| Ok(Tombstone { entity: r.get(0)?, uuid: r.get(1)?, sync_clock: r.get(2)? }),
  )
}

pub(super) fn apply(tx: &Transaction, tombstone: &Tombstone) -> Result<TombstoneEffect> {
  let Some(table) = SyncedTable::of_entity(&tombstone.entity) else {
    return Ok(TombstoneEffect { deleted: false, is_news: false });
  };
  // Uma edição local depois da exclusão remota vence: a linha fica (e volta para o outro lado).
  let doomed = local_clock(tx, table, &tombstone.uuid)?.filter(|(_, clock)| *clock < tombstone.sync_clock);
  if let Some((id, _)) = &doomed {
    tx.execute(&format!("DELETE FROM {} WHERE {} = ?1", table.table, table.primary_key), params![id])?;
  }
  let recorded = tx.execute(
    "INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES (?1, ?2, ?3)
      ON CONFLICT(entity, uuid) DO UPDATE SET sync_clock = excluded.sync_clock WHERE excluded.sync_clock > sync_clock",
    params![tombstone.entity, tombstone.uuid, tombstone.sync_clock],
  )?;
  Ok(TombstoneEffect { deleted: doomed.is_some(), is_news: recorded > 0 })
}
