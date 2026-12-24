//! Tempo dos agentes: períodos em que cada sessão trabalhou ou esperou o usuário, e as contas que
//! os gráficos mostram.
//!
//! Só o PC registra, a cada sinal de vida; o celular recebe pela sincronização. Trocas de estado não
//! bastam: um computador suspenso com a sessão em WORKING contaria a noite inteira. Por isso um
//! período de trabalho termina no último sinal quando o silêncio passa da janela de "ativo agora".

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::agents;
use crate::dates::{self, DATETIME_FORMAT};
use crate::persistence::{new_uuid, Database};

/// Períodos mais velhos são apagados.
const KEEP_DAYS: i64 = 400;
/// Quanto uma espera conta, no máximo, no total de horas (ela pode atravessar a noite).
const MAX_WAIT: Duration = Duration::hours(2);
/// Semanas mostradas, contando a atual.
const WEEKS: i64 = 12;
/// Limite de períodos por resposta da sincronização; o resto vem nas próximas.
const SYNC_MAX_ROWS: i64 = 5000;

const WORKING: &str = "WORKING";
const WAITING: &str = "WAITING";
const ENDED: &str = "ENDED";
const SILENCE: &str = "SILENCE";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Period {
  pub uuid: String,
  pub session_id: String,
  pub agent: String,
  pub project_uuid: Option<String>,
  pub project_name: Option<String>,
  pub state: String,
  pub started_at: String,
  pub ended_at: String,
  pub next_state: Option<String>,
}

const COLUMNS: &str = "a.uuid, a.session_id, a.agent, a.project_uuid, COALESCE(p.project_name, a.project_name), a.state,
  a.started_at, a.ended_at, a.next_state";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Period> {
  Ok(Period {
    uuid: r.get(0)?, session_id: r.get(1)?, agent: r.get(2)?, project_uuid: r.get(3)?, project_name: r.get(4)?,
    state: r.get(5)?, started_at: r.get(6)?, ended_at: r.get(7)?, next_state: r.get(8)?,
  })
}

// ---------- Registro ----------

/// Leva o estado atual da sessão para os períodos. Chamado depois de cada escrita em
/// `agent_sessions`, numa transação só. IMMEDIATE: hooks da mesma sessão rodam em paralelo.
pub fn record(db: &Database, session_id: &str, now: NaiveDateTime) -> Result<()> {
  let global_window = agents::global_window(db)?;
  let tx = Transaction::new_unchecked(db.conn(), TransactionBehavior::Immediate)?;
  let session = tx.query_row(
    "SELECT s.agent, s.state, p.uuid, p.project_name, p.active_window_minutes
      FROM agent_sessions s LEFT JOIN projects p ON p.project_id = s.project_id WHERE s.session_id = ?1",
    params![session_id],
    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?,
      r.get::<_, Option<String>>(3)?, r.get::<_, Option<i64>>(4)?)),
  ).optional()?;
  let Some((agent, state, project_uuid, project_name, project_window)) = session else { return Ok(()) };
  let window = Duration::minutes(project_window.unwrap_or(global_window));
  let now_text = now.format(DATETIME_FORMAT).to_string();

  let open: Option<(String, String, String, Option<String>)> = tx.query_row(
    "SELECT uuid, state, ended_at, project_uuid FROM agent_periods
      WHERE session_id = ?1 AND next_state IS NULL AND device = '' ORDER BY started_at DESC LIMIT 1",
    params![session_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
  ).optional()?;
  if let Some((uuid, open_state, last_signal, open_project)) = open {
    let silent = open_state == WORKING && dates::parse_datetime(&last_signal).is_some_and(|last| now - last > window);
    if open_state == state && open_project == project_uuid && !silent {
      // A espera em aberto não muda até acabar; o trabalho cresce a cada sinal.
      if state == WORKING {
        tx.execute("UPDATE agent_periods SET ended_at = MAX(ended_at, ?1) WHERE uuid = ?2", params![now_text, uuid])?;
        tx.commit()?;
      }
      return Ok(());
    }
    let next = if silent { SILENCE } else { state.as_str() };
    tx.execute(
      "UPDATE agent_periods SET next_state = ?1, ended_at = CASE WHEN ?2 THEN ended_at ELSE MAX(ended_at, ?3) END WHERE uuid = ?4",
      params![next, silent, now_text, uuid],
    )?;
  }
  if state != ENDED {
    tx.execute(
      "INSERT INTO agent_periods (uuid, session_id, agent, project_uuid, project_name, state, started_at, ended_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
      params![new_uuid(), session_id, agent, project_uuid, project_name, state, now_text],
    )?;
    prune(&tx, now)?;
  }
  tx.commit()?;
  Ok(())
}

