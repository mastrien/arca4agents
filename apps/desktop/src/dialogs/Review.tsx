import { useEffect, useState } from "react";
import { api, ReviewItem } from "../api";
import { Run } from "../app/actions";
import { Dialog } from "../ui/Dialog";
import { AgentChip, ProjectPill } from "../ui/labels";

/** Uma tarefa parada por vez. A lista é a do começo da revisão; o que já foi decidido fica, mesmo parando no meio. */
export function Review({ onClose, run, checkCart }: { onClose: () => void; run: Run; checkCart: (id: number) => Promise<void> }) {
  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [index, setIndex] = useState(0);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void run(async () => setItems(await api.startReview()));
  }, [run]);

  const item = items?.[index];

  function next() {
    setConfirmDelete(false);
    setIndex((i) => i + 1);
  }

  // Só avança se deu certo; o erro aparece no quadro e a tarefa continua aqui.
  async function decide(action: () => Promise<unknown>) {
    setBusy(true);
    let ok = false;
    await run(async () => {
      await action();
      ok = true;
    });
    setBusy(false);
    if (ok) next();
  }

  return (
    <Dialog title="Rever a estante" subtitle={item && items ? `${index + 1} de ${items.length}` : undefined} onClose={onClose}>
      {items && !item && <p className="muted">{items.length === 0 ? "Nada para rever na estante." : "Revisão concluída."}</p>}
      {item && (
        <div className="review">
          <strong className="review-title">{item.task.title}</strong>
          <div className="meta">
            <span>{item.idle_label}</span>
            {item.task.project && <ProjectPill name={item.task.project} />}
            {item.task.due_label && <span className={`due ${item.task.due_state ?? ""}`}>{item.task.due_label}</span>}
            {item.task.agent && <AgentChip agent={item.task.agent} />}
            <span className="mono id">#{item.task.id}</span>
          </div>
          {item.task.notes && <div className="task-notes">{item.task.notes}</div>}
          <div className="dialog-actions">
            {confirmDelete ? (
              <button className="danger" disabled={busy} onClick={() => decide(() => api.deleteTask(item.task.id))}>
                Apagar de vez?
              </button>
            ) : (
              <button disabled={busy} onClick={() => setConfirmDelete(true)}>
                Apagar
              </button>
            )}
            <button disabled={busy} onClick={next}>
              Pular
            </button>
            <button
              disabled={busy}
              onClick={() =>
                decide(async () => {
                  await api.moveTask(item.task.id, "CART");
                  await checkCart(item.task.id);
                })
              }
            >
              Levar ao carrinho
            </button>
            <button className="primary" disabled={busy} onClick={() => decide(() => api.keepOnShelf(item.task.id))}>
              Manter
            </button>
          </div>
        </div>
      )}
    </Dialog>
  );
}
