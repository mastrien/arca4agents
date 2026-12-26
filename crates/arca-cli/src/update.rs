//! Auto-atualização do binário `arca` (CLI, hooks e servidor `arca mcp`) a partir do GitHub Releases.
//!
//! O mesmo executável atende a CLI, os hooks e o servidor MCP. A atualização:
//! 1. consulta o release mais recente (ou uma tag `--version` específica) na API do GitHub;
//! 2. baixa o binário pré-compilado da plataforma em um arquivo temporário na mesma pasta;
//! 3. confere obrigatoriamente o SHA-256 (`SHA256SUMS` e/ou `digest` da API do GitHub);
//! 4. valida o executável baixado (`<tmp> --version`);
//! 5. substitui o executável atual de forma segura mesmo com `arca mcp` rodando (no Windows,
//!    renomeia o binário em uso antes de mover o novo para o lugar, com rollback em caso de erro).

mod checksum;
mod github;
mod install;
mod version;
#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail};
use colored::Colorize;
use std::fs;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use arca_core::{agents, changelog, db_path_solver};

pub use checksum::{parse_sha256_hex, parse_sha256sums};
pub use github::validate_download_url;
pub use install::{cleanup_stale_backups, replace_binary};
pub use version::{parse_version_strict, platform_asset_name, verify_binary_version};
use checksum::resolve_expected_sha256;
use github::{Release, ReleaseAsset, fetch_release, http_agent};
use install::{MAX_BINARY_BYTES, download_and_verify_to_temp};

const REPO_API_BASE: &str = "https://api.github.com/repos/mastrien/arca4agents";
const REPO_GIT_URL: &str = "https://github.com/mastrien/arca4agents";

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
    explicit_version: bool,
  },
  Updated {
    from: String,
    to: String,
    target: PathBuf,
    active_agents: Vec<String>,
    other_in_path: Vec<PathBuf>,
  },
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
    UpdateOutcome::Available { current, latest, html_url, explicit_version } => {
      print_available(current, latest, html_url.as_deref(), *explicit_version);
    }
    UpdateOutcome::Updated { from, to, target, active_agents, other_in_path } => {
      println!(
        "{} v{from} → {} ({})",
        "arca atualizado:".green().bold(),
        format!("v{to}").green().bold(),
        target.display().to_string().dimmed(),
      );
      println!("O mesmo binário atende a CLI, os hooks e o servidor `arca mcp`.");
      print_restart_hint(to, active_agents);
      print_other_binaries(other_in_path);
    }
  }
}

fn print_available(current: &str, latest: &str, html_url: Option<&str>, explicit_version: bool) {
  if explicit_version && !changelog::is_newer(latest, current) {
    println!("Versão {} disponível no GitHub (atual: v{current}).", format!("v{latest}").green().bold());
  } else {
    println!("Nova versão disponível: {} (atual: v{current}).", format!("v{latest}").green().bold());
  }
  if let Some(url) = html_url {
    println!("Release: {}", url.dimmed());
  }
  if explicit_version {
    println!(
      "Rode {} para instalar essa versão da CLI, dos hooks e do servidor MCP.",
      format!("arca update --version {latest}").bold(),
    );
  } else {
    println!("Rode {} para atualizar a CLI, os hooks e o servidor MCP.", "arca update".bold());
  }
}

fn print_restart_hint(version: &str, active_agents: &[String]) {
  if active_agents.is_empty() {
    println!(
      "{}",
      format!("Se algum agente estiver aberto (Claude Code, Codex ou Antigravity), reinicie o servidor MCP ou o agente para carregar a v{version}.").dimmed(),
    );
    return;
  }
  println!(
    "{} Sessões abertas detectadas ({}): reinicie o servidor MCP ou o agente para carregar a v{version}.",
    "Aviso:".yellow().bold(),
    active_agents.join(", "),
  );
}

fn print_other_binaries(others: &[PathBuf]) {
  if others.is_empty() {
    return;
  }
  println!(
    "{} Outro executável `arca` foi encontrado no PATH (pode ser o que o agente usa para o MCP):",
    "Atenção:".yellow().bold(),
  );
  for other in others {
    println!("  {}", other.display());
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
  let release = fetch_release(&agent, api_base, requested.as_deref(), require_https)?;
  let target_version = parse_version_strict(&release.tag_name)
    .with_context(|| format!("Tag de release inválida retornada pela API: '{}'", release.tag_name))?;
  if let Some(req) = &requested
    && target_version != *req
  {
    bail!("A API do GitHub retornou a tag v{target_version}, diferente da versão solicitada v{req}.");
  }

  if options.check {
    let is_newer = changelog::is_newer(&target_version, &current);
    if is_newer || requested.as_deref().is_some_and(|v| v != current) {
      return Ok(UpdateOutcome::Available {
        current,
        latest: target_version,
        html_url: release.html_url,
        explicit_version: requested.is_some(),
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

  let asset = find_platform_asset(&release, &target_version, os, arch)?;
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
    require_https,
    MAX_BINARY_BYTES,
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

/// O binário da plataforma no release. Sem ele, o erro ensina a compilar do código-fonte.
fn find_platform_asset<'a>(release: &'a Release, version: &str, os: &str, arch: &str) -> Result<&'a ReleaseAsset> {
  let build_from_source = format!(
    "Para instalar compilando do código-fonte:\n  \
     cargo install --locked --git {REPO_GIT_URL} --tag v{version} arca"
  );
  let Some(asset_name) = platform_asset_name(os, arch) else {
    bail!("Não há binário pré-compilado para {os}/{arch} no release v{version}.\n{build_from_source}");
  };
  release.assets.iter().find(|a| a.name == asset_name).with_context(|| {
    format!("O release v{version} não contém o arquivo '{asset_name}' para {os}/{arch}.\n{build_from_source}")
  })
}

/// Sessões de agente não encerradas registradas no banco (somente leitura, sem rodar migrations).
fn active_agent_names() -> Vec<String> {
  let Ok(db_path) = db_path_solver::get_db_path() else { return Vec::new() };
  agents::active_agents_readonly(&db_path)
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