fn prune(conn: &Connection, now: NaiveDateTime) -> rusqlite::Result<usize> {
  let cutoff = (now - Duration::days(KEEP_DAYS)).format(DATETIME_FORMAT).to_string();
  conn.execute("DELETE FROM agent_periods WHERE ended_at < ?1", params![cutoff])
}

// ---------- Sincronização (só do PC para o celular) ----------

/// Fim do período mais recente já recebido de um PC; o celular manda para receber só os novos.
pub fn latest_end(db: &Database, device: &str) -> Result<Option<String>> {
  Ok(db.conn().query_row("SELECT MAX(ended_at) FROM agent_periods WHERE device = ?1", params![device], |r| r.get(0))?)
}

/// Períodos deste PC que terminaram ou cresceram desde `since` (inclusive: o celular troca os
/// repetidos). O corte é pelo fim porque um período aberto cresce depois de enviado.
pub fn for_sync(db: &Database, since: Option<&str>) -> Result<Vec<Period>> {
  let mut stmt = db.conn().prepare(&format!(
    "SELECT {COLUMNS} FROM agent_periods a LEFT JOIN projects p ON p.uuid = a.project_uuid
      WHERE a.device = '' AND a.ended_at >= ?1 ORDER BY a.ended_at, a.uuid LIMIT ?2"
  ))?;
  let rows = stmt.query_map(params![since.unwrap_or_default(), SYNC_MAX_ROWS], from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}

/// Grava os períodos recebidos de um PC.
pub fn import(conn: &Connection, device: &str, periods: &[Period], now: NaiveDateTime) -> Result<()> {
  for p in periods {
    conn.execute(
      "INSERT INTO agent_periods (uuid, device, session_id, agent, project_uuid, project_name, state, started_at, ended_at, next_state)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(uuid) DO UPDATE SET project_name = excluded.project_name, ended_at = excluded.ended_at,
          next_state = excluded.next_state WHERE device = excluded.device",
      params![p.uuid, device, p.session_id, p.agent, p.project_uuid, p.project_name, p.state, p.started_at, p.ended_at, p.next_state],
    )?;
  }
  if !periods.is_empty() {
    prune(conn, now)?;
  }
  Ok(())
}

// ---------- Contas ----------

/// Números de um projeto numa semana, ou em todas.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AgentTimeCell {
  pub worked_hours: f64,
  pub waited_hours: f64,
  pub worked_label: String,
  pub waited_label: String,
  /// Tempo mediano entre o agente parar e voltar a trabalhar; `None` sem nenhuma espera respondida.
  pub median_wait_label: Option<String>,
  pub decisions: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentTimeSeries {
  pub label: String,
  /// Uma por semana de `AgentTime::weeks`.
  pub weeks: Vec<AgentTimeCell>,
  pub total: AgentTimeCell,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentTime {
  /// Primeiro dia com períodos (AAAA-MM-DD); `None` se ainda não há nenhum.
  pub since: Option<String>,
  /// Segundas-feiras (AAAA-MM-DD), da mais antiga para a atual.
  pub weeks: Vec<String>,
  /// Todos os projetos juntos.
  pub all: AgentTimeSeries,
  /// Por projeto, do que teve mais trabalho para o que teve menos; "sem projeto" por último.
  pub projects: Vec<AgentTimeSeries>,
}

#[derive(Clone, Default)]
struct Sums {
  worked: i64,
  waited: i64,
  answers: Vec<i64>,
  decisions: usize,
}

impl Sums {
  fn cell(mut self) -> AgentTimeCell {
    self.answers.sort_unstable();
    let n = self.answers.len();
    let median = if n > 0 { Some((self.answers[(n - 1) / 2] + self.answers[n / 2]) / 2) } else { None };
    AgentTimeCell {
      worked_hours: self.worked as f64 / 3600.0,
      waited_hours: self.waited as f64 / 3600.0,
      worked_label: duration_label(self.worked),
      waited_label: duration_label(self.waited),
      median_wait_label: median.map(duration_label),
      decisions: self.decisions,
    }
  }
}

/// `45 s`, `12 min`, `3 h`, `3 h 20 min`.
fn duration_label(seconds: i64) -> String {
  let minutes = (seconds + 30) / 60;
  match (minutes / 60, minutes % 60) {
    (0, 0) => format!("{seconds} s"),
    (0, m) => format!("{m} min"),
    (h, 0) => format!("{h} h"),
    (h, m) => format!("{h} h {m} min"),
  }
}

fn monday(day: NaiveDate) -> NaiveDate {
  day - Duration::days(i64::from(day.weekday().num_days_from_monday()))
}

/// Semanas de um projeto (`None`: sem projeto).
type ByProject = BTreeMap<Option<String>, Vec<Sums>>;

/// Horas por projeto e semana, nas últimas 12. Agentes em paralelo somam.
pub fn agent_time(db: &Database, now: NaiveDateTime) -> Result<AgentTime> {
  let first = monday(now.date()) - Duration::weeks(WEEKS - 1);
  let week_of = |t: NaiveDateTime| usize::try_from((t.date() - first).num_days().div_euclid(7)).ok().filter(|w| *w < WEEKS as usize);
  let mut by_project = ByProject::new();
  let mut sums = |project: &Option<String>, week: usize, add: &dyn Fn(&mut Sums)| {
    add(&mut by_project.entry(project.clone()).or_insert_with(|| vec![Sums::default(); WEEKS as usize])[week]);
  };

  let mut stmt = db.conn().prepare(&format!(
    "SELECT {COLUMNS} FROM agent_periods a LEFT JOIN projects p ON p.uuid = a.project_uuid
      WHERE a.ended_at >= ?1 OR a.next_state IS NULL"
  ))?;
  let start_text = first.and_time(NaiveTime::MIN).format(DATETIME_FORMAT).to_string();
  for period in stmt.query_map(params![start_text], from_row)? {
    let p = period?;
    let (Some(start), Some(end)) = (dates::parse_datetime(&p.started_at), dates::parse_datetime(&p.ended_at)) else { continue };
    let waiting = p.state == WAITING;
    let counted_end = match (waiting, &p.next_state) {
      (false, _) => end,
      (true, Some(_)) => end.min(start + MAX_WAIT),
      (true, None) => now.min(start + MAX_WAIT),
    };
    // Um período que atravessa a virada da semana conta em cada uma a sua parte.
    let mut from = start;
    while from < counted_end {
      let next_week = (monday(from.date()) + Duration::weeks(1)).and_time(NaiveTime::MIN);
      let to = counted_end.min(next_week);
      if let Some(week) = week_of(from) {
        let seconds = (to - from).num_seconds();
        sums(&p.project_name, week, &|s| if waiting { s.waited += seconds } else { s.worked += seconds });
      }
      from = to;
    }
    // A espera respondida entra na semana da resposta, com o tempo inteiro.
    if waiting && p.next_state.as_deref() == Some(WORKING) && let Some(week) = week_of(end) {
      let seconds = (end - start).num_seconds().max(0);
      sums(&p.project_name, week, &|s| s.answers.push(seconds));
    }
  }

  let mut stmt = db.conn().prepare(
    "SELECT p.project_name, d.decided_at FROM decisions d LEFT JOIN projects p ON p.project_id = d.project_id
      WHERE d.state = 'DECIDED' AND d.decided_at IS NOT NULL",
  )?;
  for row in stmt.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)))? {
    let (project, decided_at) = row?;
    if let Some(week) = dates::parse_datetime(&decided_at).and_then(week_of) {
      sums(&project, week, &|s| s.decisions += 1);
    }
  }

  let since: Option<String> = db.conn().query_row("SELECT SUBSTR(MIN(started_at), 1, 10) FROM agent_periods", [], |r| r.get(0))?;
  let mut all = vec![Sums::default(); WEEKS as usize];
  let mut projects = Vec::new();
  for (name, weeks) in by_project {
    for (total, week) in all.iter_mut().zip(&weeks) {
      add(total, week);
    }
    let worked: i64 = weeks.iter().map(|w| w.worked).sum();
    projects.push((name.is_none(), std::cmp::Reverse(worked), series(name.as_deref().unwrap_or("sem projeto"), weeks)));
  }
  projects.sort_by_key(|(none, worked, _)| (*none, *worked));
  Ok(AgentTime {
    since,
    weeks: (0..WEEKS).map(|w| (first + Duration::weeks(w)).to_string()).collect(),
    all: series("Todos", all),
    projects: projects.into_iter().map(|(_, _, series)| series).collect(),
  })
}

