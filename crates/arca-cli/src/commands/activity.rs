//! Hooks e painel dos agentes.

use anyhow::{Context, Result};
use colored::Colorize;
use std::io::{IsTerminal, Read};

use arca_core::agents::{self, ActiveWindow, Ping};
use arca_core::context::ContextFormat;
use crate::{dates, render};
use crate::persistence::Database;

/// Registra um sinal de vida de uma sessão de agente. Pensado para hooks:
/// lê o JSON do hook no stdin (`session_id`, `cwd`, `hook_event_name`) e não escreve nada no stdout.
pub fn ping(db: &Database, ping: Ping) -> Result<()> {
  agents::record_ping(db, ping, &read_hook_input()?)
}

/// Escreve no stdout as respostas de decisão que a sessão do hook ainda não viu (ou nada).
pub fn context(db: &Database, agent: Option<&str>, format: ContextFormat) -> Result<()> {
  use std::io::Write;
  let input = read_hook_input()?;
  if let Some(context) = arca_core::context::pending(db, agent, &input, format, dates::now())? {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", context.output)?;
    stdout.flush()?;
    // Só depois de escrever: se algo falhar antes, a resposta sai no próximo hook.
    arca_core::context::mark_delivered(db, &context)?;
  }
  Ok(())
}

fn read_hook_input() -> Result<serde_json::Value> {
  let stdin = std::io::stdin();
  if stdin.is_terminal() {
    return Ok(serde_json::Value::Null);
  }
  let mut raw = String::new();
  stdin.lock().take(1024 * 1024).read_to_string(&mut raw)?;
  if raw.trim().is_empty() {
    return Ok(serde_json::Value::Null);
  }
  serde_json::from_str(&raw).context("stdin do hook não é JSON válido")
}

/// Painel de atividade dos agentes por projeto.
pub fn agents(db: &Database, all: bool, window: Option<i64>) -> Result<()> {
  let window = ActiveWindow::load(db, window)?;
  let now = dates::now();
  render::render_sessions(&agents::recent_sessions(db, all, now)?, now, window);
  Ok(())
}

/// Trilha de auditoria das ações dos agentes pelo MCP, da mais recente para a mais antiga.
pub fn agent_log(db: &Database, agent: Option<&str>, limit: i64) -> Result<()> {
  let author = agent.map(agents::agent_author);
  let actions = db.get_agent_actions(author.as_deref(), limit.clamp(1, 1000))?;
  if actions.is_empty() {
    println!("{}", "Nenhuma ação de agente registrada.".dimmed());
    return Ok(());
  }
  for action in actions {
    let mark = if action.ok { "ok".green() } else { "recusada".red() };
    let task = action.task_id.map(|id| format!(" #{id}")).unwrap_or_default();
    println!("{} {} {}{} {}  {}", action.at.dimmed(), render::agent_display(&action.agent).yellow(),
      action.tool.bold(), task.purple(), action.summary, mark);
  }
  Ok(())
}
