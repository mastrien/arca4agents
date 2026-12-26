use super::*;

use crate::dates;
use serde_json::json;

fn at(s: &str) -> NaiveDateTime {
  dates::parse_datetime(s).unwrap()
}

#[test]
fn parses_claude_statusline() {
  let input = json!({
    "model": {"display_name": "Opus"},
    "rate_limits": {
      "seven_day": {"used_percentage": 41.2, "resets_at": 1_800_000_000},
      "five_hour": {"used_percentage": 23, "resets_at": 1_800_000_000},
      "broken": {"resets_at": 1}
    }
  });
  let readings = parse_claude_statusline(&input);
  let keys: Vec<_> = readings.iter().map(|r| r.window_key.as_str()).collect();
  assert_eq!(keys, ["five_hour", "seven_day"]);
  assert_eq!(readings[0].window_minutes, Some(300));
  assert!(readings[0].resets_at.is_some());
  assert_eq!(statusline_text(&readings), "5h 23% · 7d 41%");
  assert!(parse_claude_statusline(&json!({"model": {}})).is_empty());
}

#[test]
fn parses_codex_rate_limits() {
  let result = json!({
    "rateLimits": {"limitId": "codex", "primary": {"usedPercent": 9, "windowDurationMins": 43200, "resetsAt": 1_796_064_864}, "secondary": null},
    "rateLimitsByLimitId": {
      "codex": {"limitId": "codex", "primary": {"usedPercent": 9, "windowDurationMins": 43200, "resetsAt": 1_796_064_864}, "secondary": null},
      "extra": {"limitId": "extra", "primary": {"usedPercent": 50, "windowDurationMins": 300, "resetsAt": null}}
    }
  });
  let mut readings = parse_codex_rate_limits(&result);
  readings.sort_by(|a, b| a.window_key.cmp(&b.window_key));
  assert_eq!(readings.len(), 2);
  assert_eq!(readings[0].window_key, "extra:primary");
  assert_eq!(window_label(&readings[0].window_key, readings[0].window_minutes), "5h extra");
  assert_eq!(readings[1].window_key, "primary");
  assert_eq!(window_label(&readings[1].window_key, readings[1].window_minutes), "30d");
}

