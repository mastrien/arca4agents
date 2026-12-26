//! Os comandos sobre um banco temporário, chamados com o estado de um app de mentira do Tauri.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use arca_core::api::{BoardFilter, ProjectChanges, TaskChanges, TaskInput};
use arca_core::persistence::Database;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::{MockRuntime, mock_app};

use super::{dates, decisions, projects, settings, sync, tasks, usage};
use crate::state::AppState;

/// Um banco em arquivo próprio, apagado no fim do teste.
pub(crate) struct TempDb {
  dir: PathBuf,
}

impl TempDb {
  pub(crate) fn new() -> Self {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!("arca-desktop-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    Self { dir }
  }

  pub(crate) fn database(&self) -> Database {
    Database::init(self.dir.join("arca.db")).unwrap()
  }

  pub(crate) fn state(&self) -> AppState {
    AppState::new(self.dir.join("arca.db"), self.database())
  }
}

impl Drop for TempDb {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.dir);
  }
}

/// O app precisa ser descartado antes do banco: a ordem dos campos garante isso.
struct TestApp {
  app: tauri::App<MockRuntime>,
  _db: TempDb,
}

impl TestApp {
  fn new() -> Self {
    let db = TempDb::new();
    let app = mock_app();
    app.manage(db.state());
    Self { app, _db: db }
  }

  fn state(&self) -> tauri::State<'_, AppState> {
    self.app.state()
  }

  fn board(&self) -> Value {
    json!(tasks::board(self.state(), BoardFilter::default()).unwrap())
  }

  fn add(&self, input: Value) -> i64 {
    tasks::add_task(self.state(), serde_json::from_value::<TaskInput>(input).unwrap()).unwrap()
  }
}

#[test]
fn the_interface_and_the_backend_know_the_same_commands() {
  let calls: BTreeSet<&str> = include_str!("../../../src/api.ts")
    .split("invoke<")
    .skip(1)
    .filter_map(|call| call.split('"').nth(1))
    .collect();
  let handler = include_str!("../lib.rs").split("generate_handler![").nth(1).unwrap().split(']').next().unwrap();
  let registered: BTreeSet<&str> = handler.split("::").skip(1).filter_map(|name| name.split(',').next()).collect();
  assert!(calls.len() > 40, "poucos comandos encontrados em api.ts: {calls:?}");
  assert_eq!(calls, registered);
}

#[test]
fn a_task_goes_from_the_shelf_to_done() {
  let app = TestApp::new();
  let id = app.add(json!({ "title": "Ler livro", "status": "SHELF" }));
  let changes: TaskChanges = serde_json::from_value(json!({ "title": "Ler dois livros", "notes": "os curtos" })).unwrap();
  tasks::edit_task(app.state(), id, changes).unwrap();
  let shelf = app.board()["shelf"].clone();
  assert_eq!((&shelf[0]["title"], &shelf[0]["notes"]), (&json!("Ler dois livros"), &json!("os curtos")));

  tasks::move_task(app.state(), id, "CART".into()).unwrap();
  assert_eq!(app.board()["cart"][0]["id"], id);
  tasks::move_task(app.state(), id, "DONE".into()).unwrap();
  assert_eq!(app.board()["done"][0]["id"], id);
  tasks::delete_task(app.state(), id).unwrap();
  assert_eq!(app.board()["done"], json!([]));
  assert!(tasks::delete_task(app.state(), id).is_err());
}

#[test]
fn going_over_the_cart_limit_suggests_a_task_to_return() {
  let app = TestApp::new();
  settings::set_cart_limit(app.state(), Some(1)).unwrap();
  let first = app.add(json!({ "title": "Primeira", "status": "CART" }));
  assert!(tasks::cart_overflow(app.state(), first).unwrap().is_none());
  let second = app.add(json!({ "title": "Segunda", "status": "CART" }));
  let overflow = json!(tasks::cart_overflow(app.state(), second).unwrap());
  assert_eq!(overflow["task_id"], first);
}

