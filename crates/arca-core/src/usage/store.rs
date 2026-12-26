//! Leituras no banco: gravação, consulta e sincronização com o celular.

use anyhow::Result;
use chrono::NaiveDateTime;
use rusqlite::{OptionalExtension, params};

use crate::dates;
use crate::dates::DATETIME_FORMAT;
use crate::persistence::Database;
use super::{Reading, UsageSample};

/// Uma leitura que repete a anterior só é gravada depois deste intervalo, para o gráfico saber
/// que o valor continuou o mesmo (e não que a fonte parou de mandar).
const REPEAT_AFTER_MINUTES: i64 = 30;

/// Leituras mais antigas que isto são apagadas.
const KEEP_DAYS: i64 = 180;

/// Grava as leituras de um agente. Uma leitura igual à última da mesma janela (mesmo percentual e
/// mesma virada) só entra se a última tiver mais de 30 min. Devolve quantas foram gravadas.
pub fn record(db: &Database, agent: &str, readings: &[Reading], now: NaiveDateTime) -> Result<usize> {
  let conn = db.conn();
  let now_text = now.format(DATETIME_FORMAT).to_string();
  let mut written = 0;
  for reading in readings {
    let resets = reading.resets_at.map(|t| t.format(DATETIME_FORMAT).to_string());
    let last: Option<(f64, Option<String>, String)> = conn.query_row(
      "SELECT used_percent, resets_at, sampled_at FROM usage_samples
       WHERE agent = ?1 AND window_key = ?2 ORDER BY sampled_at DESC, sample_id DESC LIMIT 1",
      params![agent, reading.window_key],
      |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).optional()?;
    let repeated = last.is_some_and(|(used, last_resets, sampled_at)| {
      (used - reading.used_percent).abs() < 0.01
        && last_resets == resets
        && dates::parse_datetime(&sampled_at).is_some_and(|t| (now - t).num_minutes() < REPEAT_AFTER_MINUTES)
    });
    if repeated {
      continue;
    }
    upsert(conn, &UsageSample {
      agent: agent.to_string(),
      window_key: reading.window_key.clone(),
      used_percent: reading.used_percent,
      window_minutes: reading.window_minutes,
      resets_at: resets,
      sampled_at: now_text.clone(),
    })?;
    written += 1;
  }
  if written > 0 {
    prune(conn, now)?;
  }
  Ok(written)
}

/// Grava uma leitura; outra leitura da mesma janela no mesmo segundo é substituída.
fn upsert(conn: &rusqlite::Connection, sample: &UsageSample) -> rusqlite::Result<usize> {
  conn.execute(
    "INSERT INTO usage_samples (agent, window_key, used_percent, window_minutes, resets_at, sampled_at)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
     ON CONFLICT(agent, window_key, sampled_at) DO UPDATE SET
       used_percent = excluded.used_percent, window_minutes = excluded.window_minutes, resets_at = excluded.resets_at",
    params![sample.agent, sample.window_key, sample.used_percent, sample.window_minutes, sample.resets_at, sample.sampled_at],
  )
}

fn prune(conn: &rusqlite::Connection, now: NaiveDateTime) -> rusqlite::Result<usize> {
  let cutoff = (now - chrono::Duration::days(KEEP_DAYS)).format(DATETIME_FORMAT).to_string();
  conn.execute("DELETE FROM usage_samples WHERE sampled_at < ?1", params![cutoff])
}

/// Na primeira sincronização o celular recebe só este tanto de histórico.
const SYNC_FIRST_DAYS: i64 = 30;

/// Limite de leituras por resposta; o resto vem nas próximas sincronizações.
const SYNC_MAX_ROWS: i64 = 5000;

/// Instante da leitura mais recente deste aparelho; o celular manda para o PC pedir só as novas.
pub fn latest_sampled_at(db: &Database) -> Result<Option<String>> {
  Ok(db.conn().query_row("SELECT MAX(sampled_at) FROM usage_samples", [], |r| r.get(0))?)
}

fn sample_from_row(r: &rusqlite::Row) -> rusqlite::Result<UsageSample> {
  Ok(UsageSample {
    agent: r.get(0)?,
    window_key: r.get(1)?,
    used_percent: r.get(2)?,
    window_minutes: r.get(3)?,
    resets_at: r.get(4)?,
    sampled_at: r.get(5)?,
  })
}

/// Leituras para um celular que já tem até `since` (inclusive: o celular ignora as repetidas).
/// Sem `since`, os últimos 30 dias. Em ordem de tempo, no máximo 5000.
pub fn samples_for_sync(db: &Database, since: Option<&str>, now: NaiveDateTime) -> Result<Vec<UsageSample>> {
  let first = (now - chrono::Duration::days(SYNC_FIRST_DAYS)).format(DATETIME_FORMAT).to_string();
  let since = since.filter(|s| !s.is_empty()).map(str::to_string).unwrap_or(first);
  let mut stmt = db.conn().prepare(
    "SELECT agent, window_key, used_percent, window_minutes, resets_at, sampled_at FROM usage_samples
     WHERE sampled_at >= ?1 ORDER BY sampled_at, sample_id LIMIT ?2",
  )?;
  let rows = stmt.query_map(params![since, SYNC_MAX_ROWS], sample_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}

/// Grava as leituras recebidas do PC. Devolve quantas chegaram.
pub fn import(conn: &rusqlite::Connection, samples: &[UsageSample], now: NaiveDateTime) -> Result<usize> {
  for sample in samples {
    upsert(conn, sample)?;
  }
  if !samples.is_empty() {
    prune(conn, now)?;
  }
  Ok(samples.len())
}

/// Leituras desde `since` (todas, se `None`), em ordem de agente, janela e tempo.
pub fn samples(db: &Database, since: Option<NaiveDateTime>) -> Result<Vec<UsageSample>> {
  let since = since.map(|t| t.format(DATETIME_FORMAT).to_string()).unwrap_or_default();
  let mut stmt = db.conn().prepare(
    "SELECT agent, window_key, used_percent, window_minutes, resets_at, sampled_at FROM usage_samples
     WHERE sampled_at >= ?1 ORDER BY agent, window_key, sampled_at, sample_id",
  )?;
  let rows = stmt.query_map(params![since], sample_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}

/// Última leitura de cada janela de cada agente.
pub fn latest(db: &Database) -> Result<Vec<UsageSample>> {
  let mut stmt = db.conn().prepare(
    "SELECT agent, window_key, used_percent, window_minutes, resets_at, sampled_at FROM usage_samples s
     WHERE sample_id = (SELECT sample_id FROM usage_samples t WHERE t.agent = s.agent AND t.window_key = s.window_key
                        ORDER BY sampled_at DESC, sample_id DESC LIMIT 1)
     ORDER BY agent, COALESCE(window_minutes, 1e18), window_key",
  )?;
  let rows = stmt.query_map([], sample_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}
