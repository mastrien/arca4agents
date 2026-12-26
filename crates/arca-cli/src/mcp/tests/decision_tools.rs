use super::*;

#[test]
fn decisions_mcp_lifecycle_policy_and_no_base64() {
  let server = server_with(|db| {
    db.add_project("arca", Policy::Own).unwrap();
    db.add_project("leitura", Policy::None).unwrap();
  });

  // NONE blocks request_decision
  let err = server.register_decision(Parameters(RequestDecisionParams {
    title: "Bloqueada".into(), context: None, kind: Some(DecisionKindParam::Approval),
    allow_multiple: None, options: None, project: Some("leitura".into()), task_id: None, attachments: None, wait: None,
  })).unwrap_err();
  assert!(err.contains("NONE"), "{err}");

  let png: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
  ];
  let img_path = std::env::temp_dir().join(format!("arca-mcp-dec-{}.png", crate::persistence::new_uuid()));
  std::fs::write(&img_path, png).unwrap();

  let created: Value = serde_json::from_str(&server.register_decision(Parameters(RequestDecisionParams {
    title: "Escolha layout".into(),
    context: Some("Duas opções".into()),
    kind: Some(DecisionKindParam::Alternatives),
    allow_multiple: Some(false),
    options: Some(vec![
      DecisionOptionParam { id: Some("a".into()), label: "Split".into(), description: None, recommended: Some(true) },
      DecisionOptionParam { id: Some("b".into()), label: "Tabs".into(), description: None, recommended: None },
    ]),
    project: Some("arca".into()),
    task_id: None,
    attachments: Some(vec![
      DecisionAttachmentParam { kind: AttachmentKindParam::Mermaid, label: Some("Fluxo".into()), mermaid: Some("graph TD; A-->B".into()), image_path: None },
      DecisionAttachmentParam { kind: AttachmentKindParam::Image, label: Some("Mock".into()), mermaid: None, image_path: Some(img_path.to_string_lossy().into()) },
    ]),
    wait: None,
  })).unwrap()).unwrap();
  let _ = std::fs::remove_file(&img_path);

  let id = created["id"].as_i64().unwrap();
  assert_eq!(created["state"], "PENDING");
  assert_eq!(created["attachments"][0]["mermaid"], "graph TD; A-->B");
  assert_eq!(created["attachments"][1]["mime_type"], "image/png");
  assert_eq!(created["attachments"][1]["byte_size"], png.len());
  assert!(created["attachments"][1].get("data_base64").is_none());

  // get_decision returns metadata without base64
  let fetched: Value = serde_json::from_str(&server.get_decision(Parameters(DecisionIdParams { id })).unwrap()).unwrap();
  assert_eq!(fetched["attachments"][1]["byte_size"], png.len());
  assert!(fetched["attachments"][1].get("data_base64").is_none());

  // User resolves -> agent sees updated state
  {
    let db = server.db.lock().unwrap();
    db.resolve_decision(id, &arca_core::decisions::DecisionResolution {
      selected_options: vec!["a".into()],
      approved: None,
      notes: Some("Prefiro split".into()),
    }).unwrap();
  }
  let after: Value = serde_json::from_str(&server.get_decision(Parameters(DecisionIdParams { id })).unwrap()).unwrap();
  assert_eq!(after["state"], "DECIDED");
  assert_eq!(after["selected_options"], json!(["a"]));
  assert_eq!(after["notes"], "Prefiro split");

  // Cannot cancel decided decision
  assert!(server.cancel_decision(Parameters(DecisionIdParams { id })).is_err());

  // Create another and cancel it
  let pending: Value = serde_json::from_str(&server.register_decision(Parameters(RequestDecisionParams {
    title: "Cancelar depois".into(), context: None, kind: Some(DecisionKindParam::Approval),
    allow_multiple: None, options: None, project: Some("arca".into()), task_id: None, attachments: None, wait: None,
  })).unwrap()).unwrap();
  let pid2 = pending["id"].as_i64().unwrap();
  let cancelled: Value = serde_json::from_str(&server.cancel_decision(Parameters(DecisionIdParams { id: pid2 })).unwrap()).unwrap();
  assert_eq!(cancelled["state"], "CANCELLED");

  let list: Value = serde_json::from_str(&server.list_decisions(Parameters(ListDecisionsParams {
    project: Some("arca".into()), only_pending: Some(true), include_all_agents: None,
  })).unwrap()).unwrap();
  assert_eq!(list.as_array().unwrap().len(), 0);
}
