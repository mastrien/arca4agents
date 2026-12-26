//! Sincronização entre dispositivos (spec-apps.md, seção 3), independente do transporte.
//!
//! Cada linha sincronizável tem `uuid` e `sync_clock` (HLC, ver `clock.rs`), carimbados pelos
//! triggers da migration 05. A regra é "a última escrita vence, por linha": uma mudança remota só
//! sobrescreve a local se o relógio dela for maior. Exclusões viajam como tombstones.
//!
//! Protocolo (cliente = celular, servidor = PC):
//! 1. push: o cliente envia `changes_since(cliente, last_pushed, Some(dispositivo do servidor))`
//!    e o servidor aplica com `apply`.
//! 2. pull: o servidor devolve `changes_since(servidor, last_pulled, Some(dispositivo do cliente))`
//!    com as sessões de agentes, e o cliente aplica.
//!
//! Os ids inteiros são locais: referências viajam como uuid e são traduzidas ao aplicar.

mod apply;
mod collect;
mod dates;
mod decisions;
mod history;
mod peers;
mod projects;
mod rows;
mod sessions;
mod settings;
mod suggestions;
mod tables;
mod task_links;
mod tasks;
mod tombstones;
#[cfg(test)]
mod late_tests;
#[cfg(test)]
mod tests;

pub use apply::{ApplyReport, apply};
pub use collect::changes_since;
pub use peers::{
  META_SYNC_TOKEN, Peer, peers, remove_peer, rotate_server_token, save_peer, server_token,
  update_peer_cursors,
};
pub use rows::{
  BirthdayRow, ChangeSet, DecisionAttachmentRow, DecisionRow, HistoryRow, ProjectRow, SessionRow,
  SettingRow, SuggestionRow, SyncedBoolSetting, TaskLinkRow, TaskRow, Tombstone, TrackedDateRow,
};
