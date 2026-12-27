//! `request_decision` com `wait`, contra um cliente MCP de verdade, nas versões antiga e nova do protocolo.

use std::sync::{Arc, Mutex};

use rmcp::model::*;
use rmcp::service::{RequestContext, RoleClient, RunningService};
use rmcp::{ClientHandler, ClientLifecycleMode, ClientServiceExt, ServiceExt};
use serde_json::{json, Value};

use super::ArcaServer;
use crate::persistence::{Database, Policy, SessionState};
use arca_core::decisions::{DecisionResolution, DecisionState};

/// O que o usuário simulado faz com a pergunta.
#[derive(Clone)]
enum User {
  Answers(Value),
  Declines,
  Closes,
  Fails,
  /// Nunca responde na conversa; chama outra ferramenta e, se mandado, responde pelo app.
  Ignores { answers_in_app: bool },
  /// Responde pelo app e, logo depois, também na conversa.
  AnswersTwice(Value),
  /// Demora 3 segundos para responder.
  AnswersLater(Value),
}

#[derive(Clone)]
struct Client {
  user: User,
  capabilities: ClientCapabilities,
  db: Arc<Mutex<Database>>,
  questions: Arc<Mutex<Vec<Value>>>,
  /// Se a pergunta aberta foi cancelada pelo servidor.
  closed: Arc<Mutex<bool>>,
  /// Estado da sessão quando a pergunta apareceu e, no `AnswersLater`, logo antes da resposta.
  states: Arc<Mutex<Vec<SessionState>>>,
}

fn session_state(db: &Arc<Mutex<Database>>) -> SessionState {
  db.lock().unwrap().get_sessions().unwrap()[0].state
}

fn answer_in_app(db: &Arc<Mutex<Database>>) {
  let db = db.lock().unwrap();
  let id = db.list_decisions(None, None).unwrap()[0].id;
  let from_app = DecisionResolution { selected_options: vec!["b".into()], approved: None, notes: Some("pelo app".into()) };
  db.resolve_decision(id, &from_app).unwrap();
}

impl ClientHandler for Client {
  fn get_info(&self) -> ClientConfig {
    ClientConfig::new(self.capabilities.clone(), Implementation::new("teste", "1"))
  }

  async fn create_elicitation(&self, request: ElicitRequestParams, context: RequestContext<RoleClient>) -> Result<ElicitResult, ErrorData> {
    self.questions.lock().unwrap().push(serde_json::to_value(&request).unwrap());
    // A decisão existe, pendente, antes de a pergunta aparecer.
    assert_eq!(self.db.lock().unwrap().list_decisions(None, None).unwrap()[0].state, DecisionState::Pending);
    self.states.lock().unwrap().push(session_state(&self.db));
    match &self.user {
      User::AnswersLater(content) => {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        self.states.lock().unwrap().push(session_state(&self.db));
        Ok(ElicitResult::new(ElicitationAction::Accept).with_content(content.clone()))
      }
      User::Answers(content) => Ok(ElicitResult::new(ElicitationAction::Accept).with_content(content.clone())),
      User::Declines => Ok(ElicitResult::new(ElicitationAction::Decline)),
      User::Closes => Ok(ElicitResult::new(ElicitationAction::Cancel)),
      User::Fails => Err(ErrorData::internal_error("sem tela", None)),
      User::AnswersTwice(content) => {
        answer_in_app(&self.db);
        Ok(ElicitResult::new(ElicitationAction::Accept).with_content(content.clone()))
      }
      User::Ignores { answers_in_app } => {
        let other = context.peer.call_tool(CallToolRequestParams::new("list_projects")).await.unwrap();
        assert_ne!(other.is_error, Some(true));
        if *answers_in_app {
          answer_in_app(&self.db);
        }
        context.ct.cancelled().await;
        *self.closed.lock().unwrap() = true;
        Err(ErrorData::internal_error("fechada", None))
      }
    }
  }
}

fn with_form() -> ClientCapabilities {
  let mut capabilities = ClientCapabilities::default();
  capabilities.elicitation = Some(ElicitationCapability::new().with_form(FormElicitationCapability::new()));
  capabilities
}

fn versions() -> [ClientLifecycleMode; 2] {
  [ClientLifecycleMode::Initialize, ClientLifecycleMode::Discover { preferred_versions: vec![ProtocolVersion::V_2026_07_28] }]
}

type Running = (RunningService<RoleClient, Client>, Client);

