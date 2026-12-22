-- Um par pode ter sincronizado, antes de atualizar, com outro que já mandava `settings`: o campo foi
-- ignorado, mas o cursor avançou. Zerar os cursores faz a próxima sincronização buscar as configurações.
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
