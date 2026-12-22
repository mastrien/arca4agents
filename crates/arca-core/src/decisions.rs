//! Módulo de tomada de decisão: pedidos assíncronos de decisão com alternativas ou
//! aprovação/rejeição, anotações livres e anexos (diagramas Mermaid ou imagens até 5 MB).

use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

use anyhow::{bail, Context, Result};
use rusqlite::{params, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::persistence::Database;

pub const MAX_TITLE: usize = 200;
pub const MAX_CONTEXT: usize = 4000;
pub const MAX_OPTION_LABEL: usize = 160;
pub const MAX_OPTION_DESC: usize = 600;
pub const MAX_OPTIONS: usize = 12;
pub const MAX_ATTACHMENTS: usize = 6;
pub const MAX_MERMAID_BYTES: usize = 64 * 1024;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_NOTES: usize = 4000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionKind {
  Alternatives,
  Approval,
}

impl DecisionKind {
  pub fn as_str(self) -> &'static str {
    match self {
      DecisionKind::Alternatives => "ALTERNATIVES",
      DecisionKind::Approval => "APPROVAL",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "ALTERNATIVES" => Ok(DecisionKind::Alternatives),
      "APPROVAL" => Ok(DecisionKind::Approval),
      other => bail!("Tipo de decisão inválido: {other}. Use ALTERNATIVES ou APPROVAL."),
    }
  }

  fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionState {
  Pending,
  Decided,
  Cancelled,
}

impl DecisionState {
  pub fn as_str(self) -> &'static str {
    match self {
      DecisionState::Pending => "PENDING",
      DecisionState::Decided => "DECIDED",
      DecisionState::Cancelled => "CANCELLED",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "PENDING" => Ok(DecisionState::Pending),
      "DECIDED" => Ok(DecisionState::Decided),
      "CANCELLED" => Ok(DecisionState::Cancelled),
      other => bail!("Estado de decisão inválido: {other}. Use PENDING, DECIDED ou CANCELLED."),
    }
  }

  fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttachmentKind {
  Mermaid,
  Image,
}

impl AttachmentKind {
  pub fn as_str(self) -> &'static str {
    match self {
      AttachmentKind::Mermaid => "MERMAID",
      AttachmentKind::Image => "IMAGE",
    }
  }

  pub fn parse_str(s: &str) -> Result<Self> {
    match s.trim().to_ascii_uppercase().as_str() {
      "MERMAID" => Ok(AttachmentKind::Mermaid),
      "IMAGE" => Ok(AttachmentKind::Image),
      other => bail!("Tipo de anexo inválido: {other}. Use MERMAID ou IMAGE."),
    }
  }

  fn from_sql(s: &str) -> rusqlite::Result<Self> {
    Self::parse_str(s).map_err(|e| {
      rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.to_string().into())
    })
  }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionOption {
  pub id: String,
  pub label: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub description: Option<String>,
  #[serde(default)]
  pub recommended: bool,
}

#[derive(Clone, Debug)]
pub struct Decision {
  pub id: i64,
  pub uuid: String,
  pub title: String,
  pub context: Option<String>,
  pub kind: DecisionKind,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub state: DecisionState,
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
  pub project_id: Option<i64>,
  pub project_name: Option<String>,
  pub task_id: Option<i64>,
  pub task_title: Option<String>,
  pub created_by: String,
  pub created_at: String,
  pub updated_at: String,
  pub decided_at: Option<String>,
  pub attachment_count: usize,
  pub has_mermaid: bool,
  pub has_image: bool,
}

#[derive(Clone, Debug)]
pub struct DecisionAttachment {
  pub id: i64,
  pub uuid: String,
  pub decision_id: i64,
  pub kind: AttachmentKind,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub content_blob: Option<Vec<u8>>,
  pub sort_order: i64,
  pub created_at: String,
}

#[derive(Clone, Debug)]
pub struct NewAttachment {
  pub kind: AttachmentKind,
  pub label: Option<String>,
  pub mime_type: Option<String>,
  pub content_text: Option<String>,
  pub content_blob: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct NewDecision<'a> {
  pub title: &'a str,
  pub context: Option<&'a str>,
  pub kind: DecisionKind,
  pub allow_multiple: bool,
  pub options: Vec<DecisionOption>,
  pub project_id: Option<i64>,
  pub task_id: Option<i64>,
  pub created_by: &'a str,
  pub attachments: Vec<NewAttachment>,
}

#[derive(Clone, Debug, Default)]
pub struct DecisionResolution {
  pub selected_options: Vec<String>,
  pub approved: Option<bool>,
  pub notes: Option<String>,
}

