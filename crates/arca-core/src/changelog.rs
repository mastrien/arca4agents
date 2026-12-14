//! Notas de versão (patch notes) lidas do `CHANGELOG.md` embutido e estado de leitura por aparelho.

use anyhow::Result;
use serde::Serialize;

use crate::persistence::Database;

const RAW: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CHANGELOG.md"));

/// Chave local em `app_meta` (não sincronizada entre aparelhos) com a última versão lida.
pub const META_SEEN_VERSION: &str = "changelog_seen_version";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangelogItem {
  pub lead: Option<String>,
  pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseEntry {
  pub version: String,
  pub label: String,
  pub date: Option<String>,
  pub unreleased: bool,
  pub items: Vec<ChangelogItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangelogView {
  pub current_version: String,
  pub seen_version: Option<String>,
  pub has_unread: bool,
  pub releases: Vec<ReleaseEntry>,
}

fn parse_version_triple(raw: &str) -> Option<(u64, u64, u64)> {
  let core = raw.trim().trim_start_matches(['v', 'V']).split('-').next()?;
  let mut parts = core.split('.');
  let major = parts.next()?.parse::<u64>().ok()?;
  let minor = parts.next()?.parse::<u64>().ok()?;
  let patch = parts.next()?.parse::<u64>().ok()?;
  if parts.next().is_some() {
    return None;
  }
  Some((major, minor, patch))
}

fn is_iso_date(s: &str) -> bool {
  let bytes = s.as_bytes();
  bytes.len() == 10
    && bytes[4] == b'-'
    && bytes[7] == b'-'
    && bytes.iter().enumerate().all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

fn parse_release_heading(heading: &str) -> (String, String, Option<String>, bool) {
  let trimmed = heading.trim();
  let without_v = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')).unwrap_or(trimmed);
  let token_end = without_v.find(|c: char| c.is_whitespace() || matches!(c, '—' | '–')).unwrap_or(without_v.len());
  let candidate = &without_v[..token_end];
  if parse_version_triple(candidate).is_some() {
    let rest = without_v[token_end..]
      .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '—' | '–' | '-'))
      .trim();
    let date_token = rest.split_whitespace().next().unwrap_or("");
    let date = is_iso_date(date_token).then(|| date_token.to_string());
    return (candidate.to_string(), format!("v{candidate}"), date, false);
  }
  (String::new(), trimmed.to_string(), None, true)
}

fn parse_item(line: &str) -> ChangelogItem {
  let content = line.trim();
  if let Some(after_open) = content.strip_prefix("**")
    && let Some(close_idx) = after_open.find("**")
  {
    let raw_lead = &after_open[..close_idx];
    let after_close = &after_open[close_idx + 2..];
    if let Some(lead) = raw_lead.strip_suffix(':') {
      let lead = lead.trim();
      let text = after_close.trim_start();
      if !lead.is_empty() && !text.is_empty() {
        return ChangelogItem { lead: Some(lead.to_string()), text: text.to_string() };
      }
    } else if let Some(after_colon) = after_close.trim_start().strip_prefix(':') {
      let lead = raw_lead.trim();
      let text = after_colon.trim_start();
      if !lead.is_empty() && !text.is_empty() {
        return ChangelogItem { lead: Some(lead.to_string()), text: text.to_string() };
      }
    }
  }
  ChangelogItem { lead: None, text: content.to_string() }
}

/// Faz o parse de um texto Markdown de changelog em entradas por versão.
pub fn parse(raw: &str) -> Vec<ReleaseEntry> {
  let mut entries = Vec::new();
  let mut current: Option<ReleaseEntry> = None;

  for raw_line in raw.lines() {
    let line = raw_line.trim_end();
    let trimmed_start = line.trim_start();

    if let Some(heading) = trimmed_start.strip_prefix("## ") {
      if let Some(entry) = current.take()
        && !entry.items.is_empty()
      {
        entries.push(entry);
      }
      let (version, label, date, unreleased) = parse_release_heading(heading);
      current = Some(ReleaseEntry { version, label, date, unreleased, items: Vec::new() });
      continue;
    }

    if trimmed_start.starts_with("# ") {
      continue;
    }

    let Some(entry) = current.as_mut() else {
      continue;
    };

    if let Some(bullet) = trimmed_start.strip_prefix("- ").or_else(|| trimmed_start.strip_prefix("* ")) {
      let item = parse_item(bullet);
      if !item.text.is_empty() {
        entry.items.push(item);
      }
    } else if !trimmed_start.is_empty()
      && (line.starts_with(' ') || line.starts_with('\t'))
      && let Some(last) = entry.items.last_mut()
    {
      last.text.push(' ');
      last.text.push_str(trimmed_start);
    }
  }

  if let Some(entry) = current
    && !entry.items.is_empty()
  {
    entries.push(entry);
  }

  entries
}

/// Notas de versão embutidas no binário a partir de `CHANGELOG.md`.
pub fn releases() -> Vec<ReleaseEntry> {
  parse(RAW)
}

/// Verdadeiro se `candidate` for estritamente maior que `reference` (MAJOR.MINOR.PATCH).
pub fn is_newer(candidate: &str, reference: &str) -> bool {
  let Some(a) = parse_version_triple(candidate) else {
    return false;
  };
  let Some(b) = parse_version_triple(reference) else {
    return false;
  };
  a > b
}

/// Versão já marcada como lida neste aparelho (ou `None` se nunca abriu novidades).
pub fn seen_version(db: &Database) -> Result<Option<String>> {
  Ok(
    db.get_meta(META_SEEN_VERSION)?
      .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string())
      .filter(|s| !s.is_empty()),
  )
}

