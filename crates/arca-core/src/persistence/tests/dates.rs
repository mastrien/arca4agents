use super::*;

#[test]
fn birthday_crud_works() {
  let db = Database::open_in_memory().unwrap();
  let id = db.add_birthday(NewBirthday {
    name: "Ana",
    group: "Família",
    month: 3,
    day: 15,
    year: Some(1995),
    note: Some("gosta de livros"),
  }).unwrap();

  let b = db.get_birthday(id).unwrap();
  assert_eq!(b.name, "Ana");
  assert_eq!(b.group, "Família");
  assert_eq!((b.month, b.day, b.year), (3, 15, Some(1995)));
  assert_eq!(b.note.as_deref(), Some("gosta de livros"));

  db.edit_birthday(id, BirthdayEdit {
    group: Some("Amigos"),
    year: Some(None),
    note: Some(None),
    ..Default::default()
  }).unwrap();
  let b = db.get_birthday(id).unwrap();
  assert_eq!(b.group, "Amigos");
  assert_eq!(b.year, None);
  assert_eq!(b.note, None);
  assert_eq!(db.get_birthdays().unwrap().len(), 1);

  db.delete_birthday(id).unwrap();
  assert!(db.get_birthday(id).is_err());
  assert!(db.get_birthdays().unwrap().is_empty());
}

#[test]
fn tracked_date_crud_works() {
  let db = Database::open_in_memory().unwrap();
  let proj = db.add_project("viagem", Policy::Own).unwrap();
  let id = db.add_tracked_date(NewTrackedDate {
    title: "Renovar passaporte",
    target_date: d("2026-12-10"),
    project_id: Some(proj),
    note: Some("agendar cedo"),
  }).unwrap();

  let item = db.get_tracked_date(id).unwrap();
  assert_eq!(item.title, "Renovar passaporte");
  assert_eq!(item.target_date, d("2026-12-10"));
  assert_eq!(item.project_id, Some(proj));
  assert_eq!(item.project_name.as_deref(), Some("viagem"));
  assert_eq!(item.note.as_deref(), Some("agendar cedo"));
  assert_eq!(db.get_tracked_dates(Some(proj)).unwrap().len(), 1);

  db.edit_tracked_date(id, TrackedDateEdit {
    title: Some("Passaporte"),
    target_date: Some(d("2026-12-15")),
    project_id: Some(None),
    note: Some(None),
  }).unwrap();
  let item = db.get_tracked_date(id).unwrap();
  assert_eq!(item.title, "Passaporte");
  assert_eq!(item.target_date, d("2026-12-15"));
  assert_eq!(item.project_id, None);
  assert_eq!(item.note, None);
  assert!(db.get_tracked_dates(Some(proj)).unwrap().is_empty());
  assert_eq!(db.get_tracked_dates(None).unwrap().len(), 1);

  db.delete_tracked_date(id).unwrap();
  assert!(db.get_tracked_date(id).is_err());
  assert!(db.get_tracked_dates(None).unwrap().is_empty());
}
