-- Trilha de auditoria das ações dos agentes pelo MCP (inclusive as recusadas pela política).
-- Fica só neste aparelho: não entra no sync. Retenção de 90 dias, aplicada ao gravar.
CREATE TABLE agent_actions (
  agent_action_id INTEGER PRIMARY KEY AUTOINCREMENT,
  at DATETIME NOT NULL DEFAULT (DATETIME('now', 'localtime')),
  agent TEXT NOT NULL,
  tool TEXT NOT NULL,
  task_id INTEGER,
  summary TEXT NOT NULL DEFAULT '',
  ok BOOLEAN NOT NULL DEFAULT 1
);
CREATE INDEX idx_agent_actions_at ON agent_actions (at);
CREATE INDEX idx_agent_actions_agent_tool ON agent_actions (agent, tool, at);