async fn connect(user: User, capabilities: ClientCapabilities, lifecycle: ClientLifecycleMode) -> Running {
  let db = Database::open_in_memory().unwrap();
  db.add_project("arca", Policy::Own).unwrap();
  db.add_project("leitura", Policy::None).unwrap();
  db.add_project_with_privacy("sigilo", Policy::All, true).unwrap();
  let server = ArcaServer::new(db, "teste".to_string());
  let client = Client {
    user, capabilities, db: server.db.clone(), questions: Arc::default(), closed: Arc::default(), states: Arc::default(),
  };
  let (server_side, client_side) = tokio::io::duplex(64 * 1024);
  tokio::spawn(async move {
    let _ = server.serve(server_side).await.unwrap().waiting().await;
  });
  (client.clone().serve_with_lifecycle(client_side, lifecycle).await.unwrap(), client)
}

fn alternatives(multiple: bool) -> Value {
  json!({
    "title": "Banco?", "context": "Para o cache", "project": "arca", "wait": true, "allow_multiple": multiple,
    "options": [
      { "id": "a", "label": "SQLite", "description": "Já usado", "recommended": true },
      { "id": "b", "label": "Redis" },
    ],
    "attachments": [{ "kind": "MERMAID", "mermaid": "graph TD; A-->B" }],
  })
}

fn params(arguments: Value) -> CallToolRequestParams {
  CallToolRequestParams::new("request_decision").with_arguments(arguments.as_object().unwrap().clone())
}

fn body(result: &CallToolResult) -> Value {
  let text = &result.content[0].as_text().unwrap().text;
  assert_ne!(result.is_error, Some(true), "{text}");
  serde_json::from_str(text).unwrap()
}

async fn ask(service: &RunningService<RoleClient, Client>, arguments: Value) -> Value {
  body(&service.call_tool(params(arguments)).await.unwrap())
}

fn decisions(client: &Client) -> usize {
  client.db.lock().unwrap().list_decisions(None, None).unwrap().len()
}

#[tokio::test]
async fn answers_in_the_conversation_are_recorded_once() {
  for lifecycle in versions() {
    let cases = [
      (alternatives(false), json!({ "escolha": "a", "anotacoes": "simples" }), json!(["a"]), Value::Null, json!("simples")),
      (alternatives(true), json!({ "escolha": ["a", "b"] }), json!(["a", "b"]), Value::Null, Value::Null),
      (alternatives(false), json!({ "anotacoes": "nenhum dos dois" }), json!([]), Value::Null, json!("nenhum dos dois")),
      (json!({ "title": "Publica?", "kind": "APPROVAL", "project": "arca", "wait": true }), json!({ "escolha": "aprovar" }), json!([]), json!(true), Value::Null),
      (json!({ "title": "Publica?", "kind": "APPROVAL", "project": "arca", "wait": true }), json!({ "escolha": "rejeitar" }), json!([]), json!(false), Value::Null),
    ];
    for (arguments, content, selected, approved, notes) in cases {
      let (service, client) = connect(User::Answers(content), with_form(), lifecycle.clone()).await;
      let result = ask(&service, arguments).await;
      assert_eq!((&result["state"], &result["selected_options"], &result["approved"], &result["notes"]), (&json!("DECIDED"), &selected, &approved, &notes));
      assert!(result.get("message").is_none());
      assert_eq!((client.questions.lock().unwrap().len(), decisions(&client)), (1, 1));
      let log = client.db.lock().unwrap().get_agent_actions(None, 10).unwrap();
      assert!(log.iter().any(|entry| entry.summary.contains("respondida na conversa")));
    }
  }
}

#[tokio::test]
async fn the_question_shows_labels_descriptions_and_attachment_notice() {
  for lifecycle in versions() {
    let (service, client) = connect(User::Declines, with_form(), lifecycle).await;
    ask(&service, alternatives(false)).await;
    let question = client.questions.lock().unwrap()[0].clone();
    assert_eq!(question["message"], "Banco?\n\nPara o cache\n\n- SQLite (recomendada): Já usado\n\nHá 1 anexo, que aparece só no app do Arca.");
    let fields = &question["requestedSchema"]["properties"];
    assert_eq!(fields["escolha"]["oneOf"], json!([{ "const": "a", "title": "SQLite (recomendada)" }, { "const": "b", "title": "Redis" }]));
    assert_eq!(fields["anotacoes"]["type"], "string");
    assert!(question["requestedSchema"].get("required").is_none_or(|r| r == &json!([])));
  }
}

#[tokio::test]
async fn unanswered_questions_stay_in_the_queue() {
  for lifecycle in versions() {
    // Resposta vazia não decide nada: também fica na fila.
    for user in [User::Declines, User::Closes, User::Answers(json!({})), User::Answers(json!({ "escolha": "z" }))] {
      let (service, client) = connect(user, with_form(), lifecycle.clone()).await;
      let result = ask(&service, alternatives(false)).await;
      assert_eq!(result["state"], "PENDING");
      assert!(result["message"].as_str().unwrap().contains("está na fila"), "{result}");
      assert_eq!((client.questions.lock().unwrap().len(), decisions(&client)), (1, 1));
    }
  }
}

