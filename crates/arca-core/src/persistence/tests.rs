mod agents;
mod cart;
mod dates;
mod migrations;
mod projects;
mod review;
mod rollover;
mod tasks;

use rusqlite::params;

use super::*;
use super::settings::META_CARTED_AT_SINCE;

fn d(s: &str) -> NaiveDate {
  NaiveDate::parse_from_str(s, DATE_FORMAT).unwrap()
}

fn add(db: &Database, title: &str, daily: bool) -> i64 {
  db.add_task(NewTask {
    title, daily, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default()
  }).unwrap()
}

fn set_done_at(db: &Database, id: i64, done_at: &str) {
  db.conn().execute("UPDATE tasks SET task_status = 'DONE', done_at = ?1 WHERE task_id = ?2", params![done_at, id]).unwrap();
}

fn cart_task(db: &Database, title: &str, created_by: &str, daily: bool, every: Option<i64>, status: Status) -> i64 {
  db.add_task(NewTask { title, daily, status, created_by, repeat_every_days: every, ..Default::default() }).unwrap()
}

fn carted(db: &Database, id: i64) -> Option<String> {
  db.get_task(id).unwrap().carted_at
}

fn set_carted(db: &Database, id: i64, value: Option<&str>) {
  db.conn().execute("UPDATE tasks SET carted_at = ?1 WHERE task_id = ?2", params![value, id]).unwrap();
}

fn day(s: &str) -> NaiveDate {
  NaiveDate::parse_from_str(s, DATE_FORMAT).unwrap()
}

/// Finge que a última mudança foi em `value`.
fn set_updated(db: &Database, id: i64, value: &str) {
  db.conn().execute("UPDATE tasks SET updated_at = ?1 WHERE task_id = ?2", params![value, id]).unwrap();
}
