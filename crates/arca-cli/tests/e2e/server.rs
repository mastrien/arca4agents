//! `arca serve` de um aparelho, no ar até ser descartado.

use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use crate::sandbox::Sandbox;

pub struct Server {
  process: Child,
  port: u16,
  printed_code: Value,
}

impl Server {
  pub fn start(device: &Sandbox) -> Self {
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let mut process = device.command(&["serve", "--bind", "127.0.0.1", "--port", &port.to_string(), "--no-qr"])
      .stdout(Stdio::piped()).stderr(Stdio::null())
      .spawn().unwrap();
    let mut lines = BufReader::new(process.stdout.take().unwrap()).lines().map(Result::unwrap);
    let printed_code = lines.find_map(|line| serde_json::from_str(&line).ok()).expect("`arca serve` não mostrou o código");
    // Continua lendo: com o cano fechado, o próximo aviso derrubaria o servidor.
    std::thread::spawn(move || lines.for_each(drop));
    let server = Self { process, port, printed_code };
    server.wait_until_ready();
    server
  }

  /// O código que `arca serve` mostrou, com o endereço local no lugar dos da rede de casa.
  pub fn pairing_code(&self) -> String {
    let mut code = self.printed_code.clone();
    code["urls"] = json!([format!("http://127.0.0.1:{}", self.port)]);
    code.to_string()
  }

  fn wait_until_ready(&self) {
    for _ in 0..250 {
      if TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
        return;
      }
      std::thread::sleep(Duration::from_millis(20));
    }
    panic!("`arca serve` não abriu a porta {}", self.port);
  }
}

impl Drop for Server {
  fn drop(&mut self) {
    let _ = self.process.kill();
    let _ = self.process.wait();
  }
}
