use super::*;

#[test]
fn cart_limit_counts_only_the_users_plain_tasks() {
  let db = Database::open_in_memory().unwrap();
  cart_task(&db, "conta", USER, false, None, Status::Cart);
  cart_task(&db, "estante", USER, false, None, Status::Shelf);
  cart_task(&db, "feita", USER, false, None, Status::Done);
  cart_task(&db, "diária", USER, true, None, Status::Cart);
  cart_task(&db, "periódica", USER, false, Some(3), Status::Cart);
  cart_task(&db, "agente", "agent:claude", false, None, Status::Cart);
  assert_eq!(db.cart_usage().unwrap(), CartUsage { count: 1, limit: None });

  for bad in [0, 100, -1] {
    assert!(db.set_cart_limit(Some(bad)).is_err());
  }
  for good in [1, 99] {
    db.set_cart_limit(Some(good)).unwrap();
    assert_eq!(db.cart_limit().unwrap(), Some(good));
  }
  db.set_cart_limit(None).unwrap();
  assert_eq!(db.cart_limit().unwrap(), None);
}

#[test]
fn cart_overflow_suggests_the_oldest_other_task() {
  let db = Database::open_in_memory().unwrap();
  let agent = cart_task(&db, "agente", "agent:claude", false, None, Status::Cart);
  let daily = cart_task(&db, "diária", USER, true, None, Status::Cart);
  let newer = cart_task(&db, "nova", USER, false, None, Status::Cart);
  let oldest = cart_task(&db, "antiga", USER, false, None, Status::Cart);
  db.conn().execute("UPDATE tasks SET created_at = '2020-01-01 10:00:00' WHERE task_id = ?1", params![oldest]).unwrap();

  assert_eq!(db.cart_overflow(newer).unwrap(), None, "sem limite");
  db.set_cart_limit(Some(2)).unwrap();
  assert_eq!(db.cart_overflow(newer).unwrap(), None, "no limite, ainda cabe");

  db.set_cart_limit(Some(1)).unwrap();
  let suggested = |id| db.cart_overflow(id).unwrap().map(|(usage, id, title)| (usage.count, id, title));
  assert_eq!(suggested(newer), Some((2, oldest, "antiga".into())));
  // Nunca sugere devolver a que acabou de entrar.
  assert_eq!(suggested(oldest), Some((2, newer, "nova".into())));
  // Com mais de uma candidata, vale a data de criação, não a ordem de id.
  let middle = cart_task(&db, "do meio", USER, false, None, Status::Cart);
  db.conn().execute("UPDATE tasks SET created_at = '2021-01-01 10:00:00' WHERE task_id = ?1", params![middle]).unwrap();
  assert_eq!(suggested(newer), Some((3, oldest, "antiga".into())));
  assert_eq!(suggested(oldest), Some((3, middle, "do meio".into())));
  // Diárias e tarefas de agentes não contam, então a entrada delas não avisa.
  assert_eq!((suggested(daily), suggested(agent)), (None, None));
}

#[test]
fn carted_at_changes_only_when_leaving_or_returning_to_the_shelf() {
  let db = Database::open_in_memory().unwrap();
  let old = "2020-01-01 10:00:00";
  let shelf = cart_task(&db, "estante", USER, false, None, Status::Shelf);
  assert_eq!(carted(&db, shelf), None);
  let id = cart_task(&db, "carrinho", USER, false, None, Status::Cart);
  assert!(carted(&db, id).is_some());

  set_carted(&db, id, Some(old));
  db.edit_task(id, TaskEdit { title: Some("outro"), due_date: Some(Some(day("2026-01-01"))), ..Default::default() }).unwrap();
  db.change_task_status(id, Status::Done).unwrap();
  db.change_task_status(id, Status::Cart).unwrap();
  db.change_task_status(id, Status::Cart).unwrap();
  assert_eq!(carted(&db, id).as_deref(), Some(old), "editar, concluir e reabrir não contam");

  db.change_task_status(id, Status::Shelf).unwrap();
  assert_eq!(carted(&db, id), None);
  db.change_task_status(id, Status::Cart).unwrap();
  assert!(carted(&db, id).unwrap().as_str() > old, "a volta da estante recomeça");

  // Concluir direto da estante e reabrir: a entrada é a conclusão, não a data da atualização.
  db.change_task_status(shelf, Status::Done).unwrap();
  db.change_task_status(shelf, Status::Cart).unwrap();
  assert!(carted(&db, shelf).is_some());
}

