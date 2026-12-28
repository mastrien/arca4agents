//! Sugestões de agentes (decisão 5): o agente propõe, só o usuário aplica.

use anyhow::{bail, Result};
use serde_json::Value;

use crate::dates;
use crate::recurrence::ScheduleChange;
use crate::persistence::{Database, Status, Suggestion, SuggestionAction, SuggestionState, TaskEdit};

fn pending(db: &Database, id: i64) -> Result<Suggestion> {
  let suggestion = db.get_suggestion(id)?;
  if suggestion.state != SuggestionState::Pending {
    bail!("A sugestão [{id}] já foi resolvida");
  }
  Ok(suggestion)
}

/// Aplica a mudança proposta, com as permissões do usuário.
fn apply(db: &Database, suggestion: &Suggestion) -> Result<()> {
  let payload = &suggestion.payload;
  let id = suggestion.task_id;
  match suggestion.action {
    SuggestionAction::Done => db.change_task_status(id, Status::Done),
    SuggestionAction::Delete => db.delete_task(id),
    SuggestionAction::Move => {
      let to = match payload.get("to").and_then(|v| v.as_str()) {
        Some("CART") => Status::Cart,
        Some("SHELF") => Status::Shelf,
        other => bail!("Destino inválido na sugestão: {other:?}"),
      };
      db.change_task_status(id, to)
    }
    SuggestionAction::Edit => apply_edit(db, id, payload),
  }
}

fn apply_edit(db: &Database, task_id: i64, payload: &Value) -> Result<()> {
  let current = db.get_task(task_id)?;
  let today = dates::today();
  let parse_date = |v: &Value| dates::parse_due(v.as_str().unwrap_or_default(), today);
  let due = clearable(payload, "due", parse_date)?;
  let project_id = clearable(payload, "project", |v| db.project_id(v.as_str().unwrap_or_default()))?;
  let every = clearable(payload, "repeat_every_days", |v| match v.as_i64() {
    Some(0) => Ok(0),
    Some(days) => dates::validate_repeat_days(days),
    None => bail!("Intervalo periódico inválido na sugestão: {v:?}"),
  })?.map(|days| days.filter(|d| *d != 0));
  let start = clearable(payload, "repeat_anchor", parse_date)?.flatten();
  let daily = payload.get("daily").and_then(Value::as_bool);
  let schedule = ScheduleChange { daily, every, start, due }.resolve(&current, today)?;
  db.edit_task(task_id, TaskEdit {
    title: payload.get("title").and_then(Value::as_str),
    project_id,
    notes: payload.get("notes").map(Value::as_str),
    ..schedule
  })
}

/// Campo ausente: `None`. `null`: `Some(None)`, que limpa. Com valor: o resultado de `parse`.
fn clearable<T>(payload: &Value, field: &str, parse: impl FnOnce(&Value) -> Result<T>) -> Result<Option<Option<T>>> {
  match payload.get(field) {
    None => Ok(None),
    Some(Value::Null) => Ok(Some(None)),
    Some(value) => Ok(Some(Some(parse(value)?))),
  }
}

/// Aplica e marca como aprovada. Devolve a sugestão como estava antes de aplicar.
pub fn approve(db: &Database, id: i64) -> Result<Suggestion> {
  let suggestion = pending(db, id)?;
  apply(db, &suggestion)?;
  // Se a sugestão era apagar, a linha dela já saiu junto com a tarefa.
  db.resolve_suggestion(id, SuggestionState::Approved, None)?;
  Ok(suggestion)
}

/// Tamanho máximo do motivo da rejeição, em caracteres (o mesmo do motivo da sugestão no MCP).
pub const MAX_REJECTION_REASON: usize = 500;

/// Rejeita, com um motivo opcional para o agente ler. Motivo vazio ou só com espaços conta como nenhum.
pub fn reject(db: &Database, id: i64, reason: Option<&str>) -> Result<Suggestion> {
  let reason = reason.map(str::trim).filter(|r| !r.is_empty());
  if let Some(r) = reason
    && r.chars().count() > MAX_REJECTION_REASON
  {
    bail!("O motivo da rejeição passa de {MAX_REJECTION_REASON} caracteres");
  }
  let suggestion = pending(db, id)?;
  db.resolve_suggestion(id, SuggestionState::Rejected, reason)?;
  Ok(suggestion)
}

/// Aprovar põe a tarefa no carrinho? Quem aprova confere o limite dele depois.
pub fn enters_cart(suggestion: &Suggestion) -> bool {
  suggestion.action == SuggestionAction::Move && suggestion.payload.get("to").and_then(Value::as_str) == Some("CART")
}

/// Texto inteiro das notas propostas, para o usuário ler antes de aprovar.
pub fn proposed_notes(suggestion: &Suggestion) -> Option<&str> {
  (suggestion.action == SuggestionAction::Edit).then(|| suggestion.payload.get("notes")?.as_str()).flatten()
}

/// "concluir", "mover para o carrinho", "editar (título → 'x', prazo → 2026-11-05)", "apagar".
pub fn describe(suggestion: &Suggestion) -> String {
  let payload = &suggestion.payload;
  match suggestion.action {
    SuggestionAction::Done => "concluir".to_string(),
    SuggestionAction::Delete => "apagar".to_string(),
    SuggestionAction::Move => match payload.get("to").and_then(|v| v.as_str()) {
      Some("CART") => "mover para o carrinho".to_string(),
      Some("SHELF") => "mover para a estante".to_string(),
      _ => "mover".to_string(),
    },
    SuggestionAction::Edit => format!("editar ({})", describe_edit(payload).join(", ")),
  }
}

