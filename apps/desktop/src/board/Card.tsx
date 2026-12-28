import { useState } from "react";
import { api, TaskView } from "../api";
import { MoveTask, Run } from "../app/actions";
import { Icon, IconName } from "../ui/icons";
import { AgentChip, ProjectTag } from "../ui/labels";

function dragProps(task: TaskView) {
  return {
    draggable: true,
    onDragStart: (e: React.DragEvent) => {
      e.dataTransfer.setData("text/arca-task", String(task.id));
      e.dataTransfer.setData("text/arca-status", task.status);
    },
  };
}

function StreakBadge({ streak }: { streak: number }) {
  const active = streak > 0;
  const label = active
    ? `Sequência de ${streak} ${streak === 1 ? "dia" : "dias"}`
    : "Sem sequência ativa";
  return (
    <span className={`meta-streak ${active ? "is-active" : ""}`} title={label} aria-label={label}>
      <Icon name="flame" size={12} />
      <span>{streak}</span>
    </span>
  );
}

/** Ação com texto, que num cartão estreito vira só o ícone. */
function ActionButton({ icon, label, danger, ...events }: { icon: IconName; label: string; danger?: boolean; onClick: () => void; onMouseLeave?: () => void; onBlur?: () => void }) {
  return (
    <button className={danger ? "danger" : `action-${icon}`} aria-label={label} title={label} {...events}>
      <Icon name={icon} size={14} />
      <span>{label}</span>
    </button>
  );
}

export function Card({ task, run, moveTask, onEdit, showProject }: { task: TaskView; run: Run; moveTask: MoveTask; onEdit: (task: TaskView) => void; showProject: boolean }) {
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [expiredOpen, setExpiredOpen] = useState(false);
  const working = task.working_agents.length > 0;

  return (
    <article className={`card ${working ? "working" : ""}`} {...dragProps(task)} onDoubleClick={() => onEdit(task)}>
      <div className="card-title">
        {task.position !== null && <span className="position">{task.position}</span>}
        <span>{task.title}</span>
      </div>
      {/* Fora dos metadados: as ações do cartão os cobrem quando o mouse está em cima. */}
      {task.expired_label && (
        <div className="expired">
          <button type="button" className="expired-mark" aria-expanded={expiredOpen} onClick={() => setExpiredOpen((open) => !open)}>
            <Icon name="clock" size={12} />
            {task.expired_label}
          </button>
          {expiredOpen && (
            <>
              <button type="button" onClick={() => moveTask(task.id, "DONE")}>
                Concluir
              </button>
              <button type="button" onClick={() => moveTask(task.id, "SHELF")}>
                Devolver à estante
              </button>
              <button
                type="button"
                title="Recomeça a contagem"
                onClick={() => {
                  setExpiredOpen(false);
                  void run(() => api.keepTask(task.id));
                }}
              >
                Mais dias
              </button>
            </>
          )}
        </div>
      )}
      <div className="meta">
        {showProject && task.project && <ProjectTag name={task.project} />}
        {task.daily && (
          <>
            <span className="meta-daily">
              <Icon name="repeat" size={12} />
              diária
            </span>
            <StreakBadge streak={task.streak} />
          </>
        )}
        {!task.daily && task.repeat_label && (
          <span className="meta-daily">
            <Icon name="repeat" size={12} />
            {task.repeat_label}
          </span>
        )}
        {task.blocked_label && (
          <span className="meta-age" title={task.blockers.filter((b) => !b.done).map((b) => `#${b.id} ${b.title}`).join("\n")}>
            <Icon name="lock" size={12} />
            {task.blocked_label}
          </span>
        )}
        {task.due_label && <span className={`due ${task.due_state ?? ""}`}>{task.due_label}</span>}
        {task.age_label && (
          <span className="meta-age" title={`Criada em ${task.created_label}`}>
            <Icon name="clock" size={12} />
            {task.age_label}
          </span>
        )}
        {task.notes && (
          <span className="meta-age" role="img" aria-label="Tem notas" title="Tem notas">
            <Icon name="note" size={12} />
          </span>
        )}
        {task.agent && <AgentChip agent={task.agent} />}
        <span className="mono id">#{task.id}</span>
      </div>
      {working && (
        <div className="working-strip">
          <span className="dot" />
          <span>
            <strong>{task.working_agents.join(", ")}</strong> trabalhando nisto
          </span>
        </div>
      )}
      {/* Num cartão estreito, o CSS troca textos por ícones e abre espaço para "Apagar?": sempre uma linha só. */}
      <div className={`actions ${confirmDelete ? "confirming" : ""}`}>
        {task.status === "SHELF" && (
          <button aria-label="→ carrinho" title="Levar ao carrinho" onClick={() => moveTask(task.id, "CART")}>
            →<span className="move-label"> carrinho</span>
          </button>
        )}
        {task.status === "CART" && <button onClick={() => moveTask(task.id, "SHELF")}>← estante</button>}
        <button className="primary" onClick={() => moveTask(task.id, "DONE")}>
          Concluir
        </button>
        <ActionButton icon="edit" label="Editar" onClick={() => onEdit(task)} />
        {/* Um botão só para os dois passos: trocá-lo por outro tiraria o foco de quem usa o teclado. */}
        <ActionButton
          icon="trash"
          label={confirmDelete ? "Apagar?" : "Apagar"}
          danger={confirmDelete}
          onClick={() => (confirmDelete ? run(() => api.deleteTask(task.id)) : setConfirmDelete(true))}
          onMouseLeave={() => setConfirmDelete(false)}
          onBlur={() => setConfirmDelete(false)}
        />
      </div>
    </article>
  );
}

export function DoneRow({ task, moveTask, showProject }: { task: TaskView; moveTask: MoveTask; showProject: boolean }) {
  const details = [
    showProject ? task.project : null,
    task.daily
      ? "diária · volta amanhã"
      : task.repeat_label
        ? `${task.repeat_label}${task.next_repeat_date ? ` · próxima em ${task.next_repeat_date}` : ""}`
        : null,
    task.agent ? `por ${task.agent}` : null,
    task.done_time,
  ].filter(Boolean);
  return (
    <article className="done-row" {...dragProps(task)}>
      <span className="check">
        <Icon name="check" size={16} />
      </span>
      <div className="done-text">
        <span>{task.title}</span>
        {(details.length > 0 || task.daily) && (
          <span className="muted small done-meta">
            {details.length > 0 && <span>{details.join(" · ")}</span>}
            {task.daily && <StreakBadge streak={task.streak} />}
          </span>
        )}
      </div>
      <button className="reopen" onClick={() => moveTask(task.id, "CART")} title="Voltar ao carrinho">
        reabrir
      </button>
    </article>
  );
}
