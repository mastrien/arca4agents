//! Projetos e pastas ligadas.

use anyhow::{Result, bail};
use colored::Colorize;

use crate::agents;
use crate::render;
use crate::paths;
use crate::persistence::{Database, Policy};
use super::tasks::clearable;

pub fn project_add(db: &Database, name: &str, policy: Policy, private: Option<bool>) -> Result<()> {
  if name.trim().is_empty() || name.eq_ignore_ascii_case("none") {
    bail!("Nome de projeto inválido: '{name}'");
  }
  let is_private = match private {
    Some(value) => value,
    None => db.private_by_default()?,
  };
  db.add_project_with_privacy(name, policy, is_private)?;
  if is_private {
    println!("Projeto '{name}' criado (política {}, privado: invisível via MCP).", policy.as_str());
  } else {
    println!("Projeto '{name}' criado (política {}).", policy.as_str());
  }
  Ok(())
}

pub fn project_list(db: &Database) -> Result<()> {
  render::render_projects(&db.get_projects()?);
  Ok(())
}

pub fn project_rename(db: &Database, name: &str, new_name: &str) -> Result<()> {
  if new_name.trim().is_empty() || new_name.eq_ignore_ascii_case("none") {
    bail!("Nome de projeto inválido: '{new_name}'");
  }
  let id = db.project_id(name)?;
  db.rename_project(id, new_name)?;
  println!("Projeto '{name}' renomeado para '{new_name}'.");
  Ok(())
}

pub fn project_delete(db: &Database, name: &str) -> Result<()> {
  let id = db.project_id(name)?;
  db.delete_project(id)?;
  println!("Projeto '{name}' apagado. As tarefas dele ficaram sem projeto.");
  Ok(())
}

/// Mostra ou muda a janela de "ativo agora" do projeto (`none` volta a usar a global).
pub fn project_window(db: &Database, name: &str, minutes: Option<&str>) -> Result<()> {
  let id = db.project_id(name)?;
  match clearable(minutes, parse_minutes)? {
    None => match db.get_project(id)?.active_window {
      Some(m) => println!("{name}: janela {m} min"),
      None => println!("{name}: usa a janela global ({} min)", agents::global_window(db)?),
    },
    Some(value) => {
      db.set_project_window(id, value)?;
      match value {
        Some(m) => println!("{name}: janela {m} min"),
        None => println!("{name}: voltou a usar a janela global"),
      }
    }
  }
  Ok(())
}

fn parse_minutes(value: &str) -> Result<i64> {
  match value.parse::<i64>() {
    Ok(m) if m > 0 => Ok(m),
    _ => bail!("Janela inválida: '{value}'. Use um número de minutos maior que zero ou none"),
  }
}

pub fn project_policy(db: &Database, name: &str, policy: Policy) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_policy(id, policy)?;
  println!("Política de agentes de '{name}': {}.", policy.as_str());
  Ok(())
}

/// Silencia (ou não) um projeto: some dos seletores e filtros dos apps, mas fica no histórico.
pub fn project_mute(db: &Database, name: &str, muted: bool) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_muted(id, muted)?;
  if muted {
    println!("Projeto '{name}' silenciado: fora dos seletores dos apps, mas segue no histórico e nas estatísticas.");
  } else {
    println!("Projeto '{name}' voltou a aparecer nos seletores.");
  }
  Ok(())
}

/// Marca um projeto como privado (invisível via MCP) ou público.
pub fn project_private(db: &Database, name: &str, private: bool) -> Result<()> {
  let id = db.project_id(name)?;
  db.set_project_private(id, private)?;
  if private {
    println!("Projeto '{name}' marcado como privado: completamente invisível e inacessível via MCP.");
  } else {
    println!("Projeto '{name}' agora é visível via MCP.");
  }
  Ok(())
}

fn folder_or_cwd(folder: Option<&str>) -> Result<String> {
  match folder {
    Some(f) => paths::normalize(f),
    None => paths::normalize(&std::env::current_dir()?.to_string_lossy()),
  }
}

pub fn project_link(db: &Database, name: &str, folder: Option<&str>) -> Result<()> {
  let id = db.project_id(name)?;
  let folder = folder_or_cwd(folder)?;
  if db.link_folder(id, &folder)? {
    println!("{folder} vinculada a '{name}'.");
  } else {
    println!("{folder} já estava vinculada a '{name}'.");
  }
  Ok(())
}

pub fn project_unlink(db: &Database, folder: Option<&str>) -> Result<()> {
  let folder = folder_or_cwd(folder)?;
  db.unlink_folder(&folder)?;
  println!("{folder} desvinculada.");
  Ok(())
}

/// Mostra o projeto de uma pasta (padrão: a atual), pela pasta vinculada mais específica.
pub fn project_which(db: &Database, folder: Option<&str>) -> Result<()> {
  let folder = folder_or_cwd(folder)?;
  match db.project_for_path(&folder)? {
    Some(id) => println!("{}", render::project_summary(&db.get_project(id)?)),
    None => println!("{}", format!("Nenhum projeto vinculado a {folder}").dimmed()),
  }
  Ok(())
}
