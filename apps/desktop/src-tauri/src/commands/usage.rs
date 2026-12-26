//! Cota e tempo dos agentes.

use arca_core::usage::{self, UsageSample};
use tauri::State;

use crate::state::{AppState, CmdResult, err};

/// Horas de trabalho e de espera dos agentes, por projeto e semana.
#[tauri::command]
pub(crate) fn agent_time(state: State<AppState>) -> CmdResult<arca_core::periods::AgentTime> {
  state.with_db(|db| arca_core::periods::agent_time(db, arca_core::dates::now()))
}

/// Leituras de cota dos últimos `days` dias.
#[tauri::command]
pub(crate) fn usage_samples(state: State<AppState>, days: i64) -> CmdResult<Vec<UsageSample>> {
  let since = arca_core::dates::now() - chrono::Duration::days(days.max(1));
  state.with_db(|db| usage::samples(db, Some(since)))
}

/// Pergunta a cota ao Codex agora. Roda fora do lock do banco: o `codex app-server` leva ~1 s.
#[tauri::command]
pub(crate) async fn refresh_codex_usage(state: State<'_, AppState>) -> CmdResult<()> {
  let readings = tauri::async_runtime::spawn_blocking(|| usage::fetch_codex().map(|r| usage::parse_codex_rate_limits(&r)))
    .await
    .map_err(err)?
    .map_err(err)?;
  state.with_db(|db| usage::record(db, usage::CODEX, &readings, arca_core::dates::now()).map(|_| ()))
}

/// Pergunta a cota ao Antigravity agora (`agy usage`, ~4 s), fora do lock do banco.
#[tauri::command]
pub(crate) async fn refresh_antigravity_usage(state: State<'_, AppState>) -> CmdResult<()> {
  let readings = tauri::async_runtime::spawn_blocking(|| usage::fetch_antigravity().map(|r| usage::parse_antigravity_usage(&r)))
    .await
    .map_err(err)?
    .map_err(err)?;
  state.with_db(|db| usage::record(db, usage::ANTIGRAVITY, &readings, arca_core::dates::now()).map(|_| ()))
}

/// Cotas que os gráficos deste aparelho não mostram (agente inteiro ou `agente|janela`).
#[tauri::command]
pub(crate) fn usage_hidden(state: State<AppState>) -> CmdResult<Vec<String>> {
  state.with_db(usage::hidden)
}

#[tauri::command]
pub(crate) fn set_usage_hidden(state: State<AppState>, keys: Vec<String>) -> CmdResult<Vec<String>> {
  state.with_db(|db| usage::set_hidden(db, &keys))
}
