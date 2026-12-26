use super::*;

#[test]
fn decisions_api_board_resolve_reopen_and_delete() {
  use crate::decisions::{AttachmentKind, DecisionKind, DecisionOption, NewAttachment, NewDecision};
  let db = Database::open_in_memory().unwrap();
  let pid = db.add_project("arca", Policy::Own).unwrap();
  let id = db.create_decision(&NewDecision {
    title: "Usar Mermaid?",
    context: Some("Visualizar diagramas offline"),
    kind: DecisionKind::Approval,
    allow_multiple: false,
    options: vec![],
    project_id: Some(pid),
    task_id: None,
    created_by: "agent:claude",
    attachments: vec![NewAttachment {
      kind: AttachmentKind::Mermaid,
      label: Some("Diagrama".into()),
      mime_type: None,
      content_text: Some("graph TD; A-->B".into()),
      content_blob: None,
    }],
  }).unwrap();

  let b = board(&db, &BoardFilter::default()).unwrap();
  assert_eq!(b.pending_decisions.len(), 1);
  assert_eq!(b.pending_decisions[0].title, "Usar Mermaid?");
  assert!(b.pending_decisions[0].has_mermaid);

  let view = decision(&db, id).unwrap();
  assert_eq!(view.attachments.len(), 1);
  assert_eq!(view.attachments[0].content_text.as_deref(), Some("graph TD; A-->B"));

  let decided = resolve_decision(&db, id, &DecisionResolutionInput {
    selected_options: vec![],
    approved: Some(true),
    notes: Some("Sim, offline".into()),
  }).unwrap();
  assert_eq!(decided.state, "DECIDED");
  assert_eq!(decided.approved, Some(true));
  assert!(decisions(&db, None, false).unwrap().is_empty());
  assert_eq!(decisions(&db, None, true).unwrap().len(), 1);

  let reopened = reopen_decision(&db, id).unwrap();
  assert_eq!(reopened.state, "PENDING");
  assert_eq!(reopened.approved, None);

  delete_decision(&db, id).unwrap();
  assert!(decision(&db, id).is_err());

  let alt_id = db.create_decision(&NewDecision {
    title: "Cor",
    context: None,
    kind: DecisionKind::Alternatives,
    allow_multiple: true,
    options: vec![
      DecisionOption { id: "a".into(), label: "Azul".into(), description: None, recommended: true },
      DecisionOption { id: "b".into(), label: "Verde".into(), description: None, recommended: false },
    ],
    project_id: None,
    task_id: None,
    created_by: "agent:claude",
    attachments: vec![],
  }).unwrap();
  let alt_res = resolve_decision(&db, alt_id, &DecisionResolutionInput {
    selected_options: vec!["a".into(), "b".into()],
    approved: None,
    notes: None,
  }).unwrap();
  assert_eq!(alt_res.selected_options, vec!["a", "b"]);
}
