use super::*;

#[test]
fn private_projects_are_completely_invisible_and_non_enumerable_via_mcp() {
  let mut priv_task_id = 0;
  let mut priv_decision_id = 0;
  let mut pub_task_id = 0;
  let server = server_with(|db| {
    let pub_p = db.add_project("publico", Policy::All).unwrap();
    let priv_p = db.add_project_with_privacy("sigilo", Policy::All, true).unwrap();
    db.link_folder(pub_p, &paths::normalize("/workspace/publico").unwrap()).unwrap();
    db.link_folder(priv_p, &paths::normalize("/workspace/sigilo").unwrap()).unwrap();
    pub_task_id = user_task(db, "tarefa publica", Some(pub_p));
    priv_task_id = user_task(db, "tarefa secreta", Some(priv_p));
    priv_decision_id = db.create_decision(&NewDecision {
      title: "Decisão secreta",
      context: None,
      kind: DecisionKind::Approval,
      allow_multiple: false,
      options: vec![],
      project_id: Some(priv_p),
      task_id: Some(priv_task_id),
      created_by: "agent:claude-code",
      attachments: vec![],
    }).unwrap();
  });

  // list_projects omite completamente projetos privados.
  let projects: Value = serde_json::from_str(&server.list_projects().unwrap()).unwrap();
  let names: Vec<&str> = projects.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
  assert_eq!(names, vec!["publico"]);

  // Controle positivo: project_for_cwd em pasta de projeto público resolve normalmente.
  let cwd_pub: Value = serde_json::from_str(&server.project_for_cwd(Parameters(ProjectForCwdParams {
    cwd: "/workspace/publico".into(),
  })).unwrap()).unwrap();
  assert_eq!(cwd_pub["project"]["name"].as_str(), Some("publico"));

  // project_for_cwd em pasta de projeto privado não vaza existência nem nome.
  let cwd_priv: Value = serde_json::from_str(&server.project_for_cwd(Parameters(ProjectForCwdParams {
    cwd: "/workspace/sigilo".into(),
  })).unwrap()).unwrap();
  assert!(cwd_priv["project"].is_null());
  assert_eq!(cwd_priv["policy"], "OWN");

  // report_activity em pasta de projeto privado retorna project: null.
  let act: Value = serde_json::from_str(&server.report_activity(Parameters(ReportActivityParams {
    state: StateParam::Working,
    cwd: Some("/workspace/sigilo".into()),
  })).unwrap()).unwrap();
  assert!(act["project"].is_null());

  // list_tasks sem filtro omite tarefas de projetos privados.
  let all_tasks: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: None, include_user_tasks: None, ready: None, limit: None,
  })).unwrap()).unwrap();
  assert_eq!(all_tasks.as_array().unwrap().len(), 1);
  assert_eq!(all_tasks[0]["id"], pub_task_id);

  // Zero oracle: filtrar/criar/editar/sugerir em projeto privado dá erro idêntico a projeto inexistente.
  let missing_proj_err = server.list_tasks(Parameters(ListTasksParams {
    project: Some("naoexiste".into()), status: None, include_user_tasks: None, ready: None, limit: None,
  })).unwrap_err();
  let priv_proj_err = server.list_tasks(Parameters(ListTasksParams {
    project: Some("sigilo".into()), status: None, include_user_tasks: None, ready: None, limit: None,
  })).unwrap_err();
  assert_eq!(priv_proj_err.replace("sigilo", "X"), missing_proj_err.replace("naoexiste", "X"));

  assert_eq!(
    server.add_task(Parameters(AddTaskParams {
      title: "t".into(), project: Some("sigilo".into()), due: None, status: None, daily: None,
      repeat_every_days: None, repeat_anchor: None, notes: None,
    })).unwrap_err().replace("sigilo", "X"),
    missing_proj_err.replace("naoexiste", "X"),
  );

  assert_eq!(
    server.edit_task(Parameters(EditTaskParams {
      id: pub_task_id, title: None, due: None, daily: None, project: Some("sigilo".into()),
      repeat_every_days: None, repeat_anchor: None, notes: None,
    })).unwrap_err().replace("sigilo", "X"),
    missing_proj_err.replace("naoexiste", "X"),
  );

  assert_eq!(
    server.suggest_change(Parameters(SuggestChangeParams {
      id: pub_task_id, action: SuggestActionParam::Edit, to: None, title: None, due: None, daily: None,
      project: Some("sigilo".into()), repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
    })).unwrap_err().replace("sigilo", "X"),
    missing_proj_err.replace("naoexiste", "X"),
  );

  // Zero oracle para tarefas de projeto privado (mesmo em Policy::All!).
  let missing_task_err = server.done_task(Parameters(TaskIdParams { id: 9999 })).unwrap_err();
  for err in [
    server.edit_task(Parameters(EditTaskParams {
      id: priv_task_id, title: Some("x".into()), due: None, daily: None, project: None,
      repeat_every_days: None, repeat_anchor: None, notes: None,
    })).unwrap_err(),
    server.move_task(Parameters(MoveTaskParams { id: priv_task_id, to: PlaceParam::Shelf })).unwrap_err(),
    server.done_task(Parameters(TaskIdParams { id: priv_task_id })).unwrap_err(),
    server.delete_task(Parameters(TaskIdParams { id: priv_task_id })).unwrap_err(),
    server.set_working_task(Parameters(SetWorkingTaskParams { id: Some(priv_task_id) })).unwrap_err(),
    server.suggest_change(Parameters(SuggestChangeParams {
      id: priv_task_id, action: SuggestActionParam::Done, to: None, title: None, due: None, daily: None,
      project: None, repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
    })).unwrap_err(),
  ] {
    assert_eq!(err.replace(&priv_task_id.to_string(), "N"), missing_task_err.replace("9999", "N"));
  }

  // Decisões de projeto privado invisíveis e sem oracle.
  let list_dec: Value = serde_json::from_str(&server.list_decisions(Parameters(ListDecisionsParams {
    project: None, only_pending: None, include_all_agents: Some(true),
  })).unwrap()).unwrap();
  assert!(list_dec.as_array().unwrap().is_empty());

  let missing_dec_err = server.get_decision(Parameters(DecisionIdParams { id: 9999 })).unwrap_err();
  assert_eq!(
    server.get_decision(Parameters(DecisionIdParams { id: priv_decision_id })).unwrap_err()
      .replace(&priv_decision_id.to_string(), "N"),
    missing_dec_err.replace("9999", "N"),
  );
  assert_eq!(
    server.cancel_decision(Parameters(DecisionIdParams { id: priv_decision_id })).unwrap_err()
      .replace(&priv_decision_id.to_string(), "N"),
    missing_dec_err.replace("9999", "N"),
  );

  // request_decision com projeto privado falha como inexistente; com cwd privado sem projeto explícito
  // não anexa ao projeto privado (cria sem projeto quando private_default = false).
  assert_eq!(
    server.register_decision(Parameters(RequestDecisionParams {
      title: "x".into(), context: None, kind: Some(DecisionKindParam::Approval), allow_multiple: None,
      options: None, project: Some("sigilo".into()), task_id: None, attachments: None, wait: None,
    })).unwrap_err().replace("sigilo", "X"),
    missing_proj_err.replace("naoexiste", "X"),
  );
  let inferred: Value = serde_json::from_str(&server.register_decision(Parameters(RequestDecisionParams {
    title: "Sem vazar sigilo".into(), context: None, kind: Some(DecisionKindParam::Approval), allow_multiple: None,
    options: None, project: None, task_id: None, attachments: None, wait: None,
  })).unwrap()).unwrap();
  assert!(inferred["project"].is_null());

  // Privacidade retroativa: sugestão e decisão em projeto que vira privado somem imediatamente.
  server.suggest_change(Parameters(SuggestChangeParams {
    id: pub_task_id, action: SuggestActionParam::Done, to: None, title: None, due: None, daily: None,
    project: None, repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
  })).unwrap();
  let pub_dec: Value = serde_json::from_str(&server.register_decision(Parameters(RequestDecisionParams {
    title: "Vai virar privada".into(), context: None, kind: Some(DecisionKindParam::Approval), allow_multiple: None,
    options: None, project: Some("publico".into()), task_id: None, attachments: None, wait: None,
  })).unwrap()).unwrap();
  let pub_dec_id = pub_dec["id"].as_i64().unwrap();
  {
    let db = server.db.lock().unwrap();
    let pub_pid = db.project_id("publico").unwrap();
    db.set_project_private(pub_pid, true).unwrap();
  }
  let sugs: Value = serde_json::from_str(&server.list_suggestions(Parameters(ListSuggestionsParams {
    only_pending: None,
  })).unwrap()).unwrap();
  assert!(sugs.as_array().unwrap().is_empty());
  assert!(server.get_decision(Parameters(DecisionIdParams { id: pub_dec_id })).is_err());
}