#[test]
fn projects_and_folders_show_up_on_the_board() {
  let app = TestApp::new();
  let id = projects::add_project(app.state(), "arca".into(), "OWN".into(), Some(true)).unwrap();
  projects::link_folder(app.state(), id, "/home/ana/arca".into()).unwrap();
  let changes: ProjectChanges = serde_json::from_value(json!({ "policy": "ALL" })).unwrap();
  projects::edit_project(app.state(), id, changes).unwrap();
  let project = app.board()["projects"][0].clone();
  assert_eq!((&project["policy"], &project["private"]), (&json!("ALL"), &json!(true)));
  assert_eq!(project["folders"].as_array().unwrap().len(), 1);

  projects::delete_project(app.state(), id).unwrap();
  assert_eq!(app.board()["projects"], json!([]));
}

#[test]
fn settings_survive_and_refuse_unknown_values() {
  let app = TestApp::new();
  assert_eq!(settings::set_task_sort(app.state(), "due".into()).unwrap(), "due");
  assert!(settings::set_task_sort(app.state(), "aleatória".into()).is_err());
  settings::set_review_weeks(app.state(), 6).unwrap();
  settings::set_cart_lifetime(app.state(), Some(3)).unwrap();
  settings::set_cart_auto_return(app.state(), true).unwrap();
  assert!(projects::set_private_default(app.state(), true).unwrap());
  let board = app.board();
  assert_eq!(
    json!([board["task_sort"], board["review_weeks"], board["cart_lifetime"], board["cart_auto_return"], board["private_default"]]),
    json!(["due", 6, 3, true, true])
  );
}

#[test]
fn dates_and_birthdays_enter_the_overview() {
  let app = TestApp::new();
  let event = serde_json::from_value(json!({ "title": "Consulta", "date": "+3d" })).unwrap();
  let event = dates::add_tracked_date(app.state(), event).unwrap();
  let person = serde_json::from_value(json!({ "name": "Bia", "month": 3, "day": 15 })).unwrap();
  let person = dates::add_birthday(app.state(), person).unwrap();
  let overview = json!(dates::dates_overview(app.state(), Some(7)).unwrap());
  assert_eq!(overview["upcoming"][0]["title"], "Consulta");
  assert_eq!(overview["birthdays"][0]["name"], "Bia");

  dates::delete_tracked_date(app.state(), event).unwrap();
  dates::delete_birthday(app.state(), person).unwrap();
  let overview = json!(dates::dates_overview(app.state(), None).unwrap());
  assert_eq!(json!([overview["upcoming"], overview["birthdays"]]), json!([[], []]));
}

#[test]
fn an_empty_database_has_nothing_to_list() {
  let app = TestApp::new();
  assert!(decisions::decisions(app.state(), None, true).unwrap().is_empty());
  assert!(decisions::decision(app.state(), 1).is_err());
  assert!(tasks::history(app.state()).unwrap().is_empty());
  assert!(tasks::start_review(app.state()).unwrap().is_empty());
  assert!(tasks::approve_suggestion(app.state(), 1).is_err());
  assert!(usage::usage_samples(app.state(), 30).unwrap().is_empty());
}

#[test]
fn the_pairing_code_carries_the_current_token() {
  let app = TestApp::new();
  let before = sync::pairing(app.state()).unwrap();
  sync::rotate_token(app.state()).unwrap();
  let [before, after] = [before, sync::pairing(app.state()).unwrap()].map(|p| json!(p));
  assert!(before["svg"].as_str().unwrap().contains("<svg"));
  let token = |view: &Value| serde_json::from_str::<Value>(view["code"].as_str().unwrap()).unwrap()["token"].clone();
  assert_ne!(token(&before), token(&after));
  assert_eq!(json!(sync::sync_status(app.state()).unwrap())["running"], false);
}
