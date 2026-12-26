use super::*;

#[test]
fn periodic_task_syncs_clears_and_preserves_for_legacy_peer() {
  use chrono::NaiveDate;

  let pc = Database::open_in_memory().unwrap();
  let phone = Database::open_in_memory().unwrap();
  let mut cursors = Cursors::default();

  let anchor = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
  let id = pc.add_task(NewTask {
    title: "Trocar filtro",
    status: Status::Cart,
    due_date: Some(anchor),
    created_by: USER,
    repeat_every_days: Some(15),
    repeat_anchor: Some(anchor),
    ..Default::default()
  }).unwrap();
  let task_uuid = uuid_of(&pc, id);

  // PC -> celular leva intervalo e âncora.
  sync(&phone, &pc, &mut cursors);
  let on_phone = phone.get_tasks(Default::default()).unwrap().remove(0);
  assert_eq!(on_phone.repeat_every_days, Some(15));
  assert_eq!(on_phone.repeat_anchor, Some(anchor));

  // Payload legado (sem os campos novos) com relógio mais novo preserva a periodicidade local.
  let legacy_json = serde_json::json!({
    "device": "old-pc",
    "cursor": "9999999999999:0001:old-pc",
    "projects": [],
    "tasks": [{
      "uuid": task_uuid,
      "title": "Trocar filtro (editado antigo)",
      "status": "CART",
      "daily": false,
      "created_at": null,
      "updated_at": null,
      "due_date": "2026-12-22",
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "9999999999999:0001:old-pc"
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let legacy_set: ChangeSet = serde_json::from_str(&legacy_json).unwrap();
  assert_eq!(apply(&phone, &legacy_set, false).unwrap().applied, 1);
  let preserved = phone.get_task(on_phone.id).unwrap();
  assert_eq!(preserved.title, "Trocar filtro (editado antigo)");
  assert_eq!(preserved.repeat_every_days, Some(15));
  assert_eq!(preserved.repeat_anchor, Some(anchor));

  // Dispositivo novo limpando periodicidade (null explícito) propaga a limpeza.
  let clear_json = serde_json::json!({
    "device": "new-pc",
    "cursor": "9999999999999:0002:new-pc",
    "projects": [],
    "tasks": [{
      "uuid": task_uuid,
      "title": "Trocar filtro (única)",
      "status": "CART",
      "daily": false,
      "created_at": null,
      "updated_at": null,
      "due_date": null,
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "9999999999999:0002:new-pc",
      "repeat_every_days": null,
      "repeat_anchor": null
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let clear_set: ChangeSet = serde_json::from_str(&clear_json).unwrap();
  assert_eq!(apply(&phone, &clear_set, false).unwrap().applied, 1);
  let cleared = phone.get_task(on_phone.id).unwrap();
  assert_eq!(cleared.repeat_every_days, None);
  assert_eq!(cleared.repeat_anchor, None);

  // Valor inválido de intervalo vindo do sync é ignorado sem gravar lixo.
  let bad_json = serde_json::json!({
    "device": "bad-pc",
    "cursor": "9999999999999:0003:bad-pc",
    "projects": [],
    "tasks": [{
      "uuid": "t-bad-repeat",
      "title": "Inválida",
      "status": "CART",
      "daily": false,
      "created_at": null,
      "updated_at": null,
      "due_date": null,
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "9999999999999:0003:bad-pc",
      "repeat_every_days": 1,
      "repeat_anchor": null
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let bad_set: ChangeSet = serde_json::from_str(&bad_json).unwrap();
  let report = apply(&phone, &bad_set, false).unwrap();
  assert_eq!(report.skipped, 1);

  // Tarefa simultaneamente diária e periódica vinda do sync também é ignorada.
  let conflict_json = serde_json::json!({
    "device": "bad-pc",
    "cursor": "9999999999999:0004:bad-pc",
    "projects": [],
    "tasks": [{
      "uuid": "t-conflict-repeat",
      "title": "Conflito",
      "status": "CART",
      "daily": true,
      "created_at": null,
      "updated_at": null,
      "due_date": null,
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "9999999999999:0004:bad-pc",
      "repeat_every_days": 7,
      "repeat_anchor": "2026-12-22"
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let conflict_set: ChangeSet = serde_json::from_str(&conflict_json).unwrap();
  let report = apply(&phone, &conflict_set, false).unwrap();
  assert_eq!(report.skipped, 1);

  // Peer legado (sem campos novos) marcando uma tarefa periódica como daily=true limpa periodicidade
  // para não deixar o banco em estado inconsistente (daily=true + repeat_every_days=Some).
  let legacy_daily_id = pc.add_task(NewTask {
    title: "Era periódica",
    status: Status::Cart,
    due_date: Some(anchor),
    created_by: USER,
    repeat_every_days: Some(15),
    repeat_anchor: Some(anchor),
    ..Default::default()
  }).unwrap();
  let legacy_daily_uuid = uuid_of(&pc, legacy_daily_id);
  let legacy_daily_json = serde_json::json!({
    "device": "old-pc",
    "cursor": "9999999999999:0005:old-pc",
    "projects": [],
    "tasks": [{
      "uuid": legacy_daily_uuid,
      "title": "Virou diária no legado",
      "status": "CART",
      "daily": true,
      "created_at": null,
      "updated_at": null,
      "due_date": "2026-12-22",
      "done_at": null,
      "project_uuid": null,
      "created_by": "user",
      "sync_clock": "9999999999999:0005:old-pc"
    }],
    "history": [],
    "suggestions": [],
    "tombstones": [],
    "sessions": []
  }).to_string();
  let legacy_daily_set: ChangeSet = serde_json::from_str(&legacy_daily_json).unwrap();
  assert_eq!(apply(&pc, &legacy_daily_set, false).unwrap().applied, 1);
  let converted = pc.get_task(legacy_daily_id).unwrap();
  assert!(converted.daily);
  assert_eq!(converted.repeat_every_days, None);
  assert_eq!(converted.repeat_anchor, None);
  // Edição posterior continua funcionando e o resync para outro peer novo aplica normalmente.
  pc.edit_task(legacy_daily_id, TaskEdit { title: Some("Editada após legado"), ..Default::default() }).unwrap();
  let mut other_cursors = Cursors::default();
  let third = Database::open_in_memory().unwrap();
  let (_, on_third) = sync(&third, &pc, &mut other_cursors);
  assert!(on_third.applied >= 1);
  let on_third_task = third.get_tasks(Default::default()).unwrap().into_iter().find(|t| t.uuid == legacy_daily_uuid).unwrap();
  assert!(on_third_task.daily);
  assert_eq!(on_third_task.repeat_every_days, None);
}
