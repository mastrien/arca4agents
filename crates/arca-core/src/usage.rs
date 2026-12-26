//! Cota de uso dos agentes: leitura das fontes (statusline do Claude Code, app-server do Codex,
//! `agy usage` do Antigravity), gravação das leituras e consulta para os gráficos.

mod antigravity;
mod codex;
mod parse;
mod store;
#[cfg(test)]
mod tests;

use anyhow::Result;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::persistence::Database;

pub use antigravity::{check_agy_output, collect_antigravity, fetch_antigravity};
pub use codex::{collect_codex, fetch_codex};
pub use parse::{parse_antigravity_usage, parse_claude_statusline, parse_codex_rate_limits};
pub use store::{import, latest, latest_sampled_at, record, samples, samples_for_sync};

pub const CLAUDE_CODE: &str = "claude-code";
pub const CODEX: &str = "codex";
pub const ANTIGRAVITY: &str = "antigravity";

/// Leitura de uma janela de limite, ainda não gravada.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
  pub window_key: String,
  pub used_percent: f64,
  pub window_minutes: Option<i64>,
  pub resets_at: Option<NaiveDateTime>,
}

/// Leitura gravada. Também é o formato em que as leituras viajam do PC para o celular.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageSample {
  pub agent: String,
  pub window_key: String,
  pub used_percent: f64,
  pub window_minutes: Option<i64>,
  pub resets_at: Option<String>,
  pub sampled_at: String,
}

/// Chave em `app_meta` com as cotas que os gráficos deste aparelho não mostram (JSON: lista de
/// texto). Não entra na sincronização: cada aparelho escolhe as suas.
pub const META_HIDDEN: &str = "usage_hidden";

/// Cotas ocultas. Cada item é um agente inteiro (`codex`: some também as janelas que aparecerem
/// depois) ou uma janela dele (`antigravity|gemini:weekly`).
pub fn hidden(db: &Database) -> Result<Vec<String>> {
  Ok(db.get_meta(META_HIDDEN)?
    .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
    .unwrap_or_default())
}

/// Grava as cotas ocultas, sem vazios nem repetidas.
pub fn set_hidden(db: &Database, keys: &[String]) -> Result<Vec<String>> {
  let mut keys: Vec<String> = keys.iter().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect();
  keys.sort();
  keys.dedup();
  db.set_meta(META_HIDDEN, &serde_json::to_string(&keys)?)?;
  Ok(keys)
}

/// Se a janela `window_key` do `agent` está oculta (por ela mesma ou pelo agente inteiro).
pub fn is_hidden(hidden: &[String], agent: &str, window_key: &str) -> bool {
  hidden.iter().any(|k| k == agent || k.split_once('|') == Some((agent, window_key)))
}

/// Nome curto de uma janela pelo tamanho: `5h`, `7d`, `30d`; sem tamanho, a própria chave.
pub fn window_label(window_key: &str, window_minutes: Option<i64>) -> String {
  let base = match window_minutes {
    Some(m) if m % (24 * 60) == 0 => format!("{}d", m / (24 * 60)),
    Some(m) if m % 60 == 0 => format!("{}h", m / 60),
    Some(m) => format!("{m}min"),
    None => return window_key.to_string(),
  };
  // Janelas por modelo do Claude (`seven_day_opus`) ou limites extras do Codex (`x:primary`).
  match window_key.split_once(':').map(|(id, _)| id).or_else(|| window_key.strip_prefix("seven_day_")) {
    Some(extra) => format!("{base} {extra}"),
    None => base,
  }
}

/// Texto da statusline: `5h 23% · 7d 41%`.
pub fn statusline_text(readings: &[Reading]) -> String {
  readings.iter()
    .map(|r| format!("{} {}%", window_label(&r.window_key, r.window_minutes), r.used_percent.round()))
    .collect::<Vec<_>>()
    .join(" · ")
}
