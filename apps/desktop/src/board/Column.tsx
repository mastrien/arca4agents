import { useState } from "react";
import { Board, Status, TaskView } from "../api";
import { MoveTask, Run } from "../app/actions";
import { Card, DoneRow } from "./Card";

export function Column({ kind, title, hint, status, tasks, usage, run, moveTask, onEdit, showProject }: { kind: string; title: string; hint: string; status: Status; tasks: TaskView[]; usage?: Pick<Board, "cart_count" | "cart_limit">; run: Run; moveTask: MoveTask; onEdit: (task: TaskView) => void; showProject: boolean }) {
  const [over, setOver] = useState(false);
  const limit = usage?.cart_limit ?? null;
  const count = usage?.cart_count ?? 0;
  return (
    <div
      className={`column ${kind} ${over ? "over" : ""}`}
      onDragOver={(e) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        const id = Number(e.dataTransfer.getData("text/arca-task"));
        const from = e.dataTransfer.getData("text/arca-status");
        if (id && from !== status) void moveTask(id, status);
      }}
    >
      <div className="column-head">
        <h2>{title}</h2>
        {limit === null ? (
          <span className="count">{tasks.length}</span>
        ) : (
          <span className={`count ${count > limit ? "over-limit" : ""}`} title={`${count} tarefas suas no carrinho inteiro, limite de ${limit}. Diárias e periódicas não contam.`}>
            {count}/{limit}
          </span>
        )}
        <span className="hint">{hint}</span>
      </div>
      {/* A lista cresce até o espaço disponível e depois rola; o cabeçalho fica fixo. */}
      <div className="column-body">
        {tasks.length === 0 && <div className="empty">vazio</div>}
        {tasks.map((task) =>
          status === "DONE" ? (
            <DoneRow key={task.id} task={task} moveTask={moveTask} showProject={showProject} />
          ) : (
            <Card key={task.id} task={task} run={run} moveTask={moveTask} onEdit={onEdit} showProject={showProject} />
          ),
        )}
      </div>
    </div>
  );
}
