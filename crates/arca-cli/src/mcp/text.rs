//! Validação dos textos recebidos e formato das respostas.

use serde_json::Value;

/// Limites de tamanho do texto vindo do agente (em caracteres).
pub(super) const MAX_TITLE: usize = 200;
pub(super) const MAX_REASON: usize = 500;

pub(super) fn env_limit(name: &str, default: i64) -> i64 {
  std::env::var(name).ok().and_then(|v| v.trim().parse::<i64>().ok()).filter(|n| *n > 0).unwrap_or(default)
}

/// Valida e limpa o texto de uma tarefa ou sugestão vindo do agente: sem caracteres de controle
/// (inclusive quebras de linha), não vazio e com no máximo `max` caracteres.
pub(super) fn clean_text(field: &str, value: &str, max: usize) -> anyhow::Result<String> {
  let value = value.trim();
  if value.is_empty() {
    anyhow::bail!("{field} não pode ser vazio");
  }
  if value.chars().any(char::is_control) {
    anyhow::bail!("{field} não pode ter quebras de linha nem caracteres de controle");
  }
  let len = value.chars().count();
  if len > max {
    anyhow::bail!("{field} tem {len} caracteres; o máximo é {max}");
  }
  Ok(value.to_string())
}

/// Corta um texto longo (ex.: de uma tarefa antiga) para a resposta das ferramentas.
pub(super) fn shorten(text: &str, max: usize) -> String {
  if text.chars().count() <= max {
    return text.to_string();
  }
  let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
  cut.push('…');
  cut
}

/// O diretório informado pelo agente precisa ser um caminho absoluto, sem caracteres de controle.
/// Não exige que exista: o agente pode estar num contêiner ou no WSL.
pub(super) fn check_cwd(cwd: &str) -> anyhow::Result<()> {
  if cwd.is_empty() || cwd.chars().any(char::is_control) {
    anyhow::bail!("cwd inválido: use um caminho absoluto, sem caracteres de controle");
  }
  let bytes = cwd.as_bytes();
  let absolute = cwd.starts_with('/') || cwd.starts_with('\\')
    || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':');
  if !absolute {
    anyhow::bail!("cwd inválido: '{}' não é um caminho absoluto", shorten(cwd, 80));
  }
  Ok(())
}

pub(super) type ToolResult = Result<String, String>;

pub(super) fn to_text(value: Value) -> ToolResult {
  serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// Nos campos de edição, "none" limpa o valor.
pub(super) fn none_clears(value: &str) -> Option<&str> {
  (!value.eq_ignore_ascii_case("none")).then_some(value)
}

/// Texto em branco conta como ausente.
pub(super) fn filled(value: Option<&str>) -> Option<&str> {
  value.map(str::trim).filter(|v| !v.is_empty())
}
