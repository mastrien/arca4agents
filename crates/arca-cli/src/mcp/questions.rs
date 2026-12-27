//! Decisão perguntada na própria conversa (`request_decision` com `wait`).

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
  CallToolResponse, CallToolResult, ClientResult, ContentBlock, ElicitRequest, InputRequest, InputRequests,
  InputRequiredResult, ProtocolVersion, ServerRequest,
};
use rmcp::service::{PeerRequestOptions, RequestContext, RoleServer};
use serde_json::{Value, json};
use std::time::Duration;

use arca_core::decisions::DecisionState;
use crate::ask;
use crate::persistence::SessionState;
use super::ArcaServer;
use super::decisions::decision_mcp_json;
use super::params::RequestDecisionParams;
use super::text::to_text;

/// Quanto a ferramenta espera pela resposta na conversa.
const ASK_TIMEOUT: Duration = Duration::from_secs(4 * 60);
/// De quanto em quanto tempo ela olha se a resposta veio por um app.
const ASK_POLL: Duration = Duration::from_secs(1);
/// Nome da pergunta e prefixo do `request_state` no protocolo 2026-07-28.
pub(super) const ASK_KEY: &str = "decisao";
const ASK_STATE: &str = "decisao:";

pub(super) fn to_response(text: String) -> CallToolResponse {
  CallToolResult::success(vec![ContentBlock::text(text)]).into()
}

impl ArcaServer {
  /// Registra a decisão e mostra a pergunta na conversa, do jeito que a versão do protocolo permite.
  pub(super) async fn ask_decision(&self, p: RequestDecisionParams, context: &RequestContext<RoleServer>) -> Result<CallToolResponse, String> {
    let created: Value = serde_json::from_str(&self.register_decision(Parameters(p))?).map_err(|e| e.to_string())?;
    let id = created["id"].as_i64().ok_or("A decisão foi registrada sem id.")?;
    if !ask::is_supported(context.client_capabilities().as_ref()) {
      return self.question_result(id, "Este cliente não aceita perguntas na conversa.");
    }
    // Daqui em diante a decisão já existe: uma falha ao perguntar a deixa na fila, sem virar erro.
    let version = context.protocol_version().unwrap_or_default();
    let form = match self.with_db(|db| ask::form(&Self::visible_decision(db, id)?, &version)) {
      Ok(form) => form,
      Err(error) => return self.question_result(id, &error),
    };
    self.show_as_waiting();
    if version >= ProtocolVersion::V_2026_07_28 {
      let questions = InputRequests::from([(ASK_KEY.to_string(), InputRequest::Elicitation(ElicitRequest::new(form)))]);
      return Ok(InputRequiredResult::new(Some(questions), Some(format!("{ASK_STATE}{id}"))).into());
    }
    let request = ServerRequest::ElicitRequest(ElicitRequest::new(form));
    let mut question = match context.peer.send_cancellable_request(request, PeerRequestOptions::no_options()).await {
      Ok(question) => question,
      Err(error) => return self.question_result(id, &format!("A pergunta não pôde ser mostrada ({error}).")),
    };
    let reason = tokio::select! {
      answer = &mut question.rx => return match answer {
        Ok(Ok(ClientResult::ElicitResult(answer))) => match serde_json::to_value(answer) {
          Ok(answer) => self.record_answer(id, &answer),
          Err(error) => self.question_result(id, &format!("A resposta não pôde ser lida ({error}).")),
        },
        Ok(Err(error)) => self.question_result(id, &format!("O cliente não mostrou a pergunta ({error}).")),
        _ => self.question_result(id, "A pergunta ficou sem resposta."),
      },
      () = self.answered_elsewhere(id) => "",
      () = tokio::time::sleep(ASK_TIMEOUT) => "O tempo da pergunta acabou.",
      () = context.ct.cancelled() => "A chamada foi cancelada.",
    };
    // Fecha a pergunta no cliente; sem isto ela ficaria aberta depois de respondida no app.
    let _ = question.cancel(Some("a decisão não espera mais resposta na conversa".into())).await;
    self.question_result(id, reason)
  }

  /// Segunda chamada do protocolo 2026-07-28, com a resposta do usuário.
  pub(super) fn finish_question(&self, state: &str, answer: Option<&Value>) -> Result<CallToolResponse, String> {
    let id = state.strip_prefix(ASK_STATE).and_then(|id| id.parse().ok()).ok_or("request_state inválido.")?;
    // O cliente devolve o estado como quiser: só vale para uma decisão visível e deste agente.
    self.with_db(|db| {
      if Self::visible_decision(db, id)?.created_by != self.author {
        anyhow::bail!("Decisão #{id} não encontrada.");
      }
      Ok(())
    })?;
    match answer {
      Some(answer) => self.record_answer(id, answer),
      None => self.question_result(id, "A pergunta ficou sem resposta."),
    }
  }

  /// Grava a resposta dada na conversa, a não ser que a decisão já tenha sido respondida em outro lugar.
  fn record_answer(&self, id: i64, answer: &Value) -> Result<CallToolResponse, String> {
    let outcome = self.with_db(|db| {
      let decision = Self::visible_decision(db, id)?;
      let Some(resolution) = ask::resolution(&decision, answer) else {
        return Ok(Err("O usuário não respondeu na conversa.".to_string()));
      };
      Ok(db.resolve_pending_decision(id, &resolution).map(|recorded| (recorded, decision)).map_err(|e| format!("{e:#}")))
    })?;
    match outcome {
      Ok((recorded, decision)) => {
        if recorded {
          let _ = self.with_db(|db| {
            db.log_agent_action(&self.author, "request_decision", decision.task_id, &format!("decisão #{id} respondida na conversa"), true)
          });
        }
        self.question_result(id, "")
      }
      Err(reason) => self.question_result(id, &reason),
    }
  }

  /// A decisão como está agora. Se continua pendente, diz por que e que ela está na fila.
  fn question_result(&self, id: i64, reason: &str) -> Result<CallToolResponse, String> {
    let value = self.with_db(|db| {
      let decision = Self::visible_decision(db, id)?;
      let mut value = decision_mcp_json(&decision, Some(&db.get_decision_attachments(id)?));
      if decision.state == DecisionState::Pending {
        let note = format!("{reason} A decisão #{id} está na fila do usuário; consulte com get_decision e não repita o pedido.");
        value["message"] = json!(note.trim());
      }
      Ok(value)
    })?;
    to_text(value).map(to_response)
  }

  /// Com a pergunta aberta, o agente espera o usuário. A próxima ferramenta (ou o fim da pergunta, em
  /// `question_result`) volta a mostrá-lo trabalhando.
  fn show_as_waiting(&self) {
    let Ok(db) = self.db.lock() else { return };
    if let Ok(session) = self.activity_session(&db) {
      let _ = db.set_session_state(&session, SessionState::Waiting);
    }
  }

  /// Termina quando a decisão deixa de estar pendente (respondida ou cancelada por um app).
  async fn answered_elsewhere(&self, id: i64) {
    loop {
      tokio::time::sleep(ASK_POLL).await;
      // Sem `with_db`: ele conta como sinal de vida, e o agente apareceria trabalhando.
      let is_pending = self.db.lock().is_ok_and(|db| db.get_decision(id).is_ok_and(|d| d.state == DecisionState::Pending));
      if !is_pending {
        return;
      }
    }
  }
}
