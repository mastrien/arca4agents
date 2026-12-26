mod birthdays_and_dates;
mod cart;
mod decisions;
mod notes;
mod projects;
mod recurrence;
mod suggestions;

use rusqlite::params;

use super::*;
use crate::{clock, dates};
use crate::persistence::{Database, NewTask, Policy, SessionState, Status, TaskEdit, USER};

/// Cursores de um cliente em relação a um servidor, como o `sync_peers` guardaria.
#[derive(Default)]
struct Cursors {
  pulled: String,
  pushed: String,
}

fn sync(client: &Database, server: &Database, cursors: &mut Cursors) -> (ApplyReport, ApplyReport) {
  let push = changes_since(client, &cursors.pushed, Some(&server.device_id()), false).unwrap();
  let on_server = apply(server, &push, false).unwrap();
  cursors.pushed = push.cursor;

  let pull = changes_since(server, &cursors.pulled, Some(&client.device_id()), true).unwrap();
  let on_client = apply(client, &pull, true).unwrap();
  cursors.pulled = pull.cursor;
  (on_server, on_client)
}

fn add(db: &Database, title: &str, project_id: Option<i64>) -> i64 {
  db.add_task(NewTask { title, daily: false, status: Status::Shelf, due_date: None, project_id, created_by: USER, ..Default::default() }).unwrap()
}

fn titles(db: &Database) -> Vec<(String, String, Option<String>)> {
  let mut tasks: Vec<_> = db.get_tasks(crate::persistence::TaskFilter { project_id: None, authors: crate::persistence::Authors::All })
    .unwrap().into_iter().map(|t| (t.title, t.status.as_str().to_string(), t.project_name)).collect();
  tasks.sort();
  tasks
}

fn uuid_of(db: &Database, id: i64) -> String {
  db.conn().query_row("SELECT uuid FROM tasks WHERE task_id = ?1", params![id], |r| r.get(0)).unwrap()
}

fn id_of(db: &Database, uuid: &str) -> i64 {
  db.conn().query_row("SELECT task_id FROM tasks WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap()
}

#[test]
fn writes_are_stamped_by_triggers() {
  let db = Database::open_in_memory().unwrap();
  let id = add(&db, "x", None);
  let read = |db: &Database| -> (String, String) {
    db.conn().query_row("SELECT uuid, sync_clock FROM tasks WHERE task_id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
  };
  let (uuid, first) = read(&db);
  assert_eq!(uuid.len(), 36);
  assert_eq!(clock::device_of(&first), Some(db.device_id().as_str()));

  db.change_task_status(id, Status::Cart).unwrap();
  let (_, second) = read(&db);
  assert!(second > first);

  db.delete_task(id).unwrap();
  let tomb: String = db.conn().query_row("SELECT sync_clock FROM sync_tombstones WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap();
  assert!(tomb > second);
}

#[test]
fn two_devices_converge() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();

  let project = pc.add_project("arca", Policy::Own).unwrap();
  let readme = add(&pc, "README", Some(project));
  pc.upsert_session("s1", "claude-code", Some(project), "c:/x", SessionState::Working).unwrap();
  pc.set_session_task("s1", Some(readme)).unwrap();

  sync(&phone, &pc, &mut cursors);
  assert_eq!(titles(&phone), titles(&pc));
  let phone_session = phone.get_sessions().unwrap().remove(0);
  assert_eq!(phone_session.task_title.as_deref(), Some("README"));
  assert_eq!(phone_session.project_name.as_deref(), Some("arca"));

  // Celular fora de casa: edita e cria; PC também cria.
  let on_phone = id_of(&phone, &uuid_of(&pc, readme));
  phone.change_task_status(on_phone, Status::Cart).unwrap();
  add(&phone, "Ideia no ônibus", None);
  add(&pc, "Do PC", Some(project));

  let (on_server, _) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_server.applied, 2);
  assert_eq!(titles(&phone), titles(&pc));
  assert!(titles(&pc).contains(&("README".into(), "CART".into(), Some("arca".into()))));

  // Sem mudanças, nada viaja (as linhas recebidas não voltam).
  let (again_server, again_client) = sync(&phone, &pc, &mut cursors);
  assert_eq!((again_server.applied, again_client.applied), (0, 0));
}

#[test]
fn last_write_wins_and_deletes_propagate() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let id = add(&pc, "Original", None);
  let gone = add(&pc, "Vai sumir", None);
  sync(&phone, &pc, &mut cursors);

  let phone_id = id_of(&phone, &uuid_of(&pc, id));
  pc.edit_task(id, TaskEdit { title: Some("Do PC"), ..Default::default() }).unwrap();
  std::thread::sleep(std::time::Duration::from_millis(5));
  phone.edit_task(phone_id, TaskEdit { title: Some("Do celular, depois"), ..Default::default() }).unwrap();
  phone.delete_task(id_of(&phone, &uuid_of(&pc, gone))).unwrap();

  sync(&phone, &pc, &mut cursors);
  assert_eq!(titles(&pc), vec![("Do celular, depois".into(), "SHELF".into(), None)]);
  assert_eq!(titles(&phone), titles(&pc));
}

