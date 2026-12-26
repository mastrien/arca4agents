use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::*;
use crate::persistence::{Database, NewTask, Status, USER};

#[test]
fn client_and_server_sync_over_http() {
  let dir = std::env::temp_dir().join(format!("arca-net-test-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let pc_path = dir.join("pc.db");
  let _ = std::fs::remove_file(&pc_path);
  // Uma porta livre: o Windows reserva faixas inteiras, e uma porta fixa pode cair numa delas.
  let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();

  let pc = Database::init(&pc_path).unwrap();
  pc.add_task(NewTask { title: "Do PC", daily: false, status: Status::Cart, due_date: None, project_id: None, created_by: USER, ..Default::default() }).unwrap();
  let first = pc.add_task(NewTask { title: "Antes", created_by: USER, ..Default::default() }).unwrap();
  pc.link_tasks(1, first, USER).unwrap();
  let reading = crate::usage::Reading { window_key: "five_hour".into(), used_percent: 42.0, window_minutes: Some(300), resets_at: None };
  crate::usage::record(&pc, crate::usage::CLAUDE_CODE, &[reading], crate::dates::now()).unwrap();
  pc.upsert_session("s1", "codex", None, "/x", crate::persistence::SessionState::Working).unwrap();
  let mut pairing = server::pairing(&pc, port).unwrap();
  pairing.urls = vec![format!("http://127.0.0.1:{port}")];

  let stop = Arc::new(AtomicBool::new(false));
  let server_stop = Arc::clone(&stop);
  let pulled_counts = Arc::new(std::sync::Mutex::new(Vec::new()));
  let pulled_counts_srv = Arc::clone(&pulled_counts);
  pc.set_private_by_default(true).unwrap();
  pc.set_cart_limit(Some(7)).unwrap();
  pc.create_decision(&crate::decisions::NewDecision {
    title: "Decisão HTTP",
    context: None,
    kind: crate::decisions::DecisionKind::Approval,
    allow_multiple: false,
    options: vec![],
    project_id: None,
    task_id: None,
    created_by: "agent:claude",
    attachments: vec![crate::decisions::NewAttachment {
      kind: crate::decisions::AttachmentKind::Mermaid,
      label: Some("Fluxo".into()),
      mime_type: None,
      content_text: Some("graph TD; A-->B".into()),
      content_blob: None,
    }],
  }).unwrap();
  let handle = std::thread::spawn(move || server::serve(pc, "127.0.0.1", port, server_stop, move |ev| {
    if let server::Event::Pulled { rows, .. } = ev {
      pulled_counts_srv.lock().unwrap().push(rows);
    }
  }));

  let phone = Database::open_in_memory().unwrap();
  // O servidor sobe em outra thread: tenta até ele atender (10 s no máximo).
  let peer = (0..100).find_map(|_| {
    let peer = client::pair(&phone, &pairing).ok();
    if peer.is_none() {
      std::thread::sleep(std::time::Duration::from_millis(100));
    }
    peer
  }).expect("o servidor não subiu");
  let report = client::sync_with(&phone, &peer).unwrap();
  assert_eq!(report.pulled.applied, 7); // 2 tasks + 1 ligação + 1 decision + 1 attachment + 1 private_default + 1 cart_limit
  assert!(phone.get_tasks(Default::default()).unwrap().iter().any(|t| t.title == "Do PC"));
  assert_eq!(phone.blockers().unwrap().len(), 1);
  assert_eq!(phone.list_decisions(None, None).unwrap().len(), 1);
  assert!(phone.private_by_default().unwrap());
  assert_eq!(phone.cart_limit().unwrap(), Some(7));
  assert_eq!(*pulled_counts.lock().unwrap(), vec![7]);
  // A cota chega junto, e a segunda sincronização não duplica.
  client::sync_with(&phone, &peer).unwrap();
  let usage = crate::usage::samples(&phone, None).unwrap();
  assert_eq!(usage.len(), 1);
  assert_eq!(usage[0].used_percent, 42.0);
  // O tempo dos agentes também, mas só para quem sabe pedir.
  assert!(crate::periods::latest_end(&phone, &peer.device).unwrap().is_some());
  let pull = |periods_since: Option<&str>| -> crate::sync::ChangeSet {
    let mut request = ureq::get(format!("{}/sync/pull", pairing.urls[0]))
      .header("Authorization", format!("Bearer {}", peer.token))
      .header(HEADER_DEVICE, phone.device_id());
    if let Some(since) = periods_since {
      request = request.header(HEADER_PERIODS_SINCE, since);
    }
    request.call().unwrap().body_mut().read_json().unwrap()
  };
  assert_eq!(pull(None).agent_periods.len(), 0);
  assert_eq!(pull(Some("-")).agent_periods.len(), 1);
  assert_eq!(pull(Some("2999-01-01 00:00:00")).agent_periods.len(), 0);

  // Push de decisão para o servidor conta na guarda de cursor e é aplicado.
  let phone_dec = phone.list_decisions(None, None).unwrap().remove(0);
  phone.resolve_decision(phone_dec.id, &crate::decisions::DecisionResolution {
    selected_options: vec![],
    approved: Some(true),
    notes: Some("ok".into()),
  }).unwrap();
  let peer = crate::sync::peers(&phone).unwrap().remove(0);
  let pushed_report = client::sync_with(&phone, &peer).unwrap();
  assert_eq!(pushed_report.pushed.applied, 1);

  let mut wrong = pairing.clone();
  wrong.token = "errado".into();
  assert!(client::pair(&Database::open_in_memory().unwrap(), &wrong).is_err());

  stop.store(true, Ordering::Relaxed);
  handle.join().unwrap().unwrap();
  let _ = std::fs::remove_dir_all(&dir);
}

/// Trocar o token com o servidor no ar corta o aparelho antigo e aceita o código novo na hora.
#[test]
fn a_rotated_token_is_valid_without_restarting_the_server() {
  let dir = std::env::temp_dir().join(format!("arca-rotate-test-{}", uuid::Uuid::new_v4()));
  std::fs::create_dir_all(&dir).unwrap();
  let open = || Database::init(dir.join("pc.db")).unwrap();
  let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
  let url = format!("http://127.0.0.1:{port}");
  let (pc, served) = (open(), open());
  let old = crate::sync::server_token(&pc).unwrap();
  let stop = Arc::new(AtomicBool::new(false));
  let server_stop = Arc::clone(&stop);
  let handle = std::thread::spawn(move || server::serve(served, "127.0.0.1", port, server_stop, |_| {}));
  let is_up = (0..100).any(|_| {
    std::thread::sleep(std::time::Duration::from_millis(50));
    client::fetch_info(&url, &old).is_ok()
  });
  assert!(is_up, "o servidor não subiu");

  let new = crate::sync::rotate_server_token(&pc).unwrap();
  assert!(client::fetch_info(&url, &old).unwrap_err().to_string().contains("token inválido"));
  client::fetch_info(&url, &new).unwrap();

  stop.store(true, Ordering::Relaxed);
  handle.join().unwrap().unwrap();
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn client_keeps_last_pushed_when_legacy_server_drops_decisions() {
  let device = "legacy-srv".to_string();
  let token = "tok".to_string();

  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let url = format!("http://127.0.0.1:{port}");
  let srv_device = device.clone();
  let handle = std::thread::spawn(move || {
    // Simula servidor legado que ignora decisions (applied=0, skipped=0).
    for req in server.incoming_requests().take(2) {
      let body = if req.url() == "/sync/push" {
        r#"{"applied":0,"skipped":0,"deleted":0,"archived":0}"#.to_string()
      } else {
        format!(r#"{{"device":"{srv_device}","cursor":"","projects":[],"tasks":[],"history":[],"suggestions":[],"tombstones":[],"sessions":[]}}"#)
      };
      let _ = req.respond(tiny_http::Response::from_string(body));
    }
  });

  let phone = Database::open_in_memory().unwrap();
  crate::sync::save_peer(&phone, &device, "Legacy PC", &url, &token).unwrap();
  phone.create_decision(&crate::decisions::NewDecision {
    title: "Nova decisão",
    context: None,
    kind: crate::decisions::DecisionKind::Approval,
    allow_multiple: false,
    options: vec![],
    project_id: None,
    task_id: None,
    created_by: "agent:claude",
    attachments: vec![],
  }).unwrap();
  let peer = crate::sync::peers(&phone).unwrap().remove(0);
  client::sync_with(&phone, &peer).unwrap();
  let after = crate::sync::peers(&phone).unwrap().remove(0);
  assert_eq!(after.last_pushed, "", "não deve avançar cursor quando o servidor ignora decisions");

  handle.join().unwrap();
}

#[test]
fn client_keeps_last_pushed_when_legacy_server_drops_settings() {
  assert_cursor_kept_when_server_drops(0, |phone| phone.set_cart_limit(Some(7)).unwrap());
}

#[test]
fn client_keeps_last_pushed_when_legacy_server_drops_private_default() {
  assert_cursor_kept_when_server_drops(0, |phone| phone.set_private_by_default(true).unwrap());
}

#[test]
fn client_keeps_last_pushed_when_legacy_server_drops_task_links() {
  // Ele aplica as duas tarefas e ignora a ligação.
  assert_cursor_kept_when_server_drops(2, |phone| {
    let ids = ["a", "b"].map(|title| {
      phone.add_task(crate::persistence::NewTask { title, created_by: crate::persistence::USER, ..Default::default() }).unwrap()
    });
    phone.link_tasks(ids[0], ids[1], crate::persistence::USER).unwrap();
  });
}

/// O servidor falso responde que tratou só `applied` linhas, como faz uma versão que não conhece o campo.
fn assert_cursor_kept_when_server_drops(applied: usize, change: impl Fn(&Database)) {
  let device = "legacy-srv-priv".to_string();
  let token = "tok".to_string();

  let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
  let port = server.server_addr().to_ip().unwrap().port();
  let url = format!("http://127.0.0.1:{port}");
  let srv_device = device.clone();
  let handle = std::thread::spawn(move || {
    for req in server.incoming_requests().take(2) {
      let body = if req.url() == "/sync/push" {
        format!(r#"{{"applied":{applied},"skipped":0,"deleted":0,"archived":0}}"#)
      } else {
        format!(r#"{{"device":"{srv_device}","cursor":"","projects":[],"tasks":[],"history":[],"suggestions":[],"tombstones":[],"sessions":[]}}"#)
      };
      let _ = req.respond(tiny_http::Response::from_string(body));
    }
  });

  let phone = Database::open_in_memory().unwrap();
  crate::sync::save_peer(&phone, &device, "Legacy PC", &url, &token).unwrap();
  change(&phone);
  let peer = crate::sync::peers(&phone).unwrap().remove(0);
  client::sync_with(&phone, &peer).unwrap();
  let after = crate::sync::peers(&phone).unwrap().remove(0);
  assert_eq!(after.last_pushed, "", "não deve avançar cursor quando o servidor ignora a configuração");

  handle.join().unwrap();
}

#[test]
fn pairing_round_trips() {
  let pairing = Pairing { arca: 1, name: "PC".into(), device: "d".into(), urls: vec!["http://x:1".into()], token: "t".into() };
  assert_eq!(Pairing::from_json(&pairing.to_json()).unwrap(), pairing);
  assert!(Pairing::from_json("{}").is_err());
}
