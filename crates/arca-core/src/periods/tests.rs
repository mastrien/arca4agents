use super::*;
use super::agent_time::{Sums, duration_label};
use crate::decisions::{DecisionKind, DecisionResolution, NewDecision};
use crate::persistence::{Policy, SessionState};

use SessionState::{Ended, Waiting, Working};

use crate::dates;
use crate::persistence::Database;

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
fn a_question_refused_at_once_is_not_an_answer() {
  let db = Database::open_in_memory().unwrap();
  // Um cliente que recusa a pergunta sozinho: a espera começa e termina no mesmo segundo.
  ping(&db, "s", None, Working, "2026-12-14 10:00:00");
  ping(&db, "s", None, Waiting, "2026-12-14 10:01:00");
  ping(&db, "s", None, Working, "2026-12-14 10:01:00");
  ping(&db, "s", None, Waiting, "2026-12-14 10:02:00");
  ping(&db, "s", None, Working, "2026-12-14 10:12:00");
  assert_eq!(agent_time(&db, at("2026-12-14 11:00:00")).unwrap().all.total.median_wait_label.as_deref(), Some("10 min"));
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
