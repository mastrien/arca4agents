import { ProjectView, selectableProjects } from "../api";

export type StateFilter = "pending" | "resolved" | "all";

interface DecisionsHeaderProps {
  pendingCount: number;
  filter: StateFilter;
  setFilter: (filter: StateFilter) => void;
  projects: ProjectView[];
  projectFilter: string;
  setProjectFilter: (name: string) => void;
  onBack: () => void;
}

export function DecisionsHeader({ pendingCount, filter, setFilter, projects, projectFilter, setProjectFilter, onBack }: DecisionsHeaderProps) {
  return (
    <div className="decisions-header">
      <div className="decisions-header-left">
        <button type="button" className="btn-ghost" onClick={onBack}>
          ← Quadro
        </button>
        <div>
          <h1>Decisões</h1>
          <p className="muted small">
            {pendingCount === 0
              ? "Nenhuma decisão pendente."
              : pendingCount === 1
                ? "1 decisão aguardando sua resposta."
                : `${pendingCount} decisões aguardando sua resposta.`}
          </p>
        </div>
      </div>

      <div className="decisions-filters">
        <div className="segmented" role="group" aria-label="Filtrar estado">
          {(
            [
              ["pending", "Pendentes"],
              ["resolved", "Resolvidas"],
              ["all", "Todas"],
            ] as [StateFilter, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={filter === value ? "active" : ""}
              onClick={() => setFilter(value)}
            >
              {label}
            </button>
          ))}
        </div>

        <select
          className="decisions-project-select"
          aria-label="Filtrar por projeto"
          value={projectFilter}
          onChange={(e) => setProjectFilter(e.target.value)}
        >
          <option value="">Todos os projetos</option>
          {selectableProjects(projects, projectFilter).map((p) => (
            <option key={p.id} value={p.name}>
              {p.name}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
