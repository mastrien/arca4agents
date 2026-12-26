//! Valores aceitos nos argumentos e a conversão para os tipos do núcleo.

use clap::ValueEnum;

use arca::ContextFormat;
use arca::persistence::{Policy, SessionState, TaskSort};

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum PolicyArg {
    /// Agents can only read
    None,
    /// Agents manage only the tasks they created
    Own,
    /// Agents manage every task of the project
    All,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum StateArg {
    Working,
    Waiting,
    Ended,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ContextFormatArg {
    Text,
    Antigravity,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ToggleArg {
    On,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum SortArg {
    Oldest,
    Newest,
    Due,
}

/// Número ou `none`. O tipo existe para o clap não confundir `none` com o argumento ausente.
#[derive(Clone, Copy)]
pub(crate) struct OptionalNumber(pub(crate) Option<i64>);

pub(crate) fn parse_optional_number(value: &str) -> Result<OptionalNumber, String> {
    if value.eq_ignore_ascii_case("none") {
        return Ok(OptionalNumber(None));
    }
    value.parse().map(|n| OptionalNumber(Some(n))).map_err(|_| "use um número ou none".to_string())
}

impl From<PolicyArg> for Policy {
    fn from(value: PolicyArg) -> Self {
        match value {
            PolicyArg::None => Policy::None,
            PolicyArg::Own => Policy::Own,
            PolicyArg::All => Policy::All,
        }
    }
}

impl From<StateArg> for SessionState {
    fn from(value: StateArg) -> Self {
        match value {
            StateArg::Working => SessionState::Working,
            StateArg::Waiting => SessionState::Waiting,
            StateArg::Ended => SessionState::Ended,
        }
    }
}

impl From<ContextFormatArg> for ContextFormat {
    fn from(value: ContextFormatArg) -> Self {
        match value {
            ContextFormatArg::Text => ContextFormat::Text,
            ContextFormatArg::Antigravity => ContextFormat::Antigravity,
        }
    }
}

impl From<ToggleArg> for bool {
    fn from(value: ToggleArg) -> Self {
        matches!(value, ToggleArg::On)
    }
}

impl From<SortArg> for TaskSort {
    fn from(value: SortArg) -> Self {
        match value {
            SortArg::Oldest => TaskSort::Oldest,
            SortArg::Newest => TaskSort::Newest,
            SortArg::Due => TaskSort::Due,
        }
    }
}
