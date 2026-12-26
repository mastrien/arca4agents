use std::net::TcpListener;

use arca_core::net::{Pairing, client, server};
use arca_core::sync::ApplyReport;

use super::*;
use crate::commands::tests::TempDb;

fn free_port() -> u16 {
  TcpListener::bind(("0.0.0.0", 0)).unwrap().local_addr().unwrap().port()
}

fn wait_for(what: &str, ready: impl Fn() -> bool) {
  for _ in 0..200 {
    if ready() {
      return;
    }
    std::thread::sleep(Duration::from_millis(50));
  }
  panic!("não aconteceu a tempo: {what}");
}

fn pulled(client: &str, name: Option<&str>) -> Event {
  Event::Pulled { client: client.into(), name: name.map(Into::into), rows: 3 }
}

#[test]
fn activity_records_each_event_and_remembers_the_devices() {
  let activity = SyncActivity::default();
  let report = ApplyReport { applied: 2, ..Default::default() };
  activity.record(Event::Pushed { client: "id-do-celular".into(), name: Some("Celular".into()), report });
  activity.record(pulled("sem-nome-nenhum", None));
  activity.record(Event::Rejected { reason: "token inválido".into() });

  let log = activity.log.lock().unwrap().clone();
  // Cada linha começa com o horário ("HH:MM:SS ").
  let texts: Vec<&str> = log.iter().map(|line| &line[9..]).collect();
  assert_eq!(texts, ["recebidas de Celular: 2 aplicadas", "3 enviadas para sem-nome", "recusada: token inválido"]);
  let clients = activity.clients.lock().unwrap();
  assert_eq!(clients.len(), 2);
  assert_eq!(clients["id-do-celular"].name, "Celular");
}

#[test]
fn activity_keeps_only_the_latest_lines() {
  let activity = SyncActivity::default();
  for i in 0..MAX_LOG + 5 {
    activity.record(Event::Rejected { reason: format!("motivo {i}") });
  }
  let log = activity.log.lock().unwrap();
  assert_eq!(log.len(), MAX_LOG);
  assert!(log[0].ends_with("motivo 5"));
}

#[test]
fn with_db_turns_the_whole_error_chain_into_text() {
  let temp = TempDb::new();
  let result: CmdResult<()> = temp.state().with_db(|_| Err(anyhow::anyhow!("causa").context("contexto")));
  assert_eq!(result, Err("contexto: causa".to_string()));
}

#[test]
fn a_device_pairs_and_syncs_with_the_running_server() {
  let (pc, phone) = (TempDb::new(), TempDb::new());
  let (state, phone_db, port) = (pc.state(), phone.database(), free_port());
  // O código vem antes de ligar o servidor: num banco novo, os dois criariam o token ao mesmo tempo.
  let code = state.with_db(|db| server::pairing(db, port)).unwrap();
  let url = format!("http://127.0.0.1:{port}");
  state.start_server(port).unwrap();
  wait_for("o servidor responder", || client::fetch_info(&url, &code.token).is_ok());

  let peer = client::pair(&phone_db, &Pairing { urls: vec![url], ..code }).unwrap();
  client::sync_with(&phone_db, &peer).unwrap();
  assert_eq!(state.activity.clients.lock().unwrap().len(), 1);

  // Ligar de novo não abre um segundo servidor.
  state.start_server(free_port()).unwrap();
  assert_eq!(state.server.lock().unwrap().as_ref().unwrap().port, port);

  state.stop_server().unwrap();
  assert!(state.server.lock().unwrap().is_none());
  wait_for("a porta ser liberada", || TcpListener::bind(("0.0.0.0", port)).is_ok());
}

#[test]
fn a_busy_port_shows_the_error_until_it_is_released() {
  let pc = TempDb::new();
  let state = pc.state();
  let busy = TcpListener::bind(("0.0.0.0", 0)).unwrap();
  let port = busy.local_addr().unwrap().port();
  let error = || state.activity.last_error.lock().unwrap().clone();

  state.start_server(port).unwrap();
  wait_for("o erro da porta ocupada", || error().is_some_and(|e| e.contains(&format!("0.0.0.0:{port}"))));
  drop(busy);
  wait_for("o servidor abrir na nova tentativa", || error().is_none());
  state.stop_server().unwrap();
}
