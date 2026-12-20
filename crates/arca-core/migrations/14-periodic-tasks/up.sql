-- Tarefas periódicas: intervalo configurável em dias e data âncora escolhida pelo usuário.
-- Todas as colunas aceitam NULL para manter compatibilidade com versões anteriores.
ALTER TABLE tasks ADD COLUMN repeat_every_days INTEGER CHECK(repeat_every_days IS NULL OR repeat_every_days >= 2);
ALTER TABLE tasks ADD COLUMN repeat_anchor DATE;
ALTER TABLE task_history ADD COLUMN task_history_repeat_every_days INTEGER;
