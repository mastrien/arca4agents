use super::*;

#[test]
fn own_policy_protects_user_tasks() {
  let server = server_with(|db| {
    let p = db.add_project("arca", Policy::Own).unwrap();
    user_task(db, "do usuário", Some(p));
  });

  let err = server.done_task(Parameters(TaskIdParams { id: 1 })).unwrap_err();
  assert!(err.contains("criada pelo usuário; política OWN"), "{err}");
  assert!(server.delete_task(Parameters(TaskIdParams { id: 1 })).is_err());

  let added: Value = serde_json::from_str(&server.add_task(Parameters(AddTaskParams {
    title: "anotar para depois".into(), project: Some("arca".into()), due: Some("+3d".into()), status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap()).unwrap();
  assert_eq!(added["status"], "SHELF");
  assert_eq!(added["created_by"], "agent:claude-code");
  assert_eq!(added["due"], "em 3 dias");
  assert_eq!(added["can_modify"], true);

  let id = added["id"].as_i64().unwrap();
  assert!(server.move_task(Parameters(MoveTaskParams { id, to: PlaceParam::Cart })).is_ok());
  assert!(server.done_task(Parameters(TaskIdParams { id })).is_ok());
}

#[test]
fn notes_follow_the_title_policy_and_stay_out_of_lists_and_audit() {
  let server = server_with(|db| {
    let own = db.add_project("arca", Policy::Own).unwrap();
    let hidden = db.add_project("segredo", Policy::All).unwrap();
    db.set_project_private(hidden, true).unwrap();
    let id = user_task(db, "do usuário", Some(own));
    db.edit_task(id, TaskEdit { notes: Some(Some("texto do usuário")), ..Default::default() }).unwrap();
    user_task(db, "oculta", Some(hidden));
  });
  let add = |notes: &str| server.add_task(Parameters(AddTaskParams {
    title: "minha".into(), project: Some("arca".into()), due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: Some(notes.into()),
  }));
  let edit = |id: i64, notes: &str| server.edit_task(Parameters(EditTaskParams {
    id, title: None, due: None, daily: None, project: None, repeat_every_days: None, repeat_anchor: None,
    notes: Some(notes.into()),
  }));
  let get = |id: i64| server.get_task(Parameters(TaskIdParams { id }))
    .map(|text| serde_json::from_str::<Value>(&text).unwrap());

  let added: Value = serde_json::from_str(&add("SIGILO 1\n\tSIGILO 2").unwrap()).unwrap();
  let id = added["id"].as_i64().unwrap();
  assert_eq!(added["has_notes"], true);
  assert!(added.get("notes").is_none());
  assert_eq!(get(id).unwrap()["notes"], "SIGILO 1\n\tSIGILO 2");
  assert_eq!(get(1).unwrap()["notes"], "texto do usuário");

  // Escape de terminal e tamanho: recusados sem gravar.
  assert!(add("a\u{1b}[31m").unwrap_err().contains("caracteres de controle"));
  assert!(edit(id, &"á".repeat(4001)).unwrap_err().contains("4001"));
  assert!(edit(id, &"á".repeat(4000)).is_ok());
  assert!(edit(1, "SIGILO").unwrap_err().contains("suggest_change"), "mesma política do título");
  assert_eq!(get(1).unwrap()["notes"], "texto do usuário");

  // Tarefa oculta: igual a uma que não existe.
  assert_eq!(get(2).unwrap_err().replace("#2", "#99"), get(99).unwrap_err());

  let suggest = |notes: &str| server.suggest_change(Parameters(SuggestChangeParams {
    id: 1, action: SuggestActionParam::Edit, to: None, title: None, due: None, daily: None, project: None,
    repeat_every_days: None, repeat_anchor: None, notes: Some(notes.into()), reason: None,
  }));
  assert!(suggest("a\u{7}").is_err());
  suggest("SIGILO proposto").unwrap();
  suggest("none").unwrap();

  let list = server.list_tasks(Parameters(ListTasksParams { project: None, status: None, include_user_tasks: None, ready: None, limit: None })).unwrap();
  assert!(!list.contains("texto do usuário") && !list.contains("\"notes\""), "{list}");
  assert!(list.contains("\"has_notes\": true"));

  let cleared: Value = serde_json::from_str(&edit(id, "none").unwrap()).unwrap();
  assert_eq!(cleared["has_notes"], false);
  let db = server.db.lock().unwrap();
  let pending = db.get_suggestions(true).unwrap();
  assert!(pending.iter().any(|s| s.payload["notes"] == "SIGILO proposto"));
  assert!(pending.iter().any(|s| s.payload.get("notes") == Some(&Value::Null)));
  let log = format!("{:?}", db.get_agent_actions(None, 100).unwrap());
  assert!(log.contains("minha") && !log.contains("SIGILO"), "{log}");
}

#[test]
fn suggestions_go_to_the_user() {
  let server = server_with(|db| {
    let p = db.add_project("arca", Policy::Own).unwrap();
    user_task(db, "do usuário", Some(p));
  });

  let err = server.done_task(Parameters(TaskIdParams { id: 1 })).unwrap_err();
  assert!(err.contains("suggest_change"), "{err}");

  let created: Value = serde_json::from_str(&server.suggest_change(Parameters(SuggestChangeParams {
    id: 1, action: SuggestActionParam::Edit, to: None, title: None, due: Some("+3d".into()),
    daily: None, project: Some("none".into()), repeat_every_days: None, repeat_anchor: None, notes: None,
    reason: Some("prazo da banca".into()),
  })).unwrap()).unwrap();
  assert_eq!(created["state"], SuggestionState::Pending.as_str());
  assert!(created["summary"].as_str().unwrap().contains("sem projeto"));

  assert!(server.suggest_change(Parameters(SuggestChangeParams {
    id: 1, action: SuggestActionParam::Move, to: None, title: None, due: None, daily: None, project: None,
    repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
  })).is_err());

  assert!(server.suggest_change(Parameters(SuggestChangeParams {
    id: 1, action: SuggestActionParam::Edit, to: None, title: None, due: None, daily: Some(true), project: None,
    repeat_every_days: Some(7), repeat_anchor: None, notes: None, reason: None,
  })).is_err());

  let mine: Value = serde_json::from_str(&server.list_suggestions(Parameters(ListSuggestionsParams { only_pending: None })).unwrap()).unwrap();
  assert_eq!(mine.as_array().unwrap().len(), 1);
  assert_eq!(mine[0]["rejection_reason"], Value::Null);

  // O motivo da rejeição volta para o agente.
  let id = mine[0]["suggestion_id"].as_i64().unwrap();
  server.with_db(|db| crate::suggestions::reject(db, id, Some("a banca mudou a data"))).unwrap();
  let mine: Value = serde_json::from_str(&server.list_suggestions(Parameters(ListSuggestionsParams { only_pending: None })).unwrap()).unwrap();
  assert_eq!(mine[0]["state"], SuggestionState::Rejected.as_str());
  assert_eq!(mine[0]["rejection_reason"], "a banca mudou a data");
}

#[test]
fn none_policy_is_read_only() {
  let server = server_with(|db| {
    db.add_project("leitura", Policy::None).unwrap();
  });
  let err = server.add_task(Parameters(AddTaskParams {
    title: "x".into(), project: Some("leitura".into()), due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap_err();
  assert!(err.contains("NONE"), "{err}");
  assert!(server.list_tasks(Parameters(ListTasksParams { project: Some("leitura".into()), status: None, include_user_tasks: None, ready: None, limit: None })).is_ok());
}

#[test]
fn all_policy_allows_user_tasks_but_not_moving_them_out() {
  let server = server_with(|db| {
    let all = db.add_project("tudo", Policy::All).unwrap();
    db.add_project("protegido", Policy::None).unwrap();
    user_task(db, "do usuário", Some(all));
  });
  assert!(server.done_task(Parameters(TaskIdParams { id: 1 })).is_ok());
  let err = server.edit_task(Parameters(EditTaskParams {
    id: 1, title: None, due: None, daily: None, project: Some("protegido".into()),
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap_err();
  assert!(err.contains("NONE"), "{err}");
}

#[test]
fn all_policy_lets_agent_delete_only_its_own_tasks() {
  let server = server_with(|db| {
    let p = db.add_project("tudo", Policy::All).unwrap();
    user_task(db, "do usuário", Some(p));
  });
  let err = server.delete_task(Parameters(TaskIdParams { id: 1 })).unwrap_err();
  assert!(err.contains("só apaga as tarefas que ele mesmo criou") && err.contains("suggest_change"), "{err}");

  let added: Value = serde_json::from_str(&server.add_task(Parameters(AddTaskParams {
    title: "minha".into(), project: Some("tudo".into()), due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap()).unwrap();
  assert!(server.delete_task(Parameters(TaskIdParams { id: added["id"].as_i64().unwrap() })).is_ok());
}
