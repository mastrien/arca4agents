use super::*;

#[test]
fn project_name_clash_is_renamed() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  pc.add_project("mestrado", Policy::Own).unwrap();
  phone.add_project("mestrado", Policy::All).unwrap();
  sync(&phone, &pc, &mut Cursors::default());
  let mut names: Vec<_> = pc.get_projects().unwrap().into_iter().map(|p| p.name).collect();
  names.sort();
  assert_eq!(names, vec!["mestrado", "mestrado (2)"]);
}

#[test]
fn muted_project_syncs_and_old_peers_keep_it() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();
  let id = pc.add_project("tcc", Policy::Own).unwrap();
  pc.set_project_muted(id, true).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert!(phone.get_projects().unwrap()[0].muted);

  // Uma versão anterior não manda o campo: a mudança dela entra, o silêncio fica.
  let mut set = changes_since(&pc, "", None, false).unwrap();
  let row = &mut set.projects[0];
  row.muted = None;
  row.agent_policy = "ALL".into();
  row.sync_clock = format!("9{}", row.sync_clock);
  let json = serde_json::to_value(&set).unwrap();
  assert!(json["projects"][0].get("muted").is_none());
  let old: ChangeSet = serde_json::from_value(json).unwrap();
  apply(&phone, &old, false).unwrap();
  let project = phone.get_projects().unwrap().remove(0);
  assert_eq!(project.policy, Policy::All);
  assert!(project.muted);

  // Dessilenciar também viaja.
  let phone_id = project.id;
  phone.set_project_muted(phone_id, false).unwrap();
  sync(&phone, &pc, &mut cursors);
  assert!(!pc.get_projects().unwrap()[0].muted);
}

