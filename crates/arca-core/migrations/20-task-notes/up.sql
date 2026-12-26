-- NULL: este aparelho nunca viu notas nesta tarefa. Vazio: o usuário apagou as notas. A diferença
-- importa na sincronização (ver `TaskRow::notes`).
ALTER TABLE tasks ADD COLUMN notes TEXT;
ALTER TABLE task_history ADD COLUMN task_history_notes TEXT;

-- Busca de novo o que uma versão anterior ignorou (ver a migration 18).
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