// ---------- Base64 (RFC 4648 padrão, sem dependência externa) ----------

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode_base64(input: &[u8]) -> String {
  let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
  for chunk in input.chunks(3) {
    let b0 = chunk[0] as u32;
    let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
    let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
    let triple = (b0 << 16) | (b1 << 8) | b2;
    out.push(B64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
    out.push(B64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
    out.push(if chunk.len() > 1 { B64_TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
    out.push(if chunk.len() > 2 { B64_TABLE[(triple & 0x3F) as usize] as char } else { '=' });
  }
  out
}

fn b64_val(b: u8) -> Option<u8> {
  match b {
    b'A'..=b'Z' => Some(b - b'A'),
    b'a'..=b'z' => Some(b - b'a' + 26),
    b'0'..=b'9' => Some(b - b'0' + 52),
    b'+' => Some(62),
    b'/' => Some(63),
    _ => None,
  }
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>> {
  decode_base64_inner(input, None)
}

pub fn decode_base64_bounded(input: &str, max_decoded_bytes: usize) -> Result<Vec<u8>> {
  decode_base64_inner(input, Some(max_decoded_bytes))
}

fn decode_base64_inner(input: &str, max_decoded_bytes: Option<usize>) -> Result<Vec<u8>> {
  let max_encoded = max_decoded_bytes.map(|m| m.div_ceil(3).saturating_mul(4));
  let mut clean = Vec::new();
  for b in input.bytes() {
    if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
      continue;
    }
    if let Some(limit) = max_encoded
      && clean.len() >= limit
    {
      bail!("Base64 excede o limite permitido.");
    }
    clean.push(b);
  }
  if clean.is_empty() {
    return Ok(Vec::new());
  }
  if !clean.len().is_multiple_of(4) {
    bail!("Base64 inválido: tamanho não é múltiplo de 4.");
  }
  if let Some(max_bytes) = max_decoded_bytes {
    let pad = usize::from(clean[clean.len() - 1] == b'=')
      + usize::from(clean[clean.len() - 2] == b'=');
    if clean.len() / 4 * 3 - pad > max_bytes {
      bail!("Conteúdo decodificado excede o limite permitido.");
    }
  }
  let mut out = Vec::with_capacity(clean.len() / 4 * 3);
  let last_idx = clean.len() / 4 - 1;
  for (i, chunk) in clean.as_chunks::<4>().0.iter().enumerate() {
    let v0 = b64_val(chunk[0]).ok_or_else(|| anyhow::anyhow!("Base64 inválido."))?;
    let v1 = b64_val(chunk[1]).ok_or_else(|| anyhow::anyhow!("Base64 inválido."))?;
    let pad2 = chunk[2] == b'=';
    let pad3 = chunk[3] == b'=';
    if (pad2 || pad3) && i != last_idx {
      bail!("Base64 inválido: padding fora do bloco final.");
    }
    if pad2 && !pad3 {
      bail!("Base64 inválido: padding incorreto.");
    }
    let v2 = if pad2 { 0 } else { b64_val(chunk[2]).ok_or_else(|| anyhow::anyhow!("Base64 inválido."))? };
    let v3 = if pad3 { 0 } else { b64_val(chunk[3]).ok_or_else(|| anyhow::anyhow!("Base64 inválido."))? };
    let triple = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
    out.push(((triple >> 16) & 0xFF) as u8);
    if !pad2 {
      out.push(((triple >> 8) & 0xFF) as u8);
    }
    if !pad3 {
      out.push((triple & 0xFF) as u8);
    }
  }
  Ok(out)
}

// ---------- Validação de anexos e imagens ----------

/// Detecta o tipo MIME exclusivamente pelos magic bytes. Aceita PNG, JPEG e WebP.
pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
  if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
    Some("image/png")
  } else if bytes.starts_with(b"\xFF\xD8\xFF") {
    Some("image/jpeg")
  } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
    Some("image/webp")
  } else {
    None
  }
}

pub fn validate_image_bytes(bytes: &[u8]) -> Result<&'static str> {
  if bytes.is_empty() {
    bail!("Imagem vazia.");
  }
  if bytes.len() > MAX_IMAGE_BYTES {
    bail!("Imagem excede o limite de 5 MB.");
  }
  detect_image_mime(bytes).ok_or_else(|| anyhow::anyhow!("Formato de imagem não suportado. Use PNG, JPEG ou WebP."))
}

