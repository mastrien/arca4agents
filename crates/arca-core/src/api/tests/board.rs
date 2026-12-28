use super::*;

#[test]
fn board_groups_and_humanizes() {
  let db = Database::open_in_memory().unwrap();
  add_project(&db, "arca", "OWN").unwrap();
  add_task(&db, &TaskInput { title: "Hoje".into(), due: Some("hoje".into()), project: Some("arca".into()), ..Default::default() }).unwrap();
  let shelf = add_task(&db, &TaskInput { title: "Depois".into(), status: Some("SHELF".into()), ..Default::default() }).unwrap();
  assert!(add_task(&db, &TaskInput { title: "  ".into(), ..Default::default() }).is_err());

  move_task(&db, shelf, "DONE").unwrap();
  let board = board(&db, &BoardFilter::default()).unwrap();
  assert_eq!(board.cart[0].due_label.as_deref(), Some("hoje"));
  assert_eq!(board.cart[0].due_state, Some(DueState::Today));
  assert_eq!(board.done[0].title, "Depois");
  assert_eq!(board.projects[0].cart, 1);

  let only_arca = super::board(&db, &BoardFilter { project: Some("arca".into()), authors: None }).unwrap();
  assert!(only_arca.done.is_empty());
}

#[test]
fn board_order_and_positions_follow_the_choice() {
  let db = Database::open_in_memory().unwrap();
  let add = |title: &str, day: u32, status: &str| {
    let id = add_task(&db, &TaskInput { title: title.into(), status: Some(status.into()), ..Default::default() }).unwrap();
    db.conn().execute("UPDATE tasks SET created_at = ?1 WHERE task_id = ?2", rusqlite::params![format!("2026-12-{day:02} 09:00:00"), id]).unwrap();
  };
  add("c", 3, "CART");
  add("feita 2", 2, "DONE");
  add("a", 1, "CART");
  add("feita 1", 1, "DONE");
  let view = |sort: &str, authors: Option<&str>| {
    assert_eq!(set_task_sort(&db, sort).unwrap(), sort);
    let b = board(&db, &BoardFilter { project: None, authors: authors.map(Into::into) }).unwrap();
    assert_eq!(b.task_sort, sort);
    assert_eq!(b.done.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["feita 2", "feita 1"]);
    b.cart.into_iter().map(|t| (t.title, t.position)).collect::<Vec<_>>()
  };
  // As concluídas ocupam posições no `arca list`.
  assert_eq!(view("oldest", None), [("a".to_string(), Some(0)), ("c".to_string(), Some(3))]);
  assert_eq!(view("newest", None), [("c".to_string(), Some(0)), ("a".to_string(), Some(2))]);
  assert_eq!(view("newest", Some("all")), [("c".to_string(), None), ("a".to_string(), None)]);
  assert!(set_task_sort(&db, "urgência").is_err());
}

#[test]
fn board_marks_expired_tasks_and_auto_return_counts_them() {
  let db = Database::open_in_memory().unwrap();
  let id = db.add_task(NewTask { title: "t", status: Status::Cart, created_by: USER, ..Default::default() }).unwrap();
  db.conn().execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime', '-6 days')", []).unwrap();
  let marks = || {
    let b = board(&db, &BoardFilter::default()).unwrap();
    (b.cart[0].expired_label.clone(), b.cart_lifetime, b.cart_auto_return)
  };
  assert_eq!(marks(), (None, None, false));
  set_cart_lifetime(&db, Some(5)).unwrap();
  assert_eq!(set_cart_auto_return(&db, true).unwrap().unwrap(), "1 tarefa já passou do prazo e volta à estante na próxima virada do dia.");
  assert_eq!(marks(), (Some("há 6 dias no carrinho".into()), Some(5), true));
  keep_task(&db, id).unwrap();
  assert_eq!(set_cart_auto_return(&db, true).unwrap().unwrap(), "Nenhuma tarefa passou do prazo por enquanto.");
  assert_eq!(set_cart_auto_return(&db, false).unwrap(), None);
  assert_eq!(marks(), (None, Some(5), false));
}

