use super::*;

#[test]
fn opens_database_migrated_by_a_newer_version() {
  let dir = std::env::temp_dir().join(format!("arca-ahead-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("ahead.db");
  let _ = std::fs::remove_file(&path);
  Database::init(&path).unwrap().add_task(NewTask {
    title: "antes", daily: false, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
  }).unwrap();

  // Uma versão futura acrescentou uma coluna e avançou o user_version.
  let conn = Connection::open(&path).unwrap();
  conn.execute_batch("ALTER TABLE tasks ADD COLUMN futuro TEXT; PRAGMA user_version = 999;").unwrap();
  drop(conn);

  let db = Database::init(&path).unwrap();
  assert_eq!(db.get_tasks(TaskFilter::default()).unwrap()[0].title, "antes");
  let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn database_file_is_private_on_unix() {
  use std::os::unix::fs::PermissionsExt;
  let dir = std::env::temp_dir().join(format!("arca-perm-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("perm.db");
  let _ = std::fs::remove_file(&path);
  Database::init(&path).unwrap();
  assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn migration_20_makes_peers_sync_everything_again() {
  let mut conn = Connection::open_in_memory().unwrap();
  register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
  MIGRATIONS.to_version(&mut conn, 19).unwrap();
  conn.execute_batch(
    "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('d', 'PC', 'u', 't', '5', '6');",
  ).unwrap();
  MIGRATIONS.to_version(&mut conn, 20).unwrap();
  let cursors: (String, String) = conn.query_row(
    "SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?)),
  ).unwrap();
  assert_eq!(cursors, (String::new(), String::new()));
}

#[test]
fn migration_19_does_not_touch_existing_tasks() {
  let mut conn = Connection::open_in_memory().unwrap();
  register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
  MIGRATIONS.to_version(&mut conn, 18).unwrap();
  conn.execute_batch(
    "INSERT INTO tasks (task_title, task_status, updated_at, uuid, sync_clock)
      VALUES ('t', 'CART', '2020-01-01 10:00:00', 'u', '0000000000001:00001:d');
    INSERT INTO sync_peers (peer_device, name, url, token, last_pulled) VALUES ('d', 'PC', 'u', 't', '5');",
  ).unwrap();
  MIGRATIONS.to_version(&mut conn, 19).unwrap();
  let row: (Option<String>, String, String) = conn.query_row(
    "SELECT carted_at, updated_at, sync_clock FROM tasks", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
  ).unwrap();
  assert_eq!(row, (None, "2020-01-01 10:00:00".into(), "0000000000001:00001:d".into()));
  let (since, pulled): (String, String) = conn.query_row(
    "SELECT value, (SELECT last_pulled FROM sync_peers) FROM app_meta WHERE key = 'carted_at_since'", [],
    |r| Ok((r.get(0)?, r.get(1)?)),
  ).unwrap();
  assert_eq!((since, pulled), (crate::dates::today().to_string(), String::new()));
}

#[test]
fn migration_18_makes_old_peers_pull_the_settings_again() {
  let mut conn = Connection::open_in_memory().unwrap();
  register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new(new_uuid())))).unwrap();
  MIGRATIONS.to_version(&mut conn, 17).unwrap();
  conn.execute(
    "INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('d', 'PC', 'u', 't', '5', '6')", [],
  ).unwrap();
  MIGRATIONS.to_version(&mut conn, 18).unwrap();
  let cursors: (String, String) = conn.query_row(
    "SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?)),
  ).unwrap();
  assert_eq!(cursors, (String::new(), String::new()));
}

#[test]
fn migration_23_offers_everything_once_more() {
  let mut conn = Connection::open_in_memory().unwrap();
  register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new("d")))).unwrap();
  MIGRATIONS.to_version(&mut conn, 22).unwrap();
  // Um aparelho adiantado já entregou um cursor no futuro.
  let ahead = "9000000000000:00000:outro";
  conn.execute_batch(&format!(
    "INSERT INTO tasks (task_title, uuid, sync_clock) VALUES ('t', 'u', '0000000000001:00001:x');
    INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('task', 'v', '{ahead}');
    INSERT INTO app_meta (key, value) VALUES ('cart_lifetime_days_clock', '0000000000002:00001:x'), ('cart_limit', '7');",
  )).unwrap();
  MIGRATIONS.to_version(&mut conn, 23).unwrap();
  let mut stmt = conn.prepare("SELECT sync_clock, arrived_at FROM sync_arrivals ORDER BY 1").unwrap();
  let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
  assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["0000000000001:00001:x", "0000000000002:00001:x", ahead]);
  assert!(rows.iter().all(|r| r.1.as_str() > ahead), "{rows:?}");
}

#[test]
fn the_task_links_migration_asks_for_everything_again() {
  let mut conn = Connection::open_in_memory().unwrap();
  register_sync_functions(&conn, &Arc::new(Mutex::new(Hlc::new("d")))).unwrap();
  MIGRATIONS.to_version(&mut conn, 21).unwrap();
  conn.execute("INSERT INTO sync_peers (peer_device, name, url, token, last_pulled, last_pushed) VALUES ('p', 'PC', 'u', 't', '5', '7')", []).unwrap();
  MIGRATIONS.to_version(&mut conn, 22).unwrap();
  let cursors: (String, String) = conn.query_row("SELECT last_pulled, last_pushed FROM sync_peers", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
  assert_eq!(cursors, ("".into(), "7".into()));
}

#[test]
fn task_link_clock_survives_reopening() {
  let dir = std::env::temp_dir().join(format!("arca-link-clock-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("arca.db");
  let _ = std::fs::remove_file(&path);
  // Uma ligação de um aparelho com o relógio adiantado é a escrita mais nova do banco.
  let ahead = crate::clock::format(9_000_000_000_000, 0, "outro");
  let task = |db: &Database, title| db.add_task(NewTask { title, created_by: USER, ..Default::default() }).unwrap();
  {
    let db = Database::init(&path).unwrap();
    let (a, b) = (task(&db, "a"), task(&db, "b"));
    db.conn().execute("INSERT INTO task_links (task_id, blocker_id, created_by, uuid, sync_clock) VALUES (?1, ?2, 'user', 'u', ?3)", params![a, b, ahead]).unwrap();
  }
  let db = Database::init(&path).unwrap();
  let id = task(&db, "c");
  let clock: String = db.conn().query_row("SELECT sync_clock FROM tasks WHERE task_id = ?1", [id], |r| r.get(0)).unwrap();
  assert!(clock > ahead, "{clock}");
  drop(db);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cart_limit_clock_survives_reopening() {
  let dir = std::env::temp_dir().join(format!("arca-cart-limit-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("arca.db");
  let db = Database::init(&path).unwrap();
  let ahead = "9999999999999:00001:outro";
  write_synced_setting(db.conn(), META_CART_LIMIT, "7", ahead).unwrap();
  drop(db);
  let db = Database::init(&path).unwrap();
  db.set_cart_limit(Some(8)).unwrap();
  let (value, clock) = db.synced_setting(META_CART_LIMIT).unwrap().unwrap();
  assert_eq!(value, "8");
  assert!(clock.as_str() > ahead, "{clock}");
  drop(db);
  std::fs::remove_dir_all(&dir).unwrap();
}
