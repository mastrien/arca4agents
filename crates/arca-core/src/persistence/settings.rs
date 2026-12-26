//! Configurações em `app_meta`: chaves, limites e as que sincronizam entre aparelhos.

use anyhow::bail;
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::dates::DATE_FORMAT;
use super::Database;
use super::cart::CartLifetime;
use super::model::TaskSort;

pub const META_LAST_ROLLOVER: &str = "last_rollover_date";
pub const META_ACTIVE_WINDOW: &str = "active_window_minutes";
pub const META_DEVICE_ID: &str = "device_id";
pub const META_PRIVATE_DEFAULT: &str = "private_by_default";
/// Ordem das tarefas neste aparelho (não sincroniza, como o tema).
pub const META_TASK_SORT: &str = "task_sort";
pub const META_PRIVATE_DEFAULT_CLOCK: &str = "private_by_default_clock";
/// Limite de tarefas do usuário no carrinho: `1` a `99`, ou `none`.
pub const META_CART_LIMIT: &str = "cart_limit";

/// Dias que uma tarefa pode ficar no carrinho: `1` a `365`, ou `none`.
pub const META_CART_LIFETIME: &str = "cart_lifetime_days";
/// `on`: a tarefa que passa do tempo de vida volta sozinha à estante, na virada do dia. `none`: só a marca.
pub const META_CART_AUTO_RETURN: &str = "cart_auto_return";
/// Semanas sem mudança para uma tarefa da estante entrar na revisão: `1` a `52`.
pub const META_REVIEW_WEEKS: &str = "review_weeks";
/// Dia em que a última revisão da estante começou, em qualquer aparelho.
pub const META_LAST_REVIEW: &str = "last_review";
/// Data em que este aparelho passou a guardar `carted_at` (migration 19): conta para quem tem NULL.
pub(super) const META_CARTED_AT_SINCE: &str = "carted_at_since";

/// Configurações que sincronizam em `ChangeSet::settings` (a última mudança vence, por chave). O
/// relógio de cada uma fica em `<chave>_clock`. Quem não conhece uma chave a ignora; por isso, a
/// versão que acrescentar outra precisa zerar os cursores de `sync_peers` na migration (ver a 18).
pub const SYNCED_SETTINGS: &[&str] =
  &[META_CART_LIMIT, META_CART_LIFETIME, META_CART_AUTO_RETURN, META_REVIEW_WEEKS, META_LAST_REVIEW];

/// Valor que desliga uma configuração sincronizada.
pub const SETTING_OFF: &str = "none";
pub const SETTING_ON: &str = "on";

pub fn setting_clock_key(key: &str) -> String {
  format!("{key}_clock")
}

/// Se `value` serve para a configuração sincronizada `key`. Vale também para o que chega de outro aparelho.
pub fn is_valid_setting(key: &str, value: &str) -> bool {
  match key {
    META_CART_LIMIT => value == SETTING_OFF || value.parse().is_ok_and(|n| CART_LIMIT_RANGE.contains(&n)),
    META_CART_LIFETIME => value == SETTING_OFF || value.parse().is_ok_and(|n| CART_LIFETIME_RANGE.contains(&n)),
    META_REVIEW_WEEKS => value.parse().is_ok_and(|n| REVIEW_WEEKS_RANGE.contains(&n)),
    META_LAST_REVIEW => NaiveDate::parse_from_str(value, DATE_FORMAT).is_ok(),
    META_CART_AUTO_RETURN => value == SETTING_OFF || value == SETTING_ON,
    _ => false,
  }
}

pub const CART_LIMIT_RANGE: std::ops::RangeInclusive<i64> = 1..=99;
pub const REVIEW_WEEKS_RANGE: std::ops::RangeInclusive<i64> = 1..=52;
pub const DEFAULT_REVIEW_WEEKS: i64 = 4;
/// Dias entre uma revisão da estante e o próximo aviso.
pub(super) const REVIEW_NOTICE_DAYS: i64 = 7;
pub const CART_LIFETIME_RANGE: std::ops::RangeInclusive<i64> = 1..=365;

/// Grava valor e relógio juntos: nunca um sem o outro.
pub(crate) fn write_synced_setting(conn: &Connection, key: &str, value: &str, clock: &str) -> rusqlite::Result<()> {
  for (key, value) in [(key, value), (setting_clock_key(key).as_str(), clock)] {
    conn.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![key, value],
    )?;
  }
  Ok(())
}

impl Database {
  /// Ordem escolhida neste aparelho; um valor inválido no banco vale o padrão.
  pub fn task_sort(&self) -> anyhow::Result<TaskSort> {
    Ok(self.get_meta(META_TASK_SORT)?.as_deref().and_then(TaskSort::parse).unwrap_or_default())
  }

  pub fn set_task_sort(&self, sort: TaskSort) -> anyhow::Result<()> {
    self.set_meta(META_TASK_SORT, sort.as_str())
  }

