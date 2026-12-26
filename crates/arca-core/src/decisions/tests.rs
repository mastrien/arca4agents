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
