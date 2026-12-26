use super::*;

#[test]
fn cart_limit_syncs_both_ways_and_last_change_wins() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let pause = || std::thread::sleep(std::time::Duration::from_millis(5));

  pc.set_cart_limit(Some(7)).unwrap();
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_phone.applied, 1);
  assert_eq!(phone.cart_limit().unwrap(), Some(7));
  // Sem mudança, nada volta.
  let (on_pc, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!((on_pc, on_phone), Default::default());

  // Desligar também viaja.
  pause();
  phone.set_cart_limit(None).unwrap();
  let (on_pc, _) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_pc.applied, 1);
  assert_eq!(pc.cart_limit().unwrap(), None);

  // Mudança nos dois lados: vale a última, mesmo que a mais antiga chegue depois.
  pause();
  phone.set_cart_limit(Some(3)).unwrap();
  pause();
  pc.set_cart_limit(Some(9)).unwrap();
  let (on_pc, _) = sync(&phone, &pc, &mut cursors);
  assert_eq!((on_pc.applied, on_pc.skipped), (0, 1));
  assert_eq!((pc.cart_limit().unwrap(), phone.cart_limit().unwrap()), (Some(9), Some(9)));
}

#[test]
fn carted_at_and_lifetime_sync_both_ways() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let mut cursors = Cursors::default();
  let id = add(&pc, "t", None);
  let uuid = uuid_of(&pc, id);
  pc.change_task_status(id, Status::Cart).unwrap();
  pc.conn().execute("UPDATE tasks SET carted_at = '2020-01-01 10:00:00'", []).unwrap();
  pc.set_cart_lifetime(Some(5)).unwrap();
  pc.set_cart_auto_return(true).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert_eq!(carted(&phone, &uuid).as_deref(), Some("2020-01-01 10:00:00"));
  assert_eq!(phone.cart_lifetime().unwrap().unwrap().days, 5);
  assert!(phone.cart_auto_return().unwrap());

  std::thread::sleep(std::time::Duration::from_millis(5));
  let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
  phone.keep_in_cart(on_phone).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert_eq!(carted(&pc, &uuid), carted(&phone, &uuid));
  assert_ne!(carted(&pc, &uuid).as_deref(), Some("2020-01-01 10:00:00"));

  std::thread::sleep(std::time::Duration::from_millis(5));
  phone.change_task_status(on_phone, Status::Shelf).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert_eq!(carted(&pc, &uuid), None);
}

#[test]
fn carted_at_from_an_old_peer_uses_its_updated_at() {
  let pc = Database::open_in_memory().unwrap();
  let id = add(&pc, "t", None);
  let uuid = uuid_of(&pc, id);
  let mut row = serde_json::to_value(row_of(&pc, &uuid)).unwrap();
  row.as_object_mut().unwrap().remove("carted_at");
  let mut minute = 0;
  let mut push = |uuid: &str, status: &str| {
    minute += 1;
    row["uuid"] = uuid.into();
    row["status"] = status.into();
    row["updated_at"] = format!("2026-12-01 10:{minute:02}:00").into();
    row["sync_clock"] = format!("9999999999999:{minute:05}:old").into();
    let task: TaskRow = serde_json::from_value(row.clone()).unwrap();
    assert_eq!(task.carted_at, None);
    let clock = task.sync_clock.clone();
    apply(&pc, &ChangeSet { cursor: clock.clone(), tasks: vec![task], ..Default::default() }, false).unwrap();
    assert_eq!(row_of(&pc, uuid).sync_clock, clock, "nada volta para um par antigo");
    carted(&pc, uuid)
  };
  assert_eq!(push(&uuid, "CART").as_deref(), Some("2026-12-01 10:01:00"));
  assert_eq!(push(&uuid, "CART").as_deref(), Some("2026-12-01 10:01:00"), "editar não recomeça");
  assert_eq!(push(&uuid, "SHELF"), None);
  assert_eq!(push("nova", "CART").as_deref(), Some("2026-12-01 10:04:00"));
  assert_eq!(push("outra", "SHELF"), None);
}

