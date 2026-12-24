//! Auto-atualização do binário `arca` (CLI, hooks e servidor `arca mcp`) a partir do GitHub Releases.
//!
//! O mesmo executável atende a CLI, os hooks e o servidor MCP. A atualização:
//! 1. consulta o release mais recente (ou uma tag `--version` específica) na API do GitHub;
//! 2. baixa o binário pré-compilado da plataforma em um arquivo temporário na mesma pasta;
//! 3. confere obrigatoriamente o SHA-256 (`SHA256SUMS` e/ou `digest` da API do GitHub);
//! 4. valida o executável baixado (`<tmp> --version`);
//! 5. substitui o executável atual de forma segura mesmo com `arca mcp` rodando (no Windows,
//!    renomeia o binário em uso antes de mover o novo para o lugar, com rollback em caso de erro).

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use colored::Colorize;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use arca_core::{agents, changelog, dates, db_path_solver, persistence::{Database, SessionState}};

const REPO_API_BASE: &str = "https://api.github.com/repos/mastrien/arca4agents";
const REPO_GIT_URL: &str = "https://github.com/mastrien/arca4agents";
const MAX_RELEASE_JSON_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SHA256SUMS_BYTES: u64 = 64 * 1024;
const MAX_BINARY_BYTES: u64 = 100 * 1024 * 1024;
const STALE_BACKUP_PREFIX: &str = ".arca.old.";
const TEMP_FILE_PREFIX: &str = ".arca-update-";

static NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Default)]
pub struct UpdateOptions<'a> {
  pub check: bool,
  pub version: Option<&'a str>,
  pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
  UpToDate {
    current: String,
  },
  Available {
    current: String,
    latest: String,
    html_url: Option<String>,
  },
  Updated {
    from: String,
    to: String,
    target: PathBuf,
    active_agents: Vec<String>,
    other_in_path: Vec<PathBuf>,
  },
}

#[derive(Debug, Deserialize)]
struct Release {
  tag_name: String,
  #[serde(default)]
  html_url: Option<String>,
  #[serde(default)]
  assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
  name: String,
  browser_download_url: String,
  #[serde(default)]
  digest: Option<String>,
}

/// Executa `arca update` contra o GitHub Releases no executável atual.
pub fn run(options: UpdateOptions<'_>) -> Result<()> {
  let target = std::env::current_exe().context("Não foi possível localizar o executável atual do arca")?;
  #[cfg(unix)]
  let target = fs::canonicalize(&target).unwrap_or(target);
  let outcome = run_with(
    REPO_API_BASE,
    env!("CARGO_PKG_VERSION"),
    std::env::consts::OS,
    std::env::consts::ARCH,
    &target,
    options,
    true,
    verify_binary_version,
    active_agent_names,
    || other_arca_in_path(&target),
  )?;
  print_outcome(&outcome);
  Ok(())
}

fn print_outcome(outcome: &UpdateOutcome) {
  match outcome {
    UpdateOutcome::UpToDate { current } => {
      println!("{} (v{current}). Use {} para reinstalar.", "arca já está atualizado".green(), "--force".bold());
    }
    UpdateOutcome::Available { current, latest, html_url } => {
      println!("Nova versão disponível: {} (atual: v{current}).", format!("v{latest}").green().bold());
      if let Some(url) = html_url {
        println!("Release: {}", url.dimmed());
      }
      println!("Rode {} para atualizar a CLI, os hooks e o servidor MCP.", "arca update".bold());
    }
    UpdateOutcome::Updated { from, to, target, active_agents, other_in_path } => {
      println!(
        "{} v{from} → {} ({})",
        "arca atualizado:".green().bold(),
        format!("v{to}").green().bold(),
        target.display().to_string().dimmed(),
      );
      println!("O mesmo binário atende a CLI, os hooks e o servidor `arca mcp`.");
      if !active_agents.is_empty() {
        println!(
          "{} Sessões abertas detectadas ({}): reinicie o servidor MCP ou o agente para carregar a v{to}.",
          "Aviso:".yellow().bold(),
          active_agents.join(", "),
        );
      } else {
        println!(
          "{}",
          format!("Se algum agente estiver aberto (Claude Code, Codex ou Antigravity), reinicie o servidor MCP ou o agente para carregar a v{to}.").dimmed(),
        );
      }
      if !other_in_path.is_empty() {
        println!(
          "{} Outro executável `arca` foi encontrado no PATH (pode ser o que o agente usa para o MCP):",
          "Atenção:".yellow().bold(),
        );
        for other in other_in_path {
          println!("  {}", other.display());
        }
      }
    }
  }
}

