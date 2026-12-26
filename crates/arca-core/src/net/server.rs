//! Servidor HTTP da sincronização: escuta, autentica e responde a `/sync/*`.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use tiny_http::{Header, Method, Request, Response};

use super::*;
use crate::dates;
use crate::persistence::Database;
use crate::sync::{self, ChangeSet};

const MAX_BODY: u64 = 64 * 1024 * 1024;

/// Adaptadores que quase nunca são a rede de casa (WSL, Hyper-V, VirtualBox, Docker, VPNs).
fn looks_virtual(interface: &str) -> bool {
  let name = interface.to_lowercase();
  ["vethernet", "wsl", "hyper-v", "virtualbox", "vmware", "docker", "vbox", "tailscale", "zerotier", "loopback"]
    .iter()
    .any(|v| name.contains(v))
}

/// Endereços IPv4 privados desta máquina, para o QR code: os da rede física primeiro.
pub fn lan_urls(port: u16) -> Vec<String> {
  let mut found: Vec<(bool, String)> = local_ip_address::list_afinet_netifas()
    .unwrap_or_default()
    .into_iter()
    .filter_map(|(interface, ip)| match ip {
      std::net::IpAddr::V4(v4) if v4.is_private() => Some((looks_virtual(&interface), format!("http://{v4}:{port}"))),
      _ => None,
    })
    .collect();
  found.sort();
  found.dedup_by(|a, b| a.1 == b.1);
  found.into_iter().map(|(_, url)| url).collect()
}

pub fn pairing(db: &Database, port: u16) -> Result<Pairing> {
  Ok(Pairing {
    arca: 1,
    name: host_name(),
    device: db.device_id(),
    urls: lan_urls(port),
    token: sync::server_token(db)?,
  })
}

/// O que aconteceu em cada requisição, para quem estiver mostrando o servidor (CLI ou app).
#[derive(Debug, Clone)]
pub enum Event {
  Pushed { client: String, name: Option<String>, report: sync::ApplyReport },
  Pulled { client: String, name: Option<String>, rows: usize },
  Rejected { reason: String },
}

/// Atende até `stop` virar `true`. `db` é uma conexão própria do servidor.
pub fn serve(db: Database, bind: &str, port: u16, stop: Arc<AtomicBool>, mut on_event: impl FnMut(Event)) -> Result<()> {
  let server = tiny_http::Server::http((bind, port))
    .map_err(|e| anyhow::anyhow!("Não foi possível escutar em {bind}:{port}: {e}"))?;

  while !stop.load(Ordering::Relaxed) {
    let Some(request) = server.recv_timeout(Duration::from_millis(300))? else { continue };
    let _ = db.rollover_if_needed(dates::today());
    let (response, event) = handle(&db, request_parts(request));
    if let Some(event) = event {
      on_event(event);
    }
    response.send();
  }
  Ok(())
}

fn header(request: &Request, name: &str) -> Option<String> {
  request.headers().iter()
    .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
    .map(|h| h.value.as_str().to_string())
}

struct Parts {
  request: Request,
  auth: Option<String>,
  device: Option<String>,
  name: Option<String>,
  since: String,
  usage_since: Option<String>,
  periods_since: Option<String>,
}

fn request_parts(request: Request) -> Parts {
  let auth = header(&request, "Authorization");
  let device = header(&request, HEADER_DEVICE);
  let name = header(&request, HEADER_NAME).filter(|n| !n.trim().is_empty());
  let since = header(&request, HEADER_SINCE).unwrap_or_default();
  let usage_since = header(&request, HEADER_USAGE_SINCE);
  let periods_since = header(&request, HEADER_PERIODS_SINCE);
  Parts { request, auth, device, name, since, usage_since, periods_since }
}

struct Reply {
  request: Request,
  status: u16,
  body: String,
}

impl Reply {
  fn send(self) {
    let json = Header::from_bytes("Content-Type", "application/json").expect("header válido");
    let _ = self.request.respond(Response::from_string(self.body).with_status_code(self.status).with_header(json));
  }
}

fn error_body(message: &str) -> String {
  serde_json::json!({ "error": message }).to_string()
}

fn handle(db: &Database, mut parts: Parts) -> (Reply, Option<Event>) {
  // Lido a cada pedido: trocar o token vale na hora, sem reiniciar o servidor.
  let token = match sync::server_token(db) {
    Ok(token) => token,
    Err(error) => return failure(parts.request, &error),
  };
  if parts.auth.as_deref() != Some(format!("Bearer {token}").as_str()) {
    let reply = Reply { request: parts.request, status: 401, body: error_body("token inválido; pareie de novo") };
    return (reply, Some(Event::Rejected { reason: "token inválido".into() }));
  }
  let result = route(db, &mut parts);
  let request = parts.request;
  match result {
    Ok((body, event)) => (Reply { request, status: 200, body }, event),
    Err(error) => failure(request, &error),
  }
}

fn failure(request: Request, error: &anyhow::Error) -> (Reply, Option<Event>) {
  let message = format!("{error:#}");
  (Reply { request, status: 400, body: error_body(&message) }, Some(Event::Rejected { reason: message }))
}

/// Corpo da resposta e o evento para quem mostra o servidor.
fn route(db: &Database, parts: &mut Parts) -> Result<(String, Option<Event>)> {
  let method = parts.request.method().clone();
  let path = parts.request.url().split('?').next().unwrap_or("").to_string();
  match (method, path.as_str()) {
    (Method::Get, "/sync/info") => {
      let info = ServerInfo { name: host_name(), device: db.device_id(), version: env!("CARGO_PKG_VERSION").into() };
      Ok((serde_json::to_string(&info)?, None))
    }
    (Method::Post, "/sync/push") => push(db, parts),
    (Method::Get, "/sync/pull") => pull(db, parts),
    _ => anyhow::bail!("rota desconhecida: {path}"),
  }
}

fn push(db: &Database, parts: &mut Parts) -> Result<(String, Option<Event>)> {
  let client = parts.device.clone().context("falta o cabeçalho X-Arca-Device")?;
  let mut body = String::new();
  parts.request.as_reader().take(MAX_BODY).read_to_string(&mut body)?;
  let set: ChangeSet = serde_json::from_str(&body).context("corpo do push inválido")?;
  let report = sync::apply(db, &set, false)?;
  Ok((serde_json::to_string(&report)?, Some(Event::Pushed { client, name: parts.name.clone(), report })))
}

fn pull(db: &Database, parts: &Parts) -> Result<(String, Option<Event>)> {
  let client = parts.device.clone().context("falta o cabeçalho X-Arca-Device")?;
  let mut set = sync::changes_since(db, &parts.since, Some(&client), true)?;
  if let Some(usage_since) = &parts.usage_since {
    set.usage = crate::usage::samples_for_sync(db, known(usage_since), dates::now())?;
  }
  if let Some(periods_since) = &parts.periods_since {
    set.agent_periods = crate::periods::for_sync(db, known(periods_since))?;
  }
  let rows = set.row_count() + set.tombstones.len();
  Ok((serde_json::to_string(&set)?, Some(Event::Pulled { client, name: parts.name.clone(), rows })))
}

/// `-` no cabeçalho quer dizer que o celular ainda não tem nada.
fn known(since: &str) -> Option<&str> {
  Some(since).filter(|s| *s != "-")
}
