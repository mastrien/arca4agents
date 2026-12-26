//! Módulo de tomada de decisão: pedidos assíncronos de decisão com alternativas ou
//! aprovação/rejeição, anotações livres e anexos (diagramas Mermaid ou imagens até 5 MB).

mod base64;
mod model;
mod validation;
#[cfg(test)]
mod tests;

use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, Row, Transaction, TransactionBehavior, params};
use std::collections::HashSet;

use crate::persistence::Database;

pub use base64::{decode_base64, decode_base64_bounded, encode_base64};
pub use model::{
  AttachmentKind, Decision, DecisionAttachment, DecisionKind, DecisionOption, DecisionResolution,
  DecisionState, NewAttachment, NewDecision,
};
pub use validation::{
  MAX_ATTACHMENTS, MAX_CONTEXT, MAX_IMAGE_BYTES, MAX_MERMAID_BYTES, MAX_NOTES, MAX_OPTIONS,
  MAX_OPTION_DESC, MAX_OPTION_LABEL, MAX_TITLE, detect_image_mime, load_image_from_path,
  validate_image_bytes, validate_mermaid_text, validate_options,
};
use validation::{normalize_label, validate_len};

const DECISION_SELECT: &str = "SELECT d.decision_id, COALESCE(d.uuid, ''), d.title, d.context, d.kind,
    d.allow_multiple, d.options_json, d.state, d.selected_options_json, d.approved, d.notes,
    d.project_id, p.project_name, d.task_id, t.task_title, d.created_by,
    COALESCE(d.created_at, ''), COALESCE(d.updated_at, ''), d.decided_at,
    (SELECT COUNT(*) FROM decision_attachments a WHERE a.decision_id = d.decision_id),
    (SELECT COUNT(*) FROM decision_attachments a WHERE a.decision_id = d.decision_id AND a.kind = 'MERMAID'),
    (SELECT COUNT(*) FROM decision_attachments a WHERE a.decision_id = d.decision_id AND a.kind = 'IMAGE')
  FROM decisions d
    LEFT JOIN projects p ON p.project_id = d.project_id
    LEFT JOIN tasks t ON t.task_id = d.task_id";

fn decision_from_row(row: &Row) -> rusqlite::Result<Decision> {
  let options_json: String = row.get(6)?;
  let options: Vec<DecisionOption> = serde_json::from_str(&options_json).unwrap_or_default();
  let selected_json: Option<String> = row.get(8)?;
  let selected_options: Vec<String> = selected_json
    .and_then(|s| serde_json::from_str(&s).ok())
    .unwrap_or_default();
  let approved: Option<i64> = row.get(9)?;
  let attachment_count: i64 = row.get(19)?;
  let mermaid_count: i64 = row.get(20)?;
  let image_count: i64 = row.get(21)?;
  Ok(Decision {
    id: row.get(0)?,
    uuid: row.get(1)?,
    title: row.get(2)?,
    context: row.get(3)?,
    kind: DecisionKind::from_sql(&row.get::<_, String>(4)?)?,
    allow_multiple: row.get::<_, i64>(5)? != 0,
    options,
    state: DecisionState::from_sql(&row.get::<_, String>(7)?)?,
    selected_options,
    approved: approved.map(|v| v != 0),
    notes: row.get(10)?,
    project_id: row.get(11)?,
    project_name: row.get(12)?,
    task_id: row.get(13)?,
    task_title: row.get(14)?,
    created_by: row.get(15)?,
    created_at: row.get(16)?,
    updated_at: row.get(17)?,
    decided_at: row.get(18)?,
    attachment_count: attachment_count.max(0) as usize,
    has_mermaid: mermaid_count > 0,
    has_image: image_count > 0,
  })
}

