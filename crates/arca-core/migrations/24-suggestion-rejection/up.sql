-- Motivo opcional que o usuário escreve ao rejeitar uma sugestão; o agente lê em `list_suggestions`.
ALTER TABLE suggestions ADD COLUMN rejection_reason TEXT;

-- Busca de novo o que uma versão anterior ignorou (ver a migration 18).
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