#[test]
fn carted_at_is_completed_after_upgrade_without_echo() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let id = add(&pc, "t", None);
  let uuid = uuid_of(&pc, id);
  pc.change_task_status(id, Status::Cart).unwrap();
  sync(&phone, &pc, &mut Cursors::default());
  let entered = carted(&pc, &uuid);
  let forget = || {
    // Estado de quem recebeu a tarefa numa versão anterior: mesmo relógio, sem a data.
    let clock = row_of(&phone, &uuid).sync_clock;
    phone.conn().execute("UPDATE tasks SET carted_at = NULL, sync_clock = NULL", []).unwrap();
    phone.conn().execute("UPDATE tasks SET sync_clock = ?1", params![clock]).unwrap();
  };

  // Relógio igual: a data chega e a linha não muda de versão.
  forget();
  let mut cursors = Cursors::default();
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_phone.applied, 1);
  assert_eq!(carted(&phone, &uuid), entered);
  assert_eq!(row_of(&phone, &uuid).sync_clock, row_of(&pc, &uuid).sync_clock);
  let (a, b) = sync(&phone, &pc, &mut cursors);
  assert_eq!((a.applied, b.applied), (0, 0));
  // Reenvio da mesma versão: a data que já está aqui não é regravada.
  assert_eq!(apply(&phone, &changes_since(&pc, "", None, false).unwrap(), false).unwrap().applied, 0);

  // Editada no celular antes de receber a data: o PC mantém a dele e a manda de volta.
  forget();
  std::thread::sleep(std::time::Duration::from_millis(5));
  let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
  phone.edit_task(on_phone, TaskEdit { title: Some("editada"), ..Default::default() }).unwrap();
  sync(&phone, &pc, &mut cursors);
  for db in [&pc, &phone] {
    assert_eq!(carted(db, &uuid), entered);
    assert_eq!(titles(db)[0].0, "editada");
  }
  let (a, b) = sync(&phone, &pc, &mut cursors);
  assert_eq!((a.applied, b.applied), (0, 0));
}

#[test]
fn keeping_a_shelf_task_and_the_review_date_sync() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let today = dates::today();
  let mut cursors = Cursors::default();
  let id = add(&pc, "t", None);
  pc.change_task_status(id, Status::Shelf).unwrap();
  pc.conn().execute("UPDATE tasks SET updated_at = '2020-01-01 10:00:00'", []).unwrap();
  pc.set_review_weeks(2).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert_eq!((phone.review_notice(today).unwrap(), phone.review_weeks().unwrap()), (1, 2));

  std::thread::sleep(std::time::Duration::from_millis(5));
  let on_phone = phone.start_review(today).unwrap()[0].id;
  sync(&phone, &pc, &mut cursors);
  assert_eq!(pc.review_notice(today).unwrap(), 0, "a revisão começou no celular");
  assert_eq!(pc.review_tasks(today).unwrap().len(), 1);
  phone.keep_on_shelf(on_phone).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert!(pc.review_tasks(today).unwrap().is_empty());
}

#[test]
fn settings_from_other_versions_are_ignored_safely() {
  let db = Database::open_in_memory().unwrap();
  db.set_cart_limit(Some(5)).unwrap();

  // Par antigo: o conjunto dele não tem o campo, e o resto continua sincronizando.
  let mut json = serde_json::to_value(ChangeSet { device: "old".into(), ..Default::default() }).unwrap();
  assert!(json.get("settings").is_none(), "vazio não aparece no JSON");
  json["tombstones"] = serde_json::json!([{ "entity": "task", "uuid": "x", "sync_clock": "9999999999999:0001:old" }]);
  apply(&db, &serde_json::from_value(json).unwrap(), false).unwrap();
  assert_eq!(db.cart_limit().unwrap(), Some(5));

  let push = |key: &str, value: &str, clock: &str| {
    let row = SettingRow { key: key.into(), value: value.into(), sync_clock: clock.into() };
    let r = apply(&db, &ChangeSet { settings: vec![row], ..Default::default() }, false).unwrap();
    (r.applied, r.skipped)
  };
  let future = "9999999999999:0002:new";
  // Chave desconhecida fica fora da contagem e do banco: nem uma chave interna pode ser gravada assim.
  assert_eq!(push("device_id", "invasor", future), (0, 0));
  assert_ne!(db.get_meta("device_id").unwrap().as_deref(), Some("invasor"));
  for bad in ["0", "100", "", "sete"] {
    assert_eq!(push("cart_limit", bad, future), (0, 1), "{bad}");
  }
  assert_eq!(db.cart_limit().unwrap(), Some(5));
  // Sem relógio não há como comparar, nem num aparelho que nunca mudou a configuração.
  let fresh = Database::open_in_memory().unwrap();
  let row = SettingRow { key: "cart_limit".into(), value: "8".into(), sync_clock: String::new() };
  let r = apply(&fresh, &ChangeSet { settings: vec![row], ..Default::default() }, false).unwrap();
  assert_eq!((r.skipped, fresh.cart_limit().unwrap()), (1, None));
  assert_eq!(push("cart_limit", "8", future), (1, 0));
  assert_eq!(db.cart_limit().unwrap(), Some(8));
}
