use super::*;
use crate::decisions;

#[test]
fn decisions_sync_bidirectional_with_attachments_and_tombstones() {
  use crate::decisions::{
    AttachmentKind, DecisionKind, DecisionOption, DecisionResolution, DecisionState, NewAttachment, NewDecision,
  };
  let png: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
  ];
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();

  let pid = pc.add_project("arca", Policy::Own).unwrap();
  let tid = pc.add_task(NewTask { title: "task", project_id: Some(pid), created_by: USER, ..Default::default() }).unwrap();
  let did = pc.create_decision(&NewDecision {
    title: "Banco de dados",
    context: Some("Qual usar?"),
    kind: DecisionKind::Alternatives,
    allow_multiple: false,
    options: vec![
      DecisionOption { id: "sqlite".into(), label: "SQLite".into(), description: None, recommended: true },
      DecisionOption { id: "pg".into(), label: "Postgres".into(), description: None, recommended: false },
    ],
    project_id: Some(pid),
    task_id: Some(tid),
    created_by: "agent:claude",
    attachments: vec![
      NewAttachment { kind: AttachmentKind::Mermaid, label: Some("Arquitetura".into()), mime_type: None, content_text: Some("graph TD; A-->B".into()), content_blob: None },
      NewAttachment { kind: AttachmentKind::Image, label: Some("Tela".into()), mime_type: None, content_text: None, content_blob: Some(png.to_vec()) },
    ],
  }).unwrap();

  // PC -> phone
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert!(on_phone.applied >= 5); // project, task, decision, 2 attachments
  let phone_d = phone.list_decisions(None, None).unwrap();
  assert_eq!(phone_d.len(), 1);
  assert_eq!(phone_d[0].title, "Banco de dados");
  assert_eq!(phone_d[0].attachment_count, 2);
  let phone_atts = phone.get_decision_attachments(phone_d[0].id).unwrap();
  assert_eq!(phone_atts[0].content_text.as_deref(), Some("graph TD; A-->B"));
  assert_eq!(phone_atts[1].content_blob.as_deref(), Some(png));

  // Phone resolves -> PC receives answer
  phone.resolve_decision(phone_d[0].id, &DecisionResolution {
    selected_options: vec!["sqlite".into()],
    approved: None,
    notes: Some("Simples e local".into()),
  }).unwrap();
  sync(&phone, &pc, &mut cursors);
  let pc_d = pc.get_decision(did).unwrap();
  assert_eq!(pc_d.state, DecisionState::Decided);
  assert_eq!(pc_d.selected_options, vec!["sqlite"]);
  assert_eq!(pc_d.notes.as_deref(), Some("Simples e local"));

  // PC reopens -> phone sees PENDING
  pc.reopen_decision(did).unwrap();
  sync(&phone, &pc, &mut cursors);
  let phone_reopened = phone.get_decision(phone_d[0].id).unwrap();
  assert_eq!(phone_reopened.state, DecisionState::Pending);
  assert!(phone_reopened.notes.is_none());

  // Invalid attachment skipped cleanly
  let bad_set = ChangeSet {
    device: "bad".into(),
    cursor: "9999999999999:0001:bad".into(),
    decision_attachments: vec![DecisionAttachmentRow {
      uuid: "bad-att".into(),
      decision_uuid: pc_d.uuid.clone(),
      kind: "IMAGE".into(),
      label: None,
      mime_type: Some("image/svg+xml".into()),
      content_text: None,
      content_base64: Some(decisions::encode_base64(b"<svg/>")),
      sort_order: 9,
      created_at: None,
      sync_clock: "9999999999999:0001:bad".into(),
    }],
    ..Default::default()
  };
  let rep = apply(&pc, &bad_set, false).unwrap();
  assert_eq!(rep.skipped, 1);

  // Delete propagates via tombstone
  pc.delete_decision(did).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert!(phone.list_decisions(None, None).unwrap().is_empty());

  // Legacy ChangeSet JSON without decisions keys deserializes cleanly
  let legacy: ChangeSet = serde_json::from_str(r#"{"device":"x","cursor":"","projects":[],"tasks":[],"history":[],"suggestions":[],"tombstones":[],"sessions":[]}"#).unwrap();
  assert!(legacy.is_empty());
}
