//! Pares (lado cliente) e token (lado servidor).

use anyhow::{Context, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::persistence::Database;

pub const META_SYNC_TOKEN: &str = "sync_token";

/// Token que os clientes pareados precisam enviar. Criado na primeira vez; se o servidor e a tela
/// chegarem juntos, vale o primeiro que gravou, para os dois.
pub fn server_token(db: &Database) -> Result<String> {
  if let Some(token) = db.get_meta(META_SYNC_TOKEN)? {
    return Ok(token);
  }
  db.conn().execute("INSERT OR IGNORE INTO app_meta (key, value) VALUES (?1, ?2)", params![META_SYNC_TOKEN, new_token()])?;
  db.get_meta(META_SYNC_TOKEN)?.context("token de sincronização não foi gravado")
}

/// Troca o token, desfazendo todos os pareamentos. Vale na hora, mesmo com o servidor no ar.
pub fn rotate_server_token(db: &Database) -> Result<String> {
  let token = new_token();
  db.set_meta(META_SYNC_TOKEN, &token)?;
  Ok(token)
}

fn new_token() -> String {
  format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peer {
  pub device: String,
  pub name: String,
  pub url: String,
  pub token: String,
  pub last_pulled: String,
  pub last_pushed: String,
  pub last_synced_at: Option<String>,
}

pub fn save_peer(db: &Database, device: &str, name: &str, url: &str, token: &str) -> Result<()> {
  db.conn().execute(
    "INSERT INTO sync_peers (peer_device, name, url, token) VALUES (?1, ?2, ?3, ?4)
      ON CONFLICT(peer_device) DO UPDATE SET name = excluded.name, url = excluded.url, token = excluded.token",
    params![device, name, url, token],
  )?;
  Ok(())
}

pub fn peers(db: &Database) -> Result<Vec<Peer>> {
  let mut stmt = db.conn().prepare(
    "SELECT peer_device, name, url, token, last_pulled, last_pushed, last_synced_at FROM sync_peers ORDER BY name",
  )?;
  let peers = stmt.query_map([], |r| Ok(Peer {
    device: r.get(0)?, name: r.get(1)?, url: r.get(2)?, token: r.get(3)?, last_pulled: r.get(4)?,
    last_pushed: r.get(5)?, last_synced_at: r.get(6)?,
  }))?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(peers)
}

pub fn remove_peer(db: &Database, device: &str) -> Result<()> {
  db.conn().execute("DELETE FROM sync_peers WHERE peer_device = ?1", params![device])?;
  Ok(())
}

pub fn update_peer_cursors(db: &Database, device: &str, last_pulled: &str, last_pushed: &str) -> Result<()> {
  let rows = db.conn().execute(
    "UPDATE sync_peers SET last_pulled = ?1, last_pushed = ?2, last_synced_at = DATETIME('now', 'localtime')
      WHERE peer_device = ?3",
    params![last_pulled, last_pushed, device],
  ).context("Fail to update peer")?;
  if rows == 0 {
    anyhow::bail!("Servidor pareado '{device}' não encontrado");
  }
  Ok(())
}
