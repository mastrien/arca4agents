use super::*;

use arca_core::links::Blockers;
use crate::dates;
use crate::persistence::{CartUsage, Status};
use std::collections::HashMap;
use super::agents::short_session_id;
use super::board::{board_header, text_width, wrap};
use super::tasks::{join_tags, task_tags};

#[test]
fn tags_show_the_age_of_open_tasks() {
  use crate::persistence::{Database, NewTask, USER};
  let db = Database::open_in_memory().unwrap();
  let id = db.add_task(NewTask { title: "x", created_by: USER, ..Default::default() }).unwrap();
  let today = dates::today();
  let created = format!("{} 08:00:00", today - chrono::Duration::days(21));
  db.conn().execute("UPDATE tasks SET created_at = ?1", [&created]).unwrap();
  let style = ListStyle { show_id: true, show_project: true, show_author: false, today, lifetime: db.cart_lifetime().unwrap(), streaks: HashMap::new(), blockers: Blockers::new() };
  let tags = |show_done| join_tags(task_tags(&db.get_task(id).unwrap(), &style, show_done));
  assert!(tags(true).contains("criada há 3 semanas"));
  assert!(!tags(true).contains("no carrinho"));
  db.change_task_status(id, Status::Cart).unwrap();
  db.set_cart_lifetime(Some(5)).unwrap();
  db.conn().execute("UPDATE tasks SET carted_at = DATETIME('now', 'localtime', '-6 days')", []).unwrap();
  let style = ListStyle { lifetime: db.cart_lifetime().unwrap(), ..style };
  assert!(join_tags(task_tags(&db.get_task(id).unwrap(), &style, true)).contains("há 6 dias no carrinho"));
  db.change_task_status(id, Status::Done).unwrap();
  assert!(!join_tags(task_tags(&db.get_task(id).unwrap(), &style, true)).contains("criada"));
}

#[test]
fn shortens_session_ids() {
  assert_eq!(short_session_id("mcp:claude-code:1234"), "mcp 1234");
  assert_eq!(short_session_id("manual:antigravity:c:/x"), "manual");
  assert_eq!(short_session_id("9f1c2e3d-aaaa-bbbb"), "9f1c2e3d");
}

#[test]
fn wraps_words_and_cuts_long_ones() {
  assert_eq!(wrap("Escrever a proposta da pesquisa", 12), vec!["Escrever a", "proposta da", "pesquisa"]);
  assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
  assert_eq!(wrap("abcdefgh", 4), vec!["abcd", "efgh"]);
  assert_eq!(wrap("", 10), vec![""]);
  assert_eq!(wrap("ação rápida", 6), vec!["ação", "rápida"]);
}

#[test]
fn counts_emoji_as_double_width() {
  assert_eq!(text_width("🔥 3"), 4);
  assert_eq!(text_width("daily"), 5);
}

#[test]
fn cart_header_shows_the_limit_only_when_set() {
  let header = |count, limit, colored: bool| {
    colored::control::set_override(colored);
    let cell = board_header("Carrinho", 2, Some(CartUsage { count, limit }));
    colored::control::unset_override();
    cell
  };
  assert_eq!(header(5, None, false).text, "Carrinho (2)");
  assert_eq!(header(5, Some(7), false).text, "Carrinho (5/7)");
  assert_eq!(header(5, Some(7), false).width, 14);
  assert!(!header(7, Some(7), true).text.contains("31m"));
  assert!(header(8, Some(7), true).text.contains("31m"));
}
