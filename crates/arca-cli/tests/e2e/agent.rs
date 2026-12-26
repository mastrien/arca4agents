//! Um agente que conversa com `arca mcp` pela entrada e saída padrão, uma mensagem JSON por linha.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use serde_json::{Value, json};

use crate::sandbox::Sandbox;

pub struct Agent {
  process: Child,
  input: ChildStdin,
  output: BufReader<ChildStdout>,
  next_id: u64,
}

impl Agent {
  pub fn start(device: &Sandbox, name: &str) -> Self {
    let mut process = device.command(&["mcp", "--agent", name])
      .stdin(Stdio::piped()).stdout(Stdio::piped())
      .spawn().unwrap();
    let input = process.stdin.take().unwrap();
    let output = BufReader::new(process.stdout.take().unwrap());
    let mut agent = Self { process, input, output, next_id: 1 };
    agent.request("initialize", json!({
      "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": name, "version": "1" },
    }));
    agent.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    agent
  }

  /// Chama uma ferramenta que precisa dar certo e devolve o JSON da resposta.
  pub fn call(&mut self, tool: &str, arguments: Value) -> Value {
    let (text, is_error) = self.tool(tool, arguments);
    assert!(!is_error, "{tool} falhou: {text}");
    serde_json::from_str(&text).unwrap_or_else(|_| panic!("{tool} não devolveu JSON: {text}"))
  }

  /// Chama uma ferramenta que precisa ser recusada e devolve o motivo.
  pub fn refused(&mut self, tool: &str, arguments: Value) -> String {
    let (text, is_error) = self.tool(tool, arguments);
    assert!(is_error, "{tool} deveria ser recusada: {text}");
    text
  }

  fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
    let result = self.request("tools/call", json!({ "name": name, "arguments": arguments }));
    (result["content"][0]["text"].as_str().unwrap_or_default().to_string(), result["isError"] == true)
  }

  fn request(&mut self, method: &str, params: Value) -> Value {
    let id = self.next_id;
    self.next_id += 1;
    self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
    loop {
      let mut line = String::new();
      assert!(self.output.read_line(&mut line).unwrap() > 0, "o servidor MCP fechou durante {method}");
      let mut message: Value = serde_json::from_str(&line).unwrap();
      // As notificações do servidor chegam no mesmo canal, sem `id`.
      if message["id"] == id {
        assert!(message.get("error").is_none(), "{method} deu erro: {message}");
        return message["result"].take();
      }
    }
  }

  fn send(&mut self, message: Value) {
    writeln!(self.input, "{message}").unwrap();
  }
}

impl Drop for Agent {
  fn drop(&mut self) {
    let _ = self.process.kill();
    let _ = self.process.wait();
  }
}
