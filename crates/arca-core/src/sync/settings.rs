//! Sincronização das configurações, que vivem em `app_meta` com um relógio por chave.

use anyhow::Result;
use rusqlite::{OptionalExtension, Transaction, params};

use crate::persistence::{self, Database, META_PRIVATE_DEFAULT, META_PRIVATE_DEFAULT_CLOCK, SYNCED_SETTINGS};

use super::collect::Collector;
use super::rows::{SettingRow, SyncedBoolSetting};

pub(super) fn collect_private_default(db: &Database, collector: &mut Collector) -> Result<Option<SyncedBoolSetting>> {
  if let (value, Some(sync_clock)) = db.private_by_default_with_clock()?
    && collector.is_wanted(&sync_clock)?
  {
    return Ok(Some(SyncedBoolSetting { value, sync_clock }));
  }
  Ok(None)
}

pub(super) fn collect(db: &Database, collector: &mut Collector) -> Result<Vec<SettingRow>> {
  let mut rows = Vec::new();
  for key in SYNCED_SETTINGS {
    if let Some((value, sync_clock)) = db.synced_setting(key)?
      && collector.is_wanted(&sync_clock)?
    {
      rows.push(SettingRow { key: key.to_string(), value, sync_clock });
    }
  }
  Ok(rows)
}

pub(super) fn apply_private_default(tx: &Transaction, setting: &SyncedBoolSetting) -> Result<bool> {
  if !is_newer(tx, META_PRIVATE_DEFAULT_CLOCK, &setting.sync_clock)? {
    return Ok(false);
  }
  write_meta(tx, META_PRIVATE_DEFAULT, if setting.value { "1" } else { "0" })?;
  write_meta(tx, META_PRIVATE_DEFAULT_CLOCK, &setting.sync_clock)?;
  Ok(true)
}

/// Chave de uma versão mais nova fica fora da contagem, para o cliente segurar o cursor e mandar de
/// novo quando este aparelho atualizar.
pub(super) fn is_known(row: &SettingRow) -> bool {
  SYNCED_SETTINGS.contains(&row.key.as_str())
}

pub(super) fn apply(tx: &Transaction, row: &SettingRow) -> Result<bool> {
  if !persistence::is_valid_setting(&row.key, &row.value)
    || !is_newer(tx, &persistence::setting_clock_key(&row.key), &row.sync_clock)?
  {
    return Ok(false);
  }
  persistence::write_synced_setting(tx, &row.key, &row.value, &row.sync_clock)?;
  Ok(true)
}

/// Um relógio vazio nunca vence.
fn is_newer(tx: &Transaction, clock_key: &str, remote_clock: &str) -> Result<bool> {
  if remote_clock.trim().is_empty() {
    return Ok(false);
  }
  let local: Option<String> =
    tx.query_row("SELECT value FROM app_meta WHERE key = ?1", params![clock_key], |r| r.get(0)).optional()?;
  Ok(local.is_none_or(|clock| clock.as_str() < remote_clock))
}

fn write_meta(tx: &Transaction, key: &str, value: &str) -> Result<()> {
  tx.execute(
    "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    params![key, value],
  )?;
  Ok(())
}
