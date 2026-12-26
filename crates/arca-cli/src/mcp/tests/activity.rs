use super::*;

#[test]
fn calls_are_activity_and_link_tasks() {
  let server = server_with(|db| {
    user_task(db, "tarefa", None);
  });
  *server.cwd.lock().unwrap() = "c:/projeto".to_string();

  // Sem sessão de hooks, o servidor registra a própria sessão na primeira chamada.
  server.list_projects().unwrap();
  server.set_working_task(Parameters(SetWorkingTaskParams { id: Some(1) })).unwrap();
  {
    let db = server.db.lock().unwrap();
    let sessions = db.get_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert!(sessions[0].session_id.starts_with("mcp:claude-code:"));
    assert_eq!(sessions[0].state, SessionState::Working);
    assert_eq!(sessions[0].task_title.as_deref(), Some("tarefa"));
  }

  // Com uma sessão de hooks na mesma pasta, a atividade vai para ela.
  server.db.lock().unwrap().upsert_session("hook-1", "claude-code", None, "c:/projeto", SessionState::Waiting).unwrap();
  server.set_working_task(Parameters(SetWorkingTaskParams { id: Some(1) })).unwrap();
  let db = server.db.lock().unwrap();
  let hook = db.get_sessions().unwrap().into_iter().find(|s| s.session_id == "hook-1").unwrap();
  assert_eq!(hook.state, SessionState::Working);
  assert_eq!(hook.task_id, Some(1));
}

#[test]
fn list_marks_what_the_agent_can_modify() {
  let server = server_with(|db| {
    user_task(db, "do usuário", None);
  });
  server.add_task(Parameters(AddTaskParams {
    title: "minha".into(), project: None, due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap();

  let all: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: None, include_user_tasks: None, ready: None, limit: None,
  })).unwrap()).unwrap();
  let flags: Vec<(String, bool)> = all.as_array().unwrap().iter()
    .map(|t| (t["title"].as_str().unwrap().to_string(), t["can_modify"].as_bool().unwrap()))
    .collect();
  assert_eq!(flags, vec![("do usuário".into(), false), ("minha".into(), true)]);

  let only_agents: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: Some(StatusParam::Shelf), include_user_tasks: Some(false), ready: None, limit: None,
  })).unwrap()).unwrap();
  assert_eq!(only_agents.as_array().unwrap().len(), 1);
}

/// A escolha de ordem é visual: não pode mudar quais tarefas sobram depois do corte de `limit`.
#[test]
fn list_tasks_ignores_the_device_sort() {
  let server = server_with(|db| {
    for (title, day) in [("t0", 1), ("t1", 2), ("t2", 3)] {
      let id = user_task(db, title, None);
      db.conn().execute("UPDATE tasks SET created_at = ?1 WHERE task_id = ?2", (format!("2026-12-0{day} 09:00:00"), id)).unwrap();
    }
    db.set_task_sort(crate::persistence::TaskSort::Newest).unwrap();
  });
  let list: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: None, include_user_tasks: None, ready: None, limit: Some(2),
  })).unwrap()).unwrap();
  assert_eq!((&list[0]["title"], &list[1]["title"]), (&json!("t0"), &json!("t1")));
}
