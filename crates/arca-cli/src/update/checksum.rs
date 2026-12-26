//! SHA-256 do binário: lê do release e exige que as fontes concordem.

use anyhow::{Context, Result, bail};

use super::github::{Release, ReleaseAsset, get_following_redirects};

const MAX_SHA256SUMS_BYTES: u64 = 64 * 1024;

/// Decodifica exatamente 64 dígitos hexadecimais em 32 bytes.
pub fn parse_sha256_hex(hex: &str) -> Result<[u8; 32]> {
  let bytes = hex.trim().as_bytes();
  if bytes.len() != 64 {
    bail!("Hash SHA-256 inválido (esperados 64 caracteres hexadecimais).");
  }
  let nibble = |b: u8| -> Result<u8> {
    match b {
      b'0'..=b'9' => Ok(b - b'0'),
      b'a'..=b'f' => Ok(b - b'a' + 10),
      b'A'..=b'F' => Ok(b - b'A' + 10),
      _ => bail!("Hash SHA-256 contém caractere não hexadecimal."),
    }
  };
  let mut out = [0u8; 32];
  for i in 0..32 {
    out[i] = (nibble(bytes[i * 2])? << 4) | nibble(bytes[i * 2 + 1])?;
  }
  Ok(out)
}

pub(super) fn format_sha256_hex(bytes: &[u8]) -> String {
  const HEX: &[u8; 16] = b"0123456789abcdef";
  let mut out = String::with_capacity(bytes.len() * 2);
  for &b in bytes {
    out.push(HEX[(b >> 4) as usize] as char);
    out.push(HEX[(b & 0x0f) as usize] as char);
  }
  out
}

/// Extrai o hash SHA-256 de `asset_name` de um arquivo `SHA256SUMS` no formato `sha256sum`.
pub fn parse_sha256sums(content: &str, asset_name: &str) -> Result<Option<[u8; 32]>> {
  let mut found: Option<[u8; 32]> = None;
  for raw_line in content.lines() {
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with('#') {
      continue;
    }
    let Some(split_idx) = line.find(|c: char| c.is_ascii_whitespace()) else {
      continue;
    };
    let hash_str = &line[..split_idx];
    let file_part = line[split_idx..].trim_start();
    let filename = file_part
      .strip_prefix('*')
      .unwrap_or(file_part)
      .strip_prefix("./")
      .unwrap_or_else(|| file_part.strip_prefix('*').unwrap_or(file_part));
    if filename == asset_name {
      let parsed = parse_sha256_hex(hash_str)
        .with_context(|| format!("Linha inválida em SHA256SUMS para '{asset_name}'"))?;
      if let Some(prev) = found
        && prev != parsed
      {
        bail!("SHA256SUMS contém hashes conflitantes para '{asset_name}'.");
      }
      found = Some(parsed);
    }
  }
  Ok(found)
}

pub(super) fn resolve_expected_sha256(
  agent: &ureq::Agent,
  release: &Release,
  asset: &ReleaseAsset,
  version: &str,
  require_https: bool,
) -> Result<[u8; 32]> {
  let from_api = sha256_from_api(asset)?;
  let from_sums = match release.assets.iter().find(|a| a.name == "SHA256SUMS") {
    Some(sums_asset) => {
      let text = download_sha256sums(agent, &sums_asset.browser_download_url, require_https)?;
      parse_sha256sums(&text, &asset.name)?
    }
    None => None,
  };

  match (from_sums, from_api) {
    (Some(a), Some(b)) if a != b => {
      bail!(
        "Divergência de checksum SHA-256 para '{}' entre SHA256SUMS ({}) e a API do GitHub ({}); atualização cancelada.",
        asset.name,
        format_sha256_hex(&a),
        format_sha256_hex(&b),
      );
    }
    (Some(hash), _) | (None, Some(hash)) => Ok(hash),
    (None, None) => bail!(
      "Checksum SHA-256 ausente para '{}' no release v{version}; atualização cancelada por segurança.",
      asset.name,
    ),
  }
}

fn sha256_from_api(asset: &ReleaseAsset) -> Result<Option<[u8; 32]>> {
  let Some(raw) = asset.digest.as_deref() else { return Ok(None) };
  let Some(hex) = raw.strip_prefix("sha256:") else {
    bail!("Digest inesperado retornado pela API do GitHub para '{}': '{raw}'.", asset.name);
  };
  parse_sha256_hex(hex).map(Some)
}

fn download_sha256sums(agent: &ureq::Agent, url: &str, require_https: bool) -> Result<String> {
  let mut response = get_following_redirects(agent, url, false, require_https)
    .context("Não foi possível baixar SHA256SUMS do release")?;
  let status = response.status().as_u16();
  if status != 200 {
    bail!("Erro HTTP {status} ao baixar SHA256SUMS.");
  }
  response
    .body_mut()
    .with_config()
    .limit(MAX_SHA256SUMS_BYTES)
    .read_to_string()
    .context("Não foi possível ler SHA256SUMS")
}
