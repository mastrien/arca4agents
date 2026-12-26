use super::*;

#[test]
fn age_shows_only_where_it_helps_to_choose() {
  let db = Database::open_in_memory().unwrap();
  let add = |title: &str, input: TaskInput| add_task(&db, &TaskInput { title: title.into(), ..input }).unwrap();
  let cart = add("carrinho", TaskInput::default());
  let shelf = add("estante", TaskInput { status: Some("SHELF".into()), ..Default::default() });
  let done = add("feita", TaskInput { status: Some("DONE".into()), ..Default::default() });
  let daily = add("diária", TaskInput { daily: Some(true), ..Default::default() });
  let periodic = add("periódica", TaskInput { repeat_every_days: Some(15), ..Default::default() });
  let created = format!("{} 23:59:00", dates::today() - chrono::Duration::days(10));
  db.conn().execute("UPDATE tasks SET created_at = ?1", [&created]).unwrap();

  let board = board(&db, &BoardFilter::default()).unwrap();
  let find = |id: i64| board.shelf.iter().chain(&board.cart).chain(&board.done).find(|t| t.id == id).unwrap();
  for id in [cart, shelf] {
    assert_eq!(find(id).age_label.as_deref(), Some("há 10 dias"));
    let exact = find(id).created_label.as_deref().unwrap();
    assert!(exact.ends_with("23:59") && exact.len() == 16, "{exact}");
  }
  for id in [done, daily, periodic] {
    assert_eq!((&find(id).age_label, &find(id).created_label), (&None, &None), "#{id}");
  }
}

