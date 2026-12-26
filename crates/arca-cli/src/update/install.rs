//! Baixa para um arquivo temporário, confere e troca o executável.

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs;
use std::fs::OpenOptions;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::checksum::format_sha256_hex;
use super::github::get_following_redirects;

pub(super) const MAX_BINARY_BYTES: u64 = 100 * 1024 * 1024;

pub(super) const STALE_BACKUP_PREFIX: &str = ".arca.old.";
pub(super) const TEMP_FILE_PREFIX: &str = ".arca-update-";

pub(super) static NONCE: AtomicU64 = AtomicU64::new(1);

pub(super) struct TempFileGuard {
  path: PathBuf,
  armed: bool,
}

impl TempFileGuard {
  fn new(path: PathBuf) -> Self {
    Self { path, armed: true }
  }

  pub(super) fn path(&self) -> &Path {
    &self.path
  }

  pub(super) fn disarm(mut self) {
    self.armed = false;
  }
}

impl Drop for TempFileGuard {
  fn drop(&mut self) {
    if self.armed {
      let _ = fs::remove_file(&self.path);
    }
  }
}

fn unique_temp_path(dir: &Path, prefix: &str, ext: &str) -> PathBuf {
  let pid = std::process::id();
  let seq = NONCE.fetch_add(1, Ordering::Relaxed);
  let suffix = if ext.is_empty() { String::new() } else { format!(".{ext}") };
  dir.join(format!("{prefix}{pid}-{seq}{suffix}"))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn download_and_verify_to_temp(
  agent: &ureq::Agent,
  url: &str,
  target_dir: &Path,
  expected_sha256: &[u8; 32],
  expected_version: &str,
  require_https: bool,
  max_binary_bytes: u64,
  verify_fn: &impl Fn(&Path, &str) -> Result<()>,
) -> Result<TempFileGuard> {
  let mut response = get_following_redirects(agent, url, false, require_https)
    .with_context(|| format!("Não foi possível baixar o binário em {url}"))?;
  let status = response.status().as_u16();
  if status != 200 {
    bail!("Erro HTTP {status} ao baixar o binário em {url}.");
  }

  let ext = if cfg!(windows) { "exe" } else { "tmp" };
  let temp_path = unique_temp_path(target_dir, TEMP_FILE_PREFIX, ext);
  // `write_hashed` consome e fecha `file`, então o `remove_file` do guard nunca encontra o handle aberto.
  let guard = TempFileGuard::new(temp_path);

  let file = OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(guard.path())
    .map_err(|e| permission_hint(e, target_dir))?;
  let actual = write_hashed(response.body_mut().as_reader(), file, max_binary_bytes)?;
  if actual.as_slice() != expected_sha256.as_slice() {
    bail!(
      "Falha na verificação SHA-256 do binário baixado.\n  esperado: {}\n  recebido: {}",
      format_sha256_hex(expected_sha256),
      format_sha256_hex(&actual),
    );
  }

  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(guard.path(), fs::Permissions::from_mode(0o755))
      .context("Não foi possível marcar o binário baixado como executável")?;
  }

  verify_fn(guard.path(), expected_version)?;
  Ok(guard)
}

/// Grava `body` em `file` até o limite, sincroniza no disco, fecha o arquivo e devolve o SHA-256 do que foi gravado.
fn write_hashed(body: impl Read, file: fs::File, max_bytes: u64) -> Result<Vec<u8>> {
  let mut reader = body.take(max_bytes + 1);
  let mut writer = BufWriter::new(file);
  let mut hasher = Sha256::new();
  let mut buf = [0u8; 32 * 1024];
  let mut total: u64 = 0;

  loop {
    let n = reader.read(&mut buf).context("Falha ao ler o binário baixado")?;
    if n == 0 {
      break;
    }
    total += n as u64;
    if total > max_bytes {
      bail!("O binário baixado excede o limite máximo de {max_bytes} bytes.");
    }
    hasher.update(&buf[..n]);
    writer.write_all(&buf[..n]).context("Falha ao gravar arquivo temporário")?;
  }
  if total == 0 {
    bail!("O arquivo baixado está vazio.");
  }
  writer.flush().context("Falha ao descarregar buffer do arquivo temporário")?;
  writer.into_inner()
    .map_err(|e| anyhow::anyhow!("Falha ao finalizar gravação: {}", e.error()))?
    .sync_all()
    .context("Falha ao sincronizar arquivo temporário em disco")?;
  Ok(hasher.finalize().to_vec())
}

fn permission_hint(error: std::io::Error, dir: &Path) -> anyhow::Error {
  if error.kind() == std::io::ErrorKind::PermissionDenied {
    anyhow::anyhow!(
      "Sem permissão de escrita em '{}' para atualizar o binário ({error}). \
       Execute com permissão adequada ou instale o `arca` em uma pasta do seu usuário.",
      dir.display(),
    )
  } else {
    anyhow::Error::new(error).context(format!("Falha ao preparar atualização em '{}'", dir.display()))
  }
}

/// Remove backups antigos (`.arca.old.*`) que não estão mais travados por processos anteriores.
pub fn cleanup_stale_backups(dir: &Path) {
  let Ok(entries) = fs::read_dir(dir) else { return };
  for entry in entries.flatten() {
    let name = entry.file_name();
    let Some(name) = name.to_str() else { continue };
    if name.starts_with(STALE_BACKUP_PREFIX) {
      let _ = fs::remove_file(entry.path());
    }
  }
}

/// Substitui `target` por `staged` (na mesma pasta), tolerando processos `arca` / `arca mcp` em uso.
pub fn replace_binary(staged: &Path, target: &Path) -> Result<()> {
  let target_dir = target.parent()
    .filter(|p| !p.as_os_str().is_empty())
    .context("Destino sem diretório pai")?;
  cleanup_stale_backups(target_dir);

  #[cfg(unix)]
  {
    fs::rename(staged, target).map_err(|e| permission_hint(e, target_dir))?;
    Ok(())
  }

  #[cfg(windows)]
  {
    let backup = unique_temp_path(target_dir, STALE_BACKUP_PREFIX, "exe");
    let had_target = target.exists();
    if had_target {
      fs::rename(target, &backup).map_err(|e| permission_hint(e, target_dir))?;
    }
    if let Err(err) = fs::rename(staged, target) {
      if had_target {
        let _ = fs::rename(&backup, target);
      }
      return Err(permission_hint(err, target_dir));
    }
    // Se `arca.exe` (este processo ou um `arca mcp` aberto) mantiver a imagem mapeada,
    // a remoção falha silenciosamente agora e será concluída na próxima execução de `arca update`.
    let _ = fs::remove_file(&backup);
    Ok(())
  }
}
