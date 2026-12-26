use super::*;

#[test]
fn dates_overview_and_board_upcoming_combine_sources() {
  let db = Database::open_in_memory().unwrap();
  add_project(&db, "arca", "OWN").unwrap();
  let today = dates::today();

  let overdue_date = (today - chrono::Duration::days(2)).format(dates::DATE_FORMAT).to_string();
  let overdue_id = add_tracked_date(&db, &TrackedDateInput {
    title: "Entrega atrasada".into(),
    date: overdue_date,
    project: Some("arca".into()),
    note: Some("falar com cliente".into()),
  }).unwrap();
  add_tracked_date(&db, &TrackedDateInput {
    title: "Dentista".into(),
    date: "+5d".into(),
    ..Default::default()
  }).unwrap();
  let distant_id = add_tracked_date(&db, &TrackedDateInput {
    title: "Viagem".into(),
    date: "+20d".into(),
    ..Default::default()
  }).unwrap();

  add_task(&db, &TaskInput { title: "Subir build".into(), due: Some("+2d".into()), ..Default::default() }).unwrap();
  let done_task = add_task(&db, &TaskInput { title: "Já foi".into(), due: Some("+1d".into()), ..Default::default() }).unwrap();
  move_task(&db, done_task, "DONE").unwrap();

  let bday_date = today + chrono::Duration::days(3);
  let birth_year = if bday_date.month() == 2 && bday_date.day() == 29 { 1996 } else { bday_date.year() - 30 };
  let bday_id = add_birthday(&db, &BirthdayInput {
    name: "Ana".into(),
    group: None,
    month: bday_date.month(),
    day: bday_date.day(),
    year: Some(birth_year),
    note: Some("chocolate".into()),
  }).unwrap();
  assert_eq!(birthdays(&db).unwrap()[0].group, DEFAULT_BIRTHDAY_GROUP);
  edit_birthday(&db, bday_id, &BirthdayChanges { group: Some("Família".into()), ..Default::default() }).unwrap();
  let bdays = birthdays(&db).unwrap();
  assert_eq!(bdays.len(), 1);
  assert_eq!(bdays[0].group, "Família");
  assert_eq!(bdays[0].turning_age, Some((bday_date.year() - birth_year) as u32));

  assert!(edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(-5), ..Default::default() }).is_err());
  assert_eq!(db.get_birthday(bday_id).unwrap().year, Some(birth_year));
  edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(0), ..Default::default() }).unwrap();
  assert_eq!(db.get_birthday(bday_id).unwrap().year, None);
  edit_birthday(&db, bday_id, &BirthdayChanges { year: Some(birth_year), ..Default::default() }).unwrap();

  let overview = dates_overview(&db, None).unwrap();
  let kinds: Vec<(UpcomingKind, &str)> = overview.upcoming.iter().map(|i| (i.kind, i.title.as_str())).collect();
  assert_eq!(kinds, vec![
    (UpcomingKind::Event, "Entrega atrasada"),
    (UpcomingKind::Task, "Subir build"),
    (UpcomingKind::Birthday, "Ana"),
    (UpcomingKind::Event, "Dentista"),
    (UpcomingKind::Event, "Viagem"),
  ]);
  assert_eq!(overview.upcoming[0].due_state, DueState::Overdue);
  assert_eq!(overview.upcoming[0].project.as_deref(), Some("arca"));
  assert_eq!(overview.upcoming[2].group.as_deref(), Some("Família"));

  let b = board(&db, &BoardFilter::default()).unwrap();
  let soon_titles: Vec<&str> = b.upcoming_soon.iter().map(|i| i.title.as_str()).collect();
  assert_eq!(soon_titles, vec!["Entrega atrasada", "Subir build", "Ana", "Dentista"]);
  assert_eq!(b.upcoming_soon[0].due_state, DueState::Overdue);

  edit_tracked_date(&db, overdue_id, &TrackedDateChanges {
    title: Some("Entrega remarcada".into()),
    project: Some(String::new()),
    note: Some(String::new()),
    ..Default::default()
  }).unwrap();
  let edited = db.get_tracked_date(overdue_id).unwrap();
  assert_eq!((edited.title.as_str(), edited.project_id, edited.note), ("Entrega remarcada", None, None));

  delete_tracked_date(&db, overdue_id).unwrap();
  delete_tracked_date(&db, distant_id).unwrap();
  let b = board(&db, &BoardFilter::default()).unwrap();
  let soon_titles: Vec<&str> = b.upcoming_soon.iter().map(|i| i.title.as_str()).collect();
  assert_eq!(soon_titles, vec!["Subir build", "Ana", "Dentista"]);
}
