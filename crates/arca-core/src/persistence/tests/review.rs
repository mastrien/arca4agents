use super::*;

#[test]
fn review_lists_idle_shelf_tasks_oldest_first() {
  let db = Database::open_in_memory().unwrap();
  let today = day("2026-12-22");
  let newer = cart_task(&db, "nova", USER, false, None, Status::Shelf);
  let older = cart_task(&db, "velha", "agent:claude", false, None, Status::Shelf);
  let recent = cart_task(&db, "recente", USER, false, None, Status::Shelf);
  set_updated(&db, newer, "2026-11-24 23:59:00");
  set_updated(&db, older, "2026-01-01 10:00:00");
  set_updated(&db, recent, "2026-11-25 00:00:00");
  for (daily, every, status) in [
    (true, None, Status::Shelf),
    (false, Some(3), Status::Shelf),
    (false, None, Status::Cart),
    (false, None, Status::Done),
  ] {
    let id = cart_task(&db, "fora", USER, daily, every, status);
    set_updated(&db, id, "2026-01-01 10:00:00");
  }
  let ids = || db.review_tasks(today).unwrap().iter().map(|t| t.id).collect::<Vec<_>>();
  assert_eq!(ids(), [older, newer], "28 dias entram, 27 não");
  db.set_review_weeks(5).unwrap();
  assert_eq!(ids(), [older]);
  db.set_review_weeks(1).unwrap();
  assert_eq!(ids(), [older, newer, recent]);
  for bad in [0, 53] {
    assert!(db.set_review_weeks(bad).is_err());
  }
  db.set_review_weeks(52).unwrap();
  assert_eq!(db.review_weeks().unwrap(), 52);

  db.set_review_weeks(4).unwrap();
  // Outro aparelho pode mandar `updated_at` nulo: vale a criação.
  db.conn().execute("UPDATE tasks SET updated_at = NULL, created_at = '2026-02-01 10:00:00' WHERE task_id = ?1", params![newer]).unwrap();
  assert_eq!(ids(), [older, newer]);
  db.keep_on_shelf(older).unwrap();
  assert_eq!(ids(), [newer], "manter tira da revisão");
  assert_eq!(db.get_task(older).unwrap().status, Status::Shelf);
  db.change_task_status(newer, Status::Cart).unwrap();
  assert!(db.keep_on_shelf(newer).is_err());
}

#[test]
fn review_notice_waits_a_week_after_a_review_starts() {
  let db = Database::open_in_memory().unwrap();
  let today = day("2026-12-22");
  assert!(db.start_review(today).unwrap().is_empty());
  let id = cart_task(&db, "t", USER, false, None, Status::Shelf);
  set_updated(&db, id, "2026-01-01 10:00:00");
  assert_eq!(db.review_notice(today).unwrap(), 1, "abrir sem nada para rever não conta");
  assert_eq!(db.start_review(today).unwrap().len(), 1);
  assert_eq!(db.review_notice(today).unwrap(), 0);
  assert_eq!(db.review_notice(day("2026-12-29")).unwrap(), 0);
  assert_eq!(db.review_notice(day("2026-12-30")).unwrap(), 1);
  assert_eq!(db.review_notice(day("2026-12-21")).unwrap(), 1, "data no futuro não esconde");
  assert!(is_valid_setting(META_LAST_REVIEW, "2026-12-22") && !is_valid_setting(META_LAST_REVIEW, "ontem"));
  db.keep_on_shelf(id).unwrap();
  assert_eq!(db.review_notice(day("2026-12-30")).unwrap(), 0, "nada para rever");
}
