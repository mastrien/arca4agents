//! Os comandos da CLI: cada função lê o banco, imprime e devolve erro para `main`.

mod activity;
mod board;
mod config;
mod dates;
mod decisions;
mod projects;
mod review;
mod suggestions;
mod sync;
mod tasks;
mod usage;
#[cfg(test)]
mod tests;

pub use activity::{agent_log, agents, context, ping};
pub use board::{BoardOptions, board};
pub use config::{
  config_active_window, config_cart_auto_return, config_cart_lifetime, config_cart_limit,
  config_private_default, config_review_weeks, config_sort,
};
pub use dates::{
  BirthdayAddOptions, BirthdayEditOptions, DatesListOptions, TrackedDateAddOptions, TrackedDateEditOptions,
  birthday_add, birthday_delete, birthday_edit, birthday_list, dates_add, dates_delete, dates_edit,
  dates_list,
};
pub use decisions::{decision_decide, decision_reopen, decision_show, decisions_list};
pub use projects::{
  project_add, project_delete, project_link, project_list, project_mute, project_policy, project_private,
  project_rename, project_unlink, project_which, project_window,
};
pub use review::review;
pub use suggestions::{approve, list_suggestions, reject};
pub use sync::{serve, sync_now, sync_pair, sync_peers, sync_rotate_token, sync_unpair};
pub use tasks::{
  AddOptions, EditOptions, ListOptions, Target, add, block, check, delete, done, edit, history, keep, list,
  putback, show, take, unblock,
};
pub use usage::{usage_antigravity, usage_codex, usage_show, usage_statusline};