impl Database {
  pub fn create_decision(&self, input: &NewDecision) -> Result<i64> {
    let title = input.title.trim();
    if title.is_empty() {
      bail!("A decisão precisa de um título.");
    }
    validate_len(title, MAX_TITLE, "O título da decisão")?;

    let context = match input.context.map(str::trim).filter(|s| !s.is_empty()) {
      None => None,
      Some(c) => {
        validate_len(c, MAX_CONTEXT, "O contexto da decisão")?;
        Some(c.to_string())
      }
    };

    let (allow_multiple, options) = validate_options(input.kind, input.allow_multiple, &input.options)?;
    let options_json = serde_json::to_string(&options)?;

    if input.attachments.len() > MAX_ATTACHMENTS {
      bail!("Uma decisão pode ter no máximo {MAX_ATTACHMENTS} anexos.");
    }

    let mut validated_attachments = Vec::with_capacity(input.attachments.len());
    for att in &input.attachments {
      let label = normalize_label(att.label.as_deref())?;
      match att.kind {
        AttachmentKind::Mermaid => {
          let text = att.content_text.as_deref().ok_or_else(|| anyhow::anyhow!("Anexo Mermaid sem código."))?;
          let text = validate_mermaid_text(text)?;
          validated_attachments.push((att.kind, label, Some("text/vnd.mermaid".to_string()), Some(text), None));
        }
        AttachmentKind::Image => {
          let blob = att.content_blob.as_ref().ok_or_else(|| anyhow::anyhow!("Anexo de imagem sem conteúdo."))?;
          let mime = validate_image_bytes(blob)?;
          validated_attachments.push((att.kind, label, Some(mime.to_string()), None, Some(blob.clone())));
        }
      }
    }

    let tx = Transaction::new_unchecked(self.conn(), TransactionBehavior::Immediate)?;
    tx.execute(
      "INSERT INTO decisions (title, context, kind, allow_multiple, options_json, state, project_id, task_id, created_by)
        VALUES (?1, ?2, ?3, ?4, ?5, 'PENDING', ?6, ?7, ?8)",
      params![
        title,
        context,
        input.kind.as_str(),
        i64::from(allow_multiple),
        options_json,
        input.project_id,
        input.task_id,
        input.created_by,
      ],
    )?;
    let decision_id = tx.last_insert_rowid();

    for (idx, (kind, label, mime, text, blob)) in validated_attachments.into_iter().enumerate() {
      tx.execute(
        "INSERT INTO decision_attachments (decision_id, kind, label, mime_type, content_text, content_blob, sort_order)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![decision_id, kind.as_str(), label, mime, text, blob, idx as i64],
      )?;
    }

    tx.commit()?;
    Ok(decision_id)
  }

  pub fn get_decision(&self, id: i64) -> Result<Decision> {
    self.conn().query_row(
      &format!("{DECISION_SELECT} WHERE d.decision_id = ?1"),
      params![id],
      decision_from_row,
    ).optional()?.ok_or_else(|| anyhow::anyhow!("Decisão #{id} não encontrada."))
  }

