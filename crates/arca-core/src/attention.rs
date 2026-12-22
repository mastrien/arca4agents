//! Avisos do celular: o que está esperando o usuário e ainda não foi avisado.
//!
//! O aparelho chama [`updates`] depois de cada sincronização e só apresenta o resultado. O que já
//! foi avisado fica em `app_meta`, neste aparelho.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::NaiveDateTime;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::{agents, api};
use crate::decisions::DecisionState;
use crate::persistence::{Database, SessionState};

const META_ENABLED: &str = "attention_notices";
/// JSON `{chave: espera}` do que estava pendente na última vez; vazio antes da primeira.
const META_SEEN: &str = "attention_seen";

/// Um aviso. Pode aparecer com a tela bloqueada: só leva o agente e o projeto, nunca o título.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
  pub key: String,
  pub title: String,
  pub text: String,
  /// Para onde o toque leva: `agents` ou `decision:<id>`.
  pub route: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Updates {
  /// Avisos novos.
  pub post: Vec<Notice>,
  /// Chaves do que segue pendente; os outros avisos na tela devem sumir.
  pub keep: Vec<String>,
}

pub fn enabled(db: &Database) -> Result<bool> {
  Ok(db.get_meta(META_ENABLED)?.as_deref() == Some("1"))
}

/// Ao ligar, o que já estiver pendente na próxima sincronização não gera avisos.
pub fn set_enabled(db: &Database, on: bool) -> Result<()> {
  if on && !enabled(db)? {
    db.set_meta(META_SEEN, "")?;
  }
  db.set_meta(META_ENABLED, if on { "1" } else { "0" })
}

/// Compara o que está pendente com o que já foi avisado, e marca tudo como avisado. Com o app na
/// tela (`visible`), o usuário já está vendo: nada é avisado.
pub fn updates(db: &Database, visible: bool, now: NaiveDateTime) -> Result<Updates> {
  if !enabled(db)? {
    return Ok(Updates::default());
  }
  let pending = pending(db, now)?;
  let seen: Option<BTreeMap<String, String>> = db.get_meta(META_SEEN)?.and_then(|text| serde_json::from_str(&text).ok());
  let post = match &seen {
    Some(seen) if !visible => pending.iter()
      .filter(|(notice, wait)| seen.get(&notice.key) != Some(wait))
      .map(|(notice, _)| notice.clone()).collect(),
    _ => Vec::new(),
  };
  let now_seen: BTreeMap<&str, &str> = pending.iter().map(|(notice, wait)| (notice.key.as_str(), wait.as_str())).collect();
  db.set_meta(META_SEEN, &serde_json::to_string(&now_seen)?)?;
  Ok(Updates { post, keep: pending.into_iter().map(|(notice, _)| notice.key).collect() })
}