#[test]
fn both_rollovers_do_not_duplicate_history() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let id = add(&pc, "Feita ontem", None);
  pc.conn().execute("UPDATE tasks SET task_status = 'DONE', done_at = '2026-10-28 10:00:00' WHERE task_id = ?1", params![id]).unwrap();

  // O celular recebe a tarefa concluída e, ao aplicar, já faz a virada.
  let pull = changes_since(&pc, "", Some(&phone.device_id()), true).unwrap();
  assert_eq!(apply(&phone, &pull, true).unwrap().archived, 1);
  // O PC faz a mesma virada por conta própria, antes de saber do celular.
  assert_eq!(pc.archive_done_before(dates::today()).unwrap(), 1);

  sync(&phone, &pc, &mut cursors);
  assert_eq!(pc.get_history().unwrap().len(), 1);
  assert_eq!(phone.get_history().unwrap().len(), 1);
  assert!(titles(&pc).is_empty() && titles(&phone).is_empty());
}

#[test]
fn peers_and_token() {
  let db = Database::open_in_memory().unwrap();
  let token = server_token(&db).unwrap();
  assert_eq!(token.len(), 64);
  assert_eq!(server_token(&db).unwrap(), token);
  assert_ne!(rotate_server_token(&db).unwrap(), token);

  save_peer(&db, "pc-1", "PC", "http://192.168.0.10:7377", "t").unwrap();
  update_peer_cursors(&db, "pc-1", "a", "b").unwrap();
  let peer = peers(&db).unwrap().remove(0);
  assert_eq!((peer.last_pulled.as_str(), peer.last_pushed.as_str()), ("a", "b"));
  assert!(update_peer_cursors(&db, "outro", "a", "b").is_err());
}

/// O servidor e a tela abrem o banco novo por conexões diferentes e podem chegar juntos.
#[test]
fn simultaneous_connections_create_a_single_token() {
  let dir = std::env::temp_dir().join(format!("arca-token-test-{}", uuid::Uuid::new_v4()));
  std::fs::create_dir_all(&dir).unwrap();
  let connections: Vec<Database> = (0..8).map(|_| Database::init(dir.join("pc.db")).unwrap()).collect();
  let start = std::sync::Barrier::new(connections.len());
  let tokens: std::collections::BTreeSet<String> = std::thread::scope(|scope| {
    let threads: Vec<_> = connections.into_iter()
      .map(|db| {
        let start = &start;
        scope.spawn(move || {
          start.wait();
          server_token(&db).unwrap()
        })
      })
      .collect();
    threads.into_iter().map(|thread| thread.join().unwrap()).collect()
  });
  assert_eq!(tokens.len(), 1);
  let _ = std::fs::remove_dir_all(&dir);
}

fn carted(db: &Database, uuid: &str) -> Option<String> {
  db.conn().query_row("SELECT carted_at FROM tasks WHERE uuid = ?1", params![uuid], |r| r.get(0)).unwrap()
}

fn row_of(db: &Database, uuid: &str) -> TaskRow {
  changes_since(db, "", None, false).unwrap().tasks.into_iter().find(|t| t.uuid == uuid).unwrap()
}
