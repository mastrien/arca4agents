use super::*;
use crate::clock;
use crate::persistence::{Database, NewTask, USER};

/// Um aparelho que sincroniza com o PC, com os cursores dele.
struct Phone { db: Database, pulled: String, pushed: String }

impl Phone {
  fn new() -> Self {
    Phone { db: Database::open_in_memory().unwrap(), pulled: String::new(), pushed: String::new() }
  }

  /// Devolve quantas linhas foram e vieram.
  fn sync(&mut self, pc: &Database) -> (u32, u32) {
    let push = changes_since(&self.db, &self.pushed, Some(&pc.device_id()), false).unwrap();
    let sent = apply(pc, &push, false).unwrap();
    let pull = changes_since(pc, &self.pulled, Some(&self.db.device_id()), true).unwrap();
    let got = apply(&self.db, &pull, true).unwrap();
    (self.pushed, self.pulled) = (push.cursor, pull.cursor);
    ((sent.applied + sent.skipped) as u32, (got.applied + got.skipped) as u32)
  }
}

fn add(db: &Database, title: &str) -> i64 {
  std::thread::sleep(std::time::Duration::from_millis(3));
  db.add_task(NewTask { title, created_by: USER, ..Default::default() }).unwrap()
}

fn titles(db: &Database) -> Vec<String> {
  let mut titles: Vec<String> = db.get_tasks(Default::default()).unwrap().into_iter().map(|t| t.title).collect();
  titles.sort();
  titles
}

#[test]
fn a_change_that_reaches_the_pc_late_still_reaches_the_third_device() {
  let pc = Database::open_in_memory().unwrap();
  let (mut a, mut b) = (Phone::new(), Phone::new());
  add(&a.db, "de A, sem rede");
  add(&pc, "do PC");
  b.sync(&pc);
  a.sync(&pc);
  b.sync(&pc);
  assert_eq!(titles(&b.db), ["de A, sem rede", "do PC"]);
}

#[test]
fn late_changes_of_every_kind_arrive_once_and_never_go_back_to_the_author() {
  let pc = Database::open_in_memory().unwrap();
  let (mut a, mut b) = (Phone::new(), Phone::new());
  let id = add(&pc, "apagada por A");
  a.sync(&pc);
  b.sync(&pc);
  // A, sem rede: apaga, configura e edita. Depois o PC escreve e B sincroniza.
  let on_a = a.db.get_tasks(Default::default()).unwrap()[0].id;
  a.db.delete_task(on_a).unwrap();
  a.db.set_cart_limit(Some(7)).unwrap();
  a.db.set_private_by_default(true).unwrap();
  a.db.add_project("de A", crate::persistence::Policy::Own).unwrap();
  add(&pc, "do PC");
  b.sync(&pc);
  a.sync(&pc);
  b.sync(&pc);
  assert!(pc.get_task(id).is_err());
  assert_eq!(titles(&b.db), ["do PC"]);
  assert_eq!((b.db.cart_limit().unwrap(), b.db.private_by_default().unwrap()), (Some(7), true));
  assert!(b.db.project_id("de A").is_ok());

  // B devolve ao PC, uma vez, o que não é do PC; depois disso, silêncio.
  b.sync(&pc);
  for _ in 0..2 {
    assert_eq!((a.sync(&pc), b.sync(&pc)), ((0, 0), (0, 0)));
  }
  let to_a = changes_since(&pc, "", Some(&a.db.device_id()), false).unwrap();
  assert_eq!((to_a.projects.len(), to_a.settings.len(), to_a.private_default.is_none()), (0, 0, true));
}

