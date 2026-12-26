//! Versões, nome do artefato e conferência do binário baixado.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

/// Nome do artefato de CLI publicado no GitHub Releases para `(os, arch)`.
pub fn platform_asset_name(os: &str, arch: &str) -> Option<&'static str> {
  match (os, arch) {
    ("windows", "x86_64") => Some("arca-cli-windows-x64.exe"),
    ("linux", "x86_64") => Some("arca-cli-linux-x64"),
    _ => None,
  }
}

/// Aceita estritamente `X.Y.Z` ou `vX.Y.Z` (três inteiros decimais), devolvendo `X.Y.Z`.
pub fn parse_version_strict(raw: &str) -> Result<String> {
  let trimmed = raw.trim();
  let core = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')).unwrap_or(trimmed);
  let mut parts = core.split('.');
  let parse_part = |part: Option<&str>| -> Option<u64> {
    let p = part?;
    if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
      return None;
    }
    p.parse::<u64>().ok()
  };
  let (Some(major), Some(minor), Some(patch), None) = (
    parse_part(parts.next()),
    parse_part(parts.next()),
    parse_part(parts.next()),
    parts.next(),
  ) else {
    bail!("Versão inválida: '{raw}'. Use o formato X.Y.Z (ex.: 0.15.0 ou v0.15.0).");
  };
  Ok(format!("{major}.{minor}.{patch}"))
}

/// Executa `<binary> --version` e confirma que é `arca` na versão esperada.
pub fn verify_binary_version(binary: &Path, expected_version: &str) -> Result<()> {
  let output = Command::new(binary)
    .arg("--version")
    .stdin(Stdio::null())
    .output()
    .with_context(|| format!("O binário baixado falhou ao executar '{} --version'", binary.display()))?;
  if !output.status.success() {
    bail!(
      "O binário baixado retornou erro ao executar `--version` (código {:?}).",
      output.status.code(),
    );
  }
  let stdout = String::from_utf8_lossy(&output.stdout);
  parse_version_output(&stdout, expected_version)
}

pub(super) fn parse_version_output(stdout: &str, expected_version: &str) -> Result<()> {
  let line = stdout.trim();
  let Some(ver_part) = line.strip_prefix("arca ") else {
    bail!("Saída inesperada de `--version` do binário baixado: '{line}'.");
  };
  let got = parse_version_strict(ver_part)
    .with_context(|| format!("Versão inesperada no binário baixado: '{line}'"))?;
  if got != expected_version {
    bail!("Versão do binário baixado (v{got}) difere do release esperado (v{expected_version}).");
  }
  Ok(())
}