/// O que espera o usuário, com a marca que distingue uma espera da seguinte.
fn pending(db: &Database, now: NaiveDateTime) -> Result<Vec<(Notice, String)>> {
  let place = |project: Option<String>| project.unwrap_or_else(|| "sem projeto".to_string());
  let mut out = Vec::new();
  for session in db.get_sessions()? {
    if session.state != SessionState::Waiting || !agents::is_within_recent_days(&session.last_seen_at, now) {
      continue;
    }
    // `last_seen_at` não serve de marca: `Stop` e `Notification` são dois sinais da mesma espera. O
    // último período de trabalho muda só quando a sessão volta a trabalhar, mesmo que o celular não
    // tenha visto isso entre duas sincronizações. Um PC antigo não manda períodos.
    let last_work: Option<String> = db.conn().query_row(
      "SELECT uuid FROM agent_periods WHERE session_id = ?1 AND state = 'WORKING' ORDER BY started_at DESC, rowid DESC LIMIT 1",
      params![session.session_id], |r| r.get(0),
    ).optional()?;
    out.push((Notice {
      key: format!("session:{}", session.session_id),
      title: format!("{} espera você", session.agent),
      text: place(session.project_name),
      route: "agents".to_string(),
    }, last_work.unwrap_or_default()));
  }
  for decision in db.list_decisions(None, Some(DecisionState::Pending))? {
    out.push((Notice {
      key: format!("decision:{}", decision.uuid),
      title: format!("{} pede uma decisão", api::agent_of(&decision.created_by).unwrap_or(decision.created_by)),
      text: place(decision.project_name),
      route: format!("decision:{}", decision.id),
    }, String::new()));
  }
  Ok(out)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::dates;
  use crate::decisions::{DecisionKind, DecisionResolution, NewDecision};
  use crate::persistence::Policy;
  use crate::persistence::SessionState::{Ended, Waiting, Working};
  use crate::{periods, sync};

  const NOW: &str = "2026-12-22 12:00:00";

  fn at(text: &str) -> NaiveDateTime {
    dates::parse_datetime(text).unwrap()
  }

  /// Um sinal de vida num horário escolhido, como `arca ping` grava no PC.
  fn ping(db: &Database, session: &str, project: Option<i64>, state: SessionState, time: &str) {
    let now = format!("2026-12-22 {time}");
    db.conn().execute(
      "INSERT INTO agent_sessions (session_id, agent, project_id, cwd, state, started_at, last_seen_at)
        VALUES (?1, 'codex', ?2, '/x', ?3, ?4, ?4)
        ON CONFLICT(session_id) DO UPDATE SET state = excluded.state, last_seen_at = excluded.last_seen_at",
      params![session, project, state.as_str(), now],
    ).unwrap();
    periods::record(db, session, at(&now)).unwrap();
  }

  fn ask(db: &Database, title: &str, project_id: Option<i64>) -> i64 {
    db.create_decision(&NewDecision {
      title, context: None, kind: DecisionKind::Approval, allow_multiple: false, options: vec![], project_id,
      task_id: None, created_by: "agent:claude-code", attachments: vec![],
    }).unwrap()
  }

  fn answer(db: &Database, id: i64) {
    db.resolve_decision(id, &DecisionResolution { approved: Some(true), ..Default::default() }).unwrap();
  }

  /// Títulos avisados com o app fechado.
  fn posted(db: &Database) -> Vec<String> {
    updates(db, false, at(NOW)).unwrap().post.into_iter().map(|n| n.title).collect()
  }

  /// Ligado, e com a primeira sincronização já feita.
  fn watching() -> Database {
    let db = Database::open_in_memory().unwrap();
    set_enabled(&db, true).unwrap();
    assert!(posted(&db).is_empty());
    db
  }

  #[test]
  fn off_by_default_and_silent_while_off() {
    let db = Database::open_in_memory().unwrap();
    assert!(!enabled(&db).unwrap());
    ping(&db, "s", None, Waiting, "10:00:00");
    assert_eq!(updates(&db, false, at(NOW)).unwrap(), Updates::default());
  }

  #[test]
  fn what_was_pending_when_turned_on_is_not_announced() {
    let db = Database::open_in_memory().unwrap();
    set_enabled(&db, true).unwrap();
    // Chegou na primeira sincronização depois de ligar: já estava pendente.
    ping(&db, "s", None, Waiting, "10:00:00");
    ask(&db, "A", None);
    let first = updates(&db, false, at(NOW)).unwrap();
    assert!(first.post.is_empty());
    assert_eq!(first.keep.len(), 2);
    assert!(posted(&db).is_empty());
    ask(&db, "B", None);
    assert_eq!(posted(&db), ["claude-code pede uma decisão"]);

    // Ligar de novo sem ter desligado não recomeça; desligar e ligar, sim.
    ask(&db, "C", None);
    set_enabled(&db, true).unwrap();
    assert_eq!(posted(&db).len(), 1);
    set_enabled(&db, false).unwrap();
    ask(&db, "D", None);
    assert!(posted(&db).is_empty());
    set_enabled(&db, true).unwrap();
    assert!(posted(&db).is_empty());
  }

  #[test]
  fn each_wait_is_announced_once() {
    let db = watching();
    ping(&db, "s", None, Working, "10:00:00");
    assert!(posted(&db).is_empty());
    ping(&db, "s", None, Waiting, "10:05:00");
    assert_eq!(posted(&db), ["codex espera você"]);
    // Outro sinal da mesma espera (`Notification` depois do `Stop`).
    ping(&db, "s", None, Waiting, "10:06:00");
    assert!(posted(&db).is_empty());

    // Trabalhou e parou de novo entre duas sincronizações: o celular só vê "esperando" nas duas.
    ping(&db, "s", None, Working, "10:10:00");
    ping(&db, "s", None, Waiting, "10:12:00");
    assert_eq!(posted(&db), ["codex espera você"]);
    assert!(posted(&db).is_empty());

    // E o caso em que o celular vê a sessão trabalhando no meio.
    ping(&db, "s", None, Working, "10:20:00");
    let working = updates(&db, false, at(NOW)).unwrap();
    assert_eq!(working, Updates::default(), "a notificação da espera some");
    ping(&db, "s", None, Waiting, "10:21:00");
    assert_eq!(posted(&db).len(), 1);
  }

  #[test]
  fn only_new_work_of_the_same_session_starts_another_wait() {
    let db = watching();
    ping(&db, "s", None, Working, "10:00:00");
    ping(&db, "s", None, Waiting, "10:05:00");
    assert_eq!(posted(&db).len(), 1);
    // Outra sessão trabalhando não muda a espera desta.
    ping(&db, "t", None, Working, "10:10:00");
    assert!(posted(&db).is_empty());
    // Trocar o projeto abre outro período de espera, mas ela é a mesma.
    let project = db.add_project("arca", Policy::Own).unwrap();
    db.conn().execute("UPDATE agent_sessions SET project_id = ?1 WHERE session_id = 's'", params![project]).unwrap();
    ping(&db, "s", None, Waiting, "10:15:00");
    let waits: i64 = db.conn().query_row(
      "SELECT COUNT(*) FROM agent_periods WHERE session_id = 's' AND state = 'WAITING'", [], |r| r.get(0),
    ).unwrap();
    assert_eq!(waits, 2);
    assert!(posted(&db).is_empty());
  }

  #[test]
  fn without_periods_a_wait_still_announces_once() {
    let db = watching();
    let forget = || db.conn().execute("DELETE FROM agent_periods", []).unwrap();
    ping(&db, "s", None, Waiting, "10:00:00");
    forget();
    assert_eq!(posted(&db).len(), 1);
    ping(&db, "s", None, Waiting, "10:01:00");
    forget();
    assert!(posted(&db).is_empty());
    ping(&db, "s", None, Working, "10:02:00");
    forget();
    assert!(posted(&db).is_empty());
    ping(&db, "s", None, Waiting, "10:03:00");
    forget();
    assert_eq!(posted(&db).len(), 1);
  }

  #[test]
  fn resolved_items_leave_the_screen() {
    let db = watching();
    let id = ask(&db, "A", None);
    ping(&db, "s", None, Waiting, "10:00:00");
    let both = updates(&db, false, at(NOW)).unwrap();
    assert_eq!(both.post.len(), 2);
    assert_eq!(both.keep, both.post.iter().map(|n| n.key.clone()).collect::<Vec<_>>());
    answer(&db, id);
    let after = updates(&db, false, at(NOW)).unwrap();
    assert_eq!((after.post.len(), after.keep), (0, vec!["session:s".to_string()]));
    ping(&db, "s", None, Ended, "10:01:00");
    assert_eq!(updates(&db, false, at(NOW)).unwrap(), Updates::default());

    // Reaberta, a decisão volta a pedir resposta.
    db.reopen_decision(id).unwrap();
    assert_eq!(posted(&db).len(), 1);
  }

  #[test]
  fn nothing_is_announced_while_the_app_is_visible() {
    let db = watching();
    ask(&db, "A", None);
    let seen = updates(&db, true, at(NOW)).unwrap();
    assert_eq!((seen.post.len(), seen.keep.len()), (0, 1));
    assert!(posted(&db).is_empty(), "o que apareceu na tela não é avisado depois");
  }

  #[test]
  fn forgotten_sessions_are_not_announced() {
    let db = watching();
    ping(&db, "s", None, Waiting, "10:00:00");
    assert!(updates(&db, false, at("2026-12-29 10:00:00")).unwrap().post.is_empty());
    assert_eq!(updates(&db, false, at("2026-12-29 09:59:59")).unwrap().post.len(), 1);
  }

  #[test]
  fn notices_name_the_agent_and_project_but_not_the_title() {
    let db = watching();
    let project = db.add_project("arca", Policy::Own).unwrap();
    let id = ask(&db, "Segredo", Some(project));
    ping(&db, "s", Some(project), Waiting, "10:00:00");
    ping(&db, "t", None, Waiting, "10:01:00");
    let out = updates(&db, false, at(NOW)).unwrap();
    assert!(!serde_json::to_string(&out).unwrap().contains("Segredo"));
    let shown: Vec<_> = out.post.iter().map(|n| (n.title.as_str(), n.text.as_str(), n.route.clone())).collect();
    assert_eq!(shown, [
      ("codex espera você", "sem projeto", "agents".to_string()),
      ("codex espera você", "arca", "agents".to_string()),
      ("claude-code pede uma decisão", "arca", format!("decision:{id}")),
    ]);
  }

  #[test]
  fn works_with_what_the_phone_receives_from_the_pc() {
    let (pc, phone) = (Database::open_in_memory().unwrap(), watching());
    let mut cursor = String::new();
    let mut pull = || {
      let set = sync::changes_since(&pc, &cursor, None, true).unwrap();
      cursor = set.cursor.clone();
      sync::apply(&phone, &set, true).unwrap();
      let sent = periods::for_sync(&pc, periods::latest_end(&phone, "pc").unwrap().as_deref()).unwrap();
      periods::import(phone.conn(), "pc", &sent, at(NOW)).unwrap();
      posted(&phone)
    };
    ping(&pc, "s", None, Working, "10:00:00");
    ping(&pc, "s", None, Waiting, "10:01:00");
    let id = ask(&pc, "A", None);
    assert_eq!(pull().len(), 2);
    assert!(pull().is_empty());
    ping(&pc, "s", None, Working, "10:02:00");
    ping(&pc, "s", None, Waiting, "10:03:00");
    answer(&pc, id);
    assert_eq!(pull(), ["codex espera você"]);
  }
}
