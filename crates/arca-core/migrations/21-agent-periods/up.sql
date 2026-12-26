-- Períodos de trabalho e de espera das sessões de agentes, para os gráficos (ver periods.rs).
-- Não dependem da sessão nem do projeto: sobrevivem à limpeza de um e ao apagamento do outro. Por
-- isso guardam o nome do projeto, além do uuid.
-- `ended_at` é o último sinal; `next_state` é NULL enquanto o período está aberto e depois diz o que
-- veio: WORKING, WAITING, ENDED ou SILENCE (o agente parou de dar sinal).
-- `device` é o PC de onde o período veio; vazio nos deste aparelho.
CREATE TABLE agent_periods (
  uuid TEXT PRIMARY KEY,
  device TEXT NOT NULL DEFAULT '',
  session_id TEXT NOT NULL,
  agent TEXT NOT NULL,
  project_uuid TEXT,
  project_name TEXT,
  state TEXT NOT NULL CHECK (state IN ('WORKING', 'WAITING')),
  started_at DATETIME NOT NULL,
  ended_at DATETIME NOT NULL,
  next_state TEXT
);

CREATE INDEX agent_periods_open ON agent_periods(session_id) WHERE next_state IS NULL;
CREATE INDEX agent_periods_end ON agent_periods(device, ended_at);

-- O projeto apagado fica com o último nome que teve.
CREATE TRIGGER agent_periods_project_deleted BEFORE DELETE ON projects BEGIN
  UPDATE agent_periods SET project_name = OLD.project_name WHERE project_uuid = OLD.uuid;
END;
