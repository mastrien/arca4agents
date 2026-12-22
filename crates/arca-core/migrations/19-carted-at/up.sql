-- Quando a tarefa saiu da estante. Sem UPDATE em `tasks`: os triggers trocariam `sync_clock` e
-- `updated_at` de todas as linhas, e a cópia do PC poderia vencer edições do celular ainda não enviadas.
ALTER TABLE tasks ADD COLUMN carted_at DATETIME;

-- As que já estavam no carrinho ficam com NULL e contam a partir desta data.
INSERT OR IGNORE INTO app_meta (key, value) VALUES ('carted_at_since', DATE('now', 'localtime'));

-- Busca de novo o que uma versão anterior ignorou (ver a migration 18).
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
