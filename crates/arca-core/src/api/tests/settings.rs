use super::*;

#[test]
fn theme_mode_defaults_validates_and_persists() {
  let db = Database::open_in_memory().unwrap();
  assert_eq!(theme_mode(&db).unwrap(), "system");

  assert_eq!(set_theme_mode(&db, "dark").unwrap(), "dark");
  assert_eq!(theme_mode(&db).unwrap(), "dark");

  assert_eq!(set_theme_mode(&db, " LIGHT ").unwrap(), "light");
  assert_eq!(db.get_meta(META_THEME_MODE).unwrap().as_deref(), Some("light"));
  assert_eq!(theme_mode(&db).unwrap(), "light");

  assert!(set_theme_mode(&db, "sepia").is_err());
  assert_eq!(theme_mode(&db).unwrap(), "light");

  db.set_meta(META_THEME_MODE, "corrompido").unwrap();
  assert_eq!(theme_mode(&db).unwrap(), "system");
}