/// Grava `version` (ou a versão atual do pacote) como lida neste aparelho.
pub fn mark_seen(db: &Database, version: Option<&str>) -> Result<String> {
  let clean = version
    .unwrap_or(env!("CARGO_PKG_VERSION"))
    .trim()
    .trim_start_matches(['v', 'V'])
    .to_string();
  db.set_meta(META_SEEN_VERSION, &clean)?;
  Ok(clean)
}

/// Estado completo das novidades para exibição na interface.
pub fn view(db: &Database) -> Result<ChangelogView> {
  let current_version = env!("CARGO_PKG_VERSION").to_string();
  let seen_version = seen_version(db)?;
  let releases = releases();
  let has_unread = !releases.is_empty()
    && match seen_version.as_deref() {
      None => true,
      Some(seen) => is_newer(&current_version, seen),
    };
  Ok(ChangelogView { current_version, seen_version, has_unread, releases })
}

#[cfg(test)]
mod tests {
  use super::*;
  use chrono::NaiveDate;

  #[test]
  fn parse_sections_dates_and_leads() {
    let md = "\
# Título ignorado

## Próxima versão

- **Novidade A:** primeiro item.
  continua na linha seguinte.
* **Novidade B**: segundo item.

## Seção vazia

## v1.0.0-beta — 2026-12-15

- Pré-lançamento.

## v0.13.2 — 2026-12-05

- Item simples sem negrito.

## 0.13.1 - 2026-12-04

- **Gráfico:** por projeto.

## v0.13.0

- Sem data explícita.
";
    let entries = parse(md);
    assert_eq!(entries.len(), 5);

    assert!(entries[0].unreleased);
    assert_eq!(entries[0].version, "");
    assert_eq!(entries[0].label, "Próxima versão");
    assert_eq!(entries[0].date, None);
    assert_eq!(entries[0].items.len(), 2);
    assert_eq!(entries[0].items[0].lead.as_deref(), Some("Novidade A"));
    assert_eq!(entries[0].items[0].text, "primeiro item. continua na linha seguinte.");
    assert_eq!(entries[0].items[1].lead.as_deref(), Some("Novidade B"));
    assert_eq!(entries[0].items[1].text, "segundo item.");

    assert!(!entries[1].unreleased);
    assert_eq!(entries[1].version, "1.0.0-beta");
    assert_eq!(entries[1].label, "v1.0.0-beta");
    assert_eq!(entries[1].date.as_deref(), Some("2026-12-15"));
    assert_eq!(entries[1].items[0].text, "Pré-lançamento.");

    assert!(!entries[2].unreleased);
    assert_eq!(entries[2].version, "0.13.2");
    assert_eq!(entries[2].label, "v0.13.2");
    assert_eq!(entries[2].date.as_deref(), Some("2026-12-05"));
    assert_eq!(entries[2].items[0].lead, None);
    assert_eq!(entries[2].items[0].text, "Item simples sem negrito.");

    assert_eq!(entries[3].version, "0.13.1");
    assert_eq!(entries[3].label, "v0.13.1");
    assert_eq!(entries[3].date.as_deref(), Some("2026-12-04"));
    assert_eq!(entries[3].items[0].lead.as_deref(), Some("Gráfico"));
    assert_eq!(entries[3].items[0].text, "por projeto.");

    assert_eq!(entries[4].version, "0.13.0");
    assert_eq!(entries[4].date, None);
  }

