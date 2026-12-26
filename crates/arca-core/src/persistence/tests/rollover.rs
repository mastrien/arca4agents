use super::*;

#[test]
fn rollover_archives_and_resets_dailies() {
  let db = Database::open_in_memory().unwrap();
  let daily = add(&db, "Ler 10 páginas", true);
  let once = add(&db, "Comprar café", false);
  let today_done = add(&db, "Feita hoje", false);
  let pending = add(&db, "Pendente", false);

  set_done_at(&db, daily, "2026-10-26 09:00:00");
  set_done_at(&db, once, "2026-10-27 18:30:00");
  set_done_at(&db, today_done, "2026-10-29 08:00:00");

  // Fim de semana sem usar: a virada só roda hoje, mas o histórico guarda o dia da conclusão.
  assert!(db.rollover_if_needed(d("2026-10-29")).unwrap());
  assert!(!db.rollover_if_needed(d("2026-10-29")).unwrap());

  let daily_task = db.get_task(daily).unwrap();
  assert_eq!(daily_task.status, Status::Cart);
  assert!(daily_task.done_at.is_none());
  assert!(db.get_task(once).is_err());
  assert_eq!(db.get_task(today_done).unwrap().status, Status::Done);
  assert_eq!(db.get_task(pending).unwrap().status, Status::Cart);

  let history = db.get_history().unwrap();
  let rows: Vec<(&str, &str)> = history.iter().map(|h| (h.title.as_str(), h.date.as_str())).collect();
  assert_eq!(rows, vec![("Ler 10 páginas", "2026-10-26 09:00:00"), ("Comprar café", "2026-10-27 18:30:00")]);
  assert_eq!(db.get_meta(META_LAST_ROLLOVER).unwrap().as_deref(), Some("2026-10-29"));
}

#[test]
fn status_snapshot_follows_every_task_write() {
  let db = Database::open_in_memory().unwrap();
  let today: String = db.conn().query_row("SELECT DATE('now', 'localtime')", [], |r| r.get(0)).unwrap();
  let snapshot = |db: &Database| db.get_status_snapshots().unwrap();

  // A migration já grava a foto de hoje, mesmo com o banco vazio.
  assert_eq!(snapshot(&db), vec![(today.clone(), 0, 0)]);

  let a = add(&db, "No carrinho", false);
  let b = add(&db, "Também", false);
  assert_eq!(snapshot(&db), vec![(today.clone(), 0, 2)]);

  db.change_task_status(a, Status::Shelf).unwrap();
  assert_eq!(snapshot(&db), vec![(today.clone(), 1, 1)]);

  db.change_task_status(b, Status::Done).unwrap();
  assert_eq!(snapshot(&db), vec![(today.clone(), 1, 0)]);

  db.delete_task(a).unwrap();
  assert_eq!(snapshot(&db), vec![(today.clone(), 0, 0)]);
}

#[test]
fn daily_streak_counts_consecutive_days_and_handles_edges() {
  let db = Database::open_in_memory().unwrap();
  let proj = db.add_project("saude", Policy::Own).unwrap();
  let daily = db.add_task(NewTask {
    title: "Correr", daily: true, status: Status::Cart, due_date: None, project_id: Some(proj), created_by: USER, ..Default::default()
  }).unwrap();
  let normal = add(&db, "Comum", false);
  let today = d("2026-12-19");

  let streak_of = |id: i64| -> u32 {
    let tasks = db.get_tasks(TaskFilter::default()).unwrap();
    db.daily_streaks(&tasks, today).unwrap().get(&id).copied().unwrap_or(0)
  };

  // Tarefa nova: 0. Não-diária: nunca tem streak.
  assert_eq!(streak_of(daily), 0);
  assert_eq!(streak_of(normal), 0);

  let task_uuid = db.get_task(daily).unwrap().uuid;
  let insert_hist = |title: &str, project_id: Option<i64>, date: &str, hist_uuid: &str| {
    db.conn().execute(
      "INSERT INTO task_history (task_history_title, task_history_is_daily, task_history_date,
          task_history_project_id, task_history_created_by, uuid)
        VALUES (?1, 1, ?2, ?3, 'user', ?4)",
      params![title, date, project_id, hist_uuid],
    ).unwrap();
  };

  // Ontem e anteontem no histórico via uuid determinístico (+ duplicata no mesmo dia).
  insert_hist("Correr", Some(proj), "2026-12-18 08:00:00", &format!("h:{task_uuid}:2026-12-18 08:00:00"));
  insert_hist("Correr", Some(proj), "2026-12-18 20:00:00", &format!("h:{task_uuid}:2026-12-18 20:00:00"));
  insert_hist("Correr", Some(proj), "2026-12-17 08:00:00", &format!("h:{task_uuid}:2026-12-17 08:00:00"));
  // Registro futuro deve ser ignorado.
  insert_hist("Correr", Some(proj), "2026-12-25 08:00:00", &format!("h:{task_uuid}:2026-12-25 08:00:00"));
  assert_eq!(streak_of(daily), 2);

  // Renomear a tarefa preserva a sequência via h:<uuid>:.
  db.edit_task(daily, TaskEdit { title: Some("Correr 5km"), ..Default::default() }).unwrap();
  assert_eq!(streak_of(daily), 2);

  // Concluir hoje incrementa para 3; reabrir volta para 2.
  set_done_at(&db, daily, "2026-12-19 09:00:00");
  assert_eq!(streak_of(daily), 3);
  db.change_task_status(daily, Status::Cart).unwrap();
  assert_eq!(streak_of(daily), 2);

  // Fallback legado (uuid sem prefixo `h:`) ligado por título e projeto.
  insert_hist("Correr 5km", Some(proj), "2026-12-16 07:30:00", "legacy-uuid-123");
  assert_eq!(streak_of(daily), 3);

  // Dia pulado quebra a sequência: só 2026-12-10 no histórico -> 0 pendente, 1 se concluir hoje.
  let gapped = db.add_task(NewTask {
    title: "Meditar", daily: true, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
  }).unwrap();
  let gapped_uuid = db.get_task(gapped).unwrap().uuid;
  insert_hist("Meditar", None, "2026-12-10 08:00:00", &format!("h:{gapped_uuid}:2026-12-10 08:00:00"));
  assert_eq!(streak_of(gapped), 0);
  set_done_at(&db, gapped, "2026-12-19 10:00:00");
  assert_eq!(streak_of(gapped), 1);
}