#[test]
fn board_cart_count_ignores_the_filters() {
  let db = Database::open_in_memory().unwrap();
  let project = add_project(&db, "arca", "OWN").unwrap();
  for project_id in [Some(project), None, None] {
    db.add_task(NewTask { title: "t", status: Status::Cart, created_by: USER, project_id, ..Default::default() }).unwrap();
  }
  let usage = |project: Option<&str>, authors: Option<&str>| {
    let b = board(&db, &BoardFilter { project: project.map(Into::into), authors: authors.map(Into::into) }).unwrap();
    (b.cart.len(), b.cart_count, b.cart_limit)
  };
  assert_eq!(usage(None, None), (3, 3, None));
  set_cart_limit(&db, Some(2)).unwrap();
  assert_eq!(usage(Some("arca"), None), (1, 3, Some(2)));
  assert_eq!(usage(None, Some("agents")), (0, 3, Some(2)));

  let entered = db.get_tasks(TaskFilter::default()).unwrap()[2].id;
  let overflow = cart_overflow(&db, entered).unwrap().unwrap();
  assert_eq!(overflow.message, "Carrinho com 3 tarefas, e o limite é 2.");
  assert_ne!(overflow.task_id, entered);
}

#[test]
fn board_places_dailies_first_and_includes_streak() {
  let db = Database::open_in_memory().unwrap();
  let normal_cart = add_task(&db, &TaskInput { title: "Comum cart".into(), ..Default::default() }).unwrap();
  let daily_cart = add_task(&db, &TaskInput { title: "Diária cart".into(), daily: Some(true), ..Default::default() }).unwrap();
  let normal_shelf = add_task(&db, &TaskInput { title: "Comum shelf".into(), status: Some("SHELF".into()), ..Default::default() }).unwrap();
  let daily_shelf = add_task(&db, &TaskInput { title: "Diária shelf".into(), daily: Some(true), status: Some("SHELF".into()), ..Default::default() }).unwrap();
  let normal_done = add_task(&db, &TaskInput { title: "Comum done".into(), ..Default::default() }).unwrap();
  let daily_done = add_task(&db, &TaskInput { title: "Diária done".into(), daily: Some(true), ..Default::default() }).unwrap();
  move_task(&db, normal_done, "DONE").unwrap();
  move_task(&db, daily_done, "DONE").unwrap();

  let today = dates::today();
  let yesterday = (today - chrono::Duration::days(1)).format(dates::DATE_FORMAT).to_string();
  let daily_cart_uuid = db.get_task(daily_cart).unwrap().uuid;
  db.conn().execute(
    "INSERT INTO task_history (task_history_title, task_history_is_daily, task_history_date, task_history_created_by, uuid)
      VALUES ('Diária cart', 1, ?1, 'user', ?2)",
    rusqlite::params![format!("{yesterday} 09:00:00"), format!("h:{daily_cart_uuid}:{yesterday} 09:00:00")],
  ).unwrap();

  let b = board(&db, &BoardFilter::default()).unwrap();
  assert_eq!(b.cart.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_cart, normal_cart]);
  assert_eq!(b.shelf.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_shelf, normal_shelf]);
  assert_eq!(b.done.iter().map(|t| t.id).collect::<Vec<_>>(), vec![daily_done, normal_done]);
  assert_eq!(b.cart[0].streak, 1);
  assert_eq!(b.cart[1].streak, 0);
  assert_eq!(b.done[0].streak, 1);
  assert_eq!(b.done[1].streak, 0);
}

