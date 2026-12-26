use arca::decisions::{AttachmentKind, DecisionKind, DecisionOption, NewAttachment, NewDecision};

use crate::sandbox::{Sandbox, assert_has};

fn option(id: &str, label: &str, recommended: bool) -> DecisionOption {
  DecisionOption { id: id.into(), label: label.into(), description: Some(format!("sobre {label}")), recommended }
}

/// Decisão #1, de aprovação, e #2, de múltipla escolha, com projeto, tarefa e anexo.
fn seeded() -> Sandbox {
  let arca = Sandbox::new();
  arca.ok(&["project", "add", "casa"]);
  arca.ok(&["add", "Pintar", "--project", "casa"]);
  let db = arca.database();
  let approval = NewDecision {
    title: "Pode publicar?", context: Some("Tudo testado."), kind: DecisionKind::Approval, allow_multiple: false,
    options: vec![], project_id: None, task_id: None, created_by: "agent:codex", attachments: vec![],
  };
  db.create_decision(&approval).unwrap();
  db.create_decision(&NewDecision {
    title: "Quais cores?", context: None, kind: DecisionKind::Alternatives, allow_multiple: true,
    options: vec![option("azul", "Azul", true), option("verde", "Verde", false)],
    project_id: Some(db.project_id("casa").unwrap()), task_id: Some(1),
    attachments: vec![NewAttachment {
      kind: AttachmentKind::Mermaid, label: Some("Fluxo".into()), mime_type: None,
      content_text: Some("graph TD; A-->B".into()), content_blob: None,
    }],
    ..approval
  }).unwrap();
  arca
}

#[test]
fn list_shows_only_pending_unless_asked() {
  let arca = seeded();
  assert_has(&arca.ok(&["list"]), &["2 decisões pendentes: arca decisions"]);
  assert_has(&arca.ok(&["decisions"]), &[
    "#1 [PENDENTE] Pode publicar? (aprovação)",
    "#2 [PENDENTE] Quais cores? (múltipla escolha) · @casa · tarefa #1 · 1 anexo(s)",
  ]);
  arca.ok(&["decision", "decide", "2", "--option", "azul"]);
  assert_has(&arca.ok(&["decisions", "--project", "casa"]), &["Nenhuma decisão pendente."]);
  assert_has(&arca.ok(&["decisions", "--project", "casa", "--all"]), &["#2 [DECIDIDA]"]);
}

#[test]
fn deciding_and_reopening_an_approval() {
  let arca = seeded();
  assert_has(&arca.ok(&["decision", "show", "1"]), &["Pode publicar?", "Estado: PENDING", "Autor: agent:codex", "Tudo testado."]);
  assert_has(&arca.ok(&["decision", "decide", "1", "--reject", "--notes", "falta o CI"]), &["Decisão registrada: #1"]);
  assert_has(&arca.ok(&["decision", "show", "1"]), &["Estado: DECIDED", "Resposta: REJEITADA", "falta o CI"]);
  assert_has(&arca.ok(&["decision", "reopen", "1"]), &["Decisão reaberta: #1"]);
  arca.ok(&["decision", "decide", "1", "--approve"]);
  assert_has(&arca.ok(&["decision", "show", "1"]), &["Resposta: APROVADA"]);
}

#[test]
fn choosing_options_marks_them() {
  let arca = seeded();
  assert_has(&arca.fails(&["decision", "decide", "2", "--option", "roxo"]), &["error:"]);
  arca.ok(&["decision", "decide", "2", "--option", "azul", "--option", "verde"]);
  assert_has(&arca.ok(&["decision", "show", "2"]), &[
    "Projeto: @casa", "Tarefa: #1 — Pintar", "Alternativas (múltipla escolha):",
    "✓ [azul] Azul (recomendada)", "sobre Azul", "✓ [verde] Verde", "[Mermaid] Fluxo (15 bytes)",
  ]);
}
