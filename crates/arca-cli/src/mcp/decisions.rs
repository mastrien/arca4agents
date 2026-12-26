//! Ferramentas de decisões.

use rmcp::{tool, tool_router};
use rmcp::handler::server::tool::{InputResponses, RequestState};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock};
use rmcp::service::{RequestContext, RoleServer};
use serde_json::{Value, json};

use arca_core::decisions;
use arca_core::decisions::{
  AttachmentKind, Decision, DecisionAttachment, DecisionKind, DecisionOption, DecisionState, NewAttachment,
  NewDecision,
};
use crate::policy;
use crate::persistence::{Database, Policy, Task};
use super::ArcaServer;
use super::params::{
  AttachmentKindParam, DecisionAttachmentParam, DecisionIdParams, ListDecisionsParams, RequestDecisionParams,
};
use super::questions::{ASK_KEY, to_response};
use super::text::{filled, ToolResult, env_limit, to_text};

const DEFAULT_MAX_PENDING_DECISIONS: i64 = 20;

pub(super) fn decision_mcp_json(d: &Decision, attachments: Option<&[DecisionAttachment]>) -> Value {
  let mut obj = json!({
    "id": d.id,
    "title": d.title,
    "context": d.context,
    "kind": d.kind.as_str(),
    "allow_multiple": d.allow_multiple,
    "options": d.options,
    "state": d.state.as_str(),
    "selected_options": d.selected_options,
    "approved": d.approved,
    "notes": d.notes,
    "project": d.project_name,
    "task_id": d.task_id,
    "task_title": d.task_title,
    "created_by": d.created_by,
    "created_at": d.created_at,
    "decided_at": d.decided_at,
    "attachment_count": d.attachment_count,
    "has_mermaid": d.has_mermaid,
    "has_image": d.has_image,
  });
  if let Some(atts) = attachments {
    let serialized: Vec<Value> = atts.iter().map(|a| json!({
      "id": a.id,
      "kind": a.kind.as_str(),
      "label": a.label,
      "mime_type": a.mime_type,
      "mermaid": a.content_text,
      "byte_size": a.content_blob.as_ref().map(|b| b.len()),
    })).collect();
    obj["attachments"] = Value::Array(serialized);
  }
  obj
}

#[tool_router(router = decisions_router, vis = "pub(super)")]
impl ArcaServer {
  #[tool(description = "Registra um pedido assíncrono de decisão para o usuário (alternativas ou aprovar/rejeitar), opcionalmente com diagramas Mermaid e imagens locais (PNG/JPEG/WebP até 5 MB). Com wait = true, pergunta na própria conversa.")]
  pub(super) async fn request_decision(
    &self,
    Parameters(p): Parameters<RequestDecisionParams>,
    RequestState(state): RequestState,
    InputResponses(responses): InputResponses,
    context: RequestContext<RoleServer>,
  ) -> CallToolResponse {
    let response = match state {
      Some(state) => self.finish_question(&state, responses.unwrap_or_default().get(ASK_KEY)),
      None if p.wait == Some(true) => self.ask_decision(p, &context).await,
      None => self.register_decision(Parameters(p)).map(to_response),
    };
    response.unwrap_or_else(|error| CallToolResult::error(vec![ContentBlock::text(error)]).into())
  }

  pub(super) fn register_decision(&self, Parameters(p): Parameters<RequestDecisionParams>) -> ToolResult {
    let value = self.audited("request_decision", p.task_id, |db| {
      let task = p.task_id.map(|tid| Self::visible_task(db, tid)).transpose()?;
      let project_id = self.decision_project(db, filled(p.project.as_deref()), task.as_ref())?;
      reject_none_policy(db, project_id, task.as_ref(), "registrar")?;
      let max = env_limit("ARCA_MAX_PENDING_DECISIONS", DEFAULT_MAX_PENDING_DECISIONS) as usize;
      if db.count_pending_decisions_by(&self.author)? >= max {
        anyhow::bail!("Você já tem {max} decisões pendentes; espere o usuário responder antes de abrir mais.");
      }

      let kind: DecisionKind = p.kind.map(Into::into).unwrap_or(DecisionKind::Alternatives);
      let options = p.options.unwrap_or_default().into_iter().map(DecisionOption::from).collect();
      let attachments = p.attachments.unwrap_or_default().into_iter().map(load_attachment).collect::<anyhow::Result<Vec<_>>>()?;
      let id = db.create_decision(&NewDecision {
        title: &p.title,
        context: p.context.as_deref(),
        kind,
        allow_multiple: p.allow_multiple.unwrap_or(false),
        options,
        project_id,
        task_id: p.task_id,
        created_by: &self.author,
        attachments,
      })?;
      let decision = db.get_decision(id)?;
      let atts = db.get_decision_attachments(id)?;
      Ok(decision_mcp_json(&decision, Some(&atts)))
    }, |v| (v["task_id"].as_i64(), format!("registrou decisão #{} '{}'", v["id"].as_i64().unwrap_or(0), v["title"].as_str().unwrap_or(""))))?;
    to_text(value)
  }

