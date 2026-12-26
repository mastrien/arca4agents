//! Transporte HTTP da sincronização na rede de casa (spec-apps.md, seções 3.3 e 3.4).
//!
//! - `GET  /sync/info`: identifica o servidor.
//! - `POST /sync/push`: o cliente envia um `ChangeSet`; resposta: `ApplyReport`.
//! - `GET  /sync/pull`: o servidor devolve um `ChangeSet` desde `X-Arca-Since`.
//!
//! Toda requisição leva `Authorization: Bearer <token>` e `X-Arca-Device: <dispositivo do cliente>`.

#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "server")]
pub mod server;
#[cfg(all(test, feature = "server", feature = "client"))]
mod tests;

use serde::{Deserialize, Serialize};

pub const DEFAULT_PORT: u16 = 7377;
pub const HEADER_DEVICE: &str = "X-Arca-Device";
pub const HEADER_SINCE: &str = "X-Arca-Since";
/// Leitura de cota mais recente que o celular já tem (`-` se nenhuma). Sem o cabeçalho (versões
/// anteriores), o pull não leva leituras de cota.
pub const HEADER_USAGE_SINCE: &str = "X-Arca-Usage-Since";
/// Fim do último período de agente que o celular já tem deste PC (`-` se nenhum). Sem o cabeçalho
/// (celular antigo), os períodos não vão.
pub const HEADER_PERIODS_SINCE: &str = "X-Arca-Periods-Since";
/// Nome amigável do cliente ("Pixel 8"), só para exibição no servidor.
pub const HEADER_NAME: &str = "X-Arca-Name";

const META_DEVICE_NAME: &str = "device_name";

/// O que o QR code do servidor carrega.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pairing {
  /// Versão do formato.
  pub arca: u32,
  pub name: String,
  pub device: String,
  /// Endereços em que o servidor pode estar (um por interface de rede).
  pub urls: Vec<String>,
  pub token: String,
}

impl Pairing {
  pub fn to_json(&self) -> String {
    serde_json::to_string(self).unwrap_or_default()
  }

  pub fn from_json(text: &str) -> anyhow::Result<Self> {
    let pairing: Pairing = serde_json::from_str(text.trim())
      .map_err(|e| anyhow::anyhow!("Código de pareamento inválido: {e}"))?;
    if pairing.arca != 1 {
      anyhow::bail!("Código de pareamento de uma versão incompatível ({})", pairing.arca);
    }
    Ok(pairing)
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
  pub name: String,
  pub device: String,
  pub version: String,
}

/// Nome deste computador, para identificar o servidor no celular.
pub fn host_name() -> String {
  std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "Arca".to_string())
}

/// Como este aparelho se apresenta ao servidor: o nome salvo (o app do celular grava o modelo)
/// ou o nome do computador.
pub fn device_name(db: &crate::persistence::Database) -> String {
  db.get_meta(META_DEVICE_NAME).ok().flatten().filter(|n| !n.is_empty()).unwrap_or_else(host_name)
}

pub fn set_device_name(db: &crate::persistence::Database, name: &str) -> anyhow::Result<()> {
  db.set_meta(META_DEVICE_NAME, name.trim())
}
