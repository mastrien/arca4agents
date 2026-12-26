use super::*;

#[test]
fn muting_a_project_keeps_its_tasks_and_survives_other_edits() {
  let db = Database::open_in_memory().unwrap();
  let id = add_project(&db, "tcc", "OWN").unwrap();
  add_task(&db, &TaskInput { title: "Revisar".into(), project: Some("tcc".into()), ..Default::default() }).unwrap();
  edit_project(&db, id, &ProjectChanges { muted: Some(true), ..Default::default() }).unwrap();
  let board = board(&db, &BoardFilter::default()).unwrap();
  assert!(board.projects[0].muted);
  assert_eq!(board.cart[0].project.as_deref(), Some("tcc"));
  // Outras mudanças não mexem no silêncio.
  edit_project(&db, id, &ProjectChanges { policy: Some("ALL".into()), ..Default::default() }).unwrap();
  assert!(super::board(&db, &BoardFilter::default()).unwrap().projects[0].muted);
  edit_project(&db, id, &ProjectChanges { muted: Some(false), ..Default::default() }).unwrap();
  assert!(!super::board(&db, &BoardFilter::default()).unwrap().projects[0].muted);
}

#[test]
fn private_projects_inherit_global_default_and_toggle_via_edit() {
  let db = Database::open_in_memory().unwrap();
  assert!(!private_default(&db).unwrap());
  assert!(!board(&db, &BoardFilter::default()).unwrap().private_default);

  let p_pub = add_project(&db, "aberto", "OWN").unwrap();
  assert!(!db.get_project(p_pub).unwrap().private);

  assert!(set_private_default(&db, true).unwrap());
  assert!(private_default(&db).unwrap());
  assert!(board(&db, &BoardFilter::default()).unwrap().private_default);

  // Novo projeto sem override herda private_default = true.
  let p_inherited = add_project(&db, "pessoal", "OWN").unwrap();
  assert!(db.get_project(p_inherited).unwrap().private);

  // Override explícito para público funciona mesmo com private_default = true.
  let p_override = add_project_with_privacy(&db, "publico-explicito", "OWN", Some(false)).unwrap();
  assert!(!db.get_project(p_override).unwrap().private);

  // Edição parcial preserva flag private; edição explícita alterna.
  edit_project(&db, p_inherited, &ProjectChanges { policy: Some("ALL".into()), ..Default::default() }).unwrap();
  assert!(db.get_project(p_inherited).unwrap().private);
  edit_project(&db, p_inherited, &ProjectChanges { private: Some(false), ..Default::default() }).unwrap();
  assert!(!db.get_project(p_inherited).unwrap().private);
}
