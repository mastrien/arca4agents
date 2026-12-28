//! Tarefas que bloqueiam outras. É só informação: a bloqueada pode ser movida e concluída.
//!
//! Uma ligação está aberta enquanto a tarefa que bloqueia não for concluída. Nunca há ciclo, nem
//! ligação repetida, nem diária ou periódica bloqueando.

use std::collections::{HashMap, HashSet};

use anyhow::{bail, Result};
use rusqlite::{params, Connection, Transaction, TransactionBehavior};
use serde::Serialize;

use crate::persistence::{Authors, Database, Status, Task, TaskFilter};

/// Tarefa que bloqueia outra.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Blocker {
  pub id: i64,
  pub title: String,
  /// Concluída: não bloqueia mais, a não ser que seja reaberta.
  pub done: bool,
}

/// Ligações de cada tarefa bloqueada, na ordem em que foram criadas.
pub type Blockers = HashMap<i64, Vec<Blocker>>;

/// Recusa de `link_tasks`: `blocker_id` já depende de `task_id`. É um tipo próprio porque o servidor
/// MCP não pode contar isso quando o caminho passa por uma tarefa oculta.
#[derive(Debug)]
pub struct CycleError {
  pub task_id: i64,
  pub blocker_id: i64,
}

impl std::fmt::Display for CycleError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let Self { task_id, blocker_id } = self;
    write!(f, "Tarefa #{blocker_id} já depende de #{task_id}, direta ou indiretamente: a ligação fecharia um ciclo")
  }
}

impl std::error::Error for CycleError {}

impl Database {
  /// `blocker_id` passa a bloquear `task_id`.
  pub fn link_tasks(&self, task_id: i64, blocker_id: i64, created_by: &str) -> Result<()> {
    // IMMEDIATE: outro processo poderia fechar o ciclo entre a checagem e a escrita.
    let tx = Transaction::new_unchecked(self.conn(), TransactionBehavior::Immediate)?;
    self.get_task(task_id)?;
    let blocker = self.get_task(blocker_id)?;
    if task_id == blocker_id {
      bail!("Uma tarefa não pode bloquear a si mesma");
    }
    if is_recurring(&blocker) {
      bail!("Tarefa #{blocker_id} se repete e sempre volta, então não pode bloquear outra");
    }
    let links = pairs(&tx)?;
    if links.contains(&(task_id, blocker_id)) {
      bail!("Tarefa #{task_id} já está bloqueada por #{blocker_id}");
    }
    if reaches(&graph(&links), blocker_id, task_id) {
      return Err(CycleError { task_id, blocker_id }.into());
    }
    tx.execute(
      "INSERT INTO task_links (task_id, blocker_id, created_by) VALUES (?1, ?2, ?3)",
      params![task_id, blocker_id, created_by],
    )?;
    tx.commit()?;
    Ok(())
  }

  pub fn unlink_tasks(&self, task_id: i64, blocker_id: i64) -> Result<()> {
    if self.conn().execute("DELETE FROM task_links WHERE task_id = ?1 AND blocker_id = ?2", params![task_id, blocker_id])? == 0 {
      bail!("Tarefa #{task_id} não está bloqueada por #{blocker_id}");
    }
    Ok(())
  }

  pub fn blockers(&self) -> Result<Blockers> {
    let mut stmt = self.conn().prepare(
      "SELECT l.task_id, b.task_id, b.task_title, b.task_status = 'DONE'
        FROM task_links l JOIN tasks b ON b.task_id = l.blocker_id ORDER BY l.link_id",
    )?;
    let mut out = Blockers::new();
    for row in stmt.query_map([], |r| Ok((r.get(0)?, Blocker { id: r.get(1)?, title: r.get(2)?, done: r.get(3)? })))? {
      let (task_id, blocker) = row?;
      out.entry(task_id).or_default().push(blocker);
    }
    Ok(out)
  }

