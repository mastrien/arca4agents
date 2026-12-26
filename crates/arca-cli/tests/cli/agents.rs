use arca::persistence::SuggestionAction;
use serde_json::json;

use crate::sandbox::{Sandbox, assert_has, assert_lacks};

#[test]
fn hook_pings_feed_the_agents_panel() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["agents"]), &["Nenhuma sessão de agente registrada"]);
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["project", "link", "casa"]);
  arca.ok(&["add", "Pintar"]);
  let hook = json!({ "session_id": "0123456789", "cwd": arca.dir(), "hook_event_name": "UserPromptSubmit" }).to_string();
  assert_eq!(arca.ok_with_input(&["ping", "--agent", "claude-code", "--task", "1"], &hook), "");
  assert_has(&arca.ok(&["agents"]), &["casa", "claude-code 01234567", "trabalhando", "em #1 Pintar"]);

  arca.ok(&["ping", "--agent", "claude-code", "--session", "0123456789", "--state", "waiting"]);
  assert_has(&arca.ok(&["agents"]), &["esperando você"]);
  arca.ok(&["ping", "--agent", "claude-code", "--session", "0123456789", "--state", "ended"]);
  assert_has(&arca.ok(&["agents", "--all"]), &["encerrada"]);
}

/// Um hook com entrada inválida não pode quebrar o agente: sai com sucesso, sem stdout, e registra.
#[test]
fn a_broken_hook_only_writes_to_the_log() {
  let arca = Sandbox::new();
  assert_eq!(arca.ok_with_input(&["ping", "--agent", "codex"], "não é json"), "");
  assert_eq!(arca.ok_with_input(&["context", "--agent", "codex"], "não é json"), "");
  assert_eq!(arca.ok_with_input(&["usage", "statusline"], "não é json"), "\n");
  let log = std::fs::read_to_string(arca.dir().join("ping-errors.log")).unwrap();
  assert_has(&log, &["ping: stdin do hook não é JSON válido", "context: stdin do hook não é JSON válido", "statusline: "]);
}

#[test]
fn suggestions_are_approved_or_rejected_once() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["suggestions"]), &["Nenhuma sugestão pendente"]);
  arca.ok(&["add", "Pintar"]);
  let db = arca.database();
  db.add_suggestion(1, "agent:codex", SuggestionAction::Edit, &json!({ "title": "Pintar a sala" }), None).unwrap();
  db.add_suggestion(1, "agent:codex", SuggestionAction::Delete, &json!({}), Some("duplicada")).unwrap();
  assert_has(&arca.ok(&["list"]), &["2 sugestões de agentes pendentes: arca suggestions"]);
  assert_has(&arca.ok(&["suggestions"]), &["[1] codex propõe", "[2] codex propõe", "motivo: duplicada"]);

  assert_has(&arca.ok(&["approve", "1"]), &["Aprovada:"]);
  assert_has(&arca.ok(&["reject", "2", "-m", "não é duplicada"]), &["Rejeitada:"]);
  assert_has(&arca.ok(&["show", "1"]), &["Pintar a sala"]);
  assert_has(&arca.fails(&["approve", "2"]), &["A sugestão [2] já foi resolvida"]);
  assert_lacks(&arca.ok(&["suggestions"]), &["[1]", "[2]"]);
  assert_has(&arca.ok(&["suggestions", "--all"]), &["aprovada", "rejeitada porque: não é duplicada"]);
}

#[test]
fn the_log_filters_by_agent() {
  let arca = Sandbox::new();
  assert_has(&arca.ok(&["log"]), &["Nenhuma ação de agente registrada"]);
  let db = arca.database();
  db.log_agent_action("agent:codex", "add_task", Some(7), "criou a tarefa", true).unwrap();
  db.log_agent_action("agent:claude-code", "delete_task", None, "tentou apagar", false).unwrap();
  assert_has(&arca.ok(&["log"]), &["codex add_task #7 criou a tarefa  ok", "claude-code delete_task tentou apagar  recusada"]);
  assert_lacks(&arca.ok(&["log", "--agent", "codex"]), &["claude-code"]);
}
