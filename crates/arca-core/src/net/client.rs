//! Cliente da sincronização: pareia com um servidor e troca mudanças com ele.

use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::de::DeserializeOwned;

use super::*;
use crate::persistence::Database;
use crate::sync::{self, ApplyReport, ChangeSet, Peer};

const MAX_BODY: u64 = 64 * 1024 * 1024;

/// Cabeçalhos HTTP só aceitam ASCII visível.
fn header_safe(name: &str) -> String {
  name.chars().map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' }).take(64).collect()
}

fn agent() -> ureq::Agent {
  ureq::Agent::config_builder()
    .timeout_global(Some(Duration::from_secs(20)))
    // Um endereço antigo do QR (outra rede, adaptador virtual) não pode travar a tentativa.
    .timeout_connect(Some(Duration::from_secs(3)))
    .http_status_as_error(false)
    .build()
    .into()
}

fn read<T: DeserializeOwned>(mut response: ureq::http::Response<ureq::Body>) -> Result<T> {
  let status = response.status().as_u16();
  if status != 200 {
    let body: serde_json::Value = response.body_mut().read_json().unwrap_or_default();
    let message = body.get("error").and_then(|e| e.as_str()).unwrap_or("erro desconhecido").to_string();
    bail!("servidor respondeu {status}: {message}");
  }
  Ok(response.body_mut().with_config().limit(MAX_BODY).read_json()?)
}

pub fn fetch_info(url: &str, token: &str) -> Result<ServerInfo> {
  let response = agent().get(format!("{url}/sync/info"))
    .header("Authorization", format!("Bearer {token}"))
    .call()
    .with_context(|| format!("sem resposta de {url}"))?;
  read(response)
}

/// Salva o servidor do QR code, usando o primeiro endereço que responder.
pub fn pair(db: &Database, pairing: &Pairing) -> Result<Peer> {
  let mut errors = Vec::new();
  for url in &pairing.urls {
    match fetch_info(url, &pairing.token) {
      Ok(info) if info.device == pairing.device => {
        // O endereço que funcionou fica primeiro; os outros servem de reserva se o IP mudar.
        let mut urls = vec![url.clone()];
        urls.extend(pairing.urls.iter().filter(|u| *u != url).cloned());
        sync::save_peer(db, &pairing.device, &pairing.name, &urls.join(" "), &pairing.token)?;
        return sync::peers(db)?.into_iter().find(|p| p.device == pairing.device)
          .context("servidor pareado sumiu");
      }
      Ok(_) => errors.push(format!("{url}: outro servidor")),
      Err(error) => errors.push(format!("{url}: {error:#}")),
    }
  }
  bail!("Não consegui falar com o servidor ({}). Os dois aparelhos estão na mesma rede?", errors.join("; "))
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SyncReport {
  /// O que o servidor aplicou do que este dispositivo enviou.
  pub pushed: ApplyReport,
  /// O que este dispositivo aplicou do que recebeu.
  pub pulled: ApplyReport,
}

fn push_pull(db: &Database, peer: &Peer, url: &str) -> Result<SyncReport> {
  let device = db.device_id();
  let name = header_safe(&device_name(db));
  let auth = format!("Bearer {}", peer.token);

  let outgoing = sync::changes_since(db, &peer.last_pushed, Some(&peer.device), false)?;
  let pushed: ApplyReport = read(agent().post(format!("{url}/sync/push"))
    .header("Authorization", &auth)
    .header(HEADER_DEVICE, &device)
    .header(HEADER_NAME, &name)
    .send_json(&outgoing)?)?;

  let incoming: ChangeSet = read(agent().get(format!("{url}/sync/pull"))
    .header("Authorization", &auth)
    .header(HEADER_DEVICE, &device)
    .header(HEADER_NAME, &name)
    .header(HEADER_SINCE, &peer.last_pulled)
    .header(HEADER_USAGE_SINCE, crate::usage::latest_sampled_at(db)?.as_deref().unwrap_or("-"))
    .header(HEADER_PERIODS_SINCE, crate::periods::latest_end(db, &peer.device)?.as_deref().unwrap_or("-"))
    .call()?)?;
  if incoming.device != peer.device {
    bail!("{url} agora é outro servidor; pareie de novo");
  }
  let pulled = sync::apply(db, &incoming, true)?;

  let new_pushed = if pushed.applied + pushed.skipped < outgoing.row_count() {
    peer.last_pushed.as_str()
  } else {
    outgoing.cursor.as_str()
  };

  sync::update_peer_cursors(db, &peer.device, &incoming.cursor, new_pushed)?;
  Ok(SyncReport { pushed, pulled })
}

/// Sincroniza com um servidor pareado, tentando cada endereço conhecido.
pub fn sync_with(db: &Database, peer: &Peer) -> Result<SyncReport> {
  let urls: Vec<&str> = peer.url.split_whitespace().collect();
  let mut errors = Vec::new();
  for (i, url) in urls.iter().enumerate() {
    match push_pull(db, peer, url) {
      Ok(report) => {
        if i > 0 {
          let mut reordered = vec![url.to_string()];
          reordered.extend(urls.iter().filter(|u| *u != url).map(|u| u.to_string()));
          sync::save_peer(db, &peer.device, &peer.name, &reordered.join(" "), &peer.token)?;
        }
        return Ok(report);
      }
      Err(error) => errors.push(format!("{url}: {error:#}")),
    }
  }
  bail!("Não consegui sincronizar com {} ({})", peer.name, errors.join("; "))
}
