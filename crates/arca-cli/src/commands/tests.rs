use super::*;

use crate::dates;
use super::review::review_with;
use super::tasks::{Place, in_place, resolve};
use crate::persistence::{Database, NewTask, Status, TaskFilter, TaskSort, USER};

#[test]
fn positions_follow_the_user_view() {
  let db = Database::open_in_memory().unwrap();
  for (title, status, by) in [
    ("a", Status::Cart, USER), ("agente", Status::Cart, "agent:x"), ("b", Status::Shelf, USER), ("c", Status::Cart, USER),
  ] {
    db.add_task(NewTask { title, daily: false, status, due_date: None, project_id: None, created_by: by, ..Default::default() }).unwrap();
  }
  assert_eq!(resolve(&db, Target::Position(1), Place::Cart, None).unwrap().title, "c");
  assert_eq!(resolve(&db, Target::Position(0), Place::Shelf, None).unwrap().title, "b");
  assert!(resolve(&db, Target::Position(2), Place::Cart, None).is_err());
}

/// `done N`, `take N` e `put-back N` agem na tarefa que o `list` mostra na posição N.
#[test]
fn positions_match_the_list_in_every_sort() {
  for (sort, cart, shelf) in [
    (TaskSort::Oldest, ["diária", "feita", "y", "z", "x"], ["n", "m"]),
    (TaskSort::Newest, ["diária", "x", "y", "z", "feita"], ["m", "n"]),
    (TaskSort::Due, ["diária", "z", "x", "y", "feita"], ["n", "m"]),
  ] {
    let db = Database::open_in_memory().unwrap();
    db.set_task_sort(sort).unwrap();
    for (title, status, day, due, daily) in [
      ("x", Status::Cart, 9, Some("2026-12-30"), false),
      ("y", Status::Cart, 5, None, false),
      ("z", Status::Cart, 5, Some("2026-12-24"), false),
      ("feita", Status::Done, 1, None, false),
      ("diária", Status::Cart, 7, None, true),
      ("m", Status::Shelf, 8, None, false),
      ("n", Status::Shelf, 2, Some("2027-01-01"), false),
    ] {
      let id = db.add_task(NewTask { title, daily, status, created_by: USER, ..Default::default() }).unwrap();
      db.conn().execute("UPDATE tasks SET created_at = ?1, due_date = ?2 WHERE task_id = ?3",
        (format!("2026-12-{day:02} 09:00:00"), due, id)).unwrap();
    }
    let listed = |place| {
      let tasks = db.get_tasks_sorted(TaskFilter::default()).unwrap();
      tasks.into_iter().filter(|t| in_place(t, place)).map(|t| t.title).collect::<Vec<_>>()
    };
    assert_eq!(listed(Place::Cart), cart, "{sort:?}");
    assert_eq!(listed(Place::Shelf), shelf, "{sort:?}");
    let status = |title: &str| {
      db.get_tasks(TaskFilter::default()).unwrap().into_iter().find(|t| t.title == title).unwrap().status
    };
    take(&db, Target::Position(1), None).unwrap();
    assert_eq!((status(shelf[1]), status(shelf[0])), (Status::Cart, Status::Shelf), "{sort:?}");
    let now = listed(Place::Cart);
    putback(&db, Target::Position(2), None).unwrap();
    assert_eq!(status(&now[2]), Status::Shelf, "{sort:?}");
    let now = listed(Place::Cart);
    done(&db, Target::Position(1), None).unwrap();
    assert_eq!(status(&now[1]), Status::Done, "{sort:?}");
  }
}

#[test]
fn review_applies_each_answer_and_can_stop_halfway() {
  let db = Database::open_in_memory().unwrap();
  let ids: Vec<i64> = ["manter", "carrinho", "apagar", "desistir de apagar", "sair", "não vista"].into_iter()
    .map(|title| db.add_task(NewTask { title, status: Status::Shelf, created_by: USER, ..Default::default() }).unwrap())
    .collect();
  db.conn().execute("UPDATE tasks SET updated_at = '2020-01-01 10:00:00'", []).unwrap();
  // "x" não é resposta: pergunta de novo. Depois de "sair", o "m" do fim não vale para ninguém.
  review_with(&db, &mut "x\nm\nc\na\ns\na\nn\np\ns\nm\n".as_bytes()).unwrap();
  let left: Vec<i64> = db.review_tasks(dates::today()).unwrap().iter().map(|t| t.id).collect();
  assert_eq!(left, [ids[3], ids[4], ids[5]]);
  assert_eq!(db.get_task(ids[1]).unwrap().status, Status::Cart);
  assert!(db.get_task(ids[2]).is_err());

  // Entrada acaba no meio, inclusive na confirmação: nada é apagado.
  review_with(&db, &mut "a\n".as_bytes()).unwrap();
  assert!(db.get_task(ids[3]).is_ok());
}
