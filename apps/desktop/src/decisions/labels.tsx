import { DecisionState, projectColor } from "../api";

const STATE_LABEL: Record<DecisionState, string> = { PENDING: "Pendente", DECIDED: "Decidida", CANCELLED: "Cancelada" };

export function StatePill({ state }: { state: DecisionState }) {
  return <span className={`decision-state-pill ${state.toLowerCase()}`}>{STATE_LABEL[state]}</span>;
}

export function ProjectMeta({ name }: { name: string }) {
  return (
    <span className="decision-meta-project">
      <span className="dot" style={{ background: projectColor(name) }} />
      {name}
    </span>
  );
}
