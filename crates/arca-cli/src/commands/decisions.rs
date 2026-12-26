//! Decisões pedidas pelos agentes.

use anyhow::Result;
use colored::Colorize;

use crate::decisions::{
  AttachmentKind, Decision, DecisionAttachment, DecisionKind, DecisionResolution, DecisionState,
};
use crate::persistence::Database;
use super::tasks::optional_project_id;

pub fn decisions_list(db: &Database, project: Option<&str>, include_all: bool) -> Result<()> {
  let project_id = optional_project_id(db, project)?;
  let state = (!include_all).then_some(DecisionState::Pending);
  let list = db.list_decisions(project_id, state)?;
  if list.is_empty() {
    println!("{}", if include_all { "Nenhuma decisão registrada." } else { "Nenhuma decisão pendente." }.dimmed());
    return Ok(());
  }
  for decision in &list {
    println!("{}", decision_line(decision));
  }
  Ok(())
}

fn decision_line(d: &Decision) -> String {
  let state_tag = match d.state {
    DecisionState::Pending => "PENDENTE".yellow(),
    DecisionState::Decided => "DECIDIDA".green(),
    DecisionState::Cancelled => "CANCELADA".dimmed(),
  };
  let kind_tag = match d.kind {
    DecisionKind::Approval => "aprovação".cyan(),
    DecisionKind::Alternatives => if d.allow_multiple { "múltipla escolha".cyan() } else { "alternativas".cyan() },
  };
  let mut extras = Vec::new();
  if let Some(p) = &d.project_name { extras.push(format!("@{p}").magenta().to_string()); }
  if let Some(tid) = d.task_id { extras.push(format!("tarefa #{tid}").dimmed().to_string()); }
  if d.attachment_count > 0 { extras.push(format!("{} anexo(s)", d.attachment_count).blue().to_string()); }
  let extra_str = if extras.is_empty() { String::new() } else { format!(" · {}", extras.join(" · ")) };
  format!("{} [{}] {} ({}){}", format!("#{}", d.id).purple(), state_tag, d.title, kind_tag, extra_str)
}

pub fn decision_show(db: &Database, id: i64) -> Result<()> {
  let d = db.get_decision(id)?;
  let attachments = db.get_decision_attachments(id)?;
  print_header(&d);
  if d.kind == DecisionKind::Alternatives && !d.options.is_empty() {
    print_options(&d);
  }
  if let Some(approved) = d.approved {
    println!("\nResposta: {}", if approved { "APROVADA".green() } else { "REJEITADA".red() });
  }
  if let Some(notes) = &d.notes {
    println!("\nAnotações:\n{notes}");
  }
  print_attachments(&attachments);
  Ok(())
}

fn print_header(d: &Decision) {
  println!("{} {}", format!("#{}", d.id).purple(), d.title.bold());
  println!("Estado: {} · Tipo: {} · Autor: {}", d.state.as_str(), d.kind.as_str(), d.created_by);
  if let Some(p) = &d.project_name { println!("Projeto: @{p}"); }
  if let Some(tid) = d.task_id {
    println!("Tarefa: #{tid}{}", d.task_title.as_deref().map(|t| format!(" — {t}")).unwrap_or_default());
  }
  if let Some(ctx) = &d.context {
    println!("\n{ctx}");
  }
}

fn print_options(d: &Decision) {
  println!("\nAlternativas{}:", if d.allow_multiple { " (múltipla escolha)" } else { "" });
  for o in &d.options {
    let chosen = if d.selected_options.contains(&o.id) { "✓ ".green().to_string() } else { "  ".to_string() };
    let rec = if o.recommended { format!(" {}", "(recomendada)".green()) } else { String::new() };
    println!("{chosen}[{}] {}{rec}", o.id.cyan(), o.label);
    if let Some(desc) = &o.description {
      println!("    {}", desc.dimmed());
    }
  }
}

fn print_attachments(attachments: &[DecisionAttachment]) {
  if attachments.is_empty() {
    return;
  }
  println!("\nAnexos:");
  for a in attachments {
    let label = a.label.as_deref().unwrap_or("sem rótulo");
    match a.kind {
      AttachmentKind::Mermaid => println!("  - [Mermaid] {label} ({} bytes)", a.content_text.as_deref().map_or(0, str::len)),
      AttachmentKind::Image => println!("  - [Imagem {}] {label} ({} bytes)", a.mime_type.as_deref().unwrap_or("?"), a.content_blob.as_ref().map_or(0, Vec::len)),
    }
  }
}

pub fn decision_decide(db: &Database, id: i64, approve: bool, reject: bool, options: Vec<String>, notes: Option<&str>) -> Result<()> {
  let approved = if approve { Some(true) } else if reject { Some(false) } else { None };
  let d = db.resolve_decision(id, &DecisionResolution {
    selected_options: options,
    approved,
    notes: notes.map(str::to_string),
  })?;
  println!("{} #{} {}", "Decisão registrada:".green(), d.id, d.title);
  Ok(())
}

pub fn decision_reopen(db: &Database, id: i64) -> Result<()> {
  let d = db.reopen_decision(id)?;
  println!("{} #{} {}", "Decisão reaberta:".yellow(), d.id, d.title);
  Ok(())
}