  pub fn get_decision_attachments(&self, decision_id: i64) -> Result<Vec<DecisionAttachment>> {
    let mut stmt = self.conn().prepare(
      "SELECT attachment_id, COALESCE(uuid, ''), decision_id, kind, label, mime_type,
          content_text, content_blob, sort_order, COALESCE(created_at, '')
        FROM decision_attachments
        WHERE decision_id = ?1
        ORDER BY sort_order ASC, attachment_id ASC",
    )?;
    let rows = stmt.query_map(params![decision_id], |r| {
      Ok(DecisionAttachment {
        id: r.get(0)?,
        uuid: r.get(1)?,
        decision_id: r.get(2)?,
        kind: AttachmentKind::from_sql(&r.get::<_, String>(3)?)?,
        label: r.get(4)?,
        mime_type: r.get(5)?,
        content_text: r.get(6)?,
        content_blob: r.get(7)?,
        sort_order: r.get(8)?,
        created_at: r.get(9)?,
      })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
  }

  pub fn list_decisions(&self, project_id: Option<i64>, state: Option<DecisionState>) -> Result<Vec<Decision>> {
    let mut clauses = Vec::new();
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(pid) = project_id {
      clauses.push(format!("d.project_id = ?{}", values.len() + 1));
      values.push(pid.into());
    }
    if let Some(st) = state {
      clauses.push(format!("d.state = ?{}", values.len() + 1));
      values.push(st.as_str().to_string().into());
    }
    let where_sql = if clauses.is_empty() {
      String::new()
    } else {
      format!(" WHERE {}", clauses.join(" AND "))
    };
    let sql = format!(
      "{DECISION_SELECT}{where_sql}
       ORDER BY CASE d.state WHEN 'PENDING' THEN 0 WHEN 'DECIDED' THEN 1 ELSE 2 END,
         d.updated_at DESC, d.decision_id DESC"
    );
    let mut stmt = self.conn().prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(values), decision_from_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
  }

  pub fn resolve_decision(&self, id: i64, resolution: &DecisionResolution) -> Result<Decision> {
    let decision = self.get_decision(id)?;
    if decision.state == DecisionState::Cancelled {
      bail!("Não é possível responder a uma decisão cancelada.");
    }
    let notes = match resolution.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
      None => None,
      Some(n) => {
        validate_len(n, MAX_NOTES, "As anotações")?;
        Some(n.to_string())
      }
    };

    let (selected_json, approved): (Option<String>, Option<i64>) = match decision.kind {
      DecisionKind::Approval => {
        let Some(flag) = resolution.approved else {
          bail!("Informe se a decisão foi aprovada ou rejeitada.");
        };
        (None, Some(i64::from(flag)))
      }
      DecisionKind::Alternatives => {
        let valid_ids: HashSet<&str> = decision.options.iter().map(|o| o.id.as_str()).collect();
        let mut selected = Vec::new();
        let mut seen = HashSet::new();
        for raw_id in &resolution.selected_options {
          let opt_id = raw_id.trim();
          if !valid_ids.contains(opt_id) {
            bail!("Opção inválida para a decisão #{id}: {opt_id}");
          }
          if seen.insert(opt_id.to_string()) {
            selected.push(opt_id.to_string());
          }
        }
        if !decision.allow_multiple && selected.len() > 1 {
          bail!("Esta decisão aceita apenas uma alternativa.");
        }
        if selected.is_empty() && notes.is_none() {
          bail!("Escolha pelo menos uma alternativa ou escreva uma anotação.");
        }
        (Some(serde_json::to_string(&selected)?), None)
      }
    };

    self.conn().execute(
      "UPDATE decisions
         SET state = 'DECIDED',
             selected_options_json = ?1,
             approved = ?2,
             notes = ?3,
             decided_at = DATETIME('now', 'localtime'),
             updated_at = DATETIME('now', 'localtime')
       WHERE decision_id = ?4",
      params![selected_json, approved, notes, id],
    )?;
    self.get_decision(id)
  }

  /// Responde só se a decisão ainda estiver pendente: a resposta (ou o cancelamento) que chegou antes,
  /// por exemplo do app em outro processo, fica valendo. Devolve se esta resposta foi a gravada.
  pub fn resolve_pending_decision(&self, id: i64, resolution: &DecisionResolution) -> Result<bool> {
    let tx = Transaction::new_unchecked(self.conn(), TransactionBehavior::Immediate)?;
    if self.get_decision(id)?.state != DecisionState::Pending {
      return Ok(false);
    }
    self.resolve_decision(id, resolution)?;
    tx.commit()?;
    Ok(true)
  }

  pub fn reopen_decision(&self, id: i64) -> Result<Decision> {
    let decision = self.get_decision(id)?;
    if decision.state == DecisionState::Cancelled {
      bail!("Não é possível reabrir uma decisão cancelada.");
    }
    if decision.state == DecisionState::Pending {
      return Ok(decision);
    }
    self.conn().execute(
      "UPDATE decisions
         SET state = 'PENDING',
             selected_options_json = NULL,
             approved = NULL,
             notes = NULL,
             decided_at = NULL,
             updated_at = DATETIME('now', 'localtime')
       WHERE decision_id = ?1",
      params![id],
    )?;
    self.get_decision(id)
  }

  pub fn cancel_decision(&self, id: i64, required_creator: Option<&str>) -> Result<()> {
    let decision = self.get_decision(id)?;
    if let Some(creator) = required_creator
      && decision.created_by != creator
    {
      bail!("Apenas quem registrou a decisão #{id} pode cancelá-la.");
    }
    if decision.state != DecisionState::Pending {
      bail!("Só é possível cancelar decisões pendentes.");
    }
    self.conn().execute(
      "UPDATE decisions
         SET state = 'CANCELLED',
             updated_at = DATETIME('now', 'localtime')
       WHERE decision_id = ?1",
      params![id],
    )?;
    Ok(())
  }

  pub fn delete_decision(&self, id: i64) -> Result<()> {
    let changed = self.conn().execute("DELETE FROM decisions WHERE decision_id = ?1", params![id])?;
    if changed == 0 {
      bail!("Decisão #{id} não encontrada.");
    }
    Ok(())
  }

  pub fn count_pending_decisions(&self) -> Result<usize> {
    let n: i64 = self.conn().query_row(
      "SELECT COUNT(*) FROM decisions WHERE state = 'PENDING'",
      [],
      |r| r.get(0),
    )?;
    Ok(n.max(0) as usize)
  }

  pub fn count_pending_decisions_by(&self, created_by: &str) -> Result<usize> {
    let n: i64 = self.conn().query_row(
      "SELECT COUNT(*) FROM decisions WHERE state = 'PENDING' AND created_by = ?1",
      params![created_by],
      |r| r.get(0),
    )?;
    Ok(n.max(0) as usize)
  }
}
