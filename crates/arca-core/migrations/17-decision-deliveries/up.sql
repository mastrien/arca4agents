-- Respostas de decisão já entregues a cada sessão de agente pelo `arca context`. Fica só neste
-- aparelho: não sincroniza. `decided_at` faz uma resposta editada sair de novo. Sem chave para
-- `agent_sessions`, porque o hook do `context` pode rodar antes do `ping` que cria a sessão.
CREATE TABLE decision_deliveries (
  session_id TEXT NOT NULL,
  decision_id INTEGER NOT NULL REFERENCES decisions(decision_id) ON DELETE CASCADE,
  decided_at TEXT NOT NULL,
  delivered_at DATETIME NOT NULL DEFAULT (DATETIME('now', 'localtime')),
  PRIMARY KEY (session_id, decision_id)
);