  /// O projeto pedido; sem ele, o da pasta da sessão (se não for privado) ou o da tarefa.
  fn decision_project(&self, db: &Database, name: Option<&str>, task: Option<&Task>) -> anyhow::Result<Option<i64>> {
    if let Some(name) = name {
      return Ok(Some(Self::visible_project_by_name(db, name)?.id));
    }
    let cwd = self.current_cwd();
    let inferred = if cwd.is_empty() { None } else { db.project_for_path(&cwd)? };
    let project_id = match inferred {
      Some(id) if !db.is_project_private(Some(id))? => Some(id),
      _ => task.and_then(|t| t.project_id),
    };
    if project_id.is_none() && db.private_by_default()? {
      anyhow::bail!("Decisões sem projeto estão configuradas como privadas; informe um projeto público.");
    }
    Ok(project_id)
  }

  #[tool(description = "Lista pedidos de decisão (por padrão só os deste agente) e se o usuário já respondeu.")]
  pub(super) fn list_decisions(&self, Parameters(p): Parameters<ListDecisionsParams>) -> ToolResult {
    let value = self.with_db(|db| {
      let project_id = p.project.as_deref().map(str::trim).filter(|s| !s.is_empty())
        .map(|name| Self::visible_project_by_name(db, name).map(|proj| proj.id)).transpose()?;
      let private_default = db.private_by_default()?;
      let state = p.only_pending.unwrap_or(false).then_some(DecisionState::Pending);
      let include_all = p.include_all_agents.unwrap_or(false);
      let mut list = Vec::new();
      for d in db.list_decisions(project_id, state)? {
        if !(include_all || d.created_by == self.author) {
          continue;
        }
        if policy::is_decision_hidden(db, &d, private_default)? {
          continue;
        }
        list.push(decision_mcp_json(&d, None));
      }
      Ok(Value::Array(list))
    })?;
    to_text(value)
  }

  #[tool(description = "Obtém os detalhes e a resposta do usuário para uma decisão, incluindo código Mermaid e metadados das imagens (sem base64).")]
  pub(super) fn get_decision(&self, Parameters(p): Parameters<DecisionIdParams>) -> ToolResult {
    let value = self.with_db(|db| {
      let d = Self::visible_decision(db, p.id)?;
      let atts = db.get_decision_attachments(p.id)?;
      Ok(decision_mcp_json(&d, Some(&atts)))
    })?;
    to_text(value)
  }

  #[tool(description = "Cancela uma decisão pendente criada por este agente.")]
  pub(super) fn cancel_decision(&self, Parameters(p): Parameters<DecisionIdParams>) -> ToolResult {
    let value = self.audited("cancel_decision", None, |db| {
      let d = Self::visible_decision(db, p.id)?;
      let task = d.task_id.map(|id| Self::visible_task(db, id)).transpose()?;
      reject_none_policy(db, d.project_id, task.as_ref(), "cancelar")?;
      db.cancel_decision(p.id, Some(&self.author))?;
      Ok(json!({ "id": p.id, "task_id": d.task_id, "state": "CANCELLED", "title": d.title }))
    }, |v| (v["task_id"].as_i64(), format!("cancelou decisão #{} '{}'", p.id, v["title"].as_str().unwrap_or(""))))?;
    to_text(value)
  }
}

/// `verb`: "registrar" ou "cancelar".
fn reject_none_policy(db: &Database, project_id: Option<i64>, task: Option<&Task>, verb: &str) -> anyhow::Result<()> {
  if let Some(id) = project_id {
    let project = db.get_project(id)?;
    if project.policy == Policy::None {
      anyhow::bail!("Projeto '{}': política NONE, agentes não podem {verb} decisões", project.name);
    }
  }
  if let Some(task) = task
    && policy::effective(task.project_policy) == Policy::None
  {
    anyhow::bail!("Tarefa #{}: política NONE, agentes não podem {verb} decisões", task.id);
  }
  Ok(())
}

fn load_attachment(attachment: DecisionAttachmentParam) -> anyhow::Result<NewAttachment> {
  match attachment.kind {
    AttachmentKindParam::Mermaid => {
      let code = attachment.mermaid.ok_or_else(|| anyhow::anyhow!("Anexo MERMAID exige o campo 'mermaid'."))?;
      Ok(NewAttachment {
        kind: AttachmentKind::Mermaid,
        label: attachment.label,
        mime_type: None,
        content_text: Some(code),
        content_blob: None,
      })
    }
    AttachmentKindParam::Image => {
      let path = attachment.image_path.ok_or_else(|| anyhow::anyhow!("Anexo IMAGE exige o campo 'image_path'."))?;
      let (mime, bytes) = decisions::load_image_from_path(std::path::Path::new(&path))?;
      Ok(NewAttachment {
        kind: AttachmentKind::Image,
        label: attachment.label,
        mime_type: Some(mime),
        content_text: None,
        content_blob: Some(bytes),
      })
    }
  }
}
