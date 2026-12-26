//! API de dados para os apps (Tauri e Flutter). Cada função recebe tipos simples e devolve
//! estruturas serializáveis, já com os textos humanizados que a interface mostra.
//! As ações são sempre as do usuário (sem política de agentes).

mod birthdays;
mod board;
mod dates;
mod decisions;
mod format;
mod history;
mod projects;
mod review;
mod settings;
mod tasks;
#[cfg(test)]
mod tests;

pub use birthdays::{
  BirthdayChanges, BirthdayInput, BirthdayView, add_birthday, birthdays, delete_birthday, edit_birthday,
};
pub use board::{Board, BoardFilter, SessionView, SuggestionView, approve_suggestion, board, reject_suggestion};
pub use dates::{
  DatesOverview, TrackedDateChanges, TrackedDateInput, UPCOMING_SOON_DAYS, UpcomingItemView, UpcomingKind,
  add_tracked_date, dates_overview, delete_tracked_date, edit_tracked_date,
};
pub use decisions::{
  DecisionAttachmentView, DecisionResolutionInput, DecisionSummaryView, DecisionView, decision, decisions,
  delete_decision, reopen_decision, resolve_decision,
};
pub use format::DueState;
pub use history::{HistoryView, StatusSnapshotView, history, status_snapshots};
pub use projects::{
  ProjectChanges, ProjectView, add_project, add_project_with_privacy, delete_project, edit_project,
  link_folder, private_default, set_private_default, unlink_folder,
};
pub use review::{CartOverflow, ReviewItem, cart_overflow, idle_label, keep_on_shelf, start_review};
pub use settings::{
  META_THEME_MODE, parse_theme_mode, set_cart_auto_return, set_cart_lifetime, set_cart_limit,
  set_review_weeks, set_task_sort, set_theme_mode, theme_mode,
};
pub use tasks::{
  BlockerOption, TaskChanges, TaskInput, TaskView, add_task, blocker_options, delete_task, edit_task,
  keep_task, move_task, restore_task, typed_notes,
};
pub(crate) use format::agent_of;
