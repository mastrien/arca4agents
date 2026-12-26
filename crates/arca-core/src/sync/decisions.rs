//! Sincronização de decisões e dos anexos delas.

use anyhow::Result;
use rusqlite::{Transaction, params};

use crate::decisions::{
  self, AttachmentKind, DecisionKind, DecisionOption, DecisionState, MAX_ATTACHMENTS, MAX_CONTEXT, MAX_IMAGE_BYTES,
  MAX_NOTES, MAX_OPTIONS, MAX_OPTION_DESC, MAX_OPTION_LABEL, MAX_TITLE,
};

use super::collect::Collector;
use super::rows::{DecisionAttachmentRow, DecisionRow};
use super::tables::{DECISIONS, DECISION_ATTACHMENTS, LocalRow, PROJECTS, TASKS, local_id, local_row};

pub(super) fn collect(collector: &mut Collector) -> Result<Vec<DecisionRow>> {
  collector.rows(
    "SELECT d.uuid, d.title, d.context, d.kind, d.allow_multiple, d.options_json, d.state,
        d.selected_options_json, d.approved, d.notes, p.uuid, t.uuid, d.created_by,
        d.created_at, d.updated_at, d.decided_at, d.sync_clock
      FROM decisions d
        LEFT JOIN projects p ON p.project_id = d.project_id
        LEFT JOIN tasks t ON t.task_id = d.task_id",
    "d.sync_clock",
    |row: &DecisionRow| &row.sync_clock,
    |r| Ok(DecisionRow {
      uuid: r.get(0)?,
      title: r.get(1)?,
      context: r.get(2)?,
      kind: r.get(3)?,
      allow_multiple: r.get::<_, i64>(4)? != 0,
      options_json: r.get(5)?,
      state: r.get(6)?,
      selected_options_json: r.get(7)?,
      approved: r.get::<_, Option<i64>>(8)?.map(|v| v != 0),
      notes: r.get(9)?,
      project_uuid: r.get(10)?,
      task_uuid: r.get(11)?,
      created_by: r.get(12)?,
      created_at: r.get(13)?,
      updated_at: r.get(14)?,
      decided_at: r.get(15)?,
      sync_clock: r.get(16)?,
    }),
  )
}

pub(super) fn apply(tx: &Transaction, row: &DecisionRow) -> Result<bool> {
  let (Ok(kind), Ok(state)) = (DecisionKind::parse_str(&row.kind), DecisionState::parse_str(&row.state)) else {
    return Ok(false);
  };
  if !is_within_limits(row) {
    return Ok(false);
  }
  let title = row.title.trim();
  let project_id = local_id(tx, &PROJECTS, row.project_uuid.as_deref())?;
  let task_id = local_id(tx, &TASKS, row.task_uuid.as_deref())?;
  let allow_multiple = i64::from(row.allow_multiple && kind == DecisionKind::Alternatives);
  let approved = row.approved.map(i64::from);
  match local_row(tx, &DECISIONS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Same(_) | LocalRow::Deleted => Ok(false),
    LocalRow::Older(id) => {
      tx.execute(
        "UPDATE decisions SET title = ?1, context = ?2, kind = ?3, allow_multiple = ?4, options_json = ?5,
            state = ?6, selected_options_json = ?7, approved = ?8, notes = ?9, project_id = ?10, task_id = ?11,
            created_by = ?12, updated_at = COALESCE(?13, updated_at), decided_at = ?14, sync_clock = ?15
          WHERE decision_id = ?16",
        params![title, row.context, kind.as_str(), allow_multiple, row.options_json, state.as_str(),
          row.selected_options_json, approved, row.notes, project_id, task_id, row.created_by,
          row.updated_at, row.decided_at, row.sync_clock, id],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      tx.execute(
        "INSERT INTO decisions (title, context, kind, allow_multiple, options_json, state, selected_options_json,
            approved, notes, project_id, task_id, created_by, created_at, updated_at, decided_at, uuid, sync_clock)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
            COALESCE(?13, DATETIME('now', 'localtime')), COALESCE(?14, DATETIME('now', 'localtime')),
            ?15, ?16, ?17)",
        params![title, row.context, kind.as_str(), allow_multiple, row.options_json, state.as_str(),
          row.selected_options_json, approved, row.notes, project_id, task_id, row.created_by,
          row.created_at, row.updated_at, row.decided_at, row.uuid, row.sync_clock],
      )?;
      Ok(true)
    }
  }
}

/// Os mesmos limites de `decisions/validation.rs`: outro aparelho pode mandar qualquer coisa.
fn is_within_limits(row: &DecisionRow) -> bool {
  let title = row.title.trim();
  let options_ok = serde_json::from_str::<Vec<DecisionOption>>(&row.options_json)
    .is_ok_and(|options| options.len() <= MAX_OPTIONS && options.iter().all(is_valid_option));
  let selected_ok = row.selected_options_json.as_deref()
    .is_none_or(|s| serde_json::from_str::<Vec<String>>(s).is_ok_and(|sel| sel.len() <= MAX_OPTIONS));
  !title.is_empty()
    && fits(Some(title), MAX_TITLE)
    && fits(row.context.as_deref(), MAX_CONTEXT)
    && fits(row.notes.as_deref(), MAX_NOTES)
    && options_ok
    && selected_ok
}

