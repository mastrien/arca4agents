use super::*;

#[test]
fn rejects_bad_text_and_cwd() {
  let server = server_with(|_| {});
  let add = |title: &str| server.add_task(Parameters(AddTaskParams {
    title: title.into(), project: None, due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  }));
  assert!(add("   ").is_err());
  assert!(add("duas\nlinhas").is_err());
  assert!(add(&"a".repeat(MAX_TITLE + 1)).unwrap_err().contains("máximo"));
  assert!(add(&"a".repeat(MAX_TITLE)).is_ok());

  for bad in ["", "relativo/pasta", "../x", "/a\u{0}b"] {
    let err = server.project_for_cwd(Parameters(ProjectForCwdParams { cwd: bad.into() })).unwrap_err();
    assert!(err.contains("cwd inválido"), "{bad}: {err}");
  }
  for good in ["/home/u/proj", "c:/proj", "C:\\proj", "\\\\server\\share"] {
    assert!(check_cwd(good).is_ok(), "{good}");
  }
}

#[test]
fn audit_log_records_successes_and_refusals() {
  let server = server_with(|db| {
    let p = db.add_project("arca", Policy::Own).unwrap();
    user_task(db, "do usuário", Some(p));
  });
  server.add_task(Parameters(AddTaskParams {
    title: "nova".into(), project: None, due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap();
  assert!(server.delete_task(Parameters(TaskIdParams { id: 1 })).is_err());
  server.suggest_change(Parameters(SuggestChangeParams {
    id: 1, action: SuggestActionParam::Done, to: None, title: None, due: None, daily: None, project: None,
    repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
  })).unwrap();
  server.list_projects().unwrap(); // leitura não entra na trilha

  let db = server.db.lock().unwrap();
  let log = db.get_agent_actions(Some("agent:claude-code"), 10).unwrap();
  let tools: Vec<(&str, bool)> = log.iter().rev().map(|a| (a.tool.as_str(), a.ok)).collect();
  assert_eq!(tools, vec![("add_task", true), ("delete_task", false), ("suggest_change", true)]);
  assert!(log[1].summary.contains("OWN"), "a recusa guarda o motivo: {}", log[1].summary);
  assert_eq!(log[1].task_id, Some(1));
}

#[test]
fn usage_limits_apply() {
  let server = server_with(|db| {
    for i in 0..DEFAULT_MAX_PENDING_SUGGESTIONS + 1 {
      user_task(db, &format!("t{i}"), None);
    }
  });
  let suggest = |id| server.suggest_change(Parameters(SuggestChangeParams {
    id, action: SuggestActionParam::Done, to: None, title: None, due: None, daily: None, project: None,
    repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
  }));
  for id in 1..=DEFAULT_MAX_PENDING_SUGGESTIONS {
    suggest(id).unwrap();
  }
  assert!(suggest(DEFAULT_MAX_PENDING_SUGGESTIONS + 1).unwrap_err().contains("sugestões pendentes"));

  let add = || server.add_task(Parameters(AddTaskParams {
    title: "x".into(), project: None, due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  }));
  for _ in 0..DEFAULT_MAX_TASKS_PER_HOUR {
    add().unwrap();
  }
  assert!(add().unwrap_err().contains("por hora"));
}

#[test]
fn list_tasks_is_limited() {
  let server = server_with(|db| {
    for i in 0..5 {
      user_task(db, &format!("t{i}"), None);
    }
  });
  let list: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: None, include_user_tasks: None, ready: None, limit: Some(2),
  })).unwrap()).unwrap();
  let items = list.as_array().unwrap();
  assert_eq!(items.len(), 3);
  assert_eq!(items[2], json!({ "truncated": true, "shown": 2, "total": 5 }));
}