fn describe_edit(payload: &Value) -> Vec<String> {
  let mut changes = Vec::new();
  if let Some(title) = payload.get("title").and_then(|v| v.as_str()) {
    changes.push(format!("título → '{title}'"));
  }
  match payload.get("due") {
    Some(Value::Null) => changes.push("sem prazo".to_string()),
    Some(due) => changes.push(format!("prazo → {}", due.as_str().unwrap_or("?"))),
    None => {}
  }
  if let Some(daily) = payload.get("daily").and_then(|v| v.as_bool()) {
    changes.push(if daily { "tornar diária" } else { "deixar de ser diária" }.to_string());
  }
  match payload.get("project") {
    Some(Value::Null) => changes.push("sem projeto".to_string()),
    Some(project) => changes.push(format!("projeto → {}", project.as_str().unwrap_or("?"))),
    None => {}
  }
  match payload.get("repeat_every_days") {
    Some(Value::Null) => changes.push("sem repetição periódica".to_string()),
    Some(days) if days.as_i64() == Some(0) => changes.push("sem repetição periódica".to_string()),
    Some(days) => changes.push(format!("repetir a cada {} dias", days.as_i64().unwrap_or(0))),
    None => {}
  }
  if let Some(anchor) = payload.get("repeat_anchor").and_then(|v| v.as_str()) {
    changes.push(format!("início → {anchor}"));
  }
  // Sem o texto: este resumo também vai para a trilha de auditoria. Quem mostra usa `proposed_notes`.
  match payload.get("notes") {
    Some(Value::Null) => changes.push("sem notas".to_string()),
    Some(_) => changes.push("notas novas".to_string()),
    None => {}
  }
  changes
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::persistence::{NewTask, Policy, USER};

  #[test]
  fn approving_applies_the_suggested_change() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    let id = db.add_task(NewTask { title: "x", daily: false, status: Status::Cart, due_date: None, project_id: Some(project), created_by: USER, ..Default::default() }).unwrap();

    let edit = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit,
      &serde_json::json!({"title": "novo", "due": "2026-11-05", "project": null}), None).unwrap();
    assert_eq!(describe(&db.get_suggestion(edit).unwrap()), "editar (título → 'novo', prazo → 2026-11-05, sem projeto)");
    approve(&db, edit).unwrap();
    let task = db.get_task(id).unwrap();
    assert_eq!(task.title, "novo");
    assert_eq!(task.due_date.map(|d| d.to_string()).as_deref(), Some("2026-11-05"));
    assert_eq!(task.project_id, None);
    assert!(approve(&db, edit).is_err(), "não aprova duas vezes");

    let move_ = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Move, &serde_json::json!({"to": "SHELF"}), None).unwrap();
    reject(&db, move_, Some("  ainda estou usando  ")).unwrap();
    assert_eq!(db.get_task(id).unwrap().status, Status::Cart);
    assert_eq!(db.get_suggestion(move_).unwrap().rejection_reason.as_deref(), Some("ainda estou usando"));
    let blank = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Done, &serde_json::json!({}), None).unwrap();
    assert!(reject(&db, blank, Some(&"x".repeat(MAX_REJECTION_REASON + 1))).is_err(), "motivo longo demais");
    assert_eq!(db.get_suggestion(blank).unwrap().state, SuggestionState::Pending);
    reject(&db, blank, Some("   ")).unwrap();
    assert_eq!(db.get_suggestion(blank).unwrap().rejection_reason, None);

    // Sugestão periódica ajusta âncora e due_date; conflito daily+periódica é recusado; daily limpa periodicidade.
    let today = dates::today();
    let start = today + chrono::Duration::days(4);
    let periodic = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit,
      &serde_json::json!({"repeat_every_days": 15, "repeat_anchor": start.to_string()}), None).unwrap();
    assert!(describe(&db.get_suggestion(periodic).unwrap()).contains("repetir a cada 15 dias"));
    approve(&db, periodic).unwrap();
    let task = db.get_task(id).unwrap();
    assert!(!task.daily);
    assert_eq!(task.repeat_every_days, Some(15));
    assert_eq!(task.repeat_anchor, Some(start));
    assert_eq!(task.due_date, Some(start));

    let conflict = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit,
      &serde_json::json!({"daily": true, "repeat_every_days": 7}), None).unwrap();
    assert!(approve(&db, conflict).is_err());

    let to_daily = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit,
      &serde_json::json!({"daily": true}), None).unwrap();
    approve(&db, to_daily).unwrap();
    let task = db.get_task(id).unwrap();
    assert!(task.daily);
    assert_eq!((task.repeat_every_days, task.repeat_anchor), (None, None));

    // Notas: o resumo não traz o texto (vai para a auditoria), quem mostra a sugestão recebe inteiro.
    let notes = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit,
      &serde_json::json!({"notes": "linha 1\nlinha 2"}), None).unwrap();
    let suggestion = db.get_suggestion(notes).unwrap();
    assert_eq!(describe(&suggestion), "editar (notas novas)");
    assert_eq!(proposed_notes(&suggestion), Some("linha 1\nlinha 2"));
    approve(&db, notes).unwrap();
    assert_eq!(db.get_task(id).unwrap().notes.as_deref(), Some("linha 1\nlinha 2"));
    let clear = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Edit, &serde_json::json!({"notes": null}), None).unwrap();
    assert_eq!(describe(&db.get_suggestion(clear).unwrap()), "editar (sem notas)");
    approve(&db, clear).unwrap();
    assert_eq!(db.get_task(id).unwrap().notes, None);

    let delete = db.add_suggestion(id, "agent:claude-code", SuggestionAction::Delete, &serde_json::json!({}), None).unwrap();
    approve(&db, delete).unwrap();
    assert!(db.get_task(id).is_err());
  }
}