fn is_valid_option(option: &DecisionOption) -> bool {
  !option.label.trim().is_empty()
    && fits(Some(&option.label), MAX_OPTION_LABEL)
    && fits(option.description.as_deref(), MAX_OPTION_DESC)
}

fn fits(text: Option<&str>, max_chars: usize) -> bool {
  text.is_none_or(|t| t.chars().count() <= max_chars)
}

pub(super) fn collect_attachments(collector: &mut Collector) -> Result<Vec<DecisionAttachmentRow>> {
  collector.rows(
    "SELECT a.uuid, d.uuid, a.kind, a.label, a.mime_type, a.content_text, a.content_blob,
        a.sort_order, a.created_at, a.sync_clock
      FROM decision_attachments a JOIN decisions d ON d.decision_id = a.decision_id",
    "a.sync_clock",
    |row: &DecisionAttachmentRow| &row.sync_clock,
    |r| {
      let blob: Option<Vec<u8>> = r.get(6)?;
      Ok(DecisionAttachmentRow {
        uuid: r.get(0)?,
        decision_uuid: r.get(1)?,
        kind: r.get(2)?,
        label: r.get(3)?,
        mime_type: r.get(4)?,
        content_text: r.get(5)?,
        content_base64: blob.as_deref().map(decisions::encode_base64),
        sort_order: r.get(7)?,
        created_at: r.get(8)?,
        sync_clock: r.get(9)?,
      })
    },
  )
}

pub(super) fn apply_attachment(tx: &Transaction, row: &DecisionAttachmentRow) -> Result<bool> {
  let Some(decision_id) = local_id(tx, &DECISIONS, Some(&row.decision_uuid))? else {
    return Ok(false);
  };
  let Some(content) = AttachmentContent::read(row) else {
    return Ok(false);
  };
  match local_row(tx, &DECISION_ATTACHMENTS, &row.uuid, &row.sync_clock)? {
    LocalRow::Newer | LocalRow::Same(_) | LocalRow::Deleted => Ok(false),
    LocalRow::Older(id) => {
      tx.execute(
        "UPDATE decision_attachments SET decision_id = ?1, kind = ?2, label = ?3, mime_type = ?4,
            content_text = ?5, content_blob = ?6, sort_order = ?7, sync_clock = ?8
          WHERE attachment_id = ?9",
        params![decision_id, content.kind.as_str(), row.label, content.mime_type, content.text, content.blob,
          row.sort_order, row.sync_clock, id],
      )?;
      Ok(true)
    }
    LocalRow::Missing => {
      if is_full(tx, decision_id)? {
        return Ok(false);
      }
      tx.execute(
        "INSERT INTO decision_attachments (decision_id, kind, label, mime_type, content_text, content_blob,
            sort_order, created_at, uuid, sync_clock)
          VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, COALESCE(?8, DATETIME('now', 'localtime')), ?9, ?10)",
        params![decision_id, content.kind.as_str(), row.label, content.mime_type, content.text, content.blob,
          row.sort_order, row.created_at, row.uuid, row.sync_clock],
      )?;
      Ok(true)
    }
  }
}

/// Conteúdo do anexo depois de validado: texto (Mermaid) ou bytes (imagem).
struct AttachmentContent {
  kind: AttachmentKind,
  mime_type: String,
  text: Option<String>,
  blob: Option<Vec<u8>>,
}

impl AttachmentContent {
  /// `None`: tipo desconhecido, rótulo longo demais ou conteúdo inválido.
  fn read(row: &DecisionAttachmentRow) -> Option<Self> {
    let kind = AttachmentKind::parse_str(&row.kind).ok()?;
    if !fits(row.label.as_deref(), MAX_OPTION_LABEL) {
      return None;
    }
    match kind {
      AttachmentKind::Mermaid => {
        let text = decisions::validate_mermaid_text(row.content_text.as_deref()?).ok()?;
        Some(Self { kind, mime_type: "text/vnd.mermaid".to_string(), text: Some(text), blob: None })
      }
      AttachmentKind::Image => {
        let bytes = decisions::decode_base64_bounded(row.content_base64.as_deref()?, MAX_IMAGE_BYTES).ok()?;
        let mime_type = decisions::validate_image_bytes(&bytes).ok()?.to_string();
        Some(Self { kind, mime_type, text: None, blob: Some(bytes) })
      }
    }
  }
}

fn is_full(tx: &Transaction, decision_id: i64) -> Result<bool> {
  let count: i64 = tx.query_row(
    "SELECT COUNT(*) FROM decision_attachments WHERE decision_id = ?1", params![decision_id], |r| r.get(0),
  )?;
  Ok(count >= MAX_ATTACHMENTS as i64)
}