#[test]
fn private_projects_and_private_default_sync_with_legacy_compat() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();

  let pid = pc.add_project_with_privacy("pessoal", Policy::Own, true).unwrap();
  pc.set_private_by_default(true).unwrap();

  // PC -> phone
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_phone.applied, 2); // 1 project + 1 private_default
  assert!(phone.get_projects().unwrap()[0].private);
  assert!(phone.private_by_default().unwrap());

  // Segunda sincronização sem mudanças não reenvia nada.
  let (s2, c2) = sync(&phone, &pc, &mut cursors);
  assert_eq!((s2.applied, c2.applied), (0, 0));

  // Phone muda ambos -> PC converge (LWW).
  std::thread::sleep(std::time::Duration::from_millis(5));
  let phone_pid = phone.get_projects().unwrap()[0].id;
  phone.set_project_private(phone_pid, false).unwrap();
  phone.set_private_by_default(false).unwrap();
  let (on_pc, _) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_pc.applied, 2);
  assert!(!pc.get_project(pid).unwrap().private);
  assert!(!pc.private_by_default().unwrap());

  // Peer legado (sem campo `private` no JSON) atualizando o projeto preserva `private = true` local.
  pc.set_project_private(pid, true).unwrap();
  let proj_uuid: String = pc.conn().query_row(
    "SELECT uuid FROM projects WHERE project_id = ?1",
    params![pid],
    |r| r.get(0),
  ).unwrap();
  let legacy_proj_json = serde_json::json!({
    "device": "old-phone",
    "cursor": "9999999999999:0001:old-phone",
    "projects": [{
      "uuid": proj_uuid,
      "name": "pessoal-renomeado",
      "agent_policy": "NONE",
      "active_window_minutes": null,
      "created_at": null,
      "sync_clock": "9999999999999:0001:old-phone"
    }],
    "tasks": [],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let legacy_set: ChangeSet = serde_json::from_str(&legacy_proj_json).unwrap();
  assert_eq!(apply(&pc, &legacy_set, false).unwrap().applied, 1);
  let updated = pc.get_project(pid).unwrap();
  assert_eq!(updated.name, "pessoal-renomeado");
  assert!(updated.private, "peer legado não deve apagar flag private local");

  // Relógio mais antigo para private_default é ignorado (skipped).
  let stale_set = ChangeSet {
    device: "old".into(),
    cursor: "0000000000001:0001:old".into(),
    private_default: Some(SyncedBoolSetting {
      value: true,
      sync_clock: "0000000000001:0001:old".into(),
    }),
    ..Default::default()
  };
  let stale_rep = apply(&pc, &stale_set, false).unwrap();
  assert_eq!(stale_rep.skipped, 1);
  assert!(!pc.private_by_default().unwrap());
}

#[test]
fn legacy_phone_upgrade_backfills_private_flag_and_does_not_expose_project() {
  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();

  let pc_pid = pc.add_project_with_privacy("sigilo", Policy::Own, true).unwrap();
  pc.set_project_muted(pc_pid, true).unwrap();
  pc.set_private_by_default(true).unwrap();

  let pc_clock_before: String = pc.conn().query_row(
    "SELECT sync_clock FROM projects WHERE project_id = ?1",
    params![pc_pid],
    |r| r.get(0),
  ).unwrap();

  // 1. Simula sync inicial enquanto o celular ainda rodava versão legada:
  //    descarta `private`, `muted` e `private_default`, mas avança `last_pulled` para o cursor do PC.
  let initial_pull = changes_since(&pc, "", Some(&phone.device_id()), true).unwrap();
  let mut legacy_pull = initial_pull.clone();
  legacy_pull.private_default = None;
  for proj in &mut legacy_pull.projects {
    proj.private = None;
    proj.muted = None;
  }
  apply(&phone, &legacy_pull, true).unwrap();
  save_peer(&phone, &pc.device_id(), "PC", "http://127.0.0.1:1", "tok").unwrap();
  update_peer_cursors(&phone, &pc.device_id(), &initial_pull.cursor, "").unwrap();

  assert!(!phone.get_projects().unwrap()[0].private);
  assert!(!phone.private_by_default().unwrap());

  // 2. Celular atualiza (migration 16 reseta cursores de sync_peers) e sincroniza de novo.
  phone.conn().execute("UPDATE sync_peers SET last_pulled = '', last_pushed = ''", []).unwrap();
  let peer = peers(&phone).unwrap().remove(0);
  let mut cursors = Cursors { pulled: peer.last_pulled, pushed: peer.last_pushed };
  let (_, on_phone) = sync(&phone, &pc, &mut cursors);
  assert_eq!(on_phone.applied, 2, "deve aplicar backfill de project.private e private_default");
  let phone_pid = phone.get_projects().unwrap()[0].id;
  assert!(phone.get_project(phone_pid).unwrap().private);
  assert!(phone.private_by_default().unwrap());

  // O backfill preserva o sync_clock remoto (não dispara projects_sync_update) e converge sem eco.
  let phone_clock_after: String = phone.conn().query_row(
    "SELECT sync_clock FROM projects WHERE project_id = ?1",
    params![phone_pid],
    |r| r.get(0),
  ).unwrap();
  assert_eq!(phone_clock_after, pc_clock_before, "backfill não pode gerar sync_clock local novo");
  let (s_immediate, c_immediate) = sync(&phone, &pc, &mut cursors);
  assert_eq!((s_immediate.applied, c_immediate.applied), (0, 0), "não pode haver eco espúrio após backfill");
  assert!(pc.get_project(pc_pid).unwrap().muted, "backfill não pode sobrescrever muted no PC");

  // 3. Celular edita outro campo do projeto e envia push: o projeto continua privado no PC.
  phone.set_project_policy(phone_pid, Policy::All).unwrap();
  sync(&phone, &pc, &mut cursors);
  let pc_proj = pc.get_project(pc_pid).unwrap();
  assert_eq!(pc_proj.policy, Policy::All);
  assert!(pc_proj.private, "edição no celular após upgrade não pode expor projeto privado no PC");

  // 4. Novo sync sem mudanças converge sem loop.
  let (s_idle, c_idle) = sync(&phone, &pc, &mut cursors);
  assert_eq!((s_idle.applied, c_idle.applied), (0, 0));
}
