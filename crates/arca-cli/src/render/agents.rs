//! Sessões e sugestões dos agentes.

use chrono::NaiveDateTime;
use colored::{ColoredString, Colorize};

use crate::{agents, dates, suggestions};
use crate::agents::{ActiveWindow, Activity};
use crate::dates::humanize_ago;
use crate::persistence::{AGENT_PREFIX, Session, Suggestion};
use super::tasks::{print_indented, separator};

/// Como uma sessão aparece no painel de atividade.
pub fn session_label(session: &Session, now: NaiveDateTime, window: ActiveWindow) -> ColoredString {
  match agents::activity(session, now, window) {
    Activity::Working => "trabalhando".green().bold(),
    Activity::PossiblyStopped => "possivelmente parada".yellow(),
    Activity::Waiting => "esperando você".cyan().bold(),
    Activity::Ended => "encerrada".dimmed(),
  }
}

/// `mcp:claude-code:1234` → `mcp 1234`; `manual:...` → `manual`; UUIDs → primeiros 8 caracteres.
pub(super) fn short_session_id(id: &str) -> String {
  if let Some(rest) = id.strip_prefix("mcp:") {
    return format!("mcp {}", rest.rsplit(':').next().unwrap_or(rest));
  }
  if id.starts_with("manual:") {
    return "manual".to_string();
  }
  id.chars().take(8).collect()
}

pub fn render_sessions(sessions: &[Session], now: NaiveDateTime, window: ActiveWindow) {
  if sessions.is_empty() {
    println!("{}", "Nenhuma sessão de agente registrada.".dimmed());
    return;
  }

  // Agrupa por projeto mantendo a ordem (mais recente primeiro).
  let mut groups: Vec<(Option<String>, Vec<&Session>)> = Vec::new();
  for session in sessions {
    match groups.iter_mut().find(|(name, _)| *name == session.project_name) {
      Some((_, list)) => list.push(session),
      None => groups.push((session.project_name.clone(), vec![session])),
    }
  }

  for (name, list) in groups {
    match name {
      Some(name) => println!("{}", name.magenta().bold()),
      None => println!("{}", "(sem projeto)".dimmed()),
    }
    for session in list {
      let ago = dates::parse_datetime(&session.last_seen_at)
        .map(|t| humanize_ago(t, now))
        .unwrap_or_else(|| session.last_seen_at.clone());
      let short_id = short_session_id(&session.session_id);
      let mut line = format!("  {} {}  {} {} última atividade {}",
        session.agent.yellow(),
        short_id.dimmed(),
        session_label(session, now, window),
        separator(),
        ago,
      );
      if let (Some(id), Some(title)) = (session.task_id, &session.task_title) {
        line.push_str(&format!(" {} em {} {}", separator(), format!("#{id}").purple(), title));
      }
      if session.project_name.is_none() {
        let origin = agents::origin(&session.session_id, &session.cwd);
        line.push_str(&format!(" {} {}", separator(), origin.dimmed()));
      }
      if let Some(url) = &session.remote_url {
        line.push_str(&format!(" {} {}", separator(), url.blue()));
      }
      println!("{line}");
    }
  }
}

pub fn agent_display(created_by: &str) -> &str {
  created_by.strip_prefix(AGENT_PREFIX).unwrap_or(created_by)
}

pub fn render_suggestions(suggestions: &[Suggestion], now: NaiveDateTime) {
  if suggestions.is_empty() {
    println!("{}", "Nenhuma sugestão pendente.".dimmed());
    return;
  }
  for suggestion in suggestions {
    let ago = dates::parse_datetime(&suggestion.created_at)
      .map(|t| humanize_ago(t, now))
      .unwrap_or_else(|| suggestion.created_at.clone());
    let state = match suggestion.state {
      crate::persistence::SuggestionState::Pending => "".normal(),
      crate::persistence::SuggestionState::Approved => " aprovada".green(),
      crate::persistence::SuggestionState::Rejected => " rejeitada".red(),
    };
    println!("{} {} propõe {} {} {}  {}{}",
      format!("[{}]", suggestion.id).purple(),
      agent_display(&suggestion.created_by).yellow(),
      suggestions::describe(suggestion).bold(),
      format!("#{}", suggestion.task_id).purple(),
      suggestion.task_title,
      ago.dimmed(),
      state,
    );
    if let Some(reason) = &suggestion.reason {
      println!("    {} {}", "motivo:".dimmed(), reason);
    }
    if let Some(reason) = &suggestion.rejection_reason {
      println!("    {} {}", "rejeitada porque:".dimmed(), reason);
    }
    if let Some(notes) = suggestions::proposed_notes(suggestion) {
      println!("    {}", "notas propostas:".dimmed());
      print_indented(notes);
    }
  }
}
