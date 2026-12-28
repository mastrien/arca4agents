import { useEffect, useRef, useState } from "react";
import { api, BlockerOption, ProjectView, selectableProjects, TaskView } from "../api";
import { Run } from "../app/actions";
import { clampRepeatDays, localToday, RecurrenceMode, RecurrencePicker, toIsoDate } from "../RecurrencePicker";
import { Dialog } from "../ui/Dialog";

export function EditTask({ task, projects, onClose, run }: { task: TaskView; projects: ProjectView[]; onClose: () => void; run: Run }) {
  const [title, setTitle] = useState(task.title);
  const [due, setDue] = useState(task.due_date ?? "");
  const [project, setProject] = useState(task.project ?? "");
  const [notes, setNotes] = useState(task.notes ?? "");
  const [recurrence, setRecurrence] = useState<RecurrenceMode>(
    task.daily ? "daily" : task.repeat_every_days ? "periodic" : "none",
  );
  const [repeatDays, setRepeatDays] = useState(task.repeat_every_days ?? 15);
  const [repeatAnchor, setRepeatAnchor] = useState(task.repeat_anchor ?? task.due_date ?? toIsoDate(localToday()));
  const [blockers, setBlockers] = useState<{ id: number; title: string; done?: boolean }[]>(task.blockers);
  const [failure, setFailure] = useState<string | null>(null);
  const [options, setOptions] = useState<BlockerOption[]>([]);

  useEffect(() => {
    api.blockerOptions(task.id).then(setOptions, () => {});
  }, [task.id]);

  // As que acabaram de sair da lista podem voltar.
  const available = [...task.blockers.map((b) => ({ ...b, project: null })), ...options].filter(
    (o) => !blockers.some((b) => b.id === o.id),
  );

  // Numa janela baixa, o motivo fica abaixo da parte visível.
  const failureRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    failureRef.current?.scrollIntoView({ block: "nearest" });
  }, [failure]);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    // Só vão se mudaram, para não desfazer uma edição feita em outro aparelho.
    const changedNotes = notes === (task.notes ?? "") ? undefined : notes;
    const links = {
      add_blockers: blockers.filter((b) => !task.blockers.some((t) => t.id === b.id)).map((b) => b.id),
      remove_blockers: task.blockers.filter((t) => !blockers.some((b) => b.id === t.id)).map((b) => b.id),
    };
    const schedule =
      recurrence === "periodic"
        ? { daily: false, repeat_every_days: clampRepeatDays(repeatDays), repeat_anchor: repeatAnchor }
        : { due, daily: recurrence === "daily", repeat_every_days: 0 };
    setFailure(null);
    const error = await run(() => api.editTask(task.id, { title, project, ...schedule, notes: changedNotes, ...links }));
    // Com erro, a janela continua aberta: fechar jogaria fora o que foi digitado.
    setFailure(error);
    if (error === null) onClose();
  }

  return (
    <Dialog title={`Tarefa #${task.id}`} subtitle={task.agent ? `criada por ${task.agent}` : undefined} onClose={onClose}>
      <form className="form" onSubmit={save}>
        <label>
          Título
          <input value={title} onChange={(e) => setTitle(e.target.value)} autoFocus />
        </label>
        <label>
          Notas
          <textarea value={notes} onChange={(e) => setNotes(e.target.value)} rows={5} maxLength={4000} />
        </label>
        {recurrence !== "periodic" ? (
          <label>
            Prazo <span className="muted">· só referência; vazio para remover</span>
            <input className="mono" value={due} onChange={(e) => setDue(e.target.value)} placeholder="2026-11-05, +3d, amanhã" />
          </label>
        ) : (
          <div className="muted small">Prazo definido automaticamente pela repetição periódica.</div>
        )}
        <label>
          Projeto
          <select value={project} onChange={(e) => setProject(e.target.value)}>
            <option value="">sem projeto</option>
            {selectableProjects(projects, project).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <RecurrencePicker
          mode={recurrence}
          intervalDays={repeatDays}
          anchorIso={repeatAnchor}
          onModeChange={setRecurrence}
          onIntervalChange={setRepeatDays}
          onAnchorChange={setRepeatAnchor}
        />
        {(blockers.length > 0 || available.length > 0) && (
          <div className="blockers">
            <label>
              Bloqueada por <span className="muted">· tarefas que precisam ser concluídas antes</span>
              {available.length > 0 && (
                <select
                  value=""
                  onChange={(e) => {
                    const chosen = available.find((o) => o.id === Number(e.target.value));
                    if (chosen) setBlockers([...blockers, chosen]);
                  }}
                >
                  <option value="">Escolher uma tarefa…</option>
                  {available.map((o) => (
                    <option key={o.id} value={o.id}>
                      #{o.id} {o.title}
                      {o.project ? ` · ${o.project}` : ""}
                    </option>
                  ))}
                </select>
              )}
            </label>
            {blockers.map((b) => (
              <div key={b.id} className="blocker">
                <span className="mono muted">#{b.id}</span>
                <span className="blocker-title">{b.title}</span>
                {b.done && <span className="muted">concluída</span>}
                <button type="button" onClick={() => setBlockers(blockers.filter((x) => x.id !== b.id))} aria-label={`Remover #${b.id}`}>
                  Remover
                </button>
              </div>
            ))}
          </div>
        )}
        {failure && (
          <div className="error" role="alert" ref={failureRef}>
            {failure}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="primary">
            Salvar
          </button>
        </div>
      </form>
    </Dialog>
  );
}
