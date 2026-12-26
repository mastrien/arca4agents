use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use arca_core::net::{Pairing, server};
use arca_core::sync;

use crate::sandbox::{Sandbox, assert_has, assert_lacks};

/// O servidor de sincronização de `pc`, no ar até ser descartado.
struct Server {
  code: String,
  stop: Arc<AtomicBool>,
  thread: Option<JoinHandle<()>>,
}

impl Server {
  fn start(pc: &Sandbox) -> Self {
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let db = pc.database();
    let code = Pairing {
      arca: 1, name: "PC da sala".into(), device: db.device_id(),
      urls: vec![format!("http://127.0.0.1:{port}")], token: sync::server_token(&db).unwrap(),
    }.to_json();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = std::thread::spawn(move || server::serve(db, "127.0.0.1", port, flag, |_| {}).unwrap());
    let server = Self { code, stop, thread: Some(thread) };
    server.wait_until_ready(port);
    server
  }

  fn wait_until_ready(&self, port: u16) {
    for _ in 0..100 {
      if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
        return;
      }
      std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("o servidor não abriu a porta {port}");
  }
}

impl Drop for Server {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
    let _ = self.thread.take().unwrap().join();
  }
}

#[test]
fn pairing_brings_the_tasks_and_unpairing_stops_the_sync() {
  let (pc, laptop) = (Sandbox::new(), Sandbox::new());
  pc.ok(&["add", "Do PC"]);
  laptop.ok(&["add", "Do notebook"]);
  let server = Server::start(&pc);

  let code_file = laptop.dir().join("codigo.json");
  std::fs::write(&code_file, &server.code).unwrap();
  let paired = laptop.ok(&["sync", "pair", &format!("@{}", code_file.display())]);
  assert_has(&paired, &["Pareado com PC da sala", "✓ PC da sala: enviadas"]);
  assert_has(&laptop.ok(&["list"]), &["Do PC", "Do notebook"]);
  assert_has(&pc.ok(&["list"]), &["Do PC", "Do notebook"]);

  laptop.ok(&["add", "Depois"]);
  assert_has(&laptop.ok(&["sync", "now"]), &["✓ PC da sala"]);
  assert_has(&pc.ok(&["list"]), &["Depois"]);
  let peers = laptop.ok(&["sync", "peers"]);
  assert_has(&peers, &["PC da sala", "http://127.0.0.1:"]);
  assert_lacks(&peers, &["nunca"]);

  assert_eq!(laptop.ok(&["sync", "unpair", "pc da sala"]), "Pareamento com PC da sala removido.\n");
  assert_has(&laptop.ok(&["sync", "peers"]), &["Nenhum servidor pareado"]);
}

#[test]
fn an_old_token_is_refused_after_the_rotation() {
  let (pc, laptop) = (Sandbox::new(), Sandbox::new());
  let server = Server::start(&pc);
  laptop.ok(&["sync", "pair", &server.code]);
  drop(server);
  assert_has(&pc.ok(&["sync", "rotate-token"]), &["Token trocado"]);

  let restarted = Server::start(&pc);
  let peer = sync::peers(&laptop.database()).unwrap().remove(0);
  // O servidor voltou em outra porta: aponta o par para ela, ainda com o token antigo.
  let url = Pairing::from_json(&restarted.code).unwrap().urls.remove(0);
  sync::save_peer(&laptop.database(), &peer.device, &peer.name, &url, &peer.token).unwrap();
  assert_has(&laptop.fails(&["sync", "now"]), &["token inválido", "Alguma sincronização falhou"]);
}

#[test]
fn sync_explains_what_is_missing() {
  let arca = Sandbox::new();
  assert_has(&arca.fails(&["sync", "now"]), &["Nenhum servidor pareado"]);
  assert_has(&arca.fails(&["sync", "unpair", "sala"]), &["Nenhum servidor pareado chamado 'sala'"]);
  assert_has(&arca.fails(&["sync", "pair", "não é um código"]), &["Código de pareamento inválido"]);
  assert_has(&arca.fails(&["sync", "pair", "@nao-existe.json"]), &["Não consegui ler nao-existe.json"]);
}
