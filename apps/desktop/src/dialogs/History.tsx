import { useEffect, useState } from "react";
import { api, HistoryView } from "../api";
import { Dialog } from "../ui/Dialog";
import { AgentChip, ProjectPill } from "../ui/labels";

const HISTORY_PAGE = 20;

export function History({ onClose }: { onClose: () => void }) {
  const [entries, setEntries] = useState<HistoryView[] | null>(null);
  const [page, setPage] = useState(0);
  useEffect(() => {
    api.history().then(setEntries);
  }, []);

  const pages = entries ? Math.max(1, Math.ceil(entries.length / HISTORY_PAGE)) : 1;
  const shown = entries?.slice(page * HISTORY_PAGE, (page + 1) * HISTORY_PAGE);

  return (
    <Dialog title="Histórico" subtitle={entries?.length ? `${entries.length} concluídas` : undefined} onClose={onClose} wide>
      {!entries && <p className="muted">Carregando…</p>}
      {entries?.length === 0 && <p className="muted">Nada concluído ainda.</p>}
      <div className="history">
        {shown?.map((h) => (
          <div key={h.id} className="history-row">
            <span className="mono muted small" title={h.date}>
              {h.date.slice(0, 10).split("-").reverse().join("/")}
            </span>
            <span className="history-title">
              {h.title}
              {h.project && <ProjectPill name={h.project} />}
              {h.notes && (
                <details className="history-notes">
                  <summary className="muted small">Notas</summary>
                  <div className="task-notes">{h.notes}</div>
                </details>
              )}
            </span>
            <span className="meta">
              {h.daily && <span className="meta-daily">diária</span>}
              {!h.daily && h.repeat_every_days && <span className="meta-daily">a cada {h.repeat_every_days} dias</span>}
              {h.agent && <AgentChip agent={h.agent} />}
            </span>
          </div>
        ))}
      </div>
      {entries && pages > 1 && (
        <nav className="pager" aria-label="Páginas do histórico">
          <button className="small" disabled={page === 0} onClick={() => setPage(0)} aria-label="Primeira página">
            «
          </button>
          <button className="small" disabled={page === 0} onClick={() => setPage(page - 1)}>
            ‹ Anterior
          </button>
          <span className="muted small mono">
            {page * HISTORY_PAGE + 1}–{Math.min((page + 1) * HISTORY_PAGE, entries.length)} de {entries.length}
          </span>
          <button className="small" disabled={page >= pages - 1} onClick={() => setPage(page + 1)}>
            Próxima ›
          </button>
          <button className="small" disabled={page >= pages - 1} onClick={() => setPage(pages - 1)} aria-label="Última página">
            »
          </button>
        </nav>
      )}
    </Dialog>
  );
}
