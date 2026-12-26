use super::*;

#[test]
fn deleting_project_keeps_tasks() {
  let db = Database::open_in_memory().unwrap();
  let project = db.add_project("arca", Policy::Own).unwrap();
  db.link_folder(project, "c:/root_lab/arca").unwrap();
  let id = db.add_task(NewTask {
    title: "x", daily: false, status: Status::Shelf, due_date: None, project_id: Some(project), created_by: USER, ..Default::default()
  }).unwrap();

  db.delete_project(project).unwrap();
  assert_eq!(db.get_task(id).unwrap().project_id, None);
  assert!(db.get_folders().unwrap().is_empty());
}

#[test]
fn resolves_project_by_most_specific_folder() {
  let db = Database::open_in_memory().unwrap();
  let lab = db.add_project("lab", Policy::Own).unwrap();
  let arca = db.add_project("arca", Policy::All).unwrap();
  db.link_folder(lab, "c:/root_lab").unwrap();
  db.link_folder(arca, "c:/root_lab/arca4agents").unwrap();

  assert_eq!(db.project_for_path("c:/root_lab/arca4agents/src").unwrap(), Some(arca));
  assert_eq!(db.project_for_path("c:/root_lab/outro").unwrap(), Some(lab));
  assert_eq!(db.project_for_path("d:/x").unwrap(), None);

  assert!(!db.link_folder(arca, "c:/root_lab/arca4agents").unwrap());
  assert!(db.link_folder(lab, "c:/root_lab/arca4agents").is_err());
}

#[test]
fn project_private_and_global_default_round_trip() {
  let db = Database::open_in_memory().unwrap();
  assert!(!db.private_by_default().unwrap());
  assert_eq!(db.private_by_default_with_clock().unwrap(), (false, None));

  let pub_id = db.add_project("publico", Policy::Own).unwrap();
  let priv_id = db.add_project_with_privacy("sigilo", Policy::All, true).unwrap();
  assert!(!db.get_project(pub_id).unwrap().private);
  assert!(db.get_project(priv_id).unwrap().private);
  assert!(!db.is_project_private(Some(pub_id)).unwrap());
  assert!(db.is_project_private(Some(priv_id)).unwrap());
  assert!(!db.is_project_private(None).unwrap());

  let t_pub = db.add_task(NewTask { title: "A", project_id: Some(pub_id), created_by: USER, ..Default::default() }).unwrap();
  let t_priv = db.add_task(NewTask { title: "B", project_id: Some(priv_id), created_by: USER, ..Default::default() }).unwrap();
  let t_none = db.add_task(NewTask { title: "C", project_id: None, created_by: USER, ..Default::default() }).unwrap();
  assert!(!db.get_task(t_pub).unwrap().project_private);
  assert!(db.get_task(t_priv).unwrap().project_private);
  assert!(!db.get_task(t_none).unwrap().project_private);

  db.set_project_private(pub_id, true).unwrap();
  assert!(db.get_task(t_pub).unwrap().project_private);
  db.set_project_private(pub_id, false).unwrap();
  assert!(!db.get_task(t_pub).unwrap().project_private);

  db.set_private_by_default(true).unwrap();
  let (enabled, clock1) = db.private_by_default_with_clock().unwrap();
  assert!(enabled);
  assert!(clock1.is_some());
  db.set_private_by_default(false).unwrap();
  let (enabled2, clock2) = db.private_by_default_with_clock().unwrap();
  assert!(!enabled2);
  assert!(clock2 > clock1);
}
