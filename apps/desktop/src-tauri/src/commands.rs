//! Comandos chamados pela interface: cada um só repassa para o `arca_core`.

pub(crate) mod dates;
pub(crate) mod decisions;
pub(crate) mod projects;
pub(crate) mod settings;
pub(crate) mod sync;
pub(crate) mod tasks;
pub(crate) mod usage;

#[cfg(test)]
pub(crate) mod tests;