fn add(total: &mut Sums, part: &Sums) {
  total.worked += part.worked;
  total.waited += part.waited;
  total.answers.extend(&part.answers);
  total.decisions += part.decisions;
}

fn series(label: &str, weeks: Vec<Sums>) -> AgentTimeSeries {
  let mut total = Sums::default();
  weeks.iter().for_each(|week| add(&mut total, week));
  AgentTimeSeries { label: label.to_string(), weeks: weeks.into_iter().map(Sums::cell).collect(), total: total.cell() }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::decisions::{DecisionKind, DecisionResolution, NewDecision};
  use crate::persistence::{Policy, SessionState};

  fn at(text: &str) -> NaiveDateTime {
    dates::parse_datetime(text).unwrap()
  }

  /// Um sinal de vida num horário escolhido.
  fn ping(db: &Database, session: &str, project: Option<i64>, state: SessionState, now: &str) {
    db.conn().execute(
      "INSERT INTO agent_sessions (session_id, agent, project_id, cwd, state) VALUES (?1, 'codex', ?2, '/x', ?3)
        ON CONFLICT(session_id) DO UPDATE SET state = excluded.state, project_id = excluded.project_id",
      params![session, project, state.as_str()],
    ).unwrap();
    record(db, session, at(now)).unwrap();
  }

  fn periods(db: &Database) -> Vec<(String, String, String, Option<String>)> {
    let mut stmt = db.conn().prepare("SELECT state, started_at, ended_at, next_state FROM agent_periods ORDER BY started_at, rowid").unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(Result::unwrap).collect()
  }

  fn period(state: &str, start: &str, end: &str, next: Option<&str>) -> (String, String, String, Option<String>) {
    (state.into(), start.into(), end.into(), next.map(Into::into))
  }

  use SessionState::{Ended, Waiting, Working};

  #[test]
  fn silence_ends_work_at_the_last_signal() {
    let db = Database::open_in_memory().unwrap();
    for time in ["10:00:00", "10:05:00", "18:00:00"] {
      ping(&db, "s", None, Working, &format!("2026-12-22 {time}"));
    }
    assert_eq!(periods(&db), [
      period("WORKING", "2026-12-22 10:00:00", "2026-12-22 10:05:00", Some("SILENCE")),
      period("WORKING", "2026-12-22 18:00:00", "2026-12-22 18:00:00", None),
    ]);
    let time = agent_time(&db, at("2026-12-22 18:00:00")).unwrap();
    assert_eq!(time.all.total.worked_label, "5 min");
    assert_eq!(time.since.as_deref(), Some("2026-12-22"));

    // Parar depois do silêncio também não conta o silêncio.
    ping(&db, "s", None, Waiting, "2026-12-22 19:00:00");
    assert_eq!(periods(&db)[1], period("WORKING", "2026-12-22 18:00:00", "2026-12-22 18:00:00", Some("SILENCE")));
    assert_eq!(periods(&db)[2], period("WAITING", "2026-12-22 19:00:00", "2026-12-22 19:00:00", None));
  }

  #[test]
  fn the_window_is_inclusive_and_can_come_from_the_project() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    db.set_project_window(project, Some(30)).unwrap();
    for (session, project, second) in [("global", None, "10:10:00"), ("projeto", Some(project), "10:30:00")] {
      ping(&db, session, project, Working, "2026-12-22 10:00:00");
      ping(&db, session, project, Working, &format!("2026-12-22 {second}"));
    }
    assert!(periods(&db).iter().all(|p| p.3.is_none()), "{:?}", periods(&db));
    ping(&db, "global", None, Working, "2026-12-22 10:20:01");
    assert_eq!(periods(&db).iter().filter(|p| p.3.as_deref() == Some("SILENCE")).count(), 1);
  }

  #[test]
  fn waits_end_with_work_or_the_end_of_the_session() {
    let db = Database::open_in_memory().unwrap();
    ping(&db, "s", None, Working, "2026-12-22 10:00:00");
    ping(&db, "s", None, Waiting, "2026-12-22 10:04:00");
    // Stop e depois Notification: a mesma espera.
    ping(&db, "s", None, Waiting, "2026-12-22 10:05:00");
    ping(&db, "s", None, Working, "2026-12-22 10:14:00");
    ping(&db, "s", None, Waiting, "2026-12-22 10:15:00");
    ping(&db, "s", None, Ended, "2026-12-22 11:15:00");
    ping(&db, "s", None, Ended, "2026-12-22 11:16:00");
    assert_eq!(periods(&db), [
      period("WORKING", "2026-12-22 10:00:00", "2026-12-22 10:04:00", Some("WAITING")),
      period("WAITING", "2026-12-22 10:04:00", "2026-12-22 10:14:00", Some("WORKING")),
      period("WORKING", "2026-12-22 10:14:00", "2026-12-22 10:15:00", Some("WAITING")),
      period("WAITING", "2026-12-22 10:15:00", "2026-12-22 11:15:00", Some("ENDED")),
    ]);
    let total = agent_time(&db, at("2026-12-22 12:00:00")).unwrap().all.total;
    assert_eq!((total.worked_label.as_str(), total.waited_label.as_str()), ("5 min", "1 h 10 min"));
    // A espera que terminou com a sessão não foi respondida.
    assert_eq!(total.median_wait_label.as_deref(), Some("10 min"));
  }

  #[test]
  fn long_waits_count_two_hours_but_the_median_uses_all_of_it() {
    let db = Database::open_in_memory().unwrap();
    ping(&db, "a", None, Waiting, "2026-12-21 18:00:00");
    ping(&db, "a", None, Working, "2026-12-22 08:00:00");
    // Aberta: conta até agora, no máximo duas horas.
    ping(&db, "b", None, Waiting, "2026-12-22 08:30:00");
    let at_nine = agent_time(&db, at("2026-12-22 09:00:00")).unwrap().all.total;
    assert_eq!((at_nine.waited_label.as_str(), at_nine.median_wait_label.as_deref()), ("2 h 30 min", Some("14 h")));
    assert_eq!(agent_time(&db, at("2026-12-23 09:00:00")).unwrap().all.total.waited_label, "4 h");
  }

  #[test]
  fn sums_by_project_and_week_with_parallel_agents_and_decisions() {
    let db = Database::open_in_memory().unwrap();
    let arca = db.add_project("arca", Policy::Own).unwrap();
    let site = db.add_project("site", Policy::Own).unwrap();
    // 2026-12-21 é segunda: esta sessão atravessa a virada da semana.
    for (session, project, start, end) in [
      ("1", Some(arca), "2026-12-20 23:55:00", "2026-12-21 00:03:00"),
      ("2", Some(arca), "2026-12-22 10:00:00", "2026-12-22 10:10:00"),
      ("3", Some(arca), "2026-12-22 10:00:00", "2026-12-22 10:10:00"),
      ("4", Some(site), "2026-12-22 10:00:00", "2026-12-22 10:01:00"),
      ("5", None, "2026-12-22 10:00:00", "2026-12-22 10:09:00"),
      ("velha", Some(site), "2026-10-04 23:50:00", "2026-10-04 23:59:00"),
    ] {
      ping(&db, session, project, Working, start);
      ping(&db, session, project, Ended, end);
    }
    let decision = db.create_decision(&NewDecision {
      title: "t", context: None, kind: DecisionKind::Approval, allow_multiple: false, options: vec![],
      project_id: Some(site), task_id: None, created_by: "agent:codex", attachments: vec![],
    }).unwrap();
    let time = |db: &Database| agent_time(db, at("2026-12-22 12:00:00")).unwrap();
    assert_eq!(time(&db).all.total.decisions, 0, "pendente não conta");
    db.resolve_decision(decision, &DecisionResolution { selected_options: vec![], approved: Some(true), notes: None }).unwrap();
    db.conn().execute("UPDATE decisions SET decided_at = '2026-12-14 09:00:00'", []).unwrap();

    let result = time(&db);
    assert_eq!((result.weeks.len(), result.weeks[0].as_str(), result.weeks[11].as_str()), (12, "2026-10-05", "2026-12-21"));
    let labels: Vec<_> = result.projects.iter().map(|p| (p.label.as_str(), p.weeks[10].worked_label.as_str(), p.weeks[11].worked_label.as_str())).collect();
    assert_eq!(labels, [("arca", "5 min", "23 min"), ("site", "0 s", "1 min"), ("sem projeto", "0 s", "9 min")]);
    assert_eq!((result.projects[1].weeks[10].decisions, result.projects[1].weeks[11].decisions), (1, 0));
    assert_eq!((result.all.total.worked_label.as_str(), result.all.total.decisions), ("38 min", 1));
    assert_eq!(result.all.weeks[11].worked_hours, 33.0 / 60.0);
  }

  #[test]
  fn the_median_of_an_even_number_is_the_middle() {
    let cell = |answers: &[i64]| Sums { answers: answers.to_vec(), ..Default::default() }.cell().median_wait_label;
    assert_eq!(cell(&[600, 60]).as_deref(), Some("6 min"));
    assert_eq!(cell(&[600, 60, 120]).as_deref(), Some("2 min"));
    assert_eq!((cell(&[20]).as_deref(), cell(&[])), (Some("20 s"), None));
    assert_eq!((duration_label(3600), duration_label(3599)), ("1 h".to_string(), "1 h".to_string()));
  }

  #[test]
  fn periods_outlive_the_session_and_the_project_and_expire_after_400_days() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    ping(&db, "s", Some(project), Working, "2026-12-22 10:00:00");
    ping(&db, "s", Some(project), Ended, "2026-12-22 10:05:00");
    db.rename_project(project, "arca2").unwrap();
    assert_eq!(agent_time(&db, at("2026-12-22 12:00:00")).unwrap().projects[0].label, "arca2");
    db.delete_project(project).unwrap();
    db.conn().execute("DELETE FROM agent_sessions", []).unwrap();
    let time = agent_time(&db, at("2026-12-22 12:00:00")).unwrap();
    assert_eq!((time.projects[0].label.as_str(), time.projects[0].total.worked_label.as_str()), ("arca2", "5 min"));

    // 400 dias depois de 2026-12-22 é 2028-01-26.
    ping(&db, "nova", None, Working, "2028-01-26 10:05:00");
    assert_eq!(periods(&db).len(), 2);
    ping(&db, "outra", None, Working, "2028-01-26 10:05:01");
    assert_eq!(periods(&db).iter().filter(|p| p.1.starts_with("2026")).count(), 0);
  }

  #[test]
  fn every_way_of_writing_a_session_records_and_a_failure_does_not_stop_it() {
    let db = Database::open_in_memory().unwrap();
    db.touch_session("nao-existe").unwrap();
    assert!(periods(&db).is_empty());
    db.upsert_session("s", "codex", None, "/x", Waiting).unwrap();
    db.touch_session("s").unwrap();
    db.end_session("s").unwrap();
    let states: Vec<_> = periods(&db).into_iter().map(|p| (p.0, p.3.unwrap())).collect();
    assert_eq!(states, [("WAITING".to_string(), "WORKING".to_string()), ("WORKING".to_string(), "ENDED".to_string())]);

    db.conn().execute("DROP TABLE agent_periods", []).unwrap();
    db.upsert_session("s", "codex", None, "/x", Working).unwrap();
    db.touch_session("s").unwrap();
    db.end_session("s").unwrap();
    assert_eq!(db.get_sessions().unwrap()[0].state, Ended);
  }

  #[test]
  fn a_ping_writes_at_most_two_rows_and_repeated_waits_write_nothing() {
    let db = Database::open_in_memory().unwrap();
    let changes = |state, time: &str| {
      let total = || db.conn().query_row("SELECT total_changes()", [], |r| r.get::<_, i64>(0)).unwrap();
      let before = total();
      ping(&db, "s", None, state, &format!("2026-12-22 {time}"));
      total() - before - 1 // a linha da própria sessão
    };
    assert_eq!(changes(Working, "10:00:00"), 1);
    assert_eq!(changes(Working, "10:01:00"), 1);
    assert_eq!(changes(Waiting, "10:02:00"), 2);
    assert_eq!(changes(Waiting, "10:03:00"), 0);
    assert_eq!(changes(Ended, "10:04:00"), 1);
  }

  #[test]
  fn changing_projects_splits_the_period() {
    let db = Database::open_in_memory().unwrap();
    let project = db.add_project("arca", Policy::Own).unwrap();
    ping(&db, "s", None, Working, "2026-12-22 10:00:00");
    ping(&db, "s", Some(project), Working, "2026-12-22 10:02:00");
    ping(&db, "s", Some(project), Ended, "2026-12-22 10:05:00");
    let time = agent_time(&db, at("2026-12-22 12:00:00")).unwrap();
    let labels: Vec<_> = time.projects.iter().map(|p| (p.label.as_str(), p.total.worked_label.as_str())).collect();
    assert_eq!(labels, [("arca", "3 min"), ("sem projeto", "2 min")]);
  }

  #[test]
  fn phones_receive_only_new_or_grown_periods_from_each_pc() {
    let (pc, other_pc, phone) = (Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap(), Database::open_in_memory().unwrap());
    let now = at("2026-12-22 12:00:00");
    let sync = |from: &Database, device: &str| {
      let sent = for_sync(from, latest_end(&phone, device).unwrap().as_deref()).unwrap();
      import(phone.conn(), device, &sent, now).unwrap();
      sent.len()
    };
    ping(&pc, "s", None, Working, "2026-12-22 09:00:00");
    ping(&pc, "s", None, Waiting, "2026-12-22 09:05:00");
    ping(&pc, "t", None, Working, "2026-12-22 09:30:00");
    assert_eq!(sync(&pc, "pc"), 3);
    // O mais recente vai de novo (o corte é inclusivo) e não duplica.
    assert_eq!(sync(&pc, "pc"), 1);
    assert_eq!(periods(&phone).len(), 3);

    // A espera já enviada termina, e o trabalho em aberto cresce.
    ping(&pc, "t", None, Working, "2026-12-22 09:35:00");
    ping(&pc, "s", None, Working, "2026-12-22 09:45:00");
    assert_eq!(sync(&pc, "pc"), 3);
    assert_eq!(periods(&phone), periods(&pc));
    assert_eq!(agent_time(&phone, now).unwrap(), agent_time(&pc, now).unwrap());

    // Outro PC, com períodos mais antigos que os do primeiro, não fica para trás.
    ping(&other_pc, "u", None, Working, "2026-12-22 08:00:00");
    assert_eq!(sync(&other_pc, "outro"), 1);
    assert_eq!(periods(&phone).len(), 5);
    assert!(for_sync(&phone, None).unwrap().is_empty(), "o celular não repassa o que recebeu");
  }
}
