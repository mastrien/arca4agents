use super::*;

#[test]
fn agent_actions_are_logged_counted_and_pruned() {
  let db = Database::open_in_memory().unwrap();
  db.log_agent_action("agent:claude-code", "add_task", Some(1), "criou", true).unwrap();
  db.log_agent_action("agent:claude-code", "add_task", None, "recusada", false).unwrap();
  db.log_agent_action("agent:outro", "add_task", Some(2), "criou", true).unwrap();

  assert_eq!(db.count_recent_agent_actions("agent:claude-code", "add_task").unwrap(), 1);
  assert_eq!(db.get_agent_actions(None, 10).unwrap().len(), 3);
  let mine = db.get_agent_actions(Some("agent:claude-code"), 10).unwrap();
  assert_eq!(mine.len(), 2);
  assert!(!mine[0].ok, "a mais recente vem primeiro");

  db.conn.execute("UPDATE agent_actions SET at = DATETIME('now', 'localtime', '-91 days') WHERE agent = 'agent:outro'", []).unwrap();
  db.log_agent_action("agent:claude-code", "done_task", Some(1), "x", true).unwrap();
  assert_eq!(db.get_agent_actions(None, 10).unwrap().len(), 3, "o registro de 91 dias foi apagado");
}

#[test]
fn hooks_keep_the_session_task_link() {
  let db = Database::open_in_memory().unwrap();
  let id = add(&db, "Tarefa", false);
  db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Working).unwrap();
  db.upsert_session("mcp:claude-code:1", "claude-code", None, "c:/x", SessionState::Working).unwrap();

  assert_eq!(db.find_open_session("claude-code", "c:/x").unwrap().as_deref(), Some("s1"));
  assert_eq!(db.find_open_session("claude-code", "c:/y").unwrap(), None);

  db.set_session_task("s1", Some(id)).unwrap();
  db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Waiting).unwrap();
  let session = db.get_sessions().unwrap().into_iter().find(|s| s.session_id == "s1").unwrap();
  assert_eq!(session.task_title.as_deref(), Some("Tarefa"));

  db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Ended).unwrap();
  assert_eq!(db.find_open_session("claude-code", "c:/x").unwrap(), None);
  assert!(db.set_session_task("nao-existe", None).is_err());
}

#[test]
fn suggestions_are_listed_and_resolved() {
  let db = Database::open_in_memory().unwrap();
  let id = add(&db, "Tarefa", false);
  let s = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Move, &serde_json::json!({"to": "SHELF"}), Some("parada")).unwrap();
  assert_eq!(db.count_pending_suggestions().unwrap(), 1);
  assert_eq!(db.get_suggestion(s).unwrap().payload["to"], "SHELF");

  db.resolve_suggestion(s, SuggestionState::Rejected, None).unwrap();
  assert_eq!(db.count_pending_suggestions().unwrap(), 0);
  assert!(db.get_suggestions(true).unwrap().is_empty());
  assert_eq!(db.get_suggestions(false).unwrap()[0].state, SuggestionState::Rejected);

  // Apagar a tarefa leva junto as sugestões dela.
  db.delete_task(id).unwrap();
  assert!(db.get_suggestions(false).unwrap().is_empty());
}

#[test]
fn session_upsert_updates_state() {
  let db = Database::open_in_memory().unwrap();
  db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Working).unwrap();
  db.upsert_session("s1", "claude-code", None, "c:/x", SessionState::Waiting).unwrap();
  let sessions = db.get_sessions().unwrap();
  assert_eq!(sessions.len(), 1);
  assert_eq!(sessions[0].state, SessionState::Waiting);
}
