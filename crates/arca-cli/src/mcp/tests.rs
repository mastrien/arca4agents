mod activity;
mod decision_tools;
mod limits;
mod links;
mod permissions;
mod privacy;

use super::*;
use super::suggestions::DEFAULT_MAX_PENDING_SUGGESTIONS;
use super::tasks::DEFAULT_MAX_TASKS_PER_HOUR;
use crate::persistence::{SuggestionState, USER};

use arca_core::decisions::NewDecision;
use crate::persistence::{NewTask, Policy, TaskEdit};
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use super::text::{MAX_TITLE, ToolResult, check_cwd};

fn server_with(setup: impl FnOnce(&Database)) -> ArcaServer {
  let db = Database::open_in_memory().unwrap();
  setup(&db);
  ArcaServer::new(db, "claude-code".to_string())
}

fn user_task(db: &Database, title: &str, project_id: Option<i64>) -> i64 {
  db.add_task(NewTask { title, daily: false, status: Status::Cart, due_date: None, project_id, created_by: USER, ..Default::default() }).unwrap()
}
