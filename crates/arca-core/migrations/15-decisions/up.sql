-- Módulo de tomada de decisão: pedidos assíncronos de decisão com alternativas ou aprovação,
-- anotações do usuário e anexos (diagramas Mermaid ou imagens até 5 MB).
CREATE TABLE decisions (
  decision_id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT NOT NULL,
  context TEXT,
  kind TEXT NOT NULL DEFAULT 'ALTERNATIVES',
  allow_multiple INTEGER NOT NULL DEFAULT 0,
  options_json TEXT NOT NULL DEFAULT '[]',
  state TEXT NOT NULL DEFAULT 'PENDING',
  selected_options_json TEXT,
  approved INTEGER,
  notes TEXT,
  project_id INTEGER REFERENCES projects(project_id) ON DELETE SET NULL,
  task_id INTEGER REFERENCES tasks(task_id) ON DELETE SET NULL,
  created_by TEXT NOT NULL,
  created_at DATETIME DEFAULT (DATETIME('now', 'localtime')),
  updated_at DATETIME DEFAULT (DATETIME('now', 'localtime')),
  decided_at DATETIME,
  uuid TEXT,
  sync_clock TEXT
);

CREATE UNIQUE INDEX decisions_uuid ON decisions(uuid);
CREATE INDEX decisions_sync_clock ON decisions(sync_clock);
CREATE INDEX decisions_state ON decisions(state);

CREATE TRIGGER decisions_sync_insert AFTER INSERT ON decisions
FOR EACH ROW WHEN NEW.uuid IS NULL OR NEW.sync_clock IS NULL
BEGIN
  UPDATE decisions SET uuid = COALESCE(NEW.uuid, arca_uuid()), sync_clock = COALESCE(NEW.sync_clock, arca_clock())
  WHERE decision_id = NEW.decision_id;
END;

CREATE TRIGGER decisions_sync_update AFTER UPDATE ON decisions
FOR EACH ROW WHEN NEW.sync_clock IS OLD.sync_clock
BEGIN
  UPDATE decisions SET sync_clock = arca_clock() WHERE decision_id = NEW.decision_id;
END;

CREATE TRIGGER decisions_sync_delete AFTER DELETE ON decisions
FOR EACH ROW WHEN OLD.uuid IS NOT NULL
BEGIN
  INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('decision', OLD.uuid, arca_clock())
    ON CONFLICT(entity, uuid) DO UPDATE SET sync_clock = excluded.sync_clock;
END;

CREATE TABLE decision_attachments (
  attachment_id INTEGER PRIMARY KEY AUTOINCREMENT,
  decision_id INTEGER NOT NULL REFERENCES decisions(decision_id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  label TEXT,
  mime_type TEXT,
  content_text TEXT,
  content_blob BLOB,
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at DATETIME DEFAULT (DATETIME('now', 'localtime')),
  uuid TEXT,
  sync_clock TEXT
);

CREATE UNIQUE INDEX decision_attachments_uuid ON decision_attachments(uuid);
CREATE INDEX decision_attachments_sync_clock ON decision_attachments(sync_clock);
CREATE INDEX decision_attachments_decision ON decision_attachments(decision_id);

CREATE TRIGGER decision_attachments_sync_insert AFTER INSERT ON decision_attachments
FOR EACH ROW WHEN NEW.uuid IS NULL OR NEW.sync_clock IS NULL
BEGIN
  UPDATE decision_attachments SET uuid = COALESCE(NEW.uuid, arca_uuid()), sync_clock = COALESCE(NEW.sync_clock, arca_clock())
  WHERE attachment_id = NEW.attachment_id;
END;

CREATE TRIGGER decision_attachments_sync_update AFTER UPDATE ON decision_attachments
FOR EACH ROW WHEN NEW.sync_clock IS OLD.sync_clock
BEGIN
  UPDATE decision_attachments SET sync_clock = arca_clock() WHERE attachment_id = NEW.attachment_id;
END;

CREATE TRIGGER decision_attachments_sync_delete AFTER DELETE ON decision_attachments
FOR EACH ROW WHEN OLD.uuid IS NOT NULL
BEGIN
  INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('decision_attachment', OLD.uuid, arca_clock())
    ON CONFLICT(entity, uuid) DO UPDATE SET sync_clock = excluded.sync_clock;
END;

-- Força uma sincronização completa ao atualizar para incluir decisões já criadas no par.
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