  /// Tarefas que podem passar a bloquear `task_id`: abertas, que não se repetem, ainda não ligadas a
  /// ela e que não dependem dela.
  pub fn blocker_candidates(&self, task_id: i64) -> Result<Vec<Task>> {
    let links = pairs(self.conn())?;
    let graph = graph(&links);
    Ok(self.get_tasks(TaskFilter { project_id: None, authors: Authors::All })?.into_iter()
      .filter(|t| t.id != task_id && t.status != Status::Done && !is_recurring(t)
        && !links.contains(&(task_id, t.id)) && !reaches(&graph, t.id, task_id))
      .collect())
  }
}

/// `bloqueada por #12, #15`, só com as ligações abertas.
pub fn blocked_label(blockers: &[Blocker]) -> Option<String> {
  let open: Vec<String> = blockers.iter().filter(|b| !b.done).map(|b| format!("#{}", b.id)).collect();
  (!open.is_empty()).then(|| format!("bloqueada por {}", open.join(", ")))
}

fn is_recurring(task: &Task) -> bool {
  task.daily || task.repeat_every_days.is_some()
}

/// Todas as ligações, como (bloqueada, bloqueia).
fn pairs(conn: &Connection) -> Result<Vec<(i64, i64)>> {
  let mut stmt = conn.prepare("SELECT task_id, blocker_id FROM task_links")?;
  let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
  Ok(rows)
}

fn graph(links: &[(i64, i64)]) -> HashMap<i64, Vec<i64>> {
  let mut graph: HashMap<i64, Vec<i64>> = HashMap::new();
  for (task, blocker) in links {
    graph.entry(*task).or_default().push(*blocker);
  }
  graph
}

/// `from` depende de `target` usando só as tarefas `visible`?
pub fn depends_through(blockers: &Blockers, visible: &HashSet<i64>, from: i64, target: i64) -> bool {
  let graph = blockers.iter().filter(|(id, _)| visible.contains(id))
    .map(|(id, list)| (*id, list.iter().map(|b| b.id).filter(|b| visible.contains(b)).collect())).collect();
  reaches(&graph, from, target)
}

/// `from` depende de `target`, seguindo as ligações?
fn reaches(graph: &HashMap<i64, Vec<i64>>, from: i64, target: i64) -> bool {
  let (mut stack, mut seen) = (vec![from], HashSet::new());
  while let Some(id) = stack.pop() {
    if id == target {
      return true;
    }
    if seen.insert(id) {
      stack.extend(graph.get(&id).into_iter().flatten());
    }
  }
  false
}

