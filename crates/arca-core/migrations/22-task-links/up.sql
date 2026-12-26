-- Tarefas que bloqueiam outras (ver links.rs). A ligação nunca muda: só nasce e morre. Apagar ou
-- arquivar uma das tarefas a remove. `sync_clock` e triggers como em `suggestions` (migration 05).
CREATE TABLE task_links (
  link_id INTEGER PRIMARY KEY AUTOINCREMENT,
  -- A tarefa bloqueada e a que precisa ser concluída antes.
  task_id INTEGER NOT NULL REFERENCES tasks(task_id) ON DELETE CASCADE,
  blocker_id INTEGER NOT NULL REFERENCES tasks(task_id) ON DELETE CASCADE,
  created_by TEXT NOT NULL,
  created_at DATETIME NOT NULL DEFAULT (DATETIME('now', 'localtime')),
  uuid TEXT,
  sync_clock TEXT,
  CHECK (task_id <> blocker_id)
);

-- Sem índice único no par: dois aparelhos podem criar a mesma ligação sem conexão, e a sincronização
-- fica com a mais antiga (`links::settle`).
CREATE INDEX task_links_task ON task_links(task_id);
CREATE INDEX task_links_blocker ON task_links(blocker_id);
CREATE UNIQUE INDEX task_links_uuid ON task_links(uuid);
CREATE INDEX task_links_sync_clock ON task_links(sync_clock);

CREATE TRIGGER task_links_sync_insert AFTER INSERT ON task_links
FOR EACH ROW WHEN NEW.uuid IS NULL OR NEW.sync_clock IS NULL
BEGIN
  UPDATE task_links SET uuid = COALESCE(NEW.uuid, arca_uuid()), sync_clock = COALESCE(NEW.sync_clock, arca_clock())
  WHERE link_id = NEW.link_id;
END;

CREATE TRIGGER task_links_sync_delete AFTER DELETE ON task_links
FOR EACH ROW WHEN OLD.uuid IS NOT NULL
BEGIN
  INSERT INTO sync_tombstones (entity, uuid, sync_clock) VALUES ('task_link', OLD.uuid, arca_clock())
    ON CONFLICT(entity, uuid) DO UPDATE SET sync_clock = excluded.sync_clock;
END;

-- Diárias e periódicas sempre voltam, então não bloqueiam nada.
CREATE TRIGGER task_links_recurring_blocker AFTER UPDATE OF task_is_daily, repeat_every_days ON tasks
FOR EACH ROW WHEN NEW.task_is_daily = 1 OR NEW.repeat_every_days IS NOT NULL
BEGIN
  DELETE FROM task_links WHERE blocker_id = NEW.task_id;
END;

-- Antes desta versão, o aparelho ignorava as ligações que recebia: a próxima sincronização pede tudo de novo.
UPDATE sync_peers SET last_pulled = '';