#[allow(clippy::too_many_arguments)]
fn run_with(
  api_base: &str,
  current_version: &str,
  os: &str,
  arch: &str,
  target_exe: &Path,
  options: UpdateOptions<'_>,
  require_https: bool,
  verify_fn: impl Fn(&Path, &str) -> Result<()>,
  detect_agents: impl Fn() -> Vec<String>,
  detect_other_bins: impl Fn() -> Vec<PathBuf>,
) -> Result<UpdateOutcome> {
  let current = parse_version_strict(current_version)?;
  let requested = options.version.map(parse_version_strict).transpose()?;

  // Limpeza oportunista de backups antigos que já não estejam travados por `arca mcp`.
  if let Some(dir) = target_exe.parent() {
    cleanup_stale_backups(dir);
  }

  let agent = http_agent(require_https);
  let release = fetch_release(&agent, api_base, requested.as_deref())?;
  let target_version = parse_version_strict(&release.tag_name)
    .with_context(|| format!("Tag de release inválida retornada pela API: '{}'", release.tag_name))?;

  if options.check {
    let is_newer = changelog::is_newer(&target_version, &current);
    if is_newer || requested.as_deref().is_some_and(|v| v != current) {
      return Ok(UpdateOutcome::Available {
        current,
        latest: target_version,
        html_url: release.html_url,
      });
    }
    return Ok(UpdateOutcome::UpToDate { current });
  }

  let already_current = match &requested {
    Some(req) => req == &current,
    None => !changelog::is_newer(&target_version, &current),
  };
  if already_current && !options.force {
    return Ok(UpdateOutcome::UpToDate { current });
  }

  let asset_name = platform_asset_name(os, arch).ok_or_else(|| {
    anyhow::anyhow!(
      "Não há binário pré-compilado para {os}/{arch} no release v{target_version}.\n\
       Para instalar compilando do código-fonte:\n  \
       cargo install --locked --git {REPO_GIT_URL} --tag v{target_version} arca"
    )
  })?;

  let asset = release.assets.iter().find(|a| a.name == asset_name).ok_or_else(|| {
    anyhow::anyhow!(
      "O release v{target_version} não contém o arquivo '{asset_name}' para {os}/{arch}.\n\
       Para instalar compilando do código-fonte:\n  \
       cargo install --locked --git {REPO_GIT_URL} --tag v{target_version} arca"
    )
  })?;

  validate_download_url(&asset.browser_download_url, require_https)?;
  let expected_sha = resolve_expected_sha256(&agent, &release, asset, &target_version, require_https)?;

  let target_dir = target_exe.parent()
    .filter(|p| !p.as_os_str().is_empty())
    .context("Caminho do executável atual não possui diretório pai")?;

  let staged = download_and_verify_to_temp(
    &agent,
    &asset.browser_download_url,
    target_dir,
    &expected_sha,
    &target_version,
    &verify_fn,
  )?;

  replace_binary(staged.path(), target_exe)?;
  staged.disarm();

  Ok(UpdateOutcome::Updated {
    from: current,
    to: target_version,
    target: target_exe.to_path_buf(),
    active_agents: detect_agents(),
    other_in_path: detect_other_bins(),
  })
}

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

fn http_agent(require_https: bool) -> ureq::Agent {
  ureq::Agent::config_builder()
    .timeout_connect(Some(Duration::from_secs(10)))
    .timeout_global(Some(Duration::from_secs(120)))
    .https_only(require_https)
    .http_status_as_error(false)
    .build()
    .into()
}

fn user_agent() -> String {
  format!("arca-cli/{}", env!("CARGO_PKG_VERSION"))
}

