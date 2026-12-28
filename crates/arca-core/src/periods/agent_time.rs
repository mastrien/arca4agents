//! As contas dos gráficos: horas por projeto e semana.

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::params;
use serde::Serialize;
use std::collections::BTreeMap;

use crate::dates;
use crate::dates::DATETIME_FORMAT;
use crate::persistence::Database;
use super::{COLUMNS, Period, WAITING, WORKING, from_row};

/// Quanto uma espera conta, no máximo, no total de horas (ela pode atravessar a noite).
const MAX_WAIT: Duration = Duration::hours(2);

/// Semanas mostradas, contando a atual.
const WEEKS: i64 = 12;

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
pub(super) struct Sums {
  pub(super) worked: i64,
  pub(super) waited: i64,
  pub(super) answers: Vec<i64>,
  pub(super) decisions: usize,
}

impl Sums {
  pub(super) fn cell(mut self) -> AgentTimeCell {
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
pub(super) fn duration_label(seconds: i64) -> String {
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

/// Somas por projeto (`None`: sem projeto) e semana, nas últimas `WEEKS`.
struct WeeklySums {
  first: NaiveDate,
  by_project: BTreeMap<Option<String>, Vec<Sums>>,
}

impl WeeklySums {
  fn new(today: NaiveDate) -> Self {
    Self { first: monday(today) - Duration::weeks(WEEKS - 1), by_project: BTreeMap::new() }
  }

  /// Soma na semana de `at`; fora das semanas mostradas, não faz nada.
  fn update(&mut self, project: &Option<String>, at: NaiveDateTime, change: impl Fn(&mut Sums)) {
    let week = usize::try_from((at.date() - self.first).num_days().div_euclid(7)).ok().filter(|w| *w < WEEKS as usize);
    let Some(week) = week else { return };
    change(&mut self.by_project.entry(project.clone()).or_insert_with(|| vec![Sums::default(); WEEKS as usize])[week]);
  }

  fn add_periods(&mut self, db: &Database, now: NaiveDateTime) -> Result<()> {
    let mut stmt = db.conn().prepare(&format!(
      "SELECT {COLUMNS} FROM agent_periods a LEFT JOIN projects p ON p.uuid = a.project_uuid
        WHERE a.ended_at >= ?1 OR a.next_state IS NULL"
    ))?;
    let start_text = self.first.and_time(NaiveTime::MIN).format(DATETIME_FORMAT).to_string();
    for period in stmt.query_map(params![start_text], from_row)? {
      self.add_period(&period?, now);
    }
    Ok(())
  }

  fn add_period(&mut self, p: &Period, now: NaiveDateTime) {
    let (Some(start), Some(end)) = (dates::parse_datetime(&p.started_at), dates::parse_datetime(&p.ended_at)) else { return };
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
      let seconds = (to - from).num_seconds();
      self.update(&p.project_name, from, |s| if waiting { s.waited += seconds } else { s.worked += seconds });
      from = to;
    }
    // A espera respondida entra na semana da resposta, com o tempo inteiro.
    if waiting && p.next_state.as_deref() == Some(WORKING) {
      let seconds = (end - start).num_seconds().max(0);
      // Sem nem um segundo, ninguém respondeu: o cliente recusou a pergunta sozinho.
      if seconds > 0 {
        self.update(&p.project_name, end, |s| s.answers.push(seconds));
      }
    }
  }

  fn add_decisions(&mut self, db: &Database) -> Result<()> {
    let mut stmt = db.conn().prepare(
      "SELECT p.project_name, d.decided_at FROM decisions d LEFT JOIN projects p ON p.project_id = d.project_id
        WHERE d.state = 'DECIDED' AND d.decided_at IS NOT NULL",
    )?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)))? {
      let (project, decided_at) = row?;
      if let Some(at) = dates::parse_datetime(&decided_at) {
        self.update(&project, at, |s| s.decisions += 1);
      }
    }
    Ok(())
  }
}

/// Horas por projeto e semana, nas últimas 12. Agentes em paralelo somam.
pub fn agent_time(db: &Database, now: NaiveDateTime) -> Result<AgentTime> {
  let mut sums = WeeklySums::new(now.date());
  sums.add_periods(db, now)?;
  sums.add_decisions(db)?;
  let WeeklySums { first, by_project } = sums;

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
