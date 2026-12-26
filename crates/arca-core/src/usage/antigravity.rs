//! Cota do Antigravity, pelo `agy usage --json`.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::dates;
use crate::persistence::Database;
use super::{ANTIGRAVITY, Reading};
use super::parse::parse_antigravity_usage;
use super::store::record;

/// Tempo máximo esperando o `agy usage` (leva ~4 s, porque consulta a conta).
const ANTIGRAVITY_TIMEOUT: Duration = Duration::from_secs(60);

/// Pergunta a cota ao Antigravity pelo CLI oficial (`agy usage --json`). Devolve o JSON da saída.
pub fn fetch_antigravity() -> Result<Value> {
  let mut command = agy_command();
  command.args(["usage", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
  let mut child = command.spawn().context("Não consegui rodar o `agy` (o CLI do Antigravity está no PATH?)")?;
  let mut stdout = child.stdout.take().context("sem stdout do agy")?;
  let (tx, rx) = mpsc::channel::<std::io::Result<String>>();
  std::thread::spawn(move || {
    let mut text = String::new();
    let result = std::io::Read::read_to_string(&mut stdout, &mut text).map(|_| text);
    let _ = tx.send(result);
  });
  let output = match rx.recv_timeout(ANTIGRAVITY_TIMEOUT) {
    Ok(result) => result.context("não consegui ler a saída do agy")?,
    Err(_) => {
      let _ = child.kill();
      let _ = child.wait();
      bail!("o agy não respondeu a tempo");
    }
  };
  let _ = child.wait();
  check_agy_output(&output)
}

/// Saída do `agy usage --json` → JSON, se o pedido deu certo (`status` ausente ou `SUCCESS`).
pub fn check_agy_output(output: &str) -> Result<Value> {
  let value: Value = serde_json::from_str(output.trim()).context("o agy não devolveu JSON (versão antiga do CLI?)")?;
  match value.get("status").and_then(Value::as_str) {
    None | Some("SUCCESS") => Ok(value),
    Some(status) => {
      let detail = value.get("response").and_then(Value::as_str).unwrap_or_default().trim();
      bail!("o agy recusou o pedido ({status}): {detail}")
    }
  }
}

/// Lê a cota do Antigravity e grava. Devolve as leituras.
pub fn collect_antigravity(db: &Database) -> Result<Vec<Reading>> {
  let readings = parse_antigravity_usage(&fetch_antigravity()?);
  record(db, ANTIGRAVITY, &readings, dates::now())?;
  Ok(readings)
}

#[cfg(windows)]
fn agy_command() -> Command {
  use std::os::windows::process::CommandExt;
  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  let mut command = Command::new("agy");
  command.creation_flags(CREATE_NO_WINDOW);
  command
}

#[cfg(not(windows))]
fn agy_command() -> Command {
  Command::new("agy")
}