#[test]
fn undo_restores_the_original_entry() {
  let db = Database::open_in_memory().unwrap();
  let id = cart_task(&db, "t", USER, false, None, Status::Cart);
  for original in [Some("2020-01-01 10:00:00"), None] {
    set_carted(&db, id, original);
    db.change_task_status(id, Status::Shelf).unwrap();
    db.restore_task_status(id, Status::Cart, original).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!((task.status, task.carted_at.as_deref()), (Status::Cart, original));
  }
  db.restore_task_status(id, Status::Shelf, Some("2020-01-01 10:00:00")).unwrap();
  assert_eq!(carted(&db, id), None, "na estante não há data");
  assert!(db.restore_task_status(id, Status::Cart, Some("ontem")).is_err());
  assert_eq!(db.get_task(id).unwrap().status, Status::Shelf);
}

#[test]
fn tasks_expire_by_calendar_days() {
  let db = Database::open_in_memory().unwrap();
  db.set_meta(META_CARTED_AT_SINCE, "2026-12-16").unwrap();
  let id = cart_task(&db, "t", USER, false, None, Status::Cart);
  let label = |today: &str| {
    db.cart_lifetime().unwrap().and_then(|l| l.expired_label(&db.get_task(id).unwrap(), day(today)))
  };
  // Entrou na segunda à noite; com 5 dias, vence no sábado.
  set_carted(&db, id, Some("2026-12-14 23:59:00"));
  assert_eq!(label("2027-12-14"), None, "desligado");
  db.set_cart_lifetime(Some(5)).unwrap();
  assert_eq!(label("2026-12-18"), None);
  assert_eq!(label("2026-12-19").as_deref(), Some("há 5 dias no carrinho"));
  // Quem já estava no carrinho conta a partir da atualização.
  set_carted(&db, id, None);
  assert_eq!(label("2026-12-20"), None);
  assert_eq!(label("2026-12-21").as_deref(), Some("há 5 dias no carrinho"));
  db.set_cart_lifetime(Some(1)).unwrap();
  assert_eq!(label("2026-12-17").as_deref(), Some("há 1 dia no carrinho"));
  for status in [Status::Shelf, Status::Done] {
    db.change_task_status(id, status).unwrap();
    set_carted(&db, id, Some("2020-01-01 10:00:00"));
    assert_eq!(label("2026-12-30"), None);
  }

  for bad in [0, 366] {
    assert!(db.set_cart_lifetime(Some(bad)).is_err());
  }
  db.set_cart_lifetime(Some(365)).unwrap();
  assert_eq!(db.cart_lifetime().unwrap().unwrap().days, 365);
}

#[test]
fn keep_restarts_the_count_only_for_plain_cart_tasks() {
  let db = Database::open_in_memory().unwrap();
  let id = cart_task(&db, "t", USER, false, None, Status::Cart);
  set_carted(&db, id, Some("2020-01-01 10:00:00"));
  db.keep_in_cart(id).unwrap();
  assert!(carted(&db, id).unwrap().as_str() > "2026");
  for other in [
    cart_task(&db, "estante", USER, false, None, Status::Shelf),
    cart_task(&db, "diária", USER, true, None, Status::Cart),
    cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
  ] {
    assert!(db.keep_in_cart(other).is_err());
  }
}

#[test]
fn auto_return_runs_at_rollover_only_when_enabled_and_unpaired() {
  let statuses = |auto: bool, lifetime: Option<i64>, paired: bool| {
    let db = Database::open_in_memory().unwrap();
    let expired = [
      cart_task(&db, "minha", USER, false, None, Status::Cart),
      cart_task(&db, "agente", "agent:claude", false, None, Status::Cart),
      cart_task(&db, "diária", USER, true, None, Status::Cart),
      cart_task(&db, "periódica", USER, false, Some(3), Status::Cart),
    ];
    for id in expired {
      set_carted(&db, id, Some("2020-01-01 10:00:00"));
    }
    let recent = cart_task(&db, "recente", USER, false, None, Status::Cart);
    set_carted(&db, recent, Some("2026-12-21 10:00:00"));
    db.set_cart_lifetime(lifetime).unwrap();
    db.set_cart_auto_return(auto).unwrap();
    if paired {
      crate::sync::save_peer(&db, "pc", "PC", "http://127.0.0.1:1", "t").unwrap();
    }
    assert!(db.rollover_if_needed(day("2026-12-22")).unwrap());
    let task = db.get_task(expired[0]).unwrap();
    assert_eq!(task.carted_at.is_none(), task.status == Status::Shelf);
    expired.iter().chain([&recent]).filter(|id| db.get_task(**id).unwrap().status == Status::Shelf).count()
  };
  assert_eq!(statuses(true, Some(5), false), 2, "a do usuário e a do agente");
  assert_eq!(statuses(false, Some(5), false), 0);
  assert_eq!(statuses(true, None, false), 0);
  assert_eq!(statuses(true, Some(5), true), 0);
}
