//! Acesso à API de releases do GitHub, só por HTTPS e domínios oficiais.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::time::Duration;

const MAX_RELEASE_JSON_BYTES: u64 = 2 * 1024 * 1024;

pub(super) const MAX_REDIRECTS: usize = 5;

#[derive(Debug, Deserialize)]
pub(super) struct Release {
  pub(super) tag_name: String,
  #[serde(default)]
  pub(super) html_url: Option<String>,
  #[serde(default)]
  pub(super) assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ReleaseAsset {
  pub(super) name: String,
  pub(super) browser_download_url: String,
  #[serde(default)]
  pub(super) digest: Option<String>,
}

pub(super) fn http_agent(require_https: bool) -> ureq::Agent {
  ureq::Agent::config_builder()
    .timeout_connect(Some(Duration::from_secs(10)))
    .timeout_global(Some(Duration::from_secs(120)))
    .https_only(require_https)
    .max_redirects(0)
    .http_status_as_error(false)
    .build()
    .into()
}

fn user_agent() -> String {
  format!("arca-cli/{}", env!("CARGO_PKG_VERSION"))
}

pub(super) fn resolve_redirect_url(current_url: &str, location: &str) -> Result<String> {
  let loc = location.trim();
  if loc.is_empty() {
    bail!("Cabeçalho Location vazio em redirecionamento HTTP.");
  }
  if loc.starts_with("http://") || loc.starts_with("https://") {
    return Ok(loc.to_string());
  }
  if loc.starts_with('/') && !loc.starts_with("//") {
    let uri: ureq::http::Uri = current_url
      .parse()
      .with_context(|| format!("URL atual inválida para resolver redirecionamento: '{current_url}'"))?;
    let scheme = uri.scheme_str().context("URL atual sem esquema")?;
    let authority = uri.authority().context("URL atual sem autoridade")?;
    return Ok(format!("{scheme}://{authority}{loc}"));
  }
  bail!("Redirecionamento HTTP não suportado: '{loc}'");
}

/// Faz GET seguindo até `MAX_REDIRECTS` redirecionamentos, validando cada salto com
/// `validate_download_url` antes de abrir conexão.
pub(super) fn get_following_redirects(
  agent: &ureq::Agent,
  initial_url: &str,
  accept_github_json: bool,
  require_https: bool,
) -> Result<ureq::http::Response<ureq::Body>> {
  let mut current_url = initial_url.to_string();
  for hop in 0..=MAX_REDIRECTS {
    validate_download_url(&current_url, require_https)?;
    let mut req = agent.get(&current_url).header("User-Agent", &user_agent());
    if accept_github_json && hop == 0 {
      req = req.header("Accept", "application/vnd.github+json");
    }
    let response = req
      .call()
      .with_context(|| format!("Não foi possível acessar {current_url}"))?;
    let status = response.status().as_u16();
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
      if hop == MAX_REDIRECTS {
        bail!("Muitos redirecionamentos HTTP (limite: {MAX_REDIRECTS}) ao acessar {initial_url}.");
      }
      let location = response
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .context("Resposta de redirecionamento HTTP sem cabeçalho Location válido")?;
      current_url = resolve_redirect_url(&current_url, location)?;
      continue;
    }
    return Ok(response);
  }
  unreachable!("loop always returns before finishing")
}

pub(super) fn fetch_release(
  agent: &ureq::Agent,
  api_base: &str,
  version: Option<&str>,
  require_https: bool,
) -> Result<Release> {
  let base = api_base.trim_end_matches('/');
  let url = match version {
    Some(v) => format!("{base}/releases/tags/v{v}"),
    None => format!("{base}/releases/latest"),
  };
  let mut response = get_following_redirects(agent, &url, true, require_https)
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

/// Garante que a URL de download usa HTTPS, porta padrão (443) e pertence a um host oficial do GitHub.
pub fn validate_download_url(url: &str, require_https: bool) -> Result<()> {
  if url.contains('\\') {
    bail!("URL de download inválida: '{url}'");
  }
  let uri: ureq::http::Uri = url
    .parse()
    .with_context(|| format!("URL de download inválida: '{url}'"))?;
  let Some(scheme) = uri.scheme_str() else {
    bail!("URL de download sem esquema: '{url}'");
  };
  let Some(authority) = uri.authority() else {
    bail!("URL de download sem host: '{url}'");
  };
  if authority.as_str().contains('@') {
    bail!("URL de download recusada por conter credenciais no host: '{url}'");
  }
  if !require_https {
    if scheme == "http" || scheme == "https" {
      return Ok(());
    }
    bail!("URL de download inválida: '{url}'");
  }
  if scheme != "https" {
    bail!("URL de download recusada por não usar HTTPS: '{url}'");
  }
  if let Some(port) = uri.port_u16()
    && port != 443
  {
    bail!("URL de download recusada por usar porta não padrão ({port}): '{url}'");
  }
  let host = uri.host().unwrap_or("").to_ascii_lowercase();
  let is_valid_sub = |prefix: &str| {
    !prefix.is_empty()
      && !prefix.starts_with('.')
      && !prefix.ends_with('.')
      && !prefix.contains("..")
      && prefix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
  };
  let trusted = host == "github.com"
    || host == "api.github.com"
    || host.strip_suffix(".githubusercontent.com").is_some_and(is_valid_sub);
  if !trusted {
    bail!("URL de download fora dos domínios oficiais do GitHub: '{url}'");
  }
  Ok(())
}
