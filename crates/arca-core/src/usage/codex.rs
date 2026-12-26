//! Cota do Codex, pelo `codex app-server`.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::dates;
use crate::persistence::Database;
use super::{CODEX, Reading};
use super::parse::parse_codex_rate_limits;
use super::store::record;

/// Tempo máximo esperando o `codex app-server` responder.
const CODEX_TIMEOUT: Duration = Duration::from_secs(30);

/// Pergunta a cota ao Codex: sobe `codex app-server`, faz o `initialize` e chama
/// `account/rateLimits/read`. Devolve o `result` da resposta.
pub fn fetch_codex() -> Result<Value> {
  let mut server = CodexServer::start()?;
  let result = server.rate_limits();
  server.stop();
  result
}

/// Um `codex app-server` rodando, com uma mensagem JSON por linha em cada sentido.
struct CodexServer {
  child: Child,
  stdin: ChildStdin,
  lines: Receiver<String>,
}

impl CodexServer {
  fn start() -> Result<Self> {
    let mut command = codex_command();
    command.args(["app-server"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().context("Não consegui rodar o `codex` (ele está no PATH?)")?;
    let stdin = child.stdin.take().context("sem stdin do codex")?;
    let stdout = child.stdout.take().context("sem stdout do codex")?;
    let (tx, lines) = mpsc::channel::<String>();
    std::thread::spawn(move || {
      for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if tx.send(line).is_err() {
          break;
        }
      }
    });
    Ok(Self { child, stdin, lines })
  }

  fn rate_limits(&mut self) -> Result<Value> {
    self.send(json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "arca", "title": "Arca", "version": env!("CARGO_PKG_VERSION")}}}))?;
    self.wait_for(1)?;
    self.send(json!({"method": "initialized"}))?;
    self.send(json!({"id": 2, "method": "account/rateLimits/read"}))?;
    self.wait_for(2)
  }

  fn send(&mut self, message: Value) -> Result<()> {
    writeln!(self.stdin, "{message}")?;
    self.stdin.flush()?;
    Ok(())
  }

  fn wait_for(&self, id: i64) -> Result<Value> {
    let deadline = Instant::now() + CODEX_TIMEOUT;
    loop {
      let left = deadline.saturating_duration_since(Instant::now());
      let line = self.lines.recv_timeout(left).map_err(|_| anyhow::anyhow!("o codex não respondeu a tempo"))?;
      let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
      if message.get("id").and_then(Value::as_i64) != Some(id) {
        continue; // notificações
      }
      if let Some(error) = message.get("error") {
        bail!("o codex recusou o pedido: {error}");
      }
      return Ok(message.get("result").cloned().unwrap_or(Value::Null));
    }
  }

  /// Sem stdin o app-server termina sozinho; se não terminar, é encerrado.
  fn stop(self) {
    let Self { mut child, stdin, .. } = self;
    drop(stdin);
    std::thread::sleep(Duration::from_millis(200));
    if child.try_wait().ok().flatten().is_none() {
      let _ = child.kill();
    }
    let _ = child.wait();
  }
}

/// Lê a cota do Codex e grava. Devolve as leituras.
pub fn collect_codex(db: &Database) -> Result<Vec<Reading>> {
  let readings = parse_codex_rate_limits(&fetch_codex()?);
  record(db, CODEX, &readings, dates::now())?;
  Ok(readings)
}

#[cfg(windows)]
fn codex_command() -> Command {
  use std::os::windows::process::CommandExt;
  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  // O `codex` do npm é um `.cmd`, que só roda pelo cmd.
  let mut command = Command::new("cmd");
  command.args(["/D", "/C", "codex"]).creation_flags(CREATE_NO_WINDOW);
  command
}

#[cfg(not(windows))]
fn codex_command() -> Command {
  Command::new("codex")
}