#[test]
fn a_tombstone_of_something_the_pc_never_saw_is_passed_on() {
  let pc = Database::open_in_memory().unwrap();
  let (mut a, mut b) = (Phone::new(), Phone::new());
  let id = add(&a.db, "nasceu e morreu em A");
  let direct = changes_since(&a.db, "", None, false).unwrap();
  apply(&b.db, &direct, false).unwrap();
  a.db.delete_task(id).unwrap();
  // O PC não conhece a tarefa, e B a recebeu por outro caminho.
  add(&pc, "do PC");
  let pull = changes_since(&pc, "", Some(&b.db.device_id()), true).unwrap();
  apply(&b.db, &pull, true).unwrap();
  b.pulled = pull.cursor;
  a.sync(&pc);
  let pull = changes_since(&pc, &b.pulled, Some(&b.db.device_id()), true).unwrap();
  apply(&b.db, &pull, true).unwrap();
  assert_eq!(titles(&b.db), ["do PC"]);
}

#[test]
fn repeated_or_older_tombstones_change_nothing() {
  let db = Database::open_in_memory().unwrap();
  let receive = |clock: &str| {
    let tombstones = vec![Tombstone { entity: "task".into(), uuid: "u".into(), sync_clock: clock.into() }];
    apply(&db, &ChangeSet { tombstones, ..Default::default() }, false).unwrap();
    let stored = changes_since(&db, "", None, false).unwrap();
    (stored.tombstones[0].sync_clock.clone(), stored.cursor)
  };
  let first = receive("0000000000002:00000:a");
  assert_eq!(first.0, "0000000000002:00000:a");
  assert_eq!(receive("0000000000002:00000:a"), first);
  assert_eq!(receive("0000000000001:00000:a"), first);
  let newer = receive("0000000000003:00000:a");
  assert_eq!(newer.0, "0000000000003:00000:a");
  assert!(newer.1 > first.1);
}