#[test]
fn rollover_advances_periodic_tasks_on_anchor_grid() {
  let db = Database::open_in_memory().unwrap();
  let anchor = d("2026-12-05");

  // Concluída no dia exato (2026-12-05) -> volta com prazo 2026-12-20 (+15d).
  let on_time = db.add_task(NewTask {
    title: "Trocar filtro", status: Status::Cart, due_date: Some(anchor), created_by: USER,
    repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
  }).unwrap();
  set_done_at(&db, on_time, "2026-12-05 10:00:00");

  // Concluída adiantada (2026-12-02, prazo 2026-12-05) -> próximo ciclo é 2026-12-20 (não 2026-12-17).
  let early = db.add_task(NewTask {
    title: "Limpar caixa", status: Status::Cart, due_date: Some(anchor), created_by: USER,
    repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
  }).unwrap();
  set_done_at(&db, early, "2026-12-02 10:00:00");

  // Concluída atrasada pulando múltiplos ciclos (prazo 2026-12-05, concluída 2026-12-22) -> 2027-01-04 (anchor + 30d).
  let late = db.add_task(NewTask {
    title: "Backup offline", status: Status::Cart, due_date: Some(anchor), created_by: USER,
    repeat_every_days: Some(15), repeat_anchor: Some(anchor), ..Default::default()
  }).unwrap();
  set_done_at(&db, late, "2026-12-22 18:00:00");

  // Conflito diária + periódica é recusado.
  assert!(db.add_task(NewTask {
    title: "Inválida", daily: true, created_by: USER, repeat_every_days: Some(7), ..Default::default()
  }).is_err());

  db.rollover_if_needed(d("2026-12-23")).unwrap();

  let t_on_time = db.get_task(on_time).unwrap();
  assert_eq!(t_on_time.status, Status::Cart);
  assert!(t_on_time.done_at.is_none());
  assert_eq!(t_on_time.due_date, Some(d("2026-12-20")));
  assert_eq!(t_on_time.repeat_anchor, Some(anchor));

  let t_early = db.get_task(early).unwrap();
  assert_eq!(t_early.due_date, Some(d("2026-12-20")));

  let t_late = db.get_task(late).unwrap();
  assert_eq!(t_late.due_date, Some(d("2027-01-04")));

  let history = db.get_history().unwrap();
  assert_eq!(history.len(), 3);
  assert!(history.iter().all(|h| h.repeat_every_days == Some(15)));
}

#[test]
fn rollover_keeps_notes_in_history_except_for_repeating_tasks() {
  let db = Database::open_in_memory().unwrap();
  let ids = [
    cart_task(&db, "simples", USER, false, None, Status::Cart),
    cart_task(&db, "diária", USER, true, None, Status::Cart),
    cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
  ];
  for id in ids {
    db.edit_task(id, TaskEdit { notes: Some(Some("a\nb")), ..Default::default() }).unwrap();
    db.edit_task(id, TaskEdit { title: Some("outro"), ..Default::default() }).unwrap();
    assert_eq!(db.get_task(id).unwrap().notes.as_deref(), Some("a\nb"), "editar o título mantém as notas");
    db.change_task_status(id, Status::Done).unwrap();
  }
  db.archive_done_before(crate::dates::today() + chrono::Duration::days(1)).unwrap();
  let history = db.get_history().unwrap();
  assert_eq!(history.len(), 3);
  for entry in &history {
    let repeats = entry.daily || entry.repeat_every_days.is_some();
    assert_eq!(entry.notes.as_deref(), (!repeats).then_some("a\nb"));
  }
  for id in &ids[1..] {
    assert_eq!(db.get_task(*id).unwrap().notes.as_deref(), Some("a\nb"), "a tarefa que volta mantém as notas");
  }
}
