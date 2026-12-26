//! Ferramentas de sugestões ao usuário.

use rmcp::{tool, tool_router};
use chrono::NaiveDate;
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};

use crate::{dates, policy};
use crate::persistence::{Database, Policy, Status, Suggestion, SuggestionAction, clean_notes};
use crate::recurrence::reject_daily_and_periodic;
use super::ArcaServer;
use super::params::{ListSuggestionsParams, SuggestChangeParams};
use super::text::{filled, none_clears, MAX_REASON, MAX_TITLE, ToolResult, clean_text, env_limit, shorten, to_text};

pub(super) const DEFAULT_MAX_PENDING_SUGGESTIONS: i64 = 20;

#[tool_router(router = suggestions_router, vis = "pub(super)")]
impl ArcaServer {
  #[tool(description = "Propõe ao usuário uma mudança numa tarefa que você não pode alterar (concluir, mover, editar, apagar). Ele aprova ou rejeita.")]
  pub(super) fn suggest_change(&self, Parameters(p): Parameters<SuggestChangeParams>) -> ToolResult {
    let today = dates::today();
    let value = self.audited("suggest_change", Some(p.id), |db| {
      let task = Self::visible_task(db, p.id)?;
      if policy::effective(task.project_policy) == Policy::None {
        anyhow::bail!("Tarefa #{}: política NONE, agentes só leem (nem sugestões)", task.id);
      }
      let max = env_limit("ARCA_MAX_PENDING_SUGGESTIONS", DEFAULT_MAX_PENDING_SUGGESTIONS);
      if db.count_pending_suggestions_by(&self.author)? >= max {
        anyhow::bail!("Você já tem {max} sugestões pendentes; espere o usuário resolver (arca suggestions) antes de propor mais");
      }
      let reason = p.reason.as_deref().map(|r| clean_text("reason", r, MAX_REASON)).transpose()?;
      let action: SuggestionAction = p.action.into();
      let title = p.title.as_deref().map(|t| clean_text("title", t, MAX_TITLE)).transpose()?;
      let payload = match action {
        SuggestionAction::Done | SuggestionAction::Delete => json!({}),
        SuggestionAction::Move => match p.to {
          Some(to) => json!({ "to": Status::from(to).as_str() }),
          None => anyhow::bail!("MOVE precisa de to (CART ou SHELF)"),
        },
        SuggestionAction::Edit => Self::edit_payload(db, &p, title.as_deref(), today)?,
      };

      let id = db.add_suggestion(task.id, &self.author, action, &payload, reason.as_deref())?;
      let suggestion = db.get_suggestion(id)?;
      Ok(json!({
        "suggestion_id": id,
        "task_id": task.id,
        "summary": crate::suggestions::describe(&suggestion),
        "state": suggestion.state.as_str(),
        "note": "Aguardando o usuário aprovar ou rejeitar (arca suggestions).",
      }))
    }, |v| (v["task_id"].as_i64(), format!("sugeriu {}", v["summary"].as_str().unwrap_or(""))))?;
    to_text(value)
  }

  #[tool(description = "Lista as sugestões feitas por este agente e se o usuário já aprovou ou rejeitou. Em rejection_reason vem o motivo da rejeição, quando o usuário deu um: leve-o em conta nas próximas sugestões.")]
  pub(super) fn list_suggestions(&self, Parameters(p): Parameters<ListSuggestionsParams>) -> ToolResult {
    let mine = self.with_db(|db| {
      let private_default = db.private_by_default()?;
      let mut out = Vec::new();
      for s in db.get_suggestions(p.only_pending.unwrap_or(false))? {
        if s.created_by == self.author && Self::is_suggestion_visible(db, &s, private_default)? {
          out.push(suggestion_json(&s));
        }
      }
      Ok(out)
    })?;
    to_text(Value::Array(mine))
  }
}

impl ArcaServer {
  /// Os campos pedidos, já validados, no formato que `suggestions::approve` aplica.
  fn edit_payload(db: &Database, p: &SuggestChangeParams, title: Option<&str>, today: NaiveDate) -> anyhow::Result<Value> {
    let mut changes = serde_json::Map::new();
    let mut set = |field: &str, value: Value| changes.insert(field.to_string(), value);
    if let Some(title) = title {
      set("title", json!(title));
    }
    if let Some(due) = p.due.as_deref().map(none_clears) {
      // Prazos relativos (+3d) são fixados agora, para não mudarem até a aprovação.
      set("due", json!(due.map(|d| dates::parse_due(d, today)).transpose()?.map(|d| d.to_string())));
    }
    let every = p.repeat_every_days.map(|days| (days != 0).then_some(days));
    reject_daily_and_periodic(p.daily == Some(true), every.flatten().is_some())?;
    if let Some(daily) = p.daily {
      set("daily", json!(daily));
    }
    if let Some(days) = every {
      set("repeat_every_days", json!(days.map(dates::validate_repeat_days).transpose()?));
    }
    if let Some(start) = filled(p.repeat_anchor.as_deref()) {
      set("repeat_anchor", json!(dates::parse_due(start, today)?.to_string()));
    }
    if let Some(project) = p.project.as_deref().map(none_clears) {
      set("project", json!(Self::suggested_project(db, project)?));
    }
    if let Some(notes) = p.notes.as_deref().map(none_clears) {
      // Texto vazio também propõe apagar as notas.
      set("notes", json!(notes.map(clean_notes).transpose()?.flatten()));
    }
    if changes.is_empty() {
      anyhow::bail!("EDIT precisa de pelo menos um campo (title, notes, due, daily, repeat_every_days, repeat_anchor ou project)");
    }
    Ok(Value::Object(changes))
  }

  fn suggested_project(db: &Database, name: Option<&str>) -> anyhow::Result<Option<String>> {
    match name {
      Some(name) => Ok(Some(Self::visible_project_by_name(db, name)?.name)),
      None => Self::reject_hidden_without_project(db).map(|()| None),
    }
  }

  /// Falso se a tarefa ou o projeto de destino ficou privado depois da sugestão.
  fn is_suggestion_visible(db: &Database, suggestion: &Suggestion, private_default: bool) -> anyhow::Result<bool> {
    let Ok(task) = db.get_task(suggestion.task_id) else { return Ok(false) };
    if policy::is_task_hidden(&task, private_default) {
      return Ok(false);
    }
    let target = suggestion.payload.get("project").and_then(Value::as_str)
      .map(|name| db.find_project_id(name)).transpose()?.flatten();
    Ok(target.is_none() || !db.is_project_private(target)?)
  }
}

fn suggestion_json(s: &Suggestion) -> Value {
  json!({
    "suggestion_id": s.id,
      "task_id": s.task_id,
      "task_title": shorten(&s.task_title, MAX_TITLE),
      "summary": crate::suggestions::describe(s),
      "reason": s.reason.as_deref().map(|r| shorten(r, MAX_REASON)),
      "state": s.state.as_str(),
      "rejection_reason": s.rejection_reason.as_deref().map(|r| shorten(r, MAX_REASON)),
      "created_at": s.created_at,
  })
}
