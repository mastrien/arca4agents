-- Projeto privado: completamente invisível e inacessível via MCP.
ALTER TABLE projects ADD COLUMN private INTEGER NOT NULL DEFAULT 0 CHECK(private IN (0, 1));
