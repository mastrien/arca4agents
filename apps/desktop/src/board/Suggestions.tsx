import { useState } from "react";
import { api, Board, SuggestionView } from "../api";
import { Run } from "../app/actions";

interface SuggestionsProps {
  board: Board;
  run: Run;
  checkCart: (id: number) => Promise<void>;
}

export function Suggestions({ board, run, checkCart }: SuggestionsProps) {
  return (
    <section className={`panel ${board.suggestions.length === 0 ? "is-empty" : ""}`}>
      <div className="panel-head">
        <h2>Sugestões</h2>
        <span className="count">{board.suggestions.length}</span>
      </div>
      <div className="panel-body">
        {board.suggestions.length === 0 && <p className="muted">Nada esperando você.</p>}
        {board.suggestions.map((s) => (
          <SuggestionCard key={s.id} s={s} run={run} checkCart={checkCart} />
        ))}
      </div>
    </section>
  );
}

/** Tamanho máximo do motivo da rejeição (`MAX_REJECTION_REASON` no núcleo). */
const MAX_REJECTION_REASON = 500;

function SuggestionCard({ s, run, checkCart }: { s: SuggestionView } & Omit<SuggestionsProps, "board">) {
  // "Rejeitar" abre o campo do motivo; o motivo é opcional e o agente o lê em `list_suggestions`.
  const [rejecting, setRejecting] = useState(false);
  const [reason, setReason] = useState("");
  const reject = () => run(() => api.reject(s.id, reason));
  const approve = () =>
    run(async () => {
      await api.approve(s.id);
      if (s.enters_cart) await checkCart(s.task_id);
    });
  return (
    <div className="suggestion">
      <div>
        <strong>{s.agent}</strong> propõe <strong>{s.summary}</strong> #{s.task_id} {s.task_title}
      </div>
      {s.reason && <div className="reason">“{s.reason}”</div>}
      {s.notes && (
        <div>
          <span className="muted small">Notas propostas</span>
          <div className="task-notes">{s.notes}</div>
        </div>
      )}
      {rejecting ? (
        <form
          className="reject-form"
          onSubmit={(e) => {
            e.preventDefault();
            void reject();
          }}
        >
          <label className="muted small" htmlFor={`reject-${s.id}`}>
            Motivo da rejeição (opcional, o agente vê)
          </label>
          <textarea
            id={`reject-${s.id}`}
            autoFocus
            rows={2}
            maxLength={MAX_REJECTION_REASON}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                e.preventDefault();
                void reject();
              } else if (e.key === "Escape") {
                e.stopPropagation();
                setRejecting(false);
              }
            }}
          />
          <div className="actions always">
            <button type="submit" className="danger">
              Rejeitar
            </button>
            <button type="button" onClick={() => setRejecting(false)}>
              Cancelar
            </button>
          </div>
        </form>
      ) : (
        <div className="actions always">
          <button className="primary" onClick={approve}>
            Aprovar
          </button>
          <button onClick={() => setRejecting(true)}>Rejeitar</button>
          <span className="muted small">{s.created_label}</span>
        </div>
      )}
    </div>
  );
}
