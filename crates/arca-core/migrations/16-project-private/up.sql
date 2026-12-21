-- Projeto privado: completamente invisível e inacessível via MCP.
ALTER TABLE projects ADD COLUMN private INTEGER NOT NULL DEFAULT 0 CHECK(private IN (0, 1));

-- Re-sincroniza pares antigos após a atualização para recuperar `private` e `private_by_default`.
UPDATE sync_peers SET last_pulled = '', last_pushed = '';
