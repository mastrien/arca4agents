use super::*;

#[test]
fn suggestions_sync_both_ways() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let id = add(&pc, "Tarefa", None);
  let s = pc.add_suggestion(id, "agent:claude-code", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), Some("pronto")).unwrap();
  sync(&phone, &pc, &mut cursors);

  let on_phone = phone.get_suggestions(true).unwrap().remove(0);
  assert_eq!(on_phone.reason.as_deref(), Some("pronto"));
  crate::suggestions::approve(&phone, on_phone.id).unwrap();

  sync(&phone, &pc, &mut cursors);
  assert_eq!(pc.get_suggestion(s).unwrap().state, crate::persistence::SuggestionState::Approved);
  assert_eq!(pc.get_task(id).unwrap().status, Status::Done);
}

#[test]
fn rejection_reason_syncs_and_old_peers_still_parse() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let id = add(&pc, "Tarefa", None);
  let s = pc.add_suggestion(id, "agent:codex", crate::persistence::SuggestionAction::Delete, &serde_json::json!({}), None).unwrap();
  sync(&phone, &pc, &mut cursors);

  let on_phone = phone.get_suggestions(true).unwrap().remove(0);
  crate::suggestions::reject(&phone, on_phone.id, Some("ainda vou usar")).unwrap();
  sync(&phone, &pc, &mut cursors);
  let on_pc = pc.get_suggestion(s).unwrap();
  assert_eq!(on_pc.state, crate::persistence::SuggestionState::Rejected);
  assert_eq!(on_pc.rejection_reason.as_deref(), Some("ainda vou usar"));

  // Rejeitada antes de chegar ao outro aparelho: o motivo vai junto na primeira cópia (INSERT).
  let late = pc.add_suggestion(id, "agent:codex", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), None).unwrap();
  crate::suggestions::reject(&pc, late, Some("não está pronta")).unwrap();
  sync(&phone, &pc, &mut cursors);
  let copy = phone.get_suggestions(false).unwrap().into_iter().find(|x| x.rejection_reason.as_deref() == Some("não está pronta"));
  assert_eq!(copy.map(|x| x.state), Some(crate::persistence::SuggestionState::Rejected));

  // Sem motivo, o campo não vai no JSON; e um JSON sem ele (versão anterior) ainda é lido.
  let row: SuggestionRow = serde_json::from_str(r#"{"uuid":"u","task_uuid":"t","created_by":"agent:x","action":"DONE","payload":"{}",
    "reason":null,"state":"REJECTED","created_at":null,"resolved_at":null,"sync_clock":"c"}"#).unwrap();
  assert_eq!(row.rejection_reason, None);
  assert!(!serde_json::to_string(&row).unwrap().contains("rejection_reason"));
}
