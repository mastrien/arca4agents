pub mod render;
mod ask;
mod commands;
pub mod mcp;
pub mod update;

// O núcleo mora em `arca-core`; reexportado para manter os caminhos `crate::persistence` etc.
pub use arca_core::{agents, db_path_solver, dates, decisions, paths, persistence, policy, recurrence, suggestions};
pub use arca_core::agents::{agent_author, agent_name, Ping};
pub use arca_core::context::ContextFormat;
pub use commands::*;
