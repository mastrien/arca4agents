import { DecisionSummaryView } from "../api";
import { ProjectMeta, StatePill } from "./labels";

interface DecisionListProps {
  decisions: DecisionSummaryView[];
  selectedId: number | null;
  loading: boolean;
  onlyPending: boolean;
  onSelect: (id: number) => void;
}

export function DecisionList({ decisions, selectedId, loading, onlyPending, onSelect }: DecisionListProps) {
  return (
    <aside className="decisions-list" aria-label="Lista de decisões">
      {loading ? (
        <p className="muted small decisions-empty">Carregando decisões…</p>
      ) : decisions.length === 0 ? (
        <p className="muted small decisions-empty">
          {onlyPending
            ? "Tudo em dia! Nenhum agente está esperando uma decisão agora."
            : "Nenhuma decisão encontrada para este filtro."}
        </p>
      ) : (
        decisions.map((item) => (
          <button
            key={item.id}
            type="button"
            className={`decision-list-item ${selectedId === item.id ? "active" : ""} state-${item.state.toLowerCase()}`}
            onClick={() => onSelect(item.id)}
          >
            <div className="decision-list-top">
              <StatePill state={item.state} />
              <span className="muted small">{item.created_label}</span>
            </div>
            <div className="decision-list-title">{item.title}</div>
            <div className="decision-list-meta">
              <span className="decision-kind-pill subtle">
                {item.kind === "APPROVAL" ? "Aprovação" : item.allow_multiple ? "Múltipla" : "Alternativas"}
              </span>
              {item.project && <ProjectMeta name={item.project} />}
              {item.has_mermaid && <span className="decision-kind-pill mermaid">Mermaid</span>}
              {item.has_image && <span className="decision-kind-pill image">Imagem</span>}
            </div>
          </button>
        ))
      )}
    </aside>
  );
}
