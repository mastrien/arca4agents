//! Configurações.

use anyhow::Result;

use crate::agents;
use crate::persistence::{Database, TaskSort};

pub fn config_active_window(db: &Database, minutes: Option<i64>) -> Result<()> {
  if let Some(m) = minutes {
    agents::set_global_window(db, m)?;
  }
  println!("active-window = {} min", agents::global_window(db)?);
  Ok(())
}

pub fn config_private_default(db: &Database, enabled: Option<bool>) -> Result<()> {
  if let Some(value) = enabled {
    db.set_private_by_default(value)?;
  }
  let current = db.private_by_default()?;
  println!("private-default = {}", if current { "on" } else { "off" });
  Ok(())
}

pub fn config_sort(db: &Database, sort: Option<TaskSort>) -> Result<()> {
  if let Some(sort) = sort {
    db.set_task_sort(sort)?;
  }
  println!("sort = {}", db.task_sort()?.as_str());
  Ok(())
}

pub fn config_review_weeks(db: &Database, weeks: Option<i64>) -> Result<()> {
  if let Some(weeks) = weeks {
    db.set_review_weeks(weeks)?;
  }
  println!("review-weeks = {}", db.review_weeks()?);
  Ok(())
}

pub fn config_cart_limit(db: &Database, limit: Option<Option<i64>>) -> Result<()> {
  if let Some(limit) = limit {
    db.set_cart_limit(limit)?;
  }
  println!("cart-limit = {}", db.cart_limit()?.map_or("none".to_string(), |n| n.to_string()));
  Ok(())
}

pub fn config_cart_lifetime(db: &Database, days: Option<Option<i64>>) -> Result<()> {
  if let Some(days) = days {
    db.set_cart_lifetime(days)?;
  }
  println!("cart-lifetime = {}", db.cart_lifetime()?.map_or("none".to_string(), |l| format!("{} d", l.days)));
  Ok(())
}

pub fn config_cart_auto_return(db: &Database, enabled: Option<bool>) -> Result<()> {
  let notice = match enabled {
    Some(value) => arca_core::api::set_cart_auto_return(db, value)?,
    None => None,
  };
  println!("cart-auto-return = {}", if db.cart_auto_return()? { "on" } else { "off" });
  if let Some(notice) = notice {
    println!("{notice}");
  }
  Ok(())
}
