-- Quando cada mudança de outro aparelho chegou a este. `sync_clock` diz quando ela foi feita, e uma
-- mudança feita sem conexão pode chegar depois de um cursor que já passou dela (ver `changes_since`).
CREATE TABLE sync_arrivals (
  sync_clock TEXT PRIMARY KEY,
  -- Relógio deste aparelho.
  arrived_at TEXT NOT NULL
) WITHOUT ROWID;
CREATE INDEX sync_arrivals_arrived_at ON sync_arrivals(arrived_at);

-- `arca_clock()` lê o maior relógio de cada tabela, e só esta não tinha índice.
CREATE INDEX sync_tombstones_sync_clock ON sync_tombstones(sync_clock);

-- O que pode ter se perdido até aqui: tudo conta como recém-chegado e vai mais uma vez a cada aparelho,
-- que descarta o que já tem.
INSERT INTO sync_arrivals (sync_clock, arrived_at)
  SELECT c, (SELECT arca_clock()) FROM (
    SELECT sync_clock AS c FROM projects UNION SELECT sync_clock FROM tasks
    UNION SELECT sync_clock FROM task_history UNION SELECT sync_clock FROM suggestions
    UNION SELECT sync_clock FROM birthdays UNION SELECT sync_clock FROM tracked_dates
    UNION SELECT sync_clock FROM decisions UNION SELECT sync_clock FROM decision_attachments
    UNION SELECT sync_clock FROM task_links UNION SELECT sync_clock FROM sync_tombstones
    -- Relógios das configurações.
    UNION SELECT value FROM app_meta WHERE key LIKE '%\_clock' ESCAPE '\'
  ) WHERE c IS NOT NULL;