#[test]
fn parses_antigravity_usage() {
  // Saída real do `agy usage --json` (resumida).
  let output = json!({
    "status": "SUCCESS",
    "command": {"name": "usage", "data": {"groups": [
      {"name": "Gemini Models", "buckets": [
        {"id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.10248761624097824, "reset_time": "2026-12-09T11:52:13Z"},
        {"id": "gemini-5h", "window": "5h", "remaining_fraction": 1, "reset_time": "2026-12-05T05:55:08Z"}
      ]},
      {"name": "Claude and GPT models", "buckets": [
        {"id": "3p-weekly", "window": "weekly", "remaining_fraction": 0.4797686040401459, "reset_time": "2026-12-06T01:41:37Z"},
        {"id": "3p-5h", "window": "5h", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z"},
        {"id": "broken", "window": "5h"}
      ]},
      {"name": "Hipotético", "buckets": [
        {"id": "x-daily", "window": "daily", "remaining_fraction": 0.5, "reset_time": "1970-01-01T00:00:00Z"}
      ]}
    ]}}
  });
  let readings = parse_antigravity_usage(&output);
  let keys: Vec<_> = readings.iter().map(|r| r.window_key.as_str()).collect();
  assert_eq!(keys, ["claude-gpt:5h", "claude-gpt:weekly", "gemini:5h", "gemini:weekly", "x:daily"]);
  let weekly = &readings[3];
  assert_eq!(weekly.window_minutes, Some(7 * 24 * 60));
  assert_eq!(weekly.used_percent.round(), 90.0);
  assert!(weekly.resets_at.is_some());
  assert_eq!(readings[0].used_percent, 0.0);
  assert_eq!(readings[0].resets_at, None, "balde cheio (e virada em 1970)");
  assert_eq!(readings[2].resets_at, None, "balde cheio: a virada anda com o relógio");
  assert_eq!((readings[4].used_percent, readings[4].window_minutes), (50.0, Some(24 * 60)));
  assert_eq!(readings[4].resets_at, None, "virada em 1970 num balde em uso = sem virada conhecida");
  assert_eq!(window_label(&readings[1].window_key, readings[1].window_minutes), "7d claude-gpt");
  assert_eq!(statusline_text(&readings[2..4]), "5h gemini 0% · 7d gemini 90%");
  assert!(parse_antigravity_usage(&json!({"status": "SUCCESS", "response": "texto"})).is_empty());
}

#[test]
fn checks_agy_output() {
  let ok = check_agy_output("{\"status\":\"SUCCESS\",\"command\":{\"data\":{\"groups\":[]}}}\n").unwrap();
  assert!(ok.pointer("/command/data/groups").is_some());
  assert!(check_agy_output("{\"command\":{}}").is_ok(), "sem status: aceita");
  let error = check_agy_output("{\"status\":\"ERROR\",\"response\":\" faça login \"}").unwrap_err().to_string();
  assert_eq!(error, "o agy recusou o pedido (ERROR): faça login");
  let error = check_agy_output("Gemini Models	Weekly Limit Remaining	10%").unwrap_err().to_string();
  assert!(error.contains("não devolveu JSON"), "{error}");
}

#[test]
fn hidden_quotas_by_agent_or_window() {
  let db = Database::open_in_memory().unwrap();
  assert!(hidden(&db).unwrap().is_empty());
  let saved = set_hidden(&db, &["codex".into(), " antigravity|gemini:weekly ".into(), "codex".into(), "".into()]).unwrap();
  assert_eq!(saved, ["antigravity|gemini:weekly", "codex"]);
  let list = hidden(&db).unwrap();
  assert_eq!(list, saved);
  assert!(is_hidden(&list, CODEX, "primary"));
  assert!(is_hidden(&list, CODEX, "x:secondary"), "o agente inteiro inclui janelas novas");
  assert!(is_hidden(&list, ANTIGRAVITY, "gemini:weekly"));
  assert!(!is_hidden(&list, ANTIGRAVITY, "gemini:5h"));
  assert!(!is_hidden(&list, CLAUDE_CODE, "five_hour"));
  // `|` dentro da chave não confunde agente com janela.
  assert!(!is_hidden(&["antigravity|gemini".into()], ANTIGRAVITY, "gemini:weekly"));
  // Valor corrompido no banco: nada oculto, em vez de erro.
  db.set_meta(META_HIDDEN, "não é json").unwrap();
  assert!(hidden(&db).unwrap().is_empty());
  set_hidden(&db, &[]).unwrap();
  assert!(hidden(&db).unwrap().is_empty());
}

#[test]
fn records_only_changes_or_stale_repeats() {
  let db = Database::open_in_memory().unwrap();
  let reading = |used: f64| Reading { window_key: "five_hour".into(), used_percent: used, window_minutes: Some(300), resets_at: None };

  assert_eq!(record(&db, CLAUDE_CODE, &[reading(10.0)], at("2026-10-31 10:00:00")).unwrap(), 1);
  assert_eq!(record(&db, CLAUDE_CODE, &[reading(10.0)], at("2026-10-31 10:05:00")).unwrap(), 0);
  assert_eq!(record(&db, CLAUDE_CODE, &[reading(12.0)], at("2026-10-31 10:06:00")).unwrap(), 1);
  assert_eq!(record(&db, CLAUDE_CODE, &[reading(12.0)], at("2026-10-31 10:40:00")).unwrap(), 1);
  // Mesmo valor, outro agente: entra.
  assert_eq!(record(&db, CODEX, &[reading(12.0)], at("2026-10-31 10:41:00")).unwrap(), 1);

  assert_eq!(samples(&db, None).unwrap().len(), 4);
  assert_eq!(samples(&db, Some(at("2026-10-31 10:30:00"))).unwrap().len(), 2);
  let latest = latest(&db).unwrap();
  assert_eq!(latest.len(), 2);
  assert_eq!(latest.iter().find(|s| s.agent == CLAUDE_CODE).unwrap().sampled_at, "2026-10-31 10:40:00");
}

#[test]
fn sync_sends_new_samples_and_import_ignores_repeats() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let reading = |used: f64| Reading { window_key: "five_hour".into(), used_percent: used, window_minutes: Some(300), resets_at: None };
  let now = at("2026-10-31 12:00:00");
  record(&pc, CLAUDE_CODE, &[reading(10.0)], at("2026-09-01 10:00:00")).unwrap(); // antes dos 30 dias
  record(&pc, CLAUDE_CODE, &[reading(20.0)], at("2026-10-30 10:00:00")).unwrap();

  let first = samples_for_sync(&pc, None, now).unwrap();
  assert_eq!(first.len(), 1);
  import(phone.conn(), &first, now).unwrap();
  let since = latest_sampled_at(&phone).unwrap();
  assert_eq!(since.as_deref(), Some("2026-10-30 10:00:00"));

  record(&pc, CLAUDE_CODE, &[reading(30.0)], at("2026-10-31 11:00:00")).unwrap();
  let next = samples_for_sync(&pc, since.as_deref(), now).unwrap();
  assert_eq!(next.len(), 2); // a repetida (inclusive) e a nova
  import(phone.conn(), &next, now).unwrap();
  assert_eq!(samples(&phone, None).unwrap().len(), 2);
}

#[test]
fn prunes_old_samples() {
  let db = Database::open_in_memory().unwrap();
  let reading = |used: f64| Reading { window_key: "seven_day".into(), used_percent: used, window_minutes: None, resets_at: None };
  record(&db, CLAUDE_CODE, &[reading(1.0)], at("2026-01-01 00:00:00")).unwrap();
  record(&db, CLAUDE_CODE, &[reading(2.0)], at("2026-10-31 00:00:00")).unwrap();
  assert_eq!(samples(&db, None).unwrap().len(), 1);
}
