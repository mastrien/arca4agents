import { ProjectView, selectableProjects } from "../api";
import { EventDraft } from "./QuickAddEvent";

export interface EventFormState extends EventDraft {
  id: number;
}

interface EventDialogProps {
  form: EventFormState;
  onChange: (form: EventFormState) => void;
  projects: ProjectView[];
  error: string | null;
  busy: boolean;
  onSave: (e: React.FormEvent) => void;
  onDismiss: (id: number) => void;
  onClose: () => void;
}

export function EventDialog({ form, onChange, projects, error, busy, onSave, onDismiss, onClose }: EventDialogProps) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <form className="dialog" onClick={(e) => e.stopPropagation()} onSubmit={onSave}>
        <h3>Editar data</h3>
        {error && <div className="dates-error">{error}</div>}
        <label>
          Título
          <input
            type="text"
            autoFocus
            required
            value={form.title}
            onChange={(e) => onChange({ ...form, title: e.target.value })}
          />
        </label>
        <label>
          Data (AAAA-MM-DD, DD/MM/AAAA, hoje, +3d)
          <input
            type="text"
            required
            value={form.date}
            onChange={(e) => onChange({ ...form, date: e.target.value })}
          />
        </label>
        <label>
          Projeto
          <select
            value={form.project}
            onChange={(e) => onChange({ ...form, project: e.target.value })}
          >
            <option value="">Sem projeto</option>
            {selectableProjects(projects, form.project).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Nota
          <input
            type="text"
            placeholder="Opcional"
            value={form.note}
            onChange={(e) => onChange({ ...form, note: e.target.value })}
          />
        </label>
        <div className="dialog-actions">
          <button
            type="button"
            className="btn-danger"
            onClick={() => onDismiss(form.id)}
            disabled={busy}
          >
            Dispensar
          </button>
          <button type="button" className="btn-ghost" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="btn-primary" disabled={busy}>
            Salvar
          </button>
        </div>
      </form>
    </div>
  );
}
