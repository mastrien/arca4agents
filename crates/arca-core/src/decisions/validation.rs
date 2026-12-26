//! Limites e validação de textos, opções, diagramas e imagens.

use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

use super::model::{DecisionKind, DecisionOption};

pub const MAX_TITLE: usize = 200;
pub const MAX_CONTEXT: usize = 4000;
pub const MAX_OPTION_LABEL: usize = 160;
pub const MAX_OPTION_DESC: usize = 600;
pub const MAX_OPTIONS: usize = 12;
pub const MAX_ATTACHMENTS: usize = 6;
pub const MAX_MERMAID_BYTES: usize = 64 * 1024;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_NOTES: usize = 4000;

/// Detecta o tipo MIME exclusivamente pelos magic bytes. Aceita PNG, JPEG e WebP.
pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
  if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
    Some("image/png")
  } else if bytes.starts_with(b"\xFF\xD8\xFF") {
    Some("image/jpeg")
  } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
    Some("image/webp")
  } else {
    None
  }
}

pub fn validate_image_bytes(bytes: &[u8]) -> Result<&'static str> {
  if bytes.is_empty() {
    bail!("Imagem vazia.");
  }
  if bytes.len() > MAX_IMAGE_BYTES {
    bail!("Imagem excede o limite de 5 MB.");
  }
  detect_image_mime(bytes).ok_or_else(|| anyhow::anyhow!("Formato de imagem não suportado. Use PNG, JPEG ou WebP."))
}

pub fn load_image_from_path(path: &Path) -> Result<(String, Vec<u8>)> {
  let meta = std::fs::metadata(path).with_context(|| format!("Não foi possível acessar a imagem: {}", path.display()))?;
  if !meta.is_file() {
    bail!("Caminho de imagem não é um arquivo regular: {}", path.display());
  }
  if meta.len() > MAX_IMAGE_BYTES as u64 {
    bail!("Imagem excede o limite de 5 MB: {}", path.display());
  }
  let file = std::fs::File::open(path).with_context(|| format!("Não foi possível abrir a imagem: {}", path.display()))?;
  let mut bytes = Vec::with_capacity((meta.len() as usize).min(MAX_IMAGE_BYTES));
  file.take((MAX_IMAGE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
  let mime = validate_image_bytes(&bytes)?;
  Ok((mime.to_string(), bytes))
}

pub(super) fn validate_len(value: &str, max: usize, field: &str) -> Result<()> {
  if value.chars().count() > max {
    bail!("{field} excede o limite de {max} caracteres.");
  }
  Ok(())
}

pub(super) fn normalize_label(label: Option<&str>) -> Result<Option<String>> {
  match label.map(str::trim).filter(|s| !s.is_empty()) {
    None => Ok(None),
    Some(l) => {
      validate_len(l, MAX_OPTION_LABEL, "O rótulo do anexo")?;
      Ok(Some(l.to_string()))
    }
  }
}

pub fn validate_mermaid_text(text: &str) -> Result<String> {
  let trimmed = text.trim();
  if trimmed.is_empty() {
    bail!("Diagrama Mermaid vazio.");
  }
  if trimmed.len() > MAX_MERMAID_BYTES {
    bail!("Diagrama Mermaid excede o limite de 64 KB.");
  }
  Ok(trimmed.to_string())
}

pub fn validate_options(kind: DecisionKind, allow_multiple: bool, options: &[DecisionOption]) -> Result<(bool, Vec<DecisionOption>)> {
  if kind == DecisionKind::Approval {
    return Ok((false, Vec::new()));
  }
  if options.len() < 2 {
    bail!("Decisões com alternativas precisam de pelo menos 2 opções.");
  }
  if options.len() > MAX_OPTIONS {
    bail!("Uma decisão pode ter no máximo {MAX_OPTIONS} opções.");
  }
  let mut used_ids = HashSet::new();
  // Primeiro reserva ids explícitos para evitar colisão com ids auto-gerados.
  for opt in options {
    let trimmed_id = opt.id.trim();
    if !trimmed_id.is_empty() && !used_ids.insert(trimmed_id.to_string()) {
      bail!("Id de opção duplicado: {trimmed_id}");
    }
  }
  let mut normalized = Vec::with_capacity(options.len());
  let mut auto_idx = 1usize;
  for opt in options {
    let label = opt.label.trim();
    if label.is_empty() {
      bail!("Toda opção precisa de um título.");
    }
    validate_len(label, MAX_OPTION_LABEL, "O título da opção")?;
    let description = match opt.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
      None => None,
      Some(d) => {
        validate_len(d, MAX_OPTION_DESC, "A descrição da opção")?;
        Some(d.to_string())
      }
    };
    let id = {
      let trimmed_id = opt.id.trim();
      if !trimmed_id.is_empty() {
        trimmed_id.to_string()
      } else {
        loop {
          let candidate = format!("opt-{auto_idx}");
          auto_idx += 1;
          if used_ids.insert(candidate.clone()) {
            break candidate;
          }
        }
      }
    };
    normalized.push(DecisionOption {
      id,
      label: label.to_string(),
      description,
      recommended: opt.recommended,
    });
  }
  Ok((allow_multiple, normalized))
}
