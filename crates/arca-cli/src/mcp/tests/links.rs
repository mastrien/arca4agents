use super::*;

fn json_of(result: ToolResult) -> Value {
  serde_json::from_str(&result.unwrap()).unwrap()
}

fn ids_of(result: ToolResult) -> Vec<(i64, Vec<i64>)> {
  json_of(result).as_array().unwrap().iter().filter(|t| t.get("id").is_some()).map(|t| (
    t["id"].as_i64().unwrap(),
    t["blocked_by"].as_array().unwrap().iter().map(|b| b.as_i64().unwrap()).collect(),
  )).collect()
}

fn list(server: &ArcaServer, ready: Option<bool>, status: Option<StatusParam>, limit: Option<usize>) -> ToolResult {
  server.list_tasks(Parameters(ListTasksParams { project: None, status, include_user_tasks: None, ready, limit }))
}

#[test]
fn ready_lists_only_what_can_be_done_now() {
  let server = server_with(|db| {
    let project = db.add_project("arca", Policy::All).unwrap();
    for title in ["a", "b", "c"] {
      user_task(db, title, Some(project));
    }
  });
  let link = |id, blocked_by| server.link_tasks(Parameters(LinkTasksParams { id, blocked_by }));
  assert_eq!(json_of(link(1, 2))["blocked_by"], json!([2]));
  link(2, 3).unwrap();
  assert!(link(3, 1).unwrap_err().contains("ciclo"));
  assert_eq!(ids_of(list(&server, None, None, None)), [(1, vec![2]), (2, vec![3]), (3, vec![])]);
  // O filtro vem antes do corte: a única pronta é a última.
  let page = json_of(list(&server, Some(true), None, Some(1)));
  assert_eq!(page.as_array().unwrap().len(), 1, "sem aviso de corte: {page}");
  assert_eq!(page[0]["id"], 3);

  assert_eq!(json_of(server.done_task(Parameters(TaskIdParams { id: 3 })))["blocked_by"], json!([]));
  assert_eq!(ids_of(list(&server, Some(true), None, None)), [(2, vec![])], "a concluída não está pronta");
  assert!(ids_of(list(&server, Some(true), Some(StatusParam::Done), None)).is_empty());
  server.move_task(Parameters(MoveTaskParams { id: 3, to: PlaceParam::Shelf })).unwrap();
  assert_eq!(ids_of(list(&server, Some(true), None, None)), [(3, vec![])]);
  assert_eq!(json_of(server.get_task(Parameters(TaskIdParams { id: 2 })))["blocked_by"], json!([3]));

  let unlinked = server.unlink_tasks(Parameters(LinkTasksParams { id: 2, blocked_by: 3 }));
  assert_eq!(json_of(unlinked)["blocked_by"], json!([]));
  assert!(server.unlink_tasks(Parameters(LinkTasksParams { id: 2, blocked_by: 3 })).is_err());
  let db = server.db.lock().unwrap();
  let log: Vec<_> = db.get_agent_actions(None, 20).unwrap().into_iter()
    .filter(|a| a.tool.contains("link")).map(|a| (a.tool, a.task_id, a.ok)).collect();
  assert_eq!(log, [
    ("unlink_tasks".into(), Some(2), false), ("unlink_tasks".into(), Some(2), true), ("link_tasks".into(), Some(3), false),
    ("link_tasks".into(), Some(2), true), ("link_tasks".into(), Some(1), true),
  ]);
}

#[test]
fn linking_needs_permission_on_both_tasks() {
  let server = server_with(|db| {
    user_task(db, "do usuário", None);
    for title in ["minha", "minha também"] {
      db.add_task(NewTask { title, created_by: "agent:claude-code", ..Default::default() }).unwrap();
    }
    let locked = db.add_project("travado", Policy::None).unwrap();
    user_task(db, "só leitura", Some(locked));
    db.link_tasks(1, 2, "user").unwrap();
    db.link_tasks(3, 1, "user").unwrap();
  });
  let p = |id, blocked_by| Parameters(LinkTasksParams { id, blocked_by });
  server.link_tasks(p(2, 3)).unwrap_err(); // fecharia um ciclo
  for (id, blocker) in [(2, 1), (1, 2), (2, 4), (4, 2)] {
    let error = server.link_tasks(p(id, blocker)).unwrap_err();
    assert!(error.contains("política"), "{error}");
  }
  for (id, blocker) in [(1, 2), (3, 1)] {
    assert!(server.unlink_tasks(p(id, blocker)).unwrap_err().contains("política"));
  }
  server.link_tasks(p(3, 2)).unwrap();
  let db = server.db.lock().unwrap();
  assert_eq!(db.blockers().unwrap()[&3].len(), 2);
}

#[test]
fn hidden_blockers_never_show_up() {
  let server = server_with(|db| {
    let public = db.add_project("aberto", Policy::All).unwrap();
    let secret = db.add_project("segredo", Policy::All).unwrap();
    db.set_project_private(secret, true).unwrap();
    user_task(db, "visível", Some(public)); // 1
    user_task(db, "oculta", Some(secret)); // 2
    user_task(db, "sem projeto", None); // 3
    user_task(db, "outra visível", Some(public)); // 4
    db.set_private_by_default(true).unwrap();
    db.link_tasks(1, 2, "user").unwrap();
    db.link_tasks(1, 3, "user").unwrap();
    db.link_tasks(2, 4, "user").unwrap();
  });
  // Bloqueada só pelo que o agente não vê: aparece como pronta.
  assert_eq!(ids_of(list(&server, Some(true), None, None)), [(1, vec![]), (4, vec![])]);
  let p = |id, blocked_by| Parameters(LinkTasksParams { id, blocked_by });
  let replies = [
    list(&server, None, None, None), server.get_task(Parameters(TaskIdParams { id: 1 })),
    server.link_tasks(p(1, 4)), server.unlink_tasks(p(1, 4)), server.done_task(Parameters(TaskIdParams { id: 1 })),
  ].map(|r| json_of(r).to_string());
  for reply in &replies {
    assert!(!reply.contains("oculta") && !reply.contains("sem projeto") && !reply.contains("[2") && !reply.contains("[3"), "{reply}");
  }
  // Uma tarefa oculta responde igual a uma que não existe.
  for hidden in [2, 3] {
    for (call, ghost) in [(p(1, hidden), p(1, 99)), (p(hidden, 1), p(99, 1))] {
      let error = server.link_tasks(call).unwrap_err();
      assert_eq!(error.replace(&hidden.to_string(), "99"), server.link_tasks(ghost).unwrap_err());
    }
    let error = server.unlink_tasks(p(1, hidden)).unwrap_err();
    assert_eq!(error, format!("Tarefa #{hidden} não encontrada"));
  }
  // O ciclo só existe por uma tarefa oculta: a recusa não fala em ciclo nem em dependência, porque o
  // agente vê as duas tarefas sem nenhuma ligação entre elas.
  let error = server.link_tasks(p(4, 1)).unwrap_err();
  assert_eq!(error, "Não foi possível ligar a tarefa #4 à #1");
  // Com um caminho visível, o motivo continua claro.
  server.db.lock().unwrap().link_tasks(1, 4, "user").unwrap();
  let error = server.link_tasks(p(4, 1)).unwrap_err();
  assert!(error.contains("ciclo") && !error.contains("#2"), "{error}");
}