fn fetch_release(agent: &ureq::Agent, api_base: &str, version: Option<&str>) -> Result<Release> {
  let base = api_base.trim_end_matches('/');
  let url = match version {
    Some(v) => format!("{base}/releases/tags/v{v}"),
    None => format!("{base}/releases/latest"),
  };
  let mut response = agent
    .get(&url)
    .header("Accept", "application/vnd.github+json")
    .header("User-Agent", &user_agent())
    .call()
    .with_context(|| format!("Não foi possível consultar {url}"))?;

  let status = response.status().as_u16();
  if status == 404 {
    match version {
      Some(v) => bail!("Versão v{v} não encontrada nos releases do GitHub."),
      None => bail!("Nenhum release publicado encontrado no GitHub."),
    }
  }
  if status == 403 || status == 429 {
    bail!("Limite de requisições da API do GitHub atingido (HTTP {status}); tente novamente em alguns minutos.");
  }
  if status != 200 {
    bail!("A API do GitHub respondeu HTTP {status} ao consultar {url}.");
  }

  let release: Release = response
    .body_mut()
    .with_config()
    .limit(MAX_RELEASE_JSON_BYTES)
    .read_json()
    .context("Resposta JSON inválida da API do GitHub")?;
  Ok(release)
}

/// Garante que a URL de download usa HTTPS e pertence a um host oficial do GitHub.
pub fn validate_download_url(url: &str, require_https: bool) -> Result<()> {
  if !require_https {
    if url.starts_with("http://") || url.starts_with("https://") {
      return Ok(());
    }
    bail!("URL de download inválida: '{url}'");
  }
  let Some(rest) = url.strip_prefix("https://") else {
    bail!("URL de download recusada por não usar HTTPS: '{url}'");
  };
  let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
  if authority.contains('@') {
    bail!("URL de download recusada por conter credenciais no host: '{url}'");
  }
  let host = authority.split(':').next().unwrap_or("").to_ascii_lowercase();
  let trusted = host == "github.com"
    || host == "api.github.com"
    || host.ends_with(".githubusercontent.com");
  if !trusted {
    bail!("URL de download fora dos domínios oficiais do GitHub: '{url}'");
  }
  Ok(())
}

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

