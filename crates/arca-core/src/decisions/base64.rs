//! Base64 (RFC 4648 padrão), sem dependência externa.

use anyhow::{Result, bail};

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode_base64(input: &[u8]) -> String {
  let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
  for chunk in input.chunks(3) {
    let b0 = chunk[0] as u32;
    let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
    let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
    let triple = (b0 << 16) | (b1 << 8) | b2;
    out.push(B64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
    out.push(B64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
    out.push(if chunk.len() > 1 { B64_TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
    out.push(if chunk.len() > 2 { B64_TABLE[(triple & 0x3F) as usize] as char } else { '=' });
  }
  out
}

fn b64_val(b: u8) -> Option<u8> {
  match b {
    b'A'..=b'Z' => Some(b - b'A'),
    b'a'..=b'z' => Some(b - b'a' + 26),
    b'0'..=b'9' => Some(b - b'0' + 52),
    b'+' => Some(62),
    b'/' => Some(63),
    _ => None,
  }
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>> {
  decode_base64_inner(input, None)
}

pub fn decode_base64_bounded(input: &str, max_decoded_bytes: usize) -> Result<Vec<u8>> {
  decode_base64_inner(input, Some(max_decoded_bytes))
}

fn decode_base64_inner(input: &str, max_decoded_bytes: Option<usize>) -> Result<Vec<u8>> {
  let clean = strip_whitespace(input, max_decoded_bytes.map(|m| m.div_ceil(3).saturating_mul(4)))?;
  if clean.is_empty() {
    return Ok(Vec::new());
  }
  if !clean.len().is_multiple_of(4) {
    bail!("Base64 inválido: tamanho não é múltiplo de 4.");
  }
  if let Some(max_bytes) = max_decoded_bytes {
    let pad = usize::from(clean[clean.len() - 1] == b'=')
      + usize::from(clean[clean.len() - 2] == b'=');
    if clean.len() / 4 * 3 - pad > max_bytes {
      bail!("Conteúdo decodificado excede o limite permitido.");
    }
  }
  let mut out = Vec::with_capacity(clean.len() / 4 * 3);
  let last_idx = clean.len() / 4 - 1;
  for (i, block) in clean.as_chunks::<4>().0.iter().enumerate() {
    decode_block(block, i == last_idx, &mut out)?;
  }
  Ok(out)
}

/// Tira espaços e quebras de linha, parando assim que passar de `max_encoded` caracteres.
fn strip_whitespace(input: &str, max_encoded: Option<usize>) -> Result<Vec<u8>> {
  let mut clean = Vec::new();
  for b in input.bytes() {
    if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
      continue;
    }
    if max_encoded.is_some_and(|limit| clean.len() >= limit) {
      bail!("Base64 excede o limite permitido.");
    }
    clean.push(b);
  }
  Ok(clean)
}

/// Quatro caracteres viram até três bytes. Só o bloco final pode ter `=`.
fn decode_block(block: &[u8; 4], is_last: bool, out: &mut Vec<u8>) -> Result<()> {
  let value = |b: u8| b64_val(b).map(u32::from).ok_or_else(|| anyhow::anyhow!("Base64 inválido."));
  let (v0, v1) = (value(block[0])?, value(block[1])?);
  let (pad2, pad3) = (block[2] == b'=', block[3] == b'=');
  if (pad2 || pad3) && !is_last {
    bail!("Base64 inválido: padding fora do bloco final.");
  }
  if pad2 && !pad3 {
    bail!("Base64 inválido: padding incorreto.");
  }
  let v2 = if pad2 { 0 } else { value(block[2])? };
  let v3 = if pad3 { 0 } else { value(block[3])? };
  let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
  out.push(((triple >> 16) & 0xFF) as u8);
  if !pad2 {
    out.push(((triple >> 8) & 0xFF) as u8);
  }
  if !pad3 {
    out.push((triple & 0xFF) as u8);
  }
  Ok(())
}