#[tokio::test]
async fn clients_without_support_get_the_queue_and_no_wait_changes_nothing() {
  for lifecycle in versions() {
    let mut url_only = ClientCapabilities::default();
    url_only.elicitation = Some(ElicitationCapability::new().with_url(UrlElicitationCapability::default()));
    for capabilities in [ClientCapabilities::default(), url_only] {
      let (service, client) = connect(User::Answers(json!({ "escolha": "a" })), capabilities, lifecycle.clone()).await;
      let result = ask(&service, alternatives(false)).await;
      assert_eq!(result["state"], "PENDING");
      assert!(result["message"].as_str().unwrap().contains("não aceita perguntas"));
      assert_eq!((client.questions.lock().unwrap().len(), decisions(&client)), (0, 1));
    }

    let (service, client) = connect(User::Answers(json!({ "escolha": "a" })), with_form(), lifecycle).await;
    for wait in [json!(false), Value::Null] {
      let mut arguments = alternatives(false);
      arguments["wait"] = wait;
      let result = ask(&service, arguments).await;
      assert_eq!(result["state"], "PENDING");
      assert!(result.get("message").is_none());
    }
    assert_eq!(client.questions.lock().unwrap().len(), 0);
  }
}

#[tokio::test]
async fn policy_privacy_and_cap_come_before_the_question() {
  for lifecycle in versions() {
    let (service, client) = connect(User::Declines, with_form(), lifecycle).await;
    for project in ["leitura", "sigilo"] {
      let mut arguments = alternatives(false);
      arguments["project"] = json!(project);
      assert_eq!(service.call_tool(params(arguments)).await.unwrap().is_error, Some(true));
    }
    assert_eq!((client.questions.lock().unwrap().len(), decisions(&client)), (0, 0));
    for _ in 0..20 {
      ask(&service, alternatives(false)).await;
    }
    assert_eq!(service.call_tool(params(alternatives(false))).await.unwrap().is_error, Some(true));
    assert_eq!((client.questions.lock().unwrap().len(), decisions(&client)), (20, 20));
  }
}

#[tokio::test]
async fn the_app_answer_wins_over_the_conversation() {
  for lifecycle in versions() {
    let (service, _) = connect(User::AnswersTwice(json!({ "escolha": "a" })), with_form(), lifecycle).await;
    let result = ask(&service, alternatives(false)).await;
    assert_eq!((&result["selected_options"], &result["notes"]), (&json!(["b"]), &json!("pelo app")));
  }
}

#[tokio::test(start_paused = true)]
async fn an_open_question_ends_with_the_app_answer_or_the_time_limit() {
  for (answers_in_app, state) in [(true, "DECIDED"), (false, "PENDING")] {
    let (service, client) = connect(User::Ignores { answers_in_app }, with_form(), ClientLifecycleMode::Initialize).await;
    let start = tokio::time::Instant::now();
    let result = ask(&service, alternatives(false)).await;
    assert_eq!(result["state"], state);
    let waited = start.elapsed().as_secs();
    if answers_in_app {
      assert_eq!(result["notes"], "pelo app");
      assert!(waited <= 2, "{waited}");
    } else {
      assert_eq!(waited, 240);
      assert!(result["message"].as_str().unwrap().contains("tempo"));
    }
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert!(*client.closed.lock().unwrap(), "a pergunta fecha no cliente");
  }
}

#[tokio::test(start_paused = true)]
async fn the_agent_shows_as_waiting_while_the_question_is_open() {
  for lifecycle in versions() {
    let (service, client) = connect(User::AnswersLater(json!({ "escolha": "a" })), with_form(), lifecycle).await;
    assert_eq!(ask(&service, alternatives(false)).await["state"], "DECIDED");
    // Nem conferir se a resposta veio pelo app conta como trabalho.
    assert_eq!(*client.states.lock().unwrap(), [SessionState::Waiting; 2]);
    assert_eq!(session_state(&client.db), SessionState::Working);
  }
}

#[tokio::test]
async fn a_client_error_leaves_the_decision_in_the_queue() {
  let (service, client) = connect(User::Fails, with_form(), ClientLifecycleMode::Initialize).await;
  let result = ask(&service, alternatives(false)).await;
  assert_eq!((&result["state"], decisions(&client)), (&json!("PENDING"), 1));
}

