export interface BirthdayFormState {
  mode: "add" | "edit";
  id?: number;
  name: string;
  group: string;
  dateText: string;
  note: string;
}

interface BirthdayDialogProps {
  form: BirthdayFormState;
  onChange: (form: BirthdayFormState) => void;
  groups: [string, number][];
  error: string | null;
  busy: boolean;
  nameRef: React.RefObject<HTMLInputElement | null>;
  onSave: (e: React.FormEvent) => void;
  onDelete: (id: number) => void;
  onClose: () => void;
}

export function BirthdayDialog({ form, onChange, groups, error, busy, nameRef, onSave, onDelete, onClose }: BirthdayDialogProps) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <form className="dialog" onClick={(e) => e.stopPropagation()} onSubmit={onSave}>
        <h3>{form.mode === "add" ? "Novo aniversário" : "Editar aniversário"}</h3>
        {error && <div className="dates-error">{error}</div>}
        <label>
          Nome
          <input
            id="novo-aniversario-nome"
            ref={nameRef}
            type="text"
            autoFocus
            required
            placeholder="Nome da pessoa"
            value={form.name}
            onChange={(e) => onChange({ ...form, name: e.target.value })}
          />
        </label>
        <label>
          Data (DD/MM ou DD/MM/AAAA)
          <input
            type="text"
            required
            placeholder="ex.: 15/03 ou 15/03/1995"
            value={form.dateText}
            onChange={(e) => onChange({ ...form, dateText: e.target.value })}
          />
        </label>
        <label>
          Grupo
          <input
            type="text"
            list="birthday-groups-datalist"
            placeholder="Geral (ou Família, Amigos, Trabalho…)"
            value={form.group}
            onChange={(e) => onChange({ ...form, group: e.target.value })}
          />
          <datalist id="birthday-groups-datalist">
            {groups.map(([g]) => (
              <option key={g} value={g} />
            ))}
          </datalist>
        </label>
        <label>
          Nota
          <input
            type="text"
            placeholder="Ideia de presente, observação..."
            value={form.note}
            onChange={(e) => onChange({ ...form, note: e.target.value })}
          />
        </label>
        <div className="dialog-actions">
          {form.mode === "edit" && form.id !== undefined && (
            <button
              type="button"
              className="btn-danger"
              onClick={() => onDelete(form.id!)}
              disabled={busy}
            >
              Apagar
            </button>
          )}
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
