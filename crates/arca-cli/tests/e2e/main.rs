//! Fluxos de ponta a ponta, só com processos de verdade: `arca serve`, `arca mcp` e a CLI, cada
//! aparelho com o seu banco.

mod agent;
#[allow(dead_code)] // compartilhado com os testes da CLI, que usam o resto
#[path = "../cli/sandbox.rs"]
mod sandbox;
mod server;

use serde_json::json;

use agent::Agent;
use sandbox::{Sandbox, assert_has, assert_lacks};
use server::Server;

/// O agente trabalha no PC; a pessoa, em outro aparelho, responde ao que ele pediu; o agente lê a
/// resposta. Tudo passa pela sincronização.
#[test]
fn a_person_answers_the_agent_from_another_device() {
  let (pc, laptop) = (Sandbox::new(), Sandbox::new());
  pc.ok(&["project", "add", "casa"]);
  pc.ok(&["add", "Pintar a sala", "--project", "casa"]);

  let mut agent = Agent::start(&pc, "claude-code");
  agent.call("add_task", json!({ "title": "Comprar tinta", "project": "casa", "status": "CART" }));
  // A política padrão não deixa o agente concluir a tarefa da pessoa: ele precisa sugerir.
  assert_has(&agent.refused("done_task", json!({ "id": 1 })), &["suggest_change"]);
  agent.call("suggest_change", json!({ "id": 1, "action": "DONE", "reason": "a parede já secou" }));
  let decision = agent.call("request_decision", json!({
    "title": "Qual cor?", "kind": "ALTERNATIVES", "project": "casa",
    "options": [{ "id": "azul", "label": "Azul" }, { "id": "verde", "label": "Verde" }],
  }));

  let server = Server::start(&pc);
  assert_has(&laptop.ok(&["sync", "pair", &server.pairing_code()]), &["Pareado com pc-de-teste"]);
  assert_has(&laptop.ok(&["list", "--agents"]), &["Pintar a sala", "Comprar tinta", "1 decisão pendente"]);
  assert_has(&laptop.ok(&["suggestions"]), &["claude-code", "Pintar a sala", "a parede já secou"]);

  laptop.ok(&["approve", "1"]);
  laptop.ok(&["decision", "decide", "1", "--option", "verde", "--notes", "a mais clara"]);
  laptop.ok(&["sync", "now"]);

  assert_has(&pc.ok(&["suggestions"]), &["Nenhuma sugestão"]);
  let answer = agent.call("get_decision", json!({ "id": decision["id"] }));
  assert_eq!(answer["state"], "DECIDED");
  assert_eq!(answer["selected_options"], json!(["verde"]));
  assert_eq!(answer["notes"], "a mais clara");
  let task = agent.call("get_task", json!({ "id": 1 }));
  assert_eq!(task["status"], "DONE");
}

#[test]
fn a_private_project_syncs_but_stays_hidden_from_agents() {
  let (pc, laptop) = (Sandbox::new(), Sandbox::new());
  laptop.ok(&["project", "add", "diario", "--private"]);
  laptop.ok(&["add", "Escrever a carta", "--project", "diario"]);
  laptop.ok(&["add", "Regar as plantas"]);

  let server = Server::start(&pc);
  laptop.ok(&["sync", "pair", &server.pairing_code()]);
  assert_has(&pc.ok(&["list"]), &["Escrever a carta", "Regar as plantas"]);

  let mut agent = Agent::start(&pc, "codex");
  let visible = agent.call("list_tasks", json!({})).to_string();
  assert_has(&visible, &["Regar as plantas"]);
  assert_lacks(&visible, &["Escrever a carta", "diario"]);
}