#[tokio::test]
async fn older_protocol_gets_enum_names_and_one_switch_per_option() {
  let db = Database::open_in_memory().unwrap();
  let options = ["anotacoes", "b"].map(|id| arca_core::decisions::DecisionOption {
    id: id.into(), label: id.to_uppercase(), description: None, recommended: false,
  });
  let create = |allow_multiple| {
    let id = db.create_decision(&arca_core::decisions::NewDecision {
      title: "t", context: None, kind: arca_core::decisions::DecisionKind::Alternatives, allow_multiple,
      options: options.to_vec(), project_id: None, task_id: None, created_by: "agent:teste", attachments: vec![],
    }).unwrap();
    db.get_decision(id).unwrap()
  };
  let fields = |decision: &arca_core::decisions::Decision| {
    serde_json::to_value(crate::ask::form(decision, &ProtocolVersion::V_2025_06_18).unwrap()).unwrap()["requestedSchema"]["properties"].clone()
  };
  let one = fields(&create(false));
  assert_eq!((&one["escolha"]["enum"], &one["escolha"]["enumNames"]), (&json!(["anotacoes", "b"]), &json!(["ANOTACOES", "B"])));

  let multiple = create(true);
  let switches = fields(&multiple);
  assert_eq!(switches["opcao:b"]["type"], "boolean");
  // Uma alternativa com o id do campo de anotações não se confunde com ele.
  assert_eq!((&switches["opcao:anotacoes"]["type"], &switches["anotacoes"]["type"]), (&json!("boolean"), &json!("string")));
  let answer = json!({ "action": "accept", "content": { "opcao:anotacoes": true, "opcao:b": false, "anotacoes": "n" } });
  let resolution = crate::ask::resolution(&multiple, &answer).unwrap();
  assert_eq!((resolution.selected_options, resolution.notes), (vec!["anotacoes".to_string()], Some("n".to_string())));
}

#[tokio::test]
async fn repeating_the_call_uses_the_same_decision_and_checks_the_state() {
  let lifecycle = versions()[1].clone();
  let (service, client) = connect(User::Declines, with_form(), lifecycle).await;
  let CallToolResponse::InputRequired(first) = service.call_tool_once(params(alternatives(false))).await.unwrap() else {
    panic!("esperava a pergunta");
  };
  let state = first.request_state.unwrap();
  let repeat = |state: &str, answer: Option<Value>| {
    let mut call = params(alternatives(false));
    call.request_state = Some(state.to_string());
    call.input_responses = answer.map(|a| InputResponses::from([("decisao".to_string(), a)]));
    call
  };
  let once = async |call| match service.call_tool_once(call).await.unwrap() {
    CallToolResponse::Complete(result) => result,
    other => panic!("{other:?}"),
  };
  // Sem resposta junto: continua na fila.
  assert_eq!(body(&once(repeat(&state, None)).await)["state"], "PENDING");
  // Recusar vale mesmo que o cliente mande o formulário preenchido.
  let declined = Some(json!({ "action": "decline", "content": { "escolha": "a" } }));
  assert_eq!(body(&once(repeat(&state, declined)).await)["state"], "PENDING");
  let accept = |option: &str| Some(json!({ "action": "accept", "content": { "escolha": option } }));
  assert_eq!(body(&once(repeat(&state, accept("a"))).await)["selected_options"], json!(["a"]));
  // Repetir de novo não troca a resposta nem cria outra decisão.
  assert_eq!(body(&once(repeat(&state, accept("b"))).await)["selected_options"], json!(["a"]));
  assert_eq!(decisions(&client), 1);

  // Decisão de outro agente, de projeto privado, inexistente ou estado sem sentido.
  let (foreign, hidden) = {
    let db = client.db.lock().unwrap();
    let create = |created_by: &str, project: &str| db.create_decision(&arca_core::decisions::NewDecision {
      title: "t", context: None, kind: arca_core::decisions::DecisionKind::Approval, allow_multiple: false, options: vec![],
      project_id: Some(db.project_id(project).unwrap()), task_id: None, created_by, attachments: vec![],
    }).unwrap();
    let mine = db.get_decision(1).unwrap().created_by;
    (create("agent:outro", "arca"), create(&mine, "sigilo"))
  };
  let approve = Some(json!({ "action": "accept", "content": { "escolha": "aprovar" } }));
  let mut errors = Vec::new();
  for id in [foreign, hidden, 999] {
    let result = once(repeat(&format!("decisao:{id}"), approve.clone())).await;
    assert_eq!(result.is_error, Some(true));
    errors.push(result.content[0].as_text().unwrap().text.replace(&id.to_string(), "N"));
  }
  assert!(errors.iter().all(|e| e == &errors[2]), "{errors:?}");
  for state in ["", "decisao:", "decisao:x", "1"] {
    assert_eq!(once(repeat(state, approve.clone())).await.is_error, Some(true));
  }
  let db = client.db.lock().unwrap();
  assert!([foreign, hidden].iter().all(|id| db.get_decision(*id).unwrap().state == DecisionState::Pending));
  assert_eq!(db.list_decisions(None, None).unwrap().len(), 3);
}
