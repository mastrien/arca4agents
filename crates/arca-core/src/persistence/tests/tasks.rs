use super::*;

#[test]
fn status_changes_keep_done_at_consistent() {
  let db = Database::open_in_memory().unwrap();
  let id = add(&db, "Tarefa", false);

  db.change_task_status(id, Status::Done).unwrap();
  let first = db.get_task(id).unwrap().done_at;
  assert!(first.is_some());

  db.conn().execute("UPDATE tasks SET done_at = '2026-01-01 00:00:00' WHERE task_id = ?1", params![id]).unwrap();
  db.change_task_status(id, Status::Done).unwrap();
  assert_eq!(db.get_task(id).unwrap().done_at.as_deref(), Some("2026-01-01 00:00:00"));

  db.change_task_status(id, Status::Shelf).unwrap();
  assert!(db.get_task(id).unwrap().done_at.is_none());

  assert!(db.change_task_status(999, Status::Done).is_err());
}

#[test]
fn edit_sets_and_clears_due_and_project() {
  let db = Database::open_in_memory().unwrap();
  let project = db.add_project("arca", Policy::Own).unwrap();
  let id = add(&db, "Tarefa", false);

  db.edit_task(id, TaskEdit { due_date: Some(Some(d("2026-11-05"))), project_id: Some(Some(project)), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert_eq!(task.due_date, Some(d("2026-11-05")));
  assert_eq!(task.project_name.as_deref(), Some("arca"));

  db.edit_task(id, TaskEdit { title: Some("Novo título"), ..Default::default() }).unwrap();
  let task = db.get_task(id).unwrap();
  assert_eq!(task.title, "Novo título");
  assert_eq!(task.due_date, Some(d("2026-11-05")));

  db.edit_task(id, TaskEdit { due_date: Some(None), ..Default::default() }).unwrap();
  assert_eq!(db.get_task(id).unwrap().due_date, None);
}

#[test]
fn filters_by_author() {
  let db = Database::open_in_memory().unwrap();
  add(&db, "do usuário", false);
  db.add_task(NewTask {
    title: "do agente", daily: false, status: Status::Shelf, due_date: None, project_id: None, created_by: "agent:claude-code", ..Default::default()
  }).unwrap();

  let titles = |authors| -> Vec<String> {
    db.get_tasks(TaskFilter { project_id: None, authors }).unwrap().into_iter().map(|t| t.title).collect()
  };
  assert_eq!(titles(Authors::User), vec!["do usuário"]);
  assert_eq!(titles(Authors::Agents), vec!["do agente"]);
  assert_eq!(titles(Authors::All), vec!["do usuário", "do agente"]);
}

#[test]
fn dailies_are_ordered_first_in_get_tasks() {
  let db = Database::open_in_memory().unwrap();
  let first = add(&db, "Comum 1", false);
  let daily_a = add(&db, "Diária A", true);
  let second = add(&db, "Comum 2", false);
  let daily_b = add(&db, "Diária B", true);

  let ids: Vec<i64> = db.get_tasks(TaskFilter::default()).unwrap().into_iter().map(|t| t.id).collect();
  assert_eq!(ids, vec![daily_a, daily_b, first, second]);
}

#[test]
fn sorted_tasks_follow_the_device_choice() {
  let db = Database::open_in_memory().unwrap();
  // (título, criação, prazo, diária), na ordem dos ids: como chegariam pela sincronização.
  for (title, created, due, daily) in [
    ("nova", "2026-12-20", None, false),
    ("antiga", "2026-12-01", Some("2026-12-30"), false),
    ("meio-a", "2026-12-10", Some("2026-12-24"), false),
    ("meio-b", "2026-12-10", Some("2026-12-24"), false),
    ("diária", "2026-12-15", None, true),
  ] {
    let id = add(&db, title, daily);
    db.conn().execute(
      "UPDATE tasks SET created_at = ?1 || ' 09:00:00', due_date = ?2 WHERE task_id = ?3", params![created, due, id],
    ).unwrap();
  }
  let titles = |tasks: Vec<Task>| tasks.into_iter().map(|t| t.title).collect::<Vec<_>>();
  let sorted = || titles(db.get_tasks_sorted(TaskFilter::default()).unwrap());

  assert_eq!(db.task_sort().unwrap(), TaskSort::Oldest);
  let oldest = ["diária", "antiga", "meio-a", "meio-b", "nova"];
  assert_eq!(sorted(), oldest);
  db.set_task_sort(TaskSort::Newest).unwrap();
  assert_eq!(sorted(), ["diária", "nova", "meio-a", "meio-b", "antiga"]);
  db.set_task_sort(TaskSort::Due).unwrap();
  assert_eq!(sorted(), ["diária", "meio-a", "meio-b", "antiga", "nova"]);

  // A ordem fixa (MCP) ignora a escolha, e um valor inválido volta ao padrão.
  assert_eq!(titles(db.get_tasks(TaskFilter::default()).unwrap()), ["diária", "nova", "antiga", "meio-a", "meio-b"]);
  db.set_meta(META_TASK_SORT, "urgência").unwrap();
  assert_eq!(sorted(), oldest);
}

#[test]
fn notes_accept_lines_and_refuse_control_characters() {
  assert_eq!(clean_notes("\r\n  a\r\n\tb \n\n").unwrap().as_deref(), Some("  a\n\tb"));
  assert_eq!(clean_notes(" \n\t ").unwrap(), None);
  for bad in ["a\u{1b}[31m", "a\0", "a\u{9b}b", "a\u{7f}"] {
    assert!(clean_notes(bad).is_err(), "{bad:?}");
  }
  assert!(clean_notes(&"é".repeat(MAX_TASK_NOTES)).is_ok(), "conta caracteres, não bytes");
  assert!(clean_notes(&"é".repeat(MAX_TASK_NOTES + 1)).is_err());
}
