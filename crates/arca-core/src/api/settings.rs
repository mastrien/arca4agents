//! Configurações deste aparelho e as que sincronizam.

use anyhow::Result;

use crate::dates;
use crate::persistence::{Database, TaskSort};

/// Chave local em `app_meta` (não sincronizada entre aparelhos) com o tema escolhido:
/// `system`, `light` ou `dark`.
pub const META_THEME_MODE: &str = "theme_mode";

/// Normaliza uma string de modo de tema (`system`, `light` ou `dark`).
pub fn parse_theme_mode(raw: &str) -> Option<&'static str> {
  match raw.trim().to_ascii_lowercase().as_str() {
    "system" => Some("system"),
    "light" => Some("light"),
    "dark" => Some("dark"),
    _ => None,
  }
}

/// Tema escolhido neste aparelho (`system` por padrão ou se houver valor inválido no banco).
pub fn theme_mode(db: &Database) -> Result<String> {
  Ok(
    db.get_meta(META_THEME_MODE)?
      .as_deref()
      .and_then(parse_theme_mode)
      .unwrap_or("system")
      .to_string(),
  )
}

/// Grava o tema escolhido neste aparelho (`system`, `light` ou `dark`).
pub fn set_theme_mode(db: &Database, mode: &str) -> Result<String> {
  let normalized = parse_theme_mode(mode)
    .ok_or_else(|| anyhow::anyhow!("Modo de tema inválido: {mode} (use system, light ou dark)"))?;
  db.set_meta(META_THEME_MODE, normalized)?;
  Ok(normalized.to_string())
}

/// Grava a ordem da estante e do carrinho neste aparelho (`oldest`, `newest` ou `due`).
pub fn set_task_sort(db: &Database, sort: &str) -> Result<String> {
  let sort = TaskSort::parse(sort)
    .ok_or_else(|| anyhow::anyhow!("Ordem inválida: {sort} (use oldest, newest ou due)"))?;
  db.set_task_sort(sort)?;
  Ok(sort.as_str().to_string())
}

/// Liga (1 a 99) ou desliga (`None`) o limite do carrinho, em todos os aparelhos.
pub fn set_cart_limit(db: &Database, limit: Option<i64>) -> Result<()> {
  db.set_cart_limit(limit)
}

/// Liga (1 a 365 dias) ou desliga (`None`) o tempo de vida no carrinho, em todos os aparelhos.
pub fn set_cart_lifetime(db: &Database, days: Option<i64>) -> Result<()> {
  db.set_cart_lifetime(days)
}

/// Liga ou desliga a devolução automática. Ao ligar, devolve o aviso de quantas já passaram do prazo.
pub fn set_cart_auto_return(db: &Database, enabled: bool) -> Result<Option<String>> {
  db.set_cart_auto_return(enabled)?;
  if !enabled {
    return Ok(None);
  }
  Ok(Some(match db.expired_tasks(dates::today())?.len() {
    0 => "Nenhuma tarefa passou do prazo por enquanto.".to_string(),
    1 => "1 tarefa já passou do prazo e volta à estante na próxima virada do dia.".to_string(),
    n => format!("{n} tarefas já passaram do prazo e voltam à estante na próxima virada do dia."),
  }))
}

/// Prazo da revisão em todos os aparelhos: 1 a 52 semanas.
pub fn set_review_weeks(db: &Database, weeks: i64) -> Result<()> {
  db.set_review_weeks(weeks)
}