#[test]
fn edits_with_empty_strings_clear() {
  let db = Database::open_in_memory().unwrap();
  add_project(&db, "arca", "ALL").unwrap();
  let id = add_task(&db, &TaskInput { title: "x".into(), due: Some("+3d".into()), project: Some("arca".into()), ..Default::default() }).unwrap();
  edit_task(&db, id, &TaskChanges { due: Some(String::new()), project: Some(String::new()), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert_eq!((task.due_date, task.project_id), (None, None));

  let project = db.project_id("arca").unwrap();
  edit_project(&db, project, &ProjectChanges { active_window: Some(15), policy: Some("NONE".into()), ..Default::default() }).unwrap();
  assert_eq!(db.get_project(project).unwrap().active_window, Some(15));
  edit_project(&db, project, &ProjectChanges { active_window: Some(0), ..Default::default() }).unwrap();
  assert_eq!(db.get_project(project).unwrap().active_window, None);
}

#[test]
fn periodic_tasks_lifecycle_and_next_repeat_date() {
  let db = Database::open_in_memory().unwrap();
  let today = dates::today();
  let start = today + chrono::Duration::days(4);

  // Conflito diária + periódica.
  assert!(add_task(&db, &TaskInput {
    title: "Conflito".into(),
    daily: Some(true),
    repeat_every_days: Some(15),
    ..Default::default()
  }).is_err());

  // Criação com intervalo 15 dias começando em today + 4.
  let id = add_task(&db, &TaskInput {
    title: "Trocar filtro".into(),
    repeat_every_days: Some(15),
    repeat_anchor: Some(start.to_string()),
    ..Default::default()
  }).unwrap();

  let b = board(&db, &BoardFilter::default()).unwrap();
  assert_eq!(b.cart[0].repeat_every_days, Some(15));
  assert_eq!(b.cart[0].repeat_anchor.as_deref(), Some(start.to_string().as_str()));
  assert_eq!(b.cart[0].repeat_label.as_deref(), Some("a cada 15 dias"));
  assert_eq!(b.cart[0].due_date.as_deref(), Some(start.to_string().as_str()));
  assert!(b.cart[0].next_repeat_date.is_none());
  // Também aparece em upcoming_soon quando está nos próximos 7 dias.
  assert!(b.upcoming_soon.iter().any(|i| i.kind == UpcomingKind::Task && i.id == id));

  // Editar título preserva periodicidade.
  edit_task(&db, id, &TaskChanges { title: Some("Trocar filtro da cozinha".into()), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert_eq!(task.repeat_every_days, Some(15));
  assert_eq!(task.repeat_anchor, Some(start));

  // Concluir hoje mostra next_repeat_date = start + 15 dias (ciclo seguinte ao vencimento futuro).
  move_task(&db, id, "DONE").unwrap();
  let b = board(&db, &BoardFilter::default()).unwrap();
  let expected_next = format_short_date(start + chrono::Duration::days(15), today);
  assert_eq!(b.done[0].next_repeat_date.as_deref(), Some(expected_next.as_str()));

  // Conflito na edição também é recusado.
  assert!(edit_task(&db, id, &TaskChanges { daily: Some(true), repeat_every_days: Some(7), ..Default::default() }).is_err());

  // Trocar para diária limpa periodicidade.
  edit_task(&db, id, &TaskChanges { daily: Some(true), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert!(task.daily);
  assert_eq!((task.repeat_every_days, task.repeat_anchor), (None, None));

  // Voltar para periódica desliga diária.
  edit_task(&db, id, &TaskChanges { repeat_every_days: Some(7), repeat_anchor: Some("+2d".into()), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert!(!task.daily);
  assert_eq!(task.repeat_every_days, Some(7));
  assert_eq!(task.repeat_anchor, Some(today + chrono::Duration::days(2)));

  // Desativar com 0 limpa periodicidade.
  edit_task(&db, id, &TaskChanges { repeat_every_days: Some(0), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert_eq!((task.repeat_every_days, task.repeat_anchor), (None, None));
}

#[test]
fn notes_reach_the_apps_through_board_suggestions_and_history() {
  let db = Database::open_in_memory().unwrap();
  // Um controle invisível colado pelo usuário sai do texto em vez de recusar tudo.
  let id = add_task(&db, &TaskInput { title: "t".into(), notes: Some("a\r\n\u{0}b".into()), ..Default::default() }).unwrap();
  let on_card = || board(&db, &BoardFilter::default()).unwrap().cart[0].notes.clone();
  assert_eq!(on_card().as_deref(), Some("a\nb"));
  edit_task(&db, id, &TaskChanges { title: Some("u".into()), ..Default::default() }).unwrap();
  assert_eq!(on_card().as_deref(), Some("a\nb"), "campo ausente não muda");
  edit_task(&db, id, &TaskChanges { notes: Some(String::new()), ..Default::default() }).unwrap();
  assert_eq!(on_card(), None);
  edit_task(&db, id, &TaskChanges { notes: Some("c\u{7}\nd".into()), ..Default::default() }).unwrap();
  assert_eq!(on_card().as_deref(), Some("c\nd"));

  let payload = serde_json::json!({ "notes": "proposta\ninteira" });
  db.add_suggestion(id, "agent:claude", crate::persistence::SuggestionAction::Edit, &payload, None).unwrap();
  let suggestion = board(&db, &BoardFilter::default()).unwrap().suggestions.remove(0);
  assert_eq!((suggestion.summary.as_str(), suggestion.notes.as_deref()), ("editar (notas novas)", Some("proposta\ninteira")));

  db.change_task_status(id, Status::Done).unwrap();
  db.archive_done_before(dates::today() + chrono::Duration::days(1)).unwrap();
  assert_eq!(history(&db).unwrap()[0].notes.as_deref(), Some("c\nd"));
}

#[test]
fn edits_change_only_the_listed_blockers() {
  let db = Database::open_in_memory().unwrap();
  let project = db.add_project("arca", Policy::Own).unwrap();
  let add = |title: &str, project_id| db.add_task(NewTask { title, status: Status::Cart, created_by: USER, project_id, ..Default::default() }).unwrap();
  let (a, b, c, d) = (add("a", Some(project)), add("b", None), add("c", Some(project)), add("d", None));
  let ids: Vec<i64> = blocker_options(&db, a).unwrap().iter().map(|o| o.id).collect();
  assert_eq!(ids, [c, b, d], "as do mesmo projeto vêm antes");

  edit_task(&db, a, &TaskChanges { add_blockers: vec![b, c], ..Default::default() }).unwrap();
  // Ligada por um agente enquanto a edição estava aberta: fica. Repetir ou tirar o que não há não é erro.
  db.link_tasks(a, d, "agent:codex").unwrap();
  edit_task(&db, a, &TaskChanges { add_blockers: vec![c], remove_blockers: vec![b], ..Default::default() }).unwrap();
  edit_task(&db, a, &TaskChanges { remove_blockers: vec![b], ..Default::default() }).unwrap();
  move_task(&db, c, "DONE").unwrap();

  let board = board(&db, &BoardFilter { project: Some("arca".into()), ..Default::default() }).unwrap();
  let view = &board.cart[0];
  assert_eq!(view.blockers.iter().map(|b| (b.id, b.done)).collect::<Vec<_>>(), [(c, true), (d, false)]);
  assert_eq!(view.blocked_label.as_deref(), Some(format!("bloqueada por #{d}").as_str()), "mesmo com {d} fora do filtro");

  // Uma ligação recusada não deixa a edição pela metade.
  let bad = TaskChanges { title: Some("novo".into()), add_blockers: vec![a], ..Default::default() };
  assert!(edit_task(&db, d, &bad).is_err());
  assert_eq!(db.get_task(d).unwrap().title, "d");
  move_task(&db, a, "DONE").unwrap();
  let done = super::board(&db, &BoardFilter::default()).unwrap().done;
  assert!(done.iter().all(|t| t.blocked_label.is_none()));
}