#[test]
fn private_by_default_hides_unassigned_tasks_and_decisions_while_keeping_public_projects() {
  let mut unassigned_task = 0;
  let mut pub_task = 0;
  let mut unassigned_dec = 0;
  let server = server_with(|db| {
    let pub_p = db.add_project("aberto", Policy::All).unwrap();
    unassigned_task = user_task(db, "pessoal solta", None);
    pub_task = user_task(db, "aberta", Some(pub_p));
    unassigned_dec = db.create_decision(&NewDecision {
      title: "Decisão solta",
      context: None,
      kind: DecisionKind::Approval,
      allow_multiple: false,
      options: vec![],
      project_id: None,
      task_id: None,
      created_by: "agent:claude-code",
      attachments: vec![],
    }).unwrap();
    db.set_private_by_default(true).unwrap();
  });

  // project_for_cwd sem projeto informa política PRIVATE.
  let cwd_info: Value = serde_json::from_str(&server.project_for_cwd(Parameters(ProjectForCwdParams {
    cwd: "/qualquer/lugar".into(),
  })).unwrap()).unwrap();
  assert!(cwd_info["project"].is_null());
  assert_eq!(cwd_info["policy"], "PRIVATE");

  // list_tasks mostra apenas a tarefa do projeto público.
  let tasks: Value = serde_json::from_str(&server.list_tasks(Parameters(ListTasksParams {
    project: None, status: None, include_user_tasks: None, ready: None, limit: None,
  })).unwrap()).unwrap();
  assert_eq!(tasks.as_array().unwrap().len(), 1);
  assert_eq!(tasks[0]["id"], pub_task);

  // Tarefa sem projeto é inacessível e sem oracle.
  let missing_err = server.done_task(Parameters(TaskIdParams { id: 9999 })).unwrap_err();
  assert_eq!(
    server.done_task(Parameters(TaskIdParams { id: unassigned_task })).unwrap_err()
      .replace(&unassigned_task.to_string(), "N"),
    missing_err.replace("9999", "N"),
  );
  assert_eq!(
    server.set_working_task(Parameters(SetWorkingTaskParams { id: Some(unassigned_task) })).unwrap_err()
      .replace(&unassigned_task.to_string(), "N"),
    missing_err.replace("9999", "N"),
  );

  // Criar/mover/sugerir sem projeto é bloqueado; em projeto público funciona normalmente.
  assert!(server.add_task(Parameters(AddTaskParams {
    title: "sem proj".into(), project: None, due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap_err().contains("privadas"));
  assert!(server.edit_task(Parameters(EditTaskParams {
    id: pub_task, title: None, due: None, daily: None, project: Some("none".into()),
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).unwrap_err().contains("privadas"));
  assert!(server.suggest_change(Parameters(SuggestChangeParams {
    id: pub_task, action: SuggestActionParam::Edit, to: None, title: None, due: None, daily: None,
    project: Some("none".into()), repeat_every_days: None, repeat_anchor: None, notes: None, reason: None,
  })).unwrap_err().contains("privadas"));

  assert!(server.add_task(Parameters(AddTaskParams {
    title: "em aberto".into(), project: Some("aberto".into()), due: None, status: None, daily: None,
    repeat_every_days: None, repeat_anchor: None, notes: None,
  })).is_ok());

  // Decisões sem projeto ficam invisíveis e criação sem projeto é bloqueada.
  assert!(server.get_decision(Parameters(DecisionIdParams { id: unassigned_dec })).is_err());
  assert!(server.cancel_decision(Parameters(DecisionIdParams { id: unassigned_dec })).is_err());
  let decs: Value = serde_json::from_str(&server.list_decisions(Parameters(ListDecisionsParams {
    project: None, only_pending: None, include_all_agents: Some(true),
  })).unwrap()).unwrap();
  assert!(decs.as_array().unwrap().is_empty());
  assert!(server.register_decision(Parameters(RequestDecisionParams {
    title: "Sem proj".into(), context: None, kind: Some(DecisionKindParam::Approval), allow_multiple: None,
    options: None, project: None, task_id: None, attachments: None, wait: None,
  })).unwrap_err().contains("privadas"));

  // Em projeto público, request_decision funciona.
  assert!(server.register_decision(Parameters(RequestDecisionParams {
    title: "No aberto".into(), context: None, kind: Some(DecisionKindParam::Approval), allow_multiple: None,
    options: None, project: Some("aberto".into()), task_id: None, attachments: None, wait: None,
  })).is_ok());
}

#[test]
fn private_side_channels_are_closed_for_sessions_suggestions_and_task_linked_decisions() {
  let mut pub_task_id = 0;
  let mut target_pid = 0;
  let mut cross_decision_id = 0;
  let server = server_with(|db| {
    let pub_p = db.add_project("publico", Policy::Own).unwrap();
    target_pid = db.add_project("destino", Policy::Own).unwrap();
    let priv_p = db.add_project_with_privacy("sigilo", Policy::All, true).unwrap();
    let pub_a = paths::normalize("/workspace/pub-a").unwrap();
    let pub_b = paths::normalize("/workspace/pub-b").unwrap();
    let priv_a = paths::normalize("/workspace/priv-a").unwrap();
    let priv_b = paths::normalize("/workspace/priv-b").unwrap();
    db.link_folder(pub_p, &pub_a).unwrap();
    db.link_folder(pub_p, &pub_b).unwrap();
    db.link_folder(priv_p, &priv_a).unwrap();
    db.link_folder(priv_p, &priv_b).unwrap();
    // Sessão de hook aberta na primeira pasta de cada projeto (público e privado).
    db.upsert_session("hook-pub", "claude-code", Some(pub_p), &pub_a, SessionState::Waiting).unwrap();
    db.upsert_session("hook-priv", "claude-code", Some(priv_p), &priv_a, SessionState::Waiting).unwrap();

    pub_task_id = user_task(db, "tarefa publica", Some(pub_p));
    let priv_task_id = user_task(db, "tarefa secreta", Some(priv_p));

    // Decisão em projeto público (com private_default = false), mas vinculada a uma tarefa privada.
    cross_decision_id = db.create_decision(&NewDecision {
      title: "Decisão ligada a tarefa privada",
      context: None,
      kind: DecisionKind::Approval,
      allow_multiple: false,
      options: vec![],
      project_id: Some(pub_p),
      task_id: Some(priv_task_id),
      created_by: "agent:claude-code",
      attachments: vec![],
    }).unwrap();
  });

  // 1. Controle positivo: em projeto público, reutiliza a sessão de hook de outra pasta do mesmo projeto;
  //    em projeto privado, activity_session NÃO reutiliza sessão de hook em outra pasta do mesmo projeto.
  let act_pub: Value = serde_json::from_str(&server.report_activity(Parameters(ReportActivityParams {
    state: StateParam::Working,
    cwd: Some("/workspace/pub-b".into()),
  })).unwrap()).unwrap();
  assert_eq!(act_pub["session_id"].as_str(), Some("hook-pub"));
  assert_eq!(act_pub["project"].as_str(), Some("publico"));

  let act: Value = serde_json::from_str(&server.report_activity(Parameters(ReportActivityParams {
    state: StateParam::Working,
    cwd: Some("/workspace/priv-b".into()),
  })).unwrap()).unwrap();
  assert_ne!(act["session_id"].as_str(), Some("hook-priv"));
  assert!(act["session_id"].as_str().unwrap().starts_with("mcp:claude-code:"));
  assert!(act["project"].is_null());

  // 2. list_suggestions oculta sugestão em tarefa pública cujo projeto de destino virou privado.
  server.suggest_change(Parameters(SuggestChangeParams {
    id: pub_task_id,
    action: SuggestActionParam::Edit,
    to: None,
    title: None,
    due: None,
    daily: None,
    project: Some("destino".into()),
    repeat_every_days: None,
    repeat_anchor: None, notes: None,
    reason: None,
  })).unwrap();
  let before: Value = serde_json::from_str(&server.list_suggestions(Parameters(ListSuggestionsParams {
    only_pending: None,
  })).unwrap()).unwrap();
  assert_eq!(before.as_array().unwrap().len(), 1);
  {
    let db = server.db.lock().unwrap();
    db.set_project_private(target_pid, true).unwrap();
  }
  let after: Value = serde_json::from_str(&server.list_suggestions(Parameters(ListSuggestionsParams {
    only_pending: None,
  })).unwrap()).unwrap();
  assert!(after.as_array().unwrap().is_empty());

  // 3. Decisão em projeto público vinculada a tarefa privada é invisível e sem oracle.
  let list_dec: Value = serde_json::from_str(&server.list_decisions(Parameters(ListDecisionsParams {
    project: Some("publico".into()),
    only_pending: None,
    include_all_agents: Some(true),
  })).unwrap()).unwrap();
  assert!(list_dec.as_array().unwrap().is_empty());
  let missing_dec_err = server.get_decision(Parameters(DecisionIdParams { id: 9999 })).unwrap_err();
  assert_eq!(
    server.get_decision(Parameters(DecisionIdParams { id: cross_decision_id })).unwrap_err()
      .replace(&cross_decision_id.to_string(), "N"),
    missing_dec_err.replace("9999", "N"),
  );
  assert_eq!(
    server.cancel_decision(Parameters(DecisionIdParams { id: cross_decision_id })).unwrap_err()
      .replace(&cross_decision_id.to_string(), "N"),
    missing_dec_err.replace("9999", "N"),
  );
}
