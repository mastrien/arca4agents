//! Converte a resposta de cada fonte em leituras.

use chrono::{DateTime, Local, NaiveDateTime};
use serde_json::Value;

use super::Reading;

/// Segundos Unix (número) ou data ISO 8601 (texto) → horário local.
fn parse_instant(value: &Value) -> Option<NaiveDateTime> {
  let utc = match value {
    Value::Number(n) => DateTime::from_timestamp(n.as_f64()? as i64, 0)?,
    Value::String(s) => DateTime::parse_from_rfc3339(s).ok()?.to_utc(),
    _ => return None,
  };
  Some(utc.with_timezone(&Local).naive_local())
}

fn claude_window_minutes(key: &str) -> Option<i64> {
  match key {
    "five_hour" => Some(5 * 60),
    k if k.starts_with("seven_day") => Some(7 * 24 * 60),
    _ => None,
  }
}

/// Janelas do campo `rate_limits` do JSON que o Claude Code manda para a statusline
/// (`{"five_hour": {"used_percentage": 23, "resets_at": 1761...}, "seven_day": {...}}`).
/// O campo só existe nos planos de assinatura; sem ele, nenhuma leitura.
pub fn parse_claude_statusline(input: &Value) -> Vec<Reading> {
  let Some(limits) = input.get("rate_limits").and_then(Value::as_object) else { return Vec::new() };
  let mut readings: Vec<Reading> = limits.iter()
    .filter_map(|(key, window)| {
      let used = window.get("used_percentage").or_else(|| window.get("utilization"))?.as_f64()?;
      let resets = window.get("resets_at").or_else(|| window.get("reset_at"));
      Some(Reading {
        window_key: key.clone(),
        used_percent: used,
        window_minutes: claude_window_minutes(key),
        resets_at: resets.and_then(parse_instant),
      })
    })
    .collect();
  readings.sort_by_key(|r| (r.window_minutes.unwrap_or(i64::MAX), r.window_key.clone()));
  readings
}

/// Janelas da resposta de `account/rateLimits/read` do app-server do Codex. Cada limite tem uma
/// janela `primary` e talvez uma `secondary`; limites além do padrão (`codex`) ganham o id como prefixo.
pub fn parse_codex_rate_limits(result: &Value) -> Vec<Reading> {
  let limits: Vec<&Value> = match result.get("rateLimitsByLimitId").and_then(Value::as_object) {
    Some(map) if !map.is_empty() => map.values().collect(),
    _ => result.get("rateLimits").into_iter().collect(),
  };
  let mut readings = Vec::new();
  for limit in limits {
    let prefix = match limit.get("limitId").and_then(Value::as_str) {
      None | Some("codex") => String::new(),
      Some(id) => format!("{id}:"),
    };
    for slot in ["primary", "secondary"] {
      let Some(window) = limit.get(slot).filter(|w| w.is_object()) else { continue };
      let Some(used) = window.get("usedPercent").and_then(Value::as_f64) else { continue };
      readings.push(Reading {
        window_key: format!("{prefix}{slot}"),
        used_percent: used,
        window_minutes: window.get("windowDurationMins").and_then(Value::as_i64),
        resets_at: window.get("resetsAt").and_then(parse_instant),
      });
    }
  }
  readings
}

fn antigravity_window_minutes(window: &str) -> Option<i64> {
  match window {
    "weekly" => Some(7 * 24 * 60),
    "daily" => Some(24 * 60),
    w => {
      let (n, unit) = w.split_at(w.find(|c: char| !c.is_ascii_digit())?);
      let n: i64 = n.parse().ok()?;
      match unit {
        "h" => Some(n * 60),
        "d" => Some(n * 24 * 60),
        "m" | "min" => Some(n),
        _ => None,
      }
    }
  }
}

/// Janelas do `agy usage --json` do Antigravity. Os modelos vêm em grupos (Gemini; Claude e GPT),
/// cada um com baldes por janela (`{"id": "gemini-weekly", "window": "weekly",
/// "remaining_fraction": 0.1, "reset_time": "..."}`). O grupo vira o prefixo da chave
/// (`gemini:weekly`), e o que resta vira percentual usado. Balde cheio não tem virada: o
/// `reset_time` dele anda junto com o relógio (agora + janela) ou vem em 1970, e gravá-lo faria
/// cada leitura parecer nova.
pub fn parse_antigravity_usage(output: &Value) -> Vec<Reading> {
  let groups = ["/command/data/groups", "/data/groups", "/groups"].iter()
    .find_map(|path| output.pointer(path).and_then(Value::as_array));
  let Some(groups) = groups else { return Vec::new() };
  let mut readings = Vec::new();
  for group in groups {
    let group_name = group.get("name").and_then(Value::as_str).unwrap_or_default();
    for bucket in group.get("buckets").and_then(Value::as_array).into_iter().flatten() {
      let Some(remaining) = bucket.get("remaining_fraction").and_then(Value::as_f64) else { continue };
      let window = bucket.get("window").and_then(Value::as_str).unwrap_or_default();
      let id = bucket.get("id").and_then(Value::as_str).unwrap_or_default();
      // `gemini-weekly` → `gemini`; `3p-5h` → `3p` (modelos de terceiros: Claude e GPT).
      let prefix = id.strip_suffix(window).and_then(|p| p.strip_suffix('-')).filter(|p| !p.is_empty());
      let group_key = match prefix {
        Some("3p") => "claude-gpt".to_string(),
        Some(p) => p.to_string(),
        None => group_name.split_whitespace().next().unwrap_or("modelos").to_lowercase(),
      };
      let window_key = if window.is_empty() { format!("{group_key}:{id}") } else { format!("{group_key}:{window}") };
      readings.push(Reading {
        window_key,
        used_percent: ((1.0 - remaining) * 100.0).clamp(0.0, 100.0),
        window_minutes: antigravity_window_minutes(window),
        resets_at: bucket.get("reset_time").and_then(parse_instant)
          .filter(|t| remaining < 1.0 && t.and_utc().timestamp() > 24 * 60 * 60),
      });
    }
  }
  readings.sort_by_key(|r| (r.window_key.split(':').next().unwrap_or_default().to_string(), r.window_minutes.unwrap_or(i64::MAX)));
  readings
}
