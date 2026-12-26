import { useCallback, useState } from "react";
import { ProjectView } from "../api";
import { DecisionDetail } from "./DecisionDetail";
import { DecisionList } from "./DecisionList";
import { DecisionsHeader, StateFilter } from "./DecisionsHeader";
import { Lightbox, LightboxContent } from "./Lightbox";
import { useDecisions } from "./useDecisions";

interface DecisionsProps {
  projects: ProjectView[];
  initialDecisionId?: number | null;
  onBack: () => void;
  onBoardChanged: () => void;
}

export default function Decisions({ projects, initialDecisionId, onBack, onBoardChanged }: DecisionsProps) {
  const [filter, setFilter] = useState<StateFilter>("pending");
  const [projectFilter, setProjectFilter] = useState<string>("");
  const [lightbox, setLightbox] = useState<LightboxContent | null>(null);
  const closeLightbox = useCallback(() => setLightbox(null), []);

  const { filtered, pendingCount, selectedId, setSelectedId, detail, loadingList, loadingDetail, error, setError, saving, resolve, reopen, remove } = useDecisions({
    filter,
    projectFilter,
    initialDecisionId,
    onBoardChanged,
  });

  return (
    <div className="decisions-view">
      <DecisionsHeader
        pendingCount={pendingCount}
        filter={filter}
        setFilter={setFilter}
        projects={projects}
        projectFilter={projectFilter}
        setProjectFilter={setProjectFilter}
        onBack={onBack}
      />

      {error && (
        <button type="button" className="error" onClick={() => setError(null)} title="Fechar">
          {error}
        </button>
      )}

      <div className="decisions-split">
        <DecisionList decisions={filtered} selectedId={selectedId} loading={loadingList} onlyPending={filter === "pending"} onSelect={setSelectedId} />

        <section className="decisions-detail" aria-label="Detalhes da decisão">
          {loadingDetail ? (
            <p className="muted">Carregando detalhes…</p>
          ) : !detail ? (
            <p className="muted">Selecione uma decisão na lista ao lado para ver detalhes e responder.</p>
          ) : (
            // A chave descarta o rascunho e a confirmação de apagar ao trocar de decisão.
            <DecisionDetail
              key={detail.id}
              detail={detail}
              saving={saving}
              onResolve={(input) => void resolve(detail.id, input)}
              onReopen={() => void reopen(detail.id)}
              onDelete={() => void remove(detail.id)}
              onExpand={setLightbox}
            />
          )}
        </section>
      </div>

      {lightbox && <Lightbox content={lightbox} onClose={closeLightbox} />}
    </div>
  );
}
