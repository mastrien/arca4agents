use super::*;

#[test]
fn birthdays_and_tracked_dates_sync_both_ways() {
  use crate::persistence::{BirthdayEdit, NewBirthday, NewTrackedDate, TrackedDateEdit};
  use chrono::NaiveDate;

  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();

  let proj = pc.add_project("viagem", Policy::Own).unwrap();
  let b_id = pc.add_birthday(NewBirthday {
    name: "Ana",
    group: "Família",
    month: 4,
    day: 12,
    year: Some(1992),
    note: Some("bolo de chocolate"),
  }).unwrap();
  let d_id = pc.add_tracked_date(NewTrackedDate {
    title: "Passaporte",
    target_date: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
    project_id: Some(proj),
    note: None,
  }).unwrap();

  sync(&phone, &pc, &mut cursors);
  let phone_b = phone.get_birthdays().unwrap();
  let phone_d = phone.get_tracked_dates(None).unwrap();
  assert_eq!(phone_b.len(), 1);
  assert_eq!(phone_b[0].group, "Família");
  assert_eq!(phone_d.len(), 1);
  assert_eq!(phone_d[0].project_name.as_deref(), Some("viagem"));

  // Edição no celular e exclusão no PC convergem.
  phone.edit_birthday(phone_b[0].id, BirthdayEdit {
    group: Some("Trabalho"),
    note: Some(Some("alergia a nozes")),
    ..Default::default()
  }).unwrap();
  phone.edit_tracked_date(phone_d[0].id, TrackedDateEdit {
    title: Some("Renovar passaporte"),
    ..Default::default()
  }).unwrap();
  pc.delete_birthday(b_id).unwrap();

  sync(&phone, &pc, &mut cursors);
  // Edição no celular é posterior à exclusão no PC ou ambas passam pelo cursor; verifica convergência dos dois lados.
  assert_eq!(pc.get_birthdays().unwrap().len(), phone.get_birthdays().unwrap().len());
  assert_eq!(pc.get_tracked_date(d_id).unwrap().title, "Renovar passaporte");

  phone.delete_tracked_date(phone_d[0].id).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert!(pc.get_tracked_dates(None).unwrap().is_empty());
  assert!(phone.get_tracked_dates(None).unwrap().is_empty());
}

#[test]
fn malformed_birthdays_and_tracked_dates_are_skipped() {
  let db = Database::open_in_memory().unwrap();
  let set = ChangeSet {
    device: "remote".into(),
    cursor: "000010-remote".into(),
    birthdays: vec![
      BirthdayRow {
        uuid: "b-bad-month".into(), name: "Mes".into(), group: "Amigos".into(),
        month: 13, day: 1, year: None, note: None, created_at: None, sync_clock: "000001-remote".into(),
      },
      BirthdayRow {
        uuid: "b-bad-day".into(), name: "Fev".into(), group: "Amigos".into(),
        month: 2, day: 30, year: None, note: None, created_at: None, sync_clock: "000002-remote".into(),
      },
      BirthdayRow {
        uuid: "b-bad-leap-year".into(), name: "AnoNaoBissexto".into(), group: "Amigos".into(),
        month: 2, day: 29, year: Some(2023), note: None, created_at: None, sync_clock: "000002b-remote".into(),
      },
      BirthdayRow {
        uuid: "b-blank-name".into(), name: "   ".into(), group: "Amigos".into(),
        month: 5, day: 10, year: None, note: None, created_at: None, sync_clock: "000003-remote".into(),
      },
      BirthdayRow {
        uuid: "b-ok".into(), name: "  Joao ".into(), group: "   ".into(),
        month: 2, day: 29, year: Some(1996), note: None, created_at: None, sync_clock: "000004-remote".into(),
      },
    ],
    tracked_dates: vec![
      TrackedDateRow {
        uuid: "d-bad-date".into(), title: "Invalida".into(), target_date: "2026-99-99".into(),
        project_uuid: None, note: None, created_at: None, sync_clock: "000005-remote".into(),
      },
      TrackedDateRow {
        uuid: "d-blank-title".into(), title: "  ".into(), target_date: "2026-12-20".into(),
        project_uuid: None, note: None, created_at: None, sync_clock: "000006-remote".into(),
      },
      TrackedDateRow {
        uuid: "d-ok".into(), title: " Entrega ".into(), target_date: "2026-12-20".into(),
        project_uuid: None, note: None, created_at: None, sync_clock: "000007-remote".into(),
      },
    ],
    ..Default::default()
  };

  let report = apply(&db, &set, false).unwrap();
  assert_eq!(report.applied, 2);
  assert_eq!(report.skipped, 6);

  let birthdays = db.get_birthdays().unwrap();
  assert_eq!(birthdays.len(), 1);
  assert_eq!(birthdays[0].name, "Joao");
  assert_eq!(birthdays[0].group, crate::persistence::DEFAULT_BIRTHDAY_GROUP);

  let tracked = db.get_tracked_dates(None).unwrap();
  assert_eq!(tracked.len(), 1);
  assert_eq!(tracked[0].title, "Entrega");
}

#[test]
fn legacy_changeset_and_migration_11_upgrade_work() {
  let legacy_json = serde_json::json!({
    "device": "old-pc",
    "cursor": "000005-old-pc",
    "projects": [],
    "tasks": [{
      "uuid": "t-legacy",
      "title": "Da versao antiga",
      "status": "CART",
      "daily": false,
      "created_at": null,
      "updated_at": null,
      "due_date": null,
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "000005-old-pc"
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let set: ChangeSet = serde_json::from_str(&legacy_json).unwrap();
  let mem = Database::open_in_memory().unwrap();
  let report = apply(&mem, &set, false).unwrap();
  assert_eq!(report.applied, 1);
  assert_eq!(mem.get_tasks(Default::default()).unwrap()[0].title, "Da versao antiga");

  let dir = std::env::temp_dir().join(format!("arca-m11-test-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let db_path = dir.join("upgrade.db");
  let _ = std::fs::remove_file(&db_path);

  {
    static MIGRATIONS_DIR: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/migrations");
    let migrations = rusqlite_migration::Migrations::from_directory(&MIGRATIONS_DIR).unwrap();
    let mut conn = rusqlite::Connection::open(&db_path).unwrap();
    let flags = rusqlite::functions::FunctionFlags::SQLITE_UTF8;
    conn.create_scalar_function("arca_uuid", 0, flags, |_| Ok(uuid::Uuid::new_v4().to_string())).unwrap();
    conn.create_scalar_function("arca_clock", 0, flags, |_| Ok("000001-test".to_string())).unwrap();
    migrations.to_version(&mut conn, 9).unwrap();
    conn.execute(
      "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed)
        VALUES ('peer-1', 'Celular', 'http://127.0.0.1:7377', 'tok', '000010-peer', '000020-local')",
      [],
    ).unwrap();
  }

  let upgraded = Database::init(&db_path).unwrap();
  let peer = peers(&upgraded).unwrap().remove(0);
  assert_eq!(peer.last_pulled, "");
  assert_eq!(peer.last_pushed, "");
  drop(upgraded);
  let _ = std::fs::remove_dir_all(&dir);
}