/// Depois de juntar as ligações de dois aparelhos: refaz o conjunto da mais antiga para a mais nova e
/// descarta as que repetem uma ligação ou fecham um ciclo. Como a ordem é a do relógio, os dois lados
/// descartam as mesmas; a lápide leva o descarte a quem ainda não viu o conflito.
pub(crate) fn settle(conn: &Connection) -> Result<usize> {
  let mut stmt = conn.prepare("SELECT link_id, task_id, blocker_id FROM task_links ORDER BY sync_clock, uuid")?;
  let links = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<(i64, i64, i64)>>>()?;
  let (mut kept, mut removed) = (HashMap::<i64, Vec<i64>>::new(), 0);
  for (id, task, blocker) in links {
    if kept.get(&task).is_some_and(|b| b.contains(&blocker)) || reaches(&kept, blocker, task) {
      removed += conn.execute("DELETE FROM task_links WHERE link_id = ?1", params![id])?;
    } else {
      kept.entry(task).or_default().push(blocker);
    }
  }
  Ok(removed)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::dates;
  use crate::persistence::{NewTask, TaskEdit, USER};
  use crate::sync;

  fn add(db: &Database, title: &str) -> i64 {
    db.add_task(NewTask { title, created_by: USER, ..Default::default() }).unwrap()
  }

  fn db_with(titles: &str) -> (Database, Vec<i64>) {
    let db = Database::open_in_memory().unwrap();
    let ids = titles.chars().map(|c| add(&db, &c.to_string())).collect();
    (db, ids)
  }

  /// "AB": B bloqueia A. Pelos títulos, porque os ids mudam de um aparelho para o outro.
  fn links(db: &Database) -> Vec<String> {
    let mut stmt = db.conn().prepare(
      "SELECT t.task_title || b.task_title FROM task_links l JOIN tasks t ON t.task_id = l.task_id
        JOIN tasks b ON b.task_id = l.blocker_id ORDER BY 1",
    ).unwrap();
    stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
  }

  fn link(db: &Database, pair: &str) -> Result<()> {
    let id = |c: char| db.conn().query_row("SELECT task_id FROM tasks WHERE task_title = ?1", params![c.to_string()], |r| r.get(0)).unwrap();
    let (task, blocker) = (id(pair.chars().next().unwrap()), id(pair.chars().nth(1).unwrap()));
    db.link_tasks(task, blocker, USER)
  }

  fn label(db: &Database, id: i64) -> Option<String> {
    blocked_label(&db.blockers().unwrap().remove(&id).unwrap_or_default())
  }

  #[test]
  fn done_releases_and_reopening_blocks_again() {
    let (db, ids) = db_with("ABC");
    link(&db, "AB").unwrap();
    link(&db, "AC").unwrap();
    assert_eq!(label(&db, ids[0]).unwrap(), format!("bloqueada por #{}, #{}", ids[1], ids[2]));
    assert_eq!(label(&db, ids[1]), None);
    db.change_task_status(ids[1], Status::Done).unwrap();
    assert_eq!(label(&db, ids[0]).unwrap(), format!("bloqueada por #{}", ids[2]));
    db.change_task_status(ids[2], Status::Done).unwrap();
    assert_eq!(label(&db, ids[0]), None);
    db.change_task_status(ids[1], Status::Shelf).unwrap();
    assert_eq!(label(&db, ids[0]).unwrap(), format!("bloqueada por #{}", ids[1]));
    // Só informação: a bloqueada também pode ser concluída.
    db.change_task_status(ids[0], Status::Done).unwrap();
  }

  #[test]
  fn invalid_links_have_clear_errors() {
    let (db, ids) = db_with("ABCD");
    let error = |pair: &str| link(&db, pair).unwrap_err().to_string();
    assert_eq!(error("AA"), "Uma tarefa não pode bloquear a si mesma");
    link(&db, "AB").unwrap();
    assert!(error("AB").contains("já está bloqueada"));
    assert!(error("BA").contains("ciclo"));
    link(&db, "BC").unwrap();
    assert!(error("CA").contains("ciclo"));
    // Dois caminhos até a mesma tarefa não são um ciclo.
    link(&db, "AC").unwrap();
    assert_eq!(links(&db), ["AB", "AC", "BC"]);
    assert!(db.link_tasks(ids[0], 99, USER).unwrap_err().to_string().contains("#99"));
    assert!(db.link_tasks(99, ids[0], USER).unwrap_err().to_string().contains("#99"));

    db.unlink_tasks(ids[0], ids[1]).unwrap();
    assert!(db.unlink_tasks(ids[0], ids[1]).unwrap_err().to_string().contains("não está bloqueada"));
    assert_eq!(links(&db), ["AC", "BC"]);
  }

  #[test]
  fn recurring_tasks_do_not_block() {
    let (db, ids) = db_with("ABCD");
    let edit = |id, daily, days| db.edit_task(id, TaskEdit { daily, repeat_every_days: days, ..Default::default() }).unwrap();
    edit(ids[1], Some(true), None);
    assert!(link(&db, "AB").unwrap_err().to_string().contains("se repete"));
    edit(ids[2], None, Some(Some(7)));
    assert!(link(&db, "AC").unwrap_err().to_string().contains("se repete"));
    // Mas podem ser bloqueadas.
    link(&db, "BD").unwrap();
    link(&db, "CD").unwrap();
    // Passar a se repetir solta as que ela bloqueava; uma edição qualquer, não.
    edit(ids[3], Some(false), None);
    assert_eq!(links(&db), ["BD", "CD"]);
    link(&db, "DA").unwrap();
    edit(ids[3], None, Some(Some(7)));
    assert_eq!(links(&db), ["DA"]);
    edit(ids[0], Some(true), None);
    assert!(links(&db).is_empty());
  }

  #[test]
  fn deleting_or_archiving_either_task_removes_the_link() {
    let (db, ids) = db_with("ABCDE");
    for pair in ["AB", "BC", "DE"] {
      link(&db, pair).unwrap();
    }
    db.delete_task(ids[1]).unwrap();
    assert_eq!(links(&db), ["DE"]);
    db.change_task_status(ids[4], Status::Done).unwrap();
    db.archive_done_before(dates::today() + chrono::Duration::days(1)).unwrap();
    assert!(links(&db).is_empty());
    assert_eq!(db.conn().query_row("SELECT COUNT(*) FROM sync_tombstones WHERE entity = 'task_link'", [], |r| r.get::<_, i64>(0)).unwrap(), 3);
  }

  #[test]
  fn candidates_exclude_what_cannot_block() {
    let (db, ids) = db_with("ABCDEF");
    link(&db, "AB").unwrap();
    link(&db, "CA").unwrap();
    db.change_task_status(ids[3], Status::Done).unwrap();
    db.edit_task(ids[4], TaskEdit { daily: Some(true), ..Default::default() }).unwrap();
    let titles: Vec<String> = db.blocker_candidates(ids[0]).unwrap().into_iter().map(|t| t.title).collect();
    assert_eq!(titles, ["F"]);
  }

  // ---------- Sincronização ----------

  /// Um aparelho (`client`) que sincroniza com um servidor, com os cursores dele.
  #[derive(Default)]
  struct Cursors { pulled: String, pushed: String }

  fn sync(client: &Database, server: &Database, cursors: &mut Cursors) -> sync::ApplyReport {
    let push = sync::changes_since(client, &cursors.pushed, Some(&server.device_id()), false).unwrap();
    sync::apply(server, &push, false).unwrap();
    cursors.pushed = push.cursor;
    let pull = sync::changes_since(server, &cursors.pulled, Some(&client.device_id()), true).unwrap();
    let report = sync::apply(client, &pull, true).unwrap();
    cursors.pulled = pull.cursor;
    report
  }

  /// PC e celular com as mesmas tarefas.
  fn pair_with(titles: &str) -> (Database, Database, Cursors) {
    let (pc, _) = db_with(titles);
    let (phone, mut cursors) = (Database::open_in_memory().unwrap(), Cursors::default());
    sync(&phone, &pc, &mut cursors);
    (pc, phone, cursors)
  }

  #[test]
  fn links_and_their_removal_sync_both_ways() {
    let (pc, phone, mut cursors) = pair_with("ABC");
    link(&pc, "AB").unwrap();
    link(&phone, "BC").unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!((links(&pc), links(&phone)), (vec!["AB".into(), "BC".into()], vec!["AB".into(), "BC".into()]));

    pc.conn().execute("DELETE FROM task_links WHERE task_id = (SELECT task_id FROM tasks WHERE task_title = 'B')", []).unwrap();
    sync(&phone, &pc, &mut cursors);
    assert_eq!((links(&pc), links(&phone)), (vec!["AB".to_string()], vec!["AB".to_string()]));

    // Reaplicar tudo não muda nada, nem ressuscita a removida.
    let all = sync::changes_since(&pc, "", None, true).unwrap();
    assert_eq!(all.task_links.len(), 1);
    assert_eq!(sync::apply(&phone, &all, true).unwrap().applied, 0);
    assert_eq!(links(&phone), ["AB"]);
    phone.conn().execute("DELETE FROM task_links", []).unwrap();
    assert_eq!(sync::apply(&phone, &all, true).unwrap().applied, 0);
    assert!(links(&phone).is_empty(), "removida aqui depois de enviada");
  }

  #[test]
  fn opposite_links_made_offline_converge_without_a_cycle() {
    // O ciclo pode fechar com duas ou mais ligações, e a mais nova pode estar de qualquer lado.
    for (on_pc, on_phone, expected) in [
      (vec!["AB"], vec!["BA"], vec!["AB"]),
      (vec!["AB", "BC"], vec!["CD", "DA"], vec!["AB", "BC", "CD"]),
      (vec!["AB"], vec!["AB"], vec!["AB"]),
    ] {
      for phone_first in [false, true] {
        let (pc, phone, mut cursors) = pair_with("ABCD");
        let (first, second) = if phone_first { (&phone, &pc) } else { (&pc, &phone) };
        on_pc.iter().for_each(|p| link(first, p).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(5));
        on_phone.iter().for_each(|p| link(second, p).unwrap());
        for _ in 0..3 {
          sync(&phone, &pc, &mut cursors);
        }
        assert_eq!(links(&pc), expected, "PC, celular primeiro: {phone_first}");
        assert_eq!(links(&phone), expected, "celular, celular primeiro: {phone_first}");
        assert!(sync::changes_since(&phone, &cursors.pushed, Some(&pc.device_id()), false).unwrap().is_empty());
      }
    }
  }

  #[test]
  fn three_devices_converge_whatever_the_order() {
    let (pc, a, mut ca) = pair_with("ABC");
    let (b, mut cb) = (Database::open_in_memory().unwrap(), Cursors::default());
    sync(&b, &pc, &mut cb);
    for (db, pair) in [(&pc, "AB"), (&a, "BC"), (&b, "CA")] {
      link(db, pair).unwrap();
      std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // A mais nova chega primeiro.
    sync(&b, &pc, &mut cb);
    for _ in 0..3 {
      sync(&a, &pc, &mut ca);
      sync(&b, &pc, &mut cb);
    }
    assert_eq!(links(&pc), ["AB", "BC"]);
    assert_eq!((links(&a), links(&b)), (links(&pc), links(&pc)));
  }

  #[test]
  fn a_blocker_that_became_recurring_elsewhere_loses_the_link_on_both_sides() {
    for recurring_on_phone in [false, true] {
      let (pc, phone, mut cursors) = pair_with("AB");
      let (editor, linker) = if recurring_on_phone { (&phone, &pc) } else { (&pc, &phone) };
      editor.conn().execute("UPDATE tasks SET task_is_daily = 1 WHERE task_title = 'B'", []).unwrap();
      link(linker, "AB").unwrap();
      sync(&phone, &pc, &mut cursors);
      assert!(links(&phone).is_empty(), "{recurring_on_phone}");
      // Nem por um instante: o PC não pode mostrar uma diária bloqueando até a próxima sincronização.
      assert!(links(&pc).is_empty(), "{recurring_on_phone}");
      sync(&phone, &pc, &mut cursors);
      assert!(links(&pc).is_empty() && links(&phone).is_empty(), "{recurring_on_phone}");
    }
  }

  #[test]
  fn a_link_to_a_task_deleted_elsewhere_disappears() {
    let (pc, phone, mut cursors) = pair_with("AB");
    pc.conn().execute("DELETE FROM tasks WHERE task_title = 'B'", []).unwrap();
    link(&phone, "AB").unwrap();
    for _ in 0..2 {
      sync(&phone, &pc, &mut cursors);
    }
    assert!(links(&pc).is_empty() && links(&phone).is_empty());
  }

  #[test]
  fn old_peers_ignore_links_and_send_none() {
    let (pc, ids) = db_with("AB");
    let without = serde_json::to_value(sync::changes_since(&pc, "", None, false).unwrap()).unwrap();
    assert!(without.get("task_links").is_none());
    pc.link_tasks(ids[0], ids[1], USER).unwrap();
    let set = sync::changes_since(&pc, "", None, false).unwrap();
    assert!(!sync::ChangeSet { task_links: set.task_links.clone(), ..Default::default() }.is_empty());
    // O conjunto de uma versão anterior não traz o campo, e as ligações daqui ficam.
    let old: sync::ChangeSet = serde_json::from_value(without).unwrap();
    sync::apply(&pc, &old, false).unwrap();
    assert_eq!(links(&pc), ["AB"]);
  }
}
