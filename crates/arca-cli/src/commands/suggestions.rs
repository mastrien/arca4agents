//! Sugestões dos agentes.

use anyhow::Result;
use colored::Colorize;

use crate::dates;
use crate::{render, suggestions};
use crate::persistence::Database;

pub fn list_suggestions(db: &Database, all: bool) -> Result<()> {
  render::render_suggestions(&db.get_suggestions(!all)?, dates::now());
  Ok(())
}

pub fn approve(db: &Database, id: i64) -> Result<()> {
  let suggestion = suggestions::approve(db, id)?;
  println!("{} {} #{} {}", "Aprovada:".green(), suggestions::describe(&suggestion), suggestion.task_id, suggestion.task_title);
  Ok(())
}

pub fn reject(db: &Database, id: i64, reason: Option<&str>) -> Result<()> {
  let suggestion = suggestions::reject(db, id, reason)?;
  println!("{} {} #{} {}", "Rejeitada:".red(), suggestions::describe(&suggestion), suggestion.task_id, suggestion.task_title);
  Ok(())
}
