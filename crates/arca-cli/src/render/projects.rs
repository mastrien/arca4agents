//! Projetos.

use colored::{ColoredString, Colorize};

use crate::persistence::{Policy, Project};
use super::tasks::separator;

fn policy_tag(policy: Policy) -> ColoredString {
  format!("[{}]", policy.as_str()).dimmed()
}

pub fn project_summary(project: &Project) -> String {
  let window = project.active_window
    .map(|m| format!(" {}", format!("[janela {m} min]").dimmed()))
    .unwrap_or_default();
  let muted = if project.muted { format!(" {}", "[silenciado]".dimmed()) } else { String::new() };
  let private = if project.private { format!(" {}", "[privado]".yellow()) } else { String::new() };
  format!("{} {}{}{}{}  estante {} {} carrinho {} {} feitas {}",
    project.name.magenta().bold(),
    policy_tag(project.policy),
    window,
    muted,
    private,
    project.shelf, separator(), project.cart, separator(), project.done,
  )
}

pub fn render_projects(projects: &[Project]) {
  if projects.is_empty() {
    println!("{}", "Nenhum projeto. Crie um com `arca project add <nome>`.".dimmed());
    return;
  }
  for project in projects {
    println!("{}", project_summary(project));
    for folder in &project.folders {
      println!("  {}", folder.dimmed());
    }
  }
}