  #[test]
  fn is_newer_compares_semver() {
    assert!(is_newer("0.10.0", "0.9.2"));
    assert!(is_newer("v0.13.2", "0.13.1"));
    assert!(is_newer("1.0.0-beta", "0.99.99"));
    assert!(!is_newer("0.13.2", "v0.13.2"));
    assert!(!is_newer("0.9.2", "0.10.0"));
    assert!(!is_newer("invalid", "0.1.0"));
  }

  #[test]
  fn embedded_changelog_is_valid() {
    let entries = releases();
    assert!(!entries.is_empty());

    let current = env!("CARGO_PKG_VERSION");
    assert!(
      entries.iter().any(|e| !e.unreleased && e.version == current),
      "CHANGELOG.md precisa conter a versão atual {current}"
    );

    let mut prev: Option<String> = None;
    for entry in &entries {
      assert!(!entry.items.is_empty(), "seção {} está vazia", entry.label);
      if !entry.unreleased {
        let date = entry.date.as_deref().unwrap_or_else(|| panic!("versão {} sem data", entry.version));
        assert!(
          NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok(),
          "data inválida em {}: {date}",
          entry.version
        );
        if let Some(prev_ver) = &prev {
          assert!(
            is_newer(prev_ver, &entry.version),
            "versões fora de ordem decrescente: {prev_ver} antes de {}",
            entry.version
          );
        }
        prev = Some(entry.version.clone());
      }
    }
  }

  #[test]
  fn seen_state_transitions() {
    let db = Database::open_in_memory().unwrap();
    let initial = view(&db).unwrap();
    assert_eq!(initial.seen_version, None);
    assert!(initial.has_unread);

    let marked = mark_seen(&db, None).unwrap();
    assert_eq!(marked, env!("CARGO_PKG_VERSION"));
    let after_mark = view(&db).unwrap();
    assert_eq!(after_mark.seen_version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
    assert!(!after_mark.has_unread);

    let older_marked = mark_seen(&db, Some("v0.12.0")).unwrap();
    assert_eq!(older_marked, "0.12.0");
    assert_eq!(db.get_meta(META_SEEN_VERSION).unwrap().as_deref(), Some("0.12.0"));
    let older = view(&db).unwrap();
    assert_eq!(older.seen_version.as_deref(), Some("0.12.0"));
    assert!(older.has_unread);

    db.set_meta(META_SEEN_VERSION, "v0.11.0").unwrap();
    assert_eq!(seen_version(&db).unwrap().as_deref(), Some("0.11.0"));
  }
}
