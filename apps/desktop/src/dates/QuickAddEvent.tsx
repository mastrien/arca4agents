import { ProjectView, selectableProjects } from "../api";

export interface EventDraft {
  title: string;
  date: string;
  project: string;
  note: string;
}

export const EMPTY_EVENT: EventDraft = { title: "", date: "", project: "", note: "" };

interface QuickAddEventProps {
  projects: ProjectView[];
  draft: EventDraft;
  onChange: (draft: EventDraft) => void;
  onSubmit: (e: React.FormEvent) => void;
  busy: boolean;
  titleRef: React.RefObject<HTMLInputElement | null>;
}

export function QuickAddEvent({ projects, draft, onChange, onSubmit, busy, titleRef }: QuickAddEventProps) {
  const set = (changes: Partial<EventDraft>) => onChange({ ...draft, ...changes });
  return (
    <form className="panel dates-quickadd" onSubmit={onSubmit}>
      <input
        id="novo-evento-titulo"
        ref={titleRef}
        type="text"
        placeholder="Nova data ou evento (ex.: Consulta médica, Entrega...)"
        value={draft.title}
        onChange={(e) => set({ title: e.target.value })}
      />
      <div className="dates-quickadd-date">
        <input
          type="text"
          placeholder="Data (hoje, +7d, 25/12/2026)"
          value={draft.date}
          onChange={(e) => set({ date: e.target.value })}
        />
        <div className="dates-presets">
          {["hoje", "amanhã", "+7d"].map((preset) => (
            <button key={preset} type="button" onClick={() => set({ date: preset })}>
              {preset}
            </button>
          ))}
        </div>
      </div>
      <select value={draft.project} onChange={(e) => set({ project: e.target.value })}>
        <option value="">Sem projeto</option>
        {selectableProjects(projects, draft.project).map((p) => (
          <option key={p.id} value={p.name}>
            {p.name}
          </option>
        ))}
      </select>
      <input
        type="text"
        placeholder="Nota (opcional)"
        value={draft.note}
        onChange={(e) => set({ note: e.target.value })}
      />
      <button className="btn-primary" type="submit" disabled={busy || !draft.title.trim() || !draft.date.trim()}>
        Adicionar
      </button>
    </form>
  );
}