#[test]
fn every_table_sends_what_arrived_late() {
  let db = Database::open_in_memory().unwrap();
  db.conn().execute_batch(
    "INSERT INTO projects (project_name) VALUES ('p');
    INSERT INTO tasks (task_title) VALUES ('a'), ('b');
    INSERT INTO task_links (task_id, blocker_id, created_by) VALUES (1, 2, 'user');
    INSERT INTO task_history (task_history_title, task_history_date) VALUES ('h', '2026-12-01 10:00:00');
    INSERT INTO suggestions (task_id, created_by, action) VALUES (1, 'agent:x', 'DONE');
    INSERT INTO birthdays (person_name, birth_month, birth_day) VALUES ('n', 1, 2);
    INSERT INTO tracked_dates (title, target_date) VALUES ('d', '2026-12-01');
    INSERT INTO decisions (title, kind, created_by) VALUES ('q', 'APPROVAL', 'agent:x');
    INSERT INTO decision_attachments (decision_id, kind, content_text) VALUES (1, 'MERMAID', 'graph');
    INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('task', 'u', arca_clock());",
  ).unwrap();
  db.set_cart_limit(Some(7)).unwrap();
  db.set_private_by_default(true).unwrap();
  let all = changes_since(&db, "", None, false).unwrap();
  assert!(changes_since(&db, &all.cursor, None, false).unwrap().is_empty());

  // Tudo chega de novo, depois do cursor.
  let clocks = "SELECT sync_clock AS c FROM projects UNION SELECT sync_clock FROM tasks UNION SELECT sync_clock FROM task_links
    UNION SELECT sync_clock FROM task_history UNION SELECT sync_clock FROM suggestions UNION SELECT sync_clock FROM birthdays
    UNION SELECT sync_clock FROM tracked_dates UNION SELECT sync_clock FROM decisions UNION SELECT sync_clock FROM decision_attachments
    UNION SELECT sync_clock FROM sync_tombstones UNION SELECT value FROM app_meta WHERE key LIKE '%\\_clock' ESCAPE '\\'";
  db.conn().execute(&format!("INSERT INTO sync_arrivals SELECT c, (SELECT arca_clock()) FROM ({clocks})"), []).unwrap();
  let mut late = changes_since(&db, &all.cursor, None, false).unwrap();
  assert!(late.cursor > all.cursor);
  late.cursor = all.cursor.clone();
  assert_eq!(serde_json::to_value(&late).unwrap(), serde_json::to_value(&all).unwrap());
  let sizes = [all.projects.len(), all.tasks.len(), all.task_links.len(), all.history.len(), all.suggestions.len(), all.birthdays.len(),
    all.tracked_dates.len(), all.decisions.len(), all.decision_attachments.len(), all.tombstones.len(), all.settings.len()];
  assert_eq!(sizes, [1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
  assert!(all.private_default.is_some());
}

#[test]
fn a_phone_carries_late_changes_from_one_pc_to_another() {
  let (home, work) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
  let mut phone = Phone::new();
  add(&home, "de casa");
  add(&phone.db, "do celular");
  // Primeiro com o trabalho, e o cursor de envio passa do relógio da tarefa de casa.
  let push = changes_since(&phone.db, "", Some(&work.device_id()), false).unwrap();
  apply(&work, &push, false).unwrap();
  phone.sync(&home);
  let push = changes_since(&phone.db, &push.cursor, Some(&work.device_id()), false).unwrap();
  apply(&work, &push, false).unwrap();
  assert_eq!(titles(&work), ["de casa", "do celular"]);
}

#[test]
fn a_newer_version_of_a_late_row_wins() {
  let pc = Database::open_in_memory().unwrap();
  let (mut a, mut b) = (Phone::new(), Phone::new());
  let id = add(&pc, "original");
  a.sync(&pc);
  b.sync(&pc);
  let edit = |db: &Database, title: &str| {
    std::thread::sleep(std::time::Duration::from_millis(3));
    let id = db.get_tasks(Default::default()).unwrap()[0].id;
    db.edit_task(id, crate::persistence::TaskEdit { title: Some(title), ..Default::default() }).unwrap();
  };
  edit(&a.db, "antiga, de A");
  edit(&b.db, "nova, de B");
  b.sync(&pc);
  a.sync(&pc);
  b.sync(&pc);
  a.sync(&pc);
  assert_eq!(pc.get_task(id).unwrap().title, "nova, de B");
  assert_eq!((titles(&a.db), titles(&b.db)), (vec!["nova, de B".to_string()], vec!["nova, de B".to_string()]));
}

#[test]
fn another_process_of_the_pc_never_writes_behind_a_cursor() {
  let dir = std::env::temp_dir().join(format!("arca-late-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("arca.db");
  let _ = std::fs::remove_file(&path);
  // O app, que atende a sincronização, e o `arca mcp`, já aberto antes de o celular falar.
  let (app, mcp) = (Database::init(&path).unwrap(), Database::init(&path).unwrap());
  let mut phone = Phone::new();
  // Celular com o relógio adiantado.
  phone.db.observe_clock(&clock::format(9_000_000_000_000, 0, "x"));
  add(&phone.db, "do celular");
  phone.sync(&app);
  add(&mcp, "do agente");
  phone.sync(&app);
  assert_eq!(titles(&phone.db), ["do agente", "do celular"]);
  // Configurações também, e os dois processos nunca repetem um relógio.
  mcp.set_cart_limit(Some(3)).unwrap();
  add(&app, "do app");
  mcp.set_private_by_default(true).unwrap();
  phone.sync(&app);
  assert_eq!((phone.db.cart_limit().unwrap(), phone.db.private_by_default().unwrap()), (Some(3), true));
  assert_eq!(titles(&phone.db).len(), 3);
  let repeated: i64 = app.conn().query_row(
    "SELECT COUNT(*) - COUNT(DISTINCT c) FROM (SELECT sync_clock AS c FROM tasks
      UNION ALL SELECT value FROM app_meta WHERE key LIKE '%\\_clock' ESCAPE '\\')", [], |r| r.get(0),
  ).unwrap();
  assert_eq!(repeated, 0);
  drop((app, mcp));
  let _ = std::fs::remove_dir_all(&dir);
}
