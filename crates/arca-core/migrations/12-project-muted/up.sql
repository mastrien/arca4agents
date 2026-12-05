-- Projeto silenciado: some dos seletores e filtros de tarefas (útil para projetos que já
-- terminaram), mas continua no histórico, nas estatísticas e na lista de projetos.
ALTER TABLE projects ADD COLUMN muted INTEGER NOT NULL DEFAULT 0 CHECK(muted IN (0, 1));
