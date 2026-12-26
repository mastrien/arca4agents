use super::*;

fn notes_of(db: &Database) -> Option<String> {
  db.get_tasks(Default::default()).unwrap()[0].notes.clone()
}

fn set_notes(db: &Database, notes: Option<&str>) {
  std::thread::sleep(std::time::Duration::from_millis(5));
  let id = db.get_tasks(Default::default()).unwrap()[0].id;
  db.edit_task(id, TaskEdit { notes: Some(notes), ..Default::default() }).unwrap();
}

#[test]
fn notes_sync_edit_and_clear() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let mut cursors = Cursors::default();
  add(&pc, "t", None);
  set_notes(&pc, Some("linha 1\nlinha 2"));
  sync(&phone, &pc, &mut cursors);
  assert_eq!(notes_of(&phone).as_deref(), Some("linha 1\nlinha 2"));
  set_notes(&phone, None);
  sync(&phone, &pc, &mut cursors);
  assert_eq!((notes_of(&pc), notes_of(&phone)), (None, None));
  let (a, b) = sync(&phone, &pc, &mut cursors);
  assert_eq!((a.applied, b.applied), (0, 0));
}

#[test]
fn an_old_peer_does_not_erase_notes() {
  let pc = Database::open_in_memory().unwrap();
  let id = add(&pc, "t", None);
  let uuid = uuid_of(&pc, id);
  set_notes(&pc, Some("contexto"));
  let mut json = serde_json::to_value(row_of(&pc, &uuid)).unwrap();
  json["title"] = "editada".into();
  json["sync_clock"] = "9999999999999:0001:old".into();
  for field in ["carted_at", "notes"] {
    json.as_object_mut().unwrap().remove(field);
  }
  let push = |json: &serde_json::Value| {
    apply(&pc, &ChangeSet { tasks: vec![serde_json::from_value(json.clone()).unwrap()], ..Default::default() }, false).unwrap()
  };
  assert_eq!(push(&json).applied, 1);
  assert_eq!(titles(&pc)[0].0, "editada");
  assert_eq!(notes_of(&pc).as_deref(), Some("contexto"));
  assert_eq!(row_of(&pc, &uuid).sync_clock, "9999999999999:0001:old", "nada volta para um par antigo");

  // Notas inválidas de outro aparelho contam como ausentes; o resto da linha vale.
  json["sync_clock"] = "9999999999999:0002:old".into();
  json["title"] = "de novo".into();
  json["notes"] = "\u{1b}[31m".into();
  push(&json);
  assert_eq!((titles(&pc)[0].0.as_str(), notes_of(&pc).as_deref()), ("de novo", Some("contexto")));
}

#[test]
fn an_upgraded_peer_receives_the_notes_it_ignored() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let id = add(&pc, "t", None);
  let uuid = uuid_of(&pc, id);
  set_notes(&pc, Some("contexto"));
  sync(&phone, &pc, &mut Cursors::default());
  let forget = || {
    let clock = row_of(&phone, &uuid).sync_clock;
    phone.conn().execute("UPDATE tasks SET notes = NULL, sync_clock = NULL", []).unwrap();
    phone.conn().execute("UPDATE tasks SET sync_clock = ?1", params![clock]).unwrap();
  };

  forget();
  let mut cursors = Cursors::default();
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!((on_phone.applied, notes_of(&phone).as_deref()), (1, Some("contexto")));
  assert_eq!(row_of(&phone, &uuid).sync_clock, row_of(&pc, &uuid).sync_clock);
  let (a, b) = sync(&phone, &pc, &mut cursors);
  assert_eq!((a.applied, b.applied), (0, 0));
  // Reenvio da mesma versão: as notas que já estão aqui não são regravadas.
  assert_eq!(apply(&phone, &changes_since(&pc, "", None, false).unwrap(), false).unwrap().applied, 0);

  // Editada antes de receber as notas: o PC as mantém e manda de volta.
  forget();
  std::thread::sleep(std::time::Duration::from_millis(5));
  let on_phone = phone.get_tasks(Default::default()).unwrap()[0].id;
  phone.edit_task(on_phone, TaskEdit { title: Some("editada"), ..Default::default() }).unwrap();
  sync(&phone, &pc, &mut cursors);
  for db in [&pc, &phone] {
    assert_eq!((titles(db)[0].0.as_str(), notes_of(db).as_deref()), ("editada", Some("contexto")));
  }
  let (a, b) = sync(&phone, &pc, &mut cursors);
  assert_eq!((a.applied, b.applied), (0, 0));
}

#[test]
fn history_notes_survive_an_old_peer_and_an_upgrade() {
  let (pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let id = add(&pc, "t", None);
  set_notes(&pc, Some("contexto"));
  sync(&phone, &pc, &mut Cursors::default());
  pc.change_task_status(id, Status::Done).unwrap();
  pc.archive_done_before(crate::dates::today() + chrono::Duration::days(1)).unwrap();
  let history = |db: &Database| db.get_history().unwrap()[0].notes.clone();
  assert_eq!(history(&pc).as_deref(), Some("contexto"));

  // O conjunto de um par antigo não traz as notas do histórico: a tarefa daqui ainda as tem.
  let mut set = changes_since(&pc, "", None, false).unwrap();
  set.history[0].notes = None;
  apply(&phone, &set, false).unwrap();
  assert_eq!(history(&phone).as_deref(), Some("contexto"));

  let clock = |db: &Database| changes_since(db, "", None, false).unwrap().history[0].sync_clock.clone();
  let before = clock(&phone);
  phone.conn().execute("UPDATE task_history SET task_history_notes = NULL, sync_clock = NULL", []).unwrap();
  phone.conn().execute("UPDATE task_history SET sync_clock = ?1", params![before]).unwrap();
  let set = changes_since(&pc, "", None, false).unwrap();
  apply(&phone, &set, false).unwrap();
  assert_eq!((history(&phone).as_deref(), clock(&phone)), (Some("contexto"), before));
  assert_eq!(apply(&phone, &set, false).unwrap().applied, 0);
}