pub fn load_image_from_path(path: &Path) -> Result<(String, Vec<u8>)> {
  let meta = std::fs::metadata(path).with_context(|| format!("Não foi possível acessar a imagem: {}", path.display()))?;
  if !meta.is_file() {
    bail!("Caminho de imagem não é um arquivo regular: {}", path.display());
  }
  if meta.len() > MAX_IMAGE_BYTES as u64 {
    bail!("Imagem excede o limite de 5 MB: {}", path.display());
  }
  let file = std::fs::File::open(path).with_context(|| format!("Não foi possível abrir a imagem: {}", path.display()))?;
  let mut bytes = Vec::with_capacity((meta.len() as usize).min(MAX_IMAGE_BYTES));
  file.take((MAX_IMAGE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
  let mime = validate_image_bytes(&bytes)?;
  Ok((mime.to_string(), bytes))
}

fn validate_len(value: &str, max: usize, field: &str) -> Result<()> {
  if value.chars().count() > max {
    bail!("{field} excede o limite de {max} caracteres.");
  }
  Ok(())
}

fn normalize_label(label: Option<&str>) -> Result<Option<String>> {
  match label.map(str::trim).filter(|s| !s.is_empty()) {
    None => Ok(None),
    Some(l) => {
      validate_len(l, MAX_OPTION_LABEL, "O rótulo do anexo")?;
      Ok(Some(l.to_string()))
    }
  }
}

pub fn validate_mermaid_text(text: &str) -> Result<String> {
  let trimmed = text.trim();
  if trimmed.is_empty() {
    bail!("Diagrama Mermaid vazio.");
  }
  if trimmed.len() > MAX_MERMAID_BYTES {
    bail!("Diagrama Mermaid excede o limite de 64 KB.");
  }
  Ok(trimmed.to_string())
}

pub fn validate_options(kind: DecisionKind, allow_multiple: bool, options: &[DecisionOption]) -> Result<(bool, Vec<DecisionOption>)> {
  if kind == DecisionKind::Approval {
    return Ok((false, Vec::new()));
  }
  if options.len() < 2 {
    bail!("Decisões com alternativas precisam de pelo menos 2 opções.");
  }
  if options.len() > MAX_OPTIONS {
    bail!("Uma decisão pode ter no máximo {MAX_OPTIONS} opções.");
  }
  let mut used_ids = HashSet::new();
  // Primeiro reserva ids explícitos para evitar colisão com ids auto-gerados.
  for opt in options {
    let trimmed_id = opt.id.trim();
    if !trimmed_id.is_empty() && !used_ids.insert(trimmed_id.to_string()) {
      bail!("Id de opção duplicado: {trimmed_id}");
    }
  }
  let mut normalized = Vec::with_capacity(options.len());
  let mut auto_idx = 1usize;
  for opt in options {
    let label = opt.label.trim();
    if label.is_empty() {
      bail!("Toda opção precisa de um título.");
    }
    validate_len(label, MAX_OPTION_LABEL, "O título da opção")?;
    let description = match opt.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
      None => None,
      Some(d) => {
        validate_len(d, MAX_OPTION_DESC, "A descrição da opção")?;
        Some(d.to_string())
      }
    };
    let id = {
      let trimmed_id = opt.id.trim();
      if !trimmed_id.is_empty() {
        trimmed_id.to_string()
      } else {
        loop {
          let candidate = format!("opt-{auto_idx}");
          auto_idx += 1;
          if used_ids.insert(candidate.clone()) {
            break candidate;
          }
        }
      }
    };
    normalized.push(DecisionOption {
      id,
      label: label.to_string(),
      description,
      recommended: opt.recommended,
    });
  }
  Ok((allow_multiple, normalized))
}

// ---------- Consultas SQL ----------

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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::persistence::{NewTask, Policy, USER};

  const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
  ];

  #[test]
  fn base64_roundtrip_and_invalid_inputs() {
    for sample in [b"".as_slice(), b"a", b"ab", b"abc", b"hello world!", PNG_1X1] {
      let encoded = encode_base64(sample);
      let decoded = decode_base64(&encoded).unwrap();
      assert_eq!(decoded, sample);
    }
    assert_eq!(decode_base64("YWJj\n").unwrap(), b"abc");
    assert!(decode_base64("abc").is_err());
    assert!(decode_base64("a=aa").is_err());
    assert!(decode_base64("a==aYWJj").is_err());
    assert!(decode_base64("$$$=").is_err());
    assert_eq!(decode_base64_bounded("YWJj", 3).unwrap(), b"abc");
    assert!(decode_base64_bounded("YWJj", 2).is_err());
    assert!(decode_base64_bounded("YWJjZA==", 3).is_err());
  }

  #[test]
  fn image_mime_detection_and_limits() {
    assert_eq!(detect_image_mime(PNG_1X1), Some("image/png"));
    assert_eq!(detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
    assert_eq!(detect_image_mime(b"RIFF\x24\x00\x00\x00WEBPVP8 "), Some("image/webp"));
    assert_eq!(detect_image_mime(b"<svg></svg>"), None);
    assert_eq!(detect_image_mime(b"plain text"), None);
    assert!(validate_image_bytes(b"<svg></svg>").is_err());
    assert!(validate_image_bytes(&[]).is_err());

    let mut too_big = PNG_1X1.to_vec();
    too_big.resize(MAX_IMAGE_BYTES + 1, 0);
    assert!(validate_image_bytes(&too_big).is_err());
  }

  #[test]
  fn load_image_validates_file_and_size() {
    let dir = std::env::temp_dir().join(format!("arca-dec-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let png_path = dir.join("ok.png");
    let svg_path = dir.join("bad.svg");
    let big_path = dir.join("big.png");

    std::fs::write(&png_path, PNG_1X1).unwrap();
    std::fs::write(&svg_path, b"<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
    let mut big = PNG_1X1.to_vec();
    big.resize(MAX_IMAGE_BYTES + 1, 0);
    std::fs::write(&big_path, &big).unwrap();

    let (mime, bytes) = load_image_from_path(&png_path).unwrap();
    assert_eq!(mime, "image/png");
    assert_eq!(bytes, PNG_1X1);
    assert!(load_image_from_path(&svg_path).is_err());
    assert!(load_image_from_path(&big_path).is_err());

    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn alternatives_crud_edit_reopen_and_free_notes() {
    let db = Database::open_in_memory().unwrap();
    let pid = db.add_project("arca", Policy::Own).unwrap();
    let tid = db.add_task(NewTask { title: "task", project_id: Some(pid), created_by: USER, ..Default::default() }).unwrap();

    let id = db.create_decision(&NewDecision {
      title: "Escolha o parser",
      context: Some("Precisamos decidir hoje."),
      kind: DecisionKind::Alternatives,
      allow_multiple: false,
      options: vec![
        DecisionOption { id: "".into(), label: "Nom".into(), description: Some("Combinators".into()), recommended: true },
        DecisionOption { id: "custom".into(), label: "Manual".into(), description: None, recommended: false },
      ],
      project_id: Some(pid),
      task_id: Some(tid),
      created_by: "agent:claude",
      attachments: vec![
        NewAttachment {
          kind: AttachmentKind::Mermaid,
          label: Some("Fluxo".into()),
          mime_type: None,
          content_text: Some("graph TD; A-->B;".into()),
          content_blob: None,
        },
        NewAttachment {
          kind: AttachmentKind::Image,
          label: Some("Captura".into()),
          mime_type: None,
          content_text: None,
          content_blob: Some(PNG_1X1.to_vec()),
        },
      ],
    }).unwrap();

    assert_eq!(db.count_pending_decisions().unwrap(), 1);
    assert_eq!(db.count_pending_decisions_by("agent:claude").unwrap(), 1);

    let d = db.get_decision(id).unwrap();
    assert_eq!(d.options[0].id, "opt-1");
    assert_eq!(d.options[1].id, "custom");
    assert_eq!(d.attachment_count, 2);
    assert!(d.has_mermaid);
    assert!(d.has_image);

    // Múltiplas opções recusadas quando allow_multiple == false.
    assert!(db.resolve_decision(id, &DecisionResolution {
      selected_options: vec!["opt-1".into(), "custom".into()],
      approved: None,
      notes: None,
    }).is_err());

    // Resposta vazia recusada.
    assert!(db.resolve_decision(id, &DecisionResolution::default()).is_err());

    // Resposta livre só com anotação funciona.
    let decided = db.resolve_decision(id, &DecisionResolution {
      selected_options: vec![],
      approved: None,
      notes: Some("Vamos de winnow".into()),
    }).unwrap();
    assert_eq!(decided.state, DecisionState::Decided);
    assert!(decided.selected_options.is_empty());
    assert_eq!(decided.notes.as_deref(), Some("Vamos de winnow"));
    assert_eq!(db.count_pending_decisions().unwrap(), 0);

    // Editar decisão já decidida.
    let edited = db.resolve_decision(id, &DecisionResolution {
      selected_options: vec!["custom".into()],
      approved: None,
      notes: Some("Mudamos de ideia".into()),
    }).unwrap();
    assert_eq!(edited.selected_options, vec!["custom"]);
    assert_eq!(edited.notes.as_deref(), Some("Mudamos de ideia"));

    // Reabrir limpa resposta.
    let reopened = db.reopen_decision(id).unwrap();
    assert_eq!(reopened.state, DecisionState::Pending);
    assert!(reopened.selected_options.is_empty());
    assert!(reopened.notes.is_none());
    assert!(reopened.decided_at.is_none());
    assert_eq!(db.count_pending_decisions().unwrap(), 1);
  }

  #[test]
  fn approval_cancel_and_delete_cascade_tombstones() {
    let db = Database::open_in_memory().unwrap();
    let id = db.create_decision(&NewDecision {
      title: "Aprovar migração?",
      context: None,
      kind: DecisionKind::Approval,
      allow_multiple: true, // deve ser forçado a false
      options: vec![DecisionOption { id: "x".into(), label: "Ignored".into(), description: None, recommended: false }],
      project_id: None,
      task_id: None,
      created_by: "agent:claude",
      attachments: vec![NewAttachment {
        kind: AttachmentKind::Mermaid,
        label: None,
        mime_type: None,
        content_text: Some("flowchart LR; A-->B".into()),
        content_blob: None,
      }],
    }).unwrap();

    let d = db.get_decision(id).unwrap();
    assert!(!d.allow_multiple);
    assert!(d.options.is_empty());

    // Outro agente não pode cancelar.
    assert!(db.cancel_decision(id, Some("agent:codex")).is_err());

    db.cancel_decision(id, Some("agent:claude")).unwrap();
    assert_eq!(db.get_decision(id).unwrap().state, DecisionState::Cancelled);
    assert!(db.resolve_decision(id, &DecisionResolution { approved: Some(true), ..Default::default() }).is_err());
    assert!(db.reopen_decision(id).is_err());

    // Delete cascades attachments and creates tombstones for both.
    db.delete_decision(id).unwrap();
    assert!(db.get_decision(id).is_err());
    assert!(db.get_decision_attachments(id).unwrap().is_empty());
    let tombstones: Vec<String> = db.conn().prepare("SELECT entity FROM sync_tombstones ORDER BY entity").unwrap()
      .query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
    assert_eq!(tombstones, vec!["decision", "decision_attachment"]);
  }

  #[test]
  fn validation_rejects_bad_options_and_duplicate_ids() {
    let db = Database::open_in_memory().unwrap();
    let base = |opts: Vec<DecisionOption>| NewDecision {
      title: "T",
      context: None,
      kind: DecisionKind::Alternatives,
      allow_multiple: false,
      options: opts,
      project_id: None,
      task_id: None,
      created_by: "agent:a",
      attachments: vec![],
    };
    assert!(db.create_decision(&base(vec![
      DecisionOption { id: "".into(), label: "Só uma".into(), description: None, recommended: false },
    ])).is_err());
    assert!(db.create_decision(&base(vec![
      DecisionOption { id: "dup".into(), label: "A".into(), description: None, recommended: false },
      DecisionOption { id: "dup".into(), label: "B".into(), description: None, recommended: false },
    ])).is_err());
  }

  #[test]
  fn a_late_answer_does_not_replace_the_first_one() {
    let db = Database::open_in_memory().unwrap();
    let approval = |title| db.create_decision(&NewDecision {
      title, context: None, kind: DecisionKind::Approval, allow_multiple: false, options: vec![],
      project_id: None, task_id: None, created_by: "agent:teste", attachments: vec![],
    }).unwrap();
    let answer = |approved| DecisionResolution { selected_options: vec![], approved: Some(approved), notes: None };

    let id = approval("Publica?");
    // Resposta inválida não grava nada e a decisão segue pendente.
    assert!(db.resolve_pending_decision(id, &DecisionResolution { approved: None, ..answer(true) }).is_err());
    assert_eq!(db.get_decision(id).unwrap().state, DecisionState::Pending);
    assert!(db.resolve_pending_decision(id, &answer(true)).unwrap());
    assert!(!db.resolve_pending_decision(id, &answer(false)).unwrap());
    assert_eq!(db.get_decision(id).unwrap().approved, Some(true));

    let cancelled = approval("Cancelada");
    db.cancel_decision(cancelled, None).unwrap();
    assert!(!db.resolve_pending_decision(cancelled, &answer(true)).unwrap());
    assert_eq!(db.get_decision(cancelled).unwrap().state, DecisionState::Cancelled);
  }
}