#[test]
fn session_view_marks_recent_and_older_than_seven_days() {
  let db = Database::open_in_memory().unwrap();
  db.upsert_session("s1", "claude-code", None, "/x", crate::persistence::SessionState::Working).unwrap();
  let mut recent = db.get_sessions().unwrap().remove(0);
  recent.last_seen_at = "2026-03-31 12:00:00".into();

  let mut older = recent.clone();
  older.session_id = "s2".into();
  older.last_seen_at = "2026-03-20 12:00:00".into();

  let now = dates::parse_datetime("2026-04-01 12:00:00").unwrap();
  let window = ActiveWindow { forced: None, default: 10 };
  assert!(session_view(&recent, now, window).is_recent);
  assert!(!session_view(&older, now, window).is_recent);
}

#[test]
fn board_suggestions_follow_the_project_filter() {
  let db = Database::open_in_memory().unwrap();
  let arca = db.add_project("arca", crate::persistence::Policy::Own).unwrap();
  db.add_project("outro", crate::persistence::Policy::Own).unwrap();
  let new = |title, project| db.add_task(crate::persistence::NewTask {
    title, daily: false, status: Status::Shelf, due_date: None, project_id: project, created_by: USER, ..Default::default()
  }).unwrap();
  let in_arca = new("na arca", Some(arca));
  let loose = new("sem projeto", None);
  for task in [in_arca, loose] {
    db.add_suggestion(task, "agent:claude", crate::persistence::SuggestionAction::Done, &serde_json::json!({}), None).unwrap();
  }
  let titles = |project: Option<&str>| board(&db, &BoardFilter { project: project.map(str::to_string), authors: None }).unwrap()
    .suggestions.into_iter().map(|s| s.task_title).collect::<Vec<_>>();
  assert_eq!(titles(None), ["na arca", "sem projeto"]);
  assert_eq!(titles(Some("arca")), ["na arca"]);
  assert!(titles(Some("outro")).is_empty());
}

#[test]
fn board_says_which_suggestions_enter_the_cart() {
  use crate::persistence::SuggestionAction::{Done, Move};
  let db = Database::open_in_memory().unwrap();
  let task = db.add_task(crate::persistence::NewTask { title: "x", status: Status::Shelf, created_by: USER, ..Default::default() }).unwrap();
  for (action, payload) in [(Move, r#"{"to":"CART"}"#), (Move, r#"{"to":"SHELF"}"#), (Done, "{}")] {
    db.add_suggestion(task, "agent:claude", action, &serde_json::from_str(payload).unwrap(), None).unwrap();
  }
  let suggestions = board(&db, &BoardFilter::default()).unwrap().suggestions;
  assert_eq!(suggestions.iter().map(|s| (s.summary.as_str(), s.enters_cart)).collect::<Vec<_>>(), [
    ("mover para o carrinho", true), ("mover para a estante", false), ("concluir", false),
  ]);
}

#[test]
fn review_shows_the_agent_and_hides_the_notice() {
  let db = Database::open_in_memory().unwrap();
  let id = db.add_task(NewTask { title: "t", status: Status::Shelf, created_by: "agent:claude", notes: Some("n"), ..Default::default() }).unwrap();
  let old = dates::now() - chrono::Duration::days(42);
  db.conn().execute("UPDATE tasks SET updated_at = ?1", [old.format("%Y-%m-%d %H:%M:%S").to_string()]).unwrap();
  let notice = || { let b = board(&db, &BoardFilter::default()).unwrap(); (b.review_count, b.review_weeks) };
  assert_eq!(notice(), (1, 4), "conta mesmo fora do filtro");
  let items = start_review(&db).unwrap();
  assert_eq!((items[0].task.id, items[0].task.agent.as_deref(), items[0].task.notes.as_deref()), (id, Some("claude"), Some("n")));
  assert_eq!(items[0].idle_label, "sem mudança há 6 semanas");
  assert_eq!(notice(), (0, 4));
  keep_on_shelf(&db, id).unwrap();
  assert!(start_review(&db).unwrap().is_empty());
}