  /// Padrão global de privacidade: quando ativo, tarefas sem projeto ficam invisíveis via MCP e
  /// novos projetos nascem privados por padrão.
  pub fn private_by_default(&self) -> anyhow::Result<bool> {
    Ok(self.get_meta(META_PRIVATE_DEFAULT)?.as_deref() == Some("1"))
  }

  pub fn private_by_default_with_clock(&self) -> anyhow::Result<(bool, Option<String>)> {
    Ok((self.private_by_default()?, self.get_meta(META_PRIVATE_DEFAULT_CLOCK)?))
  }

  pub fn set_private_by_default(&self, enabled: bool) -> anyhow::Result<()> {
    let val = if enabled { "1" } else { "0" };
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let clock = self.tick_clock()?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_PRIVATE_DEFAULT, val],
    )?;
    tx.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![META_PRIVATE_DEFAULT_CLOCK, clock],
    )?;
    tx.commit()?;
    Ok(())
  }

  /// Valor e relógio de uma configuração sincronizada; `None` se nunca foi mudada.
  pub fn synced_setting(&self, key: &str) -> anyhow::Result<Option<(String, String)>> {
    Ok(self.get_meta(key)?.zip(self.get_meta(&setting_clock_key(key))?))
  }

  pub(super) fn set_synced_setting(&self, key: &str, value: &str) -> anyhow::Result<()> {
    let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
    let clock = self.tick_clock()?;
    write_synced_setting(&tx, key, value, &clock)?;
    tx.commit()?;
    Ok(())
  }

  /// Limite do carrinho; `None` (padrão) quando está desligado.
  pub fn cart_limit(&self) -> anyhow::Result<Option<i64>> {
    Ok(self.get_meta(META_CART_LIMIT)?.filter(|v| is_valid_setting(META_CART_LIMIT, v)).and_then(|v| v.parse().ok()))
  }

  pub fn set_cart_limit(&self, limit: Option<i64>) -> anyhow::Result<()> {
    let value = limit.map_or(SETTING_OFF.to_string(), |n| n.to_string());
    if !is_valid_setting(META_CART_LIMIT, &value) {
      bail!("O limite do carrinho vai de {} a {}", CART_LIMIT_RANGE.start(), CART_LIMIT_RANGE.end());
    }
    self.set_synced_setting(META_CART_LIMIT, &value)
  }

  pub fn review_weeks(&self) -> anyhow::Result<i64> {
    Ok(self.get_meta(META_REVIEW_WEEKS)?.filter(|v| is_valid_setting(META_REVIEW_WEEKS, v))
      .and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_REVIEW_WEEKS))
  }

  pub fn set_review_weeks(&self, weeks: i64) -> anyhow::Result<()> {
    let value = weeks.to_string();
    if !is_valid_setting(META_REVIEW_WEEKS, &value) {
      bail!("O prazo da revisão vai de {} a {} semanas", REVIEW_WEEKS_RANGE.start(), REVIEW_WEEKS_RANGE.end());
    }
    self.set_synced_setting(META_REVIEW_WEEKS, &value)
  }

  /// Tempo de vida das tarefas no carrinho; `None` (padrão) quando está desligado.
  pub fn cart_lifetime(&self) -> anyhow::Result<Option<CartLifetime>> {
    let days = self.get_meta(META_CART_LIFETIME)?
      .filter(|v| is_valid_setting(META_CART_LIFETIME, v)).and_then(|v| v.parse().ok());
    let since = self.get_meta(META_CARTED_AT_SINCE)?
      .and_then(|s| NaiveDate::parse_from_str(&s, DATE_FORMAT).ok()).unwrap_or_else(crate::dates::today);
    Ok(days.map(|days| CartLifetime { days, since }))
  }

  pub fn set_cart_lifetime(&self, days: Option<i64>) -> anyhow::Result<()> {
    let value = days.map_or(SETTING_OFF.to_string(), |n| n.to_string());
    if !is_valid_setting(META_CART_LIFETIME, &value) {
      bail!("O tempo de vida no carrinho vai de {} a {} dias", CART_LIFETIME_RANGE.start(), CART_LIFETIME_RANGE.end());
    }
    self.set_synced_setting(META_CART_LIFETIME, &value)
  }

  pub fn cart_auto_return(&self) -> anyhow::Result<bool> {
    Ok(self.get_meta(META_CART_AUTO_RETURN)?.as_deref() == Some(SETTING_ON))
  }

  pub fn set_cart_auto_return(&self, enabled: bool) -> anyhow::Result<()> {
    self.set_synced_setting(META_CART_AUTO_RETURN, if enabled { SETTING_ON } else { SETTING_OFF })
  }

  pub fn get_meta(&self, key: &str) -> anyhow::Result<Option<String>> {
    Ok(self.conn.query_row("SELECT value FROM app_meta WHERE key = ?1", params![key], |r| r.get(0)).optional()?)
  }

  pub fn set_meta(&self, key: &str, value: &str) -> anyhow::Result<()> {
    self.conn.execute(
      "INSERT INTO app_meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
      params![key, value],
    )?;
    Ok(())
  }
}