fn format_sha256_hex(bytes: &[u8]) -> String {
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

fn resolve_expected_sha256(
  agent: &ureq::Agent,
  release: &Release,
  asset: &ReleaseAsset,
  version: &str,
  require_https: bool,
) -> Result<[u8; 32]> {
  let from_api = match asset.digest.as_deref() {
    Some(raw) => {
      let Some(hex) = raw.strip_prefix("sha256:") else {
        bail!("Digest inesperado retornado pela API do GitHub para '{}': '{raw}'.", asset.name);
      };
      Some(parse_sha256_hex(hex)?)
    }
    None => None,
  };

  let from_sums = if let Some(sums_asset) = release.assets.iter().find(|a| a.name == "SHA256SUMS") {
    validate_download_url(&sums_asset.browser_download_url, require_https)?;
    let mut response = agent
      .get(&sums_asset.browser_download_url)
      .header("User-Agent", &user_agent())
      .call()
      .context("Não foi possível baixar SHA256SUMS do release")?;
    let status = response.status().as_u16();
    if status != 200 {
      bail!("Erro HTTP {status} ao baixar SHA256SUMS.");
    }
    let text = response
      .body_mut()
      .with_config()
      .limit(MAX_SHA256SUMS_BYTES)
      .read_to_string()
      .context("Não foi possível ler SHA256SUMS")?;
    parse_sha256sums(&text, &asset.name)?
  } else {
    None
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

struct TempFileGuard {
  path: PathBuf,
  armed: bool,
}

impl TempFileGuard {
  fn new(path: PathBuf) -> Self {
    Self { path, armed: true }
  }

  fn path(&self) -> &Path {
    &self.path
  }

  fn disarm(mut self) {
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

fn download_and_verify_to_temp(
  agent: &ureq::Agent,
  url: &str,
  target_dir: &Path,
  expected_sha256: &[u8; 32],
  expected_version: &str,
  verify_fn: &impl Fn(&Path, &str) -> Result<()>,
) -> Result<TempFileGuard> {
  let ext = if cfg!(windows) { "exe" } else { "tmp" };
  let temp_path = unique_temp_path(target_dir, TEMP_FILE_PREFIX, ext);
  let file = OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(&temp_path)
    .map_err(|e| permission_hint(e, target_dir))?;
  let guard = TempFileGuard::new(temp_path);

  let mut response = agent
    .get(url)
    .header("User-Agent", &user_agent())
    .call()
    .with_context(|| format!("Não foi possível baixar o binário em {url}"))?;
  let status = response.status().as_u16();
  if status != 200 {
    bail!("Erro HTTP {status} ao baixar o binário em {url}.");
  }

  {
    let mut reader = response.body_mut().as_reader().take(MAX_BINARY_BYTES + 1);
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
      if total > MAX_BINARY_BYTES {
        bail!("O binário baixado excede o limite máximo de {} MB.", MAX_BINARY_BYTES / (1024 * 1024));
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

    let actual = hasher.finalize();
    if actual.as_slice() != expected_sha256.as_slice() {
      bail!(
        "Falha na verificação SHA-256 do binário baixado.\n  esperado: {}\n  recebido: {}",
        format_sha256_hex(expected_sha256),
        format_sha256_hex(actual.as_slice()),
      );
    }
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

fn parse_version_output(stdout: &str, expected_version: &str) -> Result<()> {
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

/// Sessões de agente não encerradas registradas no banco (melhor esforço, nunca falha a atualização).
fn active_agent_names() -> Vec<String> {
  let Ok(db_path) = db_path_solver::get_db_path() else { return Vec::new() };
  if !db_path.is_file() {
    return Vec::new();
  }
  let Ok(db) = Database::init(&db_path) else { return Vec::new() };
  let Ok(sessions) = agents::recent_sessions(&db, false, dates::now()) else { return Vec::new() };
  let set: BTreeSet<String> = sessions
    .into_iter()
    .filter(|s| s.state != SessionState::Ended)
    .map(|s| s.agent)
    .collect();
  set.into_iter().collect()
}

/// Outros executáveis `arca` encontrados no `PATH` com caminho canônico diferente de `target`.
fn other_arca_in_path(target: &Path) -> Vec<PathBuf> {
  let Some(path_var) = std::env::var_os("PATH") else { return Vec::new() };
  let target_canon = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
  let bin_name = if cfg!(windows) { "arca.exe" } else { "arca" };
  let mut others = Vec::new();
  let mut seen = BTreeSet::new();
  seen.insert(target_canon);

  for dir in std::env::split_paths(&path_var) {
    let candidate = dir.join(bin_name);
    if !candidate.is_file() {
      continue;
    }
    let canon = fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
    if seen.insert(canon) {
      others.push(candidate);
    }
  }
  others
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::sync::Arc;
  use std::thread;

  fn sha256_hex_of(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format_sha256_hex(digest.as_slice())
  }

  fn temp_test_dir(name: &str) -> PathBuf {
    let seq = NONCE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("arca-update-test-{name}-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }

  fn spawn_mock_server(routes: Vec<(String, u16, Vec<u8>)>) -> (String, thread::JoinHandle<()>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let routes = Arc::new(routes);
    let expected_requests = routes.len();
    let handle = thread::spawn(move || {
      for req in server.incoming_requests().take(expected_requests) {
        let url = req.url().to_string();
        if let Some((_, status, body)) = routes.iter().find(|(path, _, _)| *path == url) {
          let _ = req.respond(tiny_http::Response::from_data(body.clone()).with_status_code(*status));
        } else {
          let _ = req.respond(tiny_http::Response::from_string("not found").with_status_code(404));
        }
      }
    });
    (base, handle)
  }

  #[test]
  fn parses_strict_versions_and_rejects_injection() {
    assert_eq!(parse_version_strict("0.15.0").unwrap(), "0.15.0");
    assert_eq!(parse_version_strict("v1.2.3").unwrap(), "1.2.3");
    assert_eq!(parse_version_strict("  V0.15.10 ").unwrap(), "0.15.10");

    for bad in ["", "v", "0.15", "0.15.0.1", "0.15.0-beta", "0.15.0/../x", "0.15.0?a=1", "latest"] {
      assert!(parse_version_strict(bad).is_err(), "deveria rejeitar '{bad}'");
    }
  }

  #[test]
  fn parses_sha256sums_and_detects_conflicts() {
    let h1 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let h2 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let sums = format!("\n# comentario\n{h1}  arca-cli-windows-x64.exe\n{h2} *./arca-cli-linux-x64\n");
    assert_eq!(
      parse_sha256sums(&sums, "arca-cli-windows-x64.exe").unwrap(),
      Some(parse_sha256_hex(h1).unwrap()),
    );
    assert_eq!(
      parse_sha256sums(&sums, "arca-cli-linux-x64").unwrap(),
      Some(parse_sha256_hex(h2).unwrap()),
    );
    assert_eq!(parse_sha256sums(&sums, "outro").unwrap(), None);

    let conflict = format!("{h1}  arca-cli-linux-x64\n{h2}  arca-cli-linux-x64\n");
    assert!(parse_sha256sums(&conflict, "arca-cli-linux-x64").is_err());
  }

  #[test]
  fn validates_github_https_urls_and_rejects_untrusted() {
    assert!(validate_download_url("https://github.com/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64", true).is_ok());
    assert!(validate_download_url("https://objects.githubusercontent.com/abc", true).is_ok());
    assert!(validate_download_url("https://release-assets.githubusercontent.com/abc", true).is_ok());

    for bad in [
      "http://github.com/mastrien/arca4agents/releases/download/v0.15.0/arca-cli-linux-x64",
      "https://evil.example/arca-cli-linux-x64",
      "https://github.com.evil.example/arca-cli-linux-x64",
      "https://user@github.com/mastrien/arca4agents",
      "file:///tmp/arca",
    ] {
      assert!(validate_download_url(bad, true).is_err(), "deveria rejeitar '{bad}'");
    }
  }

  #[test]
  fn platform_asset_mapping_and_unsupported_fallback() {
    assert_eq!(platform_asset_name("windows", "x86_64"), Some("arca-cli-windows-x64.exe"));
    assert_eq!(platform_asset_name("linux", "x86_64"), Some("arca-cli-linux-x64"));
    assert_eq!(platform_asset_name("macos", "aarch64"), None);

    let dir = temp_test_dir("unsupported");
    let target = dir.join("arca");
    fs::write(&target, b"old").unwrap();

    let body = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": []
    }).to_string().into_bytes();
    let (base, handle) = spawn_mock_server(vec![("/releases/latest".into(), 200, body)]);

    let err = run_with(
      &base, "0.15.0", "macos", "aarch64", &target,
      UpdateOptions::default(), false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap_err();
    handle.join().unwrap();
    let msg = format!("{err:#}");
    assert!(msg.contains("macos/aarch64"), "{msg}");
    assert!(msg.contains("cargo install --locked --git"), "{msg}");
    assert!(msg.contains("--tag v0.16.0 arca"), "{msg}");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn check_only_and_up_to_date_do_not_modify_target() {
    let dir = temp_test_dir("check");
    let target = dir.join("arca");
    fs::write(&target, b"original").unwrap();

    // --check com versão mais nova não toca no disco.
    let body = serde_json::json!({
      "tag_name": "v0.16.0",
      "html_url": "https://github.com/mastrien/arca4agents/releases/tag/v0.16.0",
      "assets": []
    }).to_string().into_bytes();
    let (base, handle) = spawn_mock_server(vec![("/releases/latest".into(), 200, body)]);
    let outcome = run_with(
      &base, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions { check: true, version: None, force: false }, false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap();
    handle.join().unwrap();
    assert_eq!(outcome, UpdateOutcome::Available {
      current: "0.15.0".into(),
      latest: "0.16.0".into(),
      html_url: Some("https://github.com/mastrien/arca4agents/releases/tag/v0.16.0".into()),
    });
    assert_eq!(fs::read(&target).unwrap(), b"original");

    // Já na mesma versão sem --force retorna UpToDate sem baixar nada.
    let same = serde_json::json!({ "tag_name": "v0.15.0", "assets": [] }).to_string().into_bytes();
    let (base2, handle2) = spawn_mock_server(vec![("/releases/latest".into(), 200, same)]);
    let outcome2 = run_with(
      &base2, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions::default(), false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap();
    handle2.join().unwrap();
    assert_eq!(outcome2, UpdateOutcome::UpToDate { current: "0.15.0".into() });
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn end_to_end_update_verifies_sha256_replaces_binary_and_cleans_stale_backups() {
    let dir = temp_test_dir("e2e-ok");
    let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
    fs::write(&target, b"old-binary-v0.15.0").unwrap();
    // Backup velho de uma atualização anterior deve ser limpo.
    let stale = dir.join(format!("{STALE_BACKUP_PREFIX}99999-1.exe"));
    fs::write(&stale, b"stale").unwrap();

    let new_bytes = b"new-binary-v0.16.0-payload".to_vec();
    let sha = sha256_hex_of(&new_bytes);
    let asset_name = platform_asset_name(std::env::consts::OS, std::env::consts::ARCH).unwrap();

    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let release_json = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": [
        {
          "name": asset_name,
          "browser_download_url": format!("{base}/download/{asset_name}"),
          "digest": format!("sha256:{sha}")
        },
        {
          "name": "SHA256SUMS",
          "browser_download_url": format!("{base}/download/SHA256SUMS")
        }
      ]
    }).to_string().into_bytes();
    let sums_body = format!("{sha}  {asset_name}\n").into_bytes();

    let asset_path = format!("/download/{asset_name}");
    let new_bytes_srv = new_bytes.clone();
    let handle = thread::spawn(move || {
      for req in server.incoming_requests().take(3) {
        let data = match req.url() {
          "/releases/latest" => release_json.clone(),
          "/download/SHA256SUMS" => sums_body.clone(),
          u if u == asset_path => new_bytes_srv.clone(),
          _ => {
            let _ = req.respond(tiny_http::Response::from_string("404").with_status_code(404));
            continue;
          }
        };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });

    let outcome = run_with(
      &base,
      "0.15.0",
      std::env::consts::OS,
      std::env::consts::ARCH,
      &target,
      UpdateOptions::default(),
      false,
      |staged, ver| {
        assert_eq!(ver, "0.16.0");
        assert!(staged.is_file());
        Ok(())
      },
      || vec!["claude-code".into()],
      Vec::new,
    ).unwrap();
    handle.join().unwrap();

    assert_eq!(outcome, UpdateOutcome::Updated {
      from: "0.15.0".into(),
      to: "0.16.0".into(),
      target: target.clone(),
      active_agents: vec!["claude-code".into()],
      other_in_path: vec![],
    });
    assert_eq!(fs::read(&target).unwrap(), new_bytes);
    assert!(!stale.exists(), "backup antigo deve ter sido limpo");
    // Nenhum arquivo temporário `.arca-update-*` deve sobrar.
    let leftovers: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
      .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_FILE_PREFIX))
      .collect();
    assert!(leftovers.is_empty(), "arquivos temporários não devem sobrar: {leftovers:?}");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn rejects_missing_mismatched_and_conflicting_sha256_without_touching_target() {
    let dir = temp_test_dir("bad-sha");
    let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
    fs::write(&target, b"safe-original").unwrap();
    let asset_name = "arca-cli-linux-x64";

    // Caso 1: sem SHA256SUMS nem digest na API -> recusa antes de baixar.
    let no_sha = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": [{ "name": asset_name, "browser_download_url": "http://127.0.0.1:1/bin" }]
    }).to_string().into_bytes();
    let (base1, h1) = spawn_mock_server(vec![("/releases/latest".into(), 200, no_sha)]);
    let err1 = run_with(
      &base1, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap_err();
    h1.join().unwrap();
    assert!(format!("{err1:#}").contains("Checksum SHA-256 ausente"), "{err1:#}");

    // Caso 2: SHA256SUMS diverge do digest da API -> recusa.
    let server2 = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port2 = server2.server_addr().to_ip().unwrap().port();
    let base2 = format!("http://127.0.0.1:{port2}");
    let h_a = "1111111111111111111111111111111111111111111111111111111111111111";
    let h_b = "2222222222222222222222222222222222222222222222222222222222222222";
    let rel2 = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": [
        { "name": asset_name, "browser_download_url": format!("{base2}/bin"), "digest": format!("sha256:{h_a}") },
        { "name": "SHA256SUMS", "browser_download_url": format!("{base2}/SHA256SUMS") }
      ]
    }).to_string().into_bytes();
    let sums2 = format!("{h_b}  {asset_name}\n").into_bytes();
    let h2 = thread::spawn(move || {
      for req in server2.incoming_requests().take(2) {
        let data = if req.url() == "/releases/latest" { rel2.clone() } else { sums2.clone() };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });
    let err2 = run_with(
      &base2, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap_err();
    h2.join().unwrap();
    assert!(format!("{err2:#}").contains("Divergência de checksum"), "{err2:#}");

    // Caso 3: bytes baixados não batem com SHA-256 esperado -> apaga temp e preserva alvo.
    let server3 = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port3 = server3.server_addr().to_ip().unwrap().port();
    let base3 = format!("http://127.0.0.1:{port3}");
    let rel3 = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": [
        { "name": asset_name, "browser_download_url": format!("{base3}/bin"), "digest": format!("sha256:{h_a}") }
      ]
    }).to_string().into_bytes();
    let h3 = thread::spawn(move || {
      for req in server3.incoming_requests().take(2) {
        let data = if req.url() == "/releases/latest" { rel3.clone() } else { b"tampered-bytes".to_vec() };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });
    let err3 = run_with(
      &base3, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions::default(), false, |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap_err();
    h3.join().unwrap();
    assert!(format!("{err3:#}").contains("Falha na verificação SHA-256"), "{err3:#}");

    // Caso 4: verificação do executável (`--version`) falha -> preserva alvo e limpa temp.
    let good_bytes = b"not-really-arca".to_vec();
    let good_sha = sha256_hex_of(&good_bytes);
    let server4 = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port4 = server4.server_addr().to_ip().unwrap().port();
    let base4 = format!("http://127.0.0.1:{port4}");
    let rel4 = serde_json::json!({
      "tag_name": "v0.16.0",
      "assets": [
        { "name": asset_name, "browser_download_url": format!("{base4}/bin"), "digest": format!("sha256:{good_sha}") }
      ]
    }).to_string().into_bytes();
    let h4 = thread::spawn(move || {
      for req in server4.incoming_requests().take(2) {
        let data = if req.url() == "/releases/latest" { rel4.clone() } else { good_bytes.clone() };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });
    let err4 = run_with(
      &base4, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions::default(), false, |_, _| bail!("versão incorreta"), Vec::new, Vec::new,
    ).unwrap_err();
    h4.join().unwrap();
    assert!(format!("{err4:#}").contains("versão incorreta"), "{err4:#}");

    assert_eq!(fs::read(&target).unwrap(), b"safe-original");
    let leftovers: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
      .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_FILE_PREFIX))
      .collect();
    assert!(leftovers.is_empty());
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn specific_version_and_force_reinstall_work() {
    let dir = temp_test_dir("specific-ver");
    let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
    fs::write(&target, b"v0.15.0").unwrap();
    let asset_name = "arca-cli-linux-x64";

    // --version 0.14.3 busca `/releases/tags/v0.14.3` mesmo sendo mais antiga que 0.15.0.
    let payload = b"v0.14.3-bin".to_vec();
    let sha = sha256_hex_of(&payload);
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let rel = serde_json::json!({
      "tag_name": "v0.14.3",
      "assets": [{ "name": asset_name, "browser_download_url": format!("{base}/bin"), "digest": format!("sha256:{sha}") }]
    }).to_string().into_bytes();
    let payload_srv = payload.clone();
    let handle = thread::spawn(move || {
      for req in server.incoming_requests().take(2) {
        let data = match req.url() {
          "/releases/tags/v0.14.3" => rel.clone(),
          "/bin" => payload_srv.clone(),
          _ => {
            let _ = req.respond(tiny_http::Response::from_string("404").with_status_code(404));
            continue;
          }
        };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });

    let outcome = run_with(
      &base, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions { check: false, version: Some("0.14.3"), force: false }, false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap();
    handle.join().unwrap();
    assert!(matches!(outcome, UpdateOutcome::Updated { ref to, .. } if to == "0.14.3"));
    assert_eq!(fs::read(&target).unwrap(), payload);

    // --force reinstala mesmo quando latest == current.
    let forced_payload = b"v0.15.0-reinstalled".to_vec();
    let forced_sha = sha256_hex_of(&forced_payload);
    let server_f = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port_f = server_f.server_addr().to_ip().unwrap().port();
    let base_f = format!("http://127.0.0.1:{port_f}");
    let rel_f = serde_json::json!({
      "tag_name": "v0.15.0",
      "assets": [{ "name": asset_name, "browser_download_url": format!("{base_f}/bin"), "digest": format!("sha256:{forced_sha}") }]
    }).to_string().into_bytes();
    let forced_srv = forced_payload.clone();
    let handle_f = thread::spawn(move || {
      for req in server_f.incoming_requests().take(2) {
        let data = if req.url() == "/releases/latest" { rel_f.clone() } else { forced_srv.clone() };
        let _ = req.respond(tiny_http::Response::from_data(data).with_status_code(200));
      }
    });
    let outcome_f = run_with(
      &base_f, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions { check: false, version: None, force: true }, false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap();
    handle_f.join().unwrap();
    assert!(matches!(outcome_f, UpdateOutcome::Updated { ref from, ref to, .. } if from == "0.15.0" && to == "0.15.0"));
    assert_eq!(fs::read(&target).unwrap(), forced_payload);

    // 404 na tag solicitada gera mensagem clara.
    let (base404, h404) = spawn_mock_server(vec![("/releases/tags/v9.9.9".into(), 404, b"{}".to_vec())]);
    let err = run_with(
      &base404, "0.15.0", "linux", "x86_64", &target,
      UpdateOptions { check: false, version: Some("v9.9.9"), force: false }, false,
      |_, _| Ok(()), Vec::new, Vec::new,
    ).unwrap_err();
    h404.join().unwrap();
    assert!(format!("{err:#}").contains("v9.9.9 não encontrada"), "{err:#}");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn replace_binary_succeeds_while_target_is_locked_for_write() {
    let dir = temp_test_dir("locked-swap");
    let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
    let staged = dir.join(if cfg!(windows) { ".arca-update-test.exe" } else { ".arca-update-test.tmp" });
    fs::write(&target, b"running-mcp-old").unwrap();
    fs::write(&staged, b"fresh-binary-new").unwrap();

    // Simula um processo `arca mcp` mantendo o executável aberto (no Windows: sem share de escrita,
    // mas permitindo rename/delete share como o loader PE faz).
    #[cfg(windows)]
    let _held = {
      use std::os::windows::fs::OpenOptionsExt;
      OpenOptions::new().read(true).share_mode(1 | 4).open(&target).unwrap()
    };
    #[cfg(unix)]
    let _held = fs::File::open(&target).unwrap();

    replace_binary(&staged, &target).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"fresh-binary-new");
    assert!(!staged.exists());

    drop(_held);
    cleanup_stale_backups(&dir);
    let backups: Vec<_> = fs::read_dir(&dir).unwrap().flatten()
      .filter(|e| e.file_name().to_string_lossy().starts_with(STALE_BACKUP_PREFIX))
      .collect();
    assert!(backups.is_empty(), "backup deve sumir após liberar o lock: {backups:?}");
    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn verify_binary_version_executes_and_validates_stdout() {
    let dir = temp_test_dir("verify-bin");

    #[cfg(windows)]
    let (good_bin, bad_bin, fail_bin) = {
      let good = dir.join("good.cmd");
      let bad = dir.join("bad.cmd");
      let fail = dir.join("fail.cmd");
      fs::write(&good, "@echo off\r\necho arca 0.16.0\r\n").unwrap();
      fs::write(&bad, "@echo off\r\necho arca 0.15.0\r\n").unwrap();
      fs::write(&fail, "@echo off\r\nexit /b 1\r\n").unwrap();
      (good, bad, fail)
    };

    #[cfg(unix)]
    let (good_bin, bad_bin, fail_bin) = {
      use std::os::unix::fs::PermissionsExt;
      let good = dir.join("good.sh");
      let bad = dir.join("bad.sh");
      let fail = dir.join("fail.sh");
      fs::write(&good, "#!/bin/sh\necho 'arca 0.16.0'\n").unwrap();
      fs::write(&bad, "#!/bin/sh\necho 'arca 0.15.0'\n").unwrap();
      fs::write(&fail, "#!/bin/sh\nexit 1\n").unwrap();
      for p in [&good, &bad, &fail] {
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
      }
      (good, bad, fail)
    };

    assert!(verify_binary_version(&good_bin, "0.16.0").is_ok());
    let mismatch = verify_binary_version(&bad_bin, "0.16.0").unwrap_err();
    assert!(format!("{mismatch:#}").contains("difere do release esperado"), "{mismatch:#}");
    let failed = verify_binary_version(&fail_bin, "0.16.0").unwrap_err();
    assert!(format!("{failed:#}").contains("retornou erro"), "{failed:#}");
    assert!(parse_version_output("outro-bin 0.16.0\n", "0.16.0").is_err());

    let _ = fs::remove_dir_all(&dir);
  }

  #[test]
  fn replace_binary_restores_target_if_swap_fails() {
    let dir = temp_test_dir("rollback");
    let target = dir.join(if cfg!(windows) { "arca.exe" } else { "arca" });
    let missing_staged = dir.join("nao-existe.tmp");
    fs::write(&target, b"original-intact").unwrap();

    assert!(replace_binary(&missing_staged, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"original-intact", "target deve permanecer intacto após falha");
    let _ = fs::remove_dir_all(&dir);
  }
}
