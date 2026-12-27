import { useEffect, useState } from "react";
import { api, ProjectView, selectableProjects, Status } from "../api";
import { clampRepeatDays, localToday, RecurrenceMode, RecurrencePicker, toIsoDate } from "../RecurrencePicker";
import { ProjectDot } from "../ui/labels";

/** `onAdd` diz se a tarefa entrou: se não, o que foi digitado fica. */
export function AddBar({ projects, defaultProject, onAdd }: { projects: ProjectView[]; defaultProject: string; onAdd: (input: Parameters<typeof api.addTask>[0]) => Promise<boolean> }) {
  const [title, setTitle] = useState("");
  const [due, setDue] = useState("");
  const [project, setProject] = useState(defaultProject);
  const [recurrence, setRecurrence] = useState<RecurrenceMode>("none");
  const [repeatDays, setRepeatDays] = useState(15);
  const [repeatAnchor, setRepeatAnchor] = useState(() => toIsoDate(localToday()));

  useEffect(() => setProject(defaultProject), [defaultProject]);

  async function add(status: Status) {
    if (!title.trim()) return;
    let added: boolean;
    if (recurrence === "periodic") {
      added = await onAdd({
        title,
        project: project || undefined,
        daily: false,
        repeat_every_days: clampRepeatDays(repeatDays),
        repeat_anchor: repeatAnchor,
        status,
      });
    } else {
      added = await onAdd({ title, due: due || undefined, project: project || undefined, daily: recurrence === "daily", status });
    }
    if (!added) return;
    setTitle("");
    setDue("");
    setRecurrence("none");
    setRepeatDays(15);
    setRepeatAnchor(toIsoDate(localToday()));
  }

  return (
    <form
      className="addbar"
      onSubmit={(e) => {
        e.preventDefault();
        add("CART");
      }}
    >
      <label htmlFor="nova" className="addbar-label">
        Nova tarefa
      </label>
      <input
        id="nova"
        className="addbar-title"
        placeholder="O que vai para o carrinho?"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && e.shiftKey) {
            e.preventDefault();
            add("SHELF");
          }
        }}
        title="Enter: carrinho · Shift+Enter: estante"
        autoFocus
      />
      <div className="addbar-options">
        {recurrence !== "periodic" && (
          <label className="field">
            Prazo
            <input className="mono" placeholder="+3d" value={due} onChange={(e) => setDue(e.target.value)} title="AAAA-MM-DD, hoje, amanhã, +3d, +2w" />
          </label>
        )}
        <label className="field select">
          {project && <ProjectDot name={project} />}
          <select value={project} onChange={(e) => setProject(e.target.value)} aria-label="Projeto">
            <option value="">sem projeto</option>
            {selectableProjects(projects, project).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <div className="segmented addbar-recurrence" role="group" aria-label="Repetição da nova tarefa">
          {(
            [
              ["none", "Única"],
              ["daily", "Diária"],
              ["periodic", "Periódica"],
            ] as [RecurrenceMode, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={recurrence === value ? "active" : ""}
              onClick={() => setRecurrence(value)}
            >
              {label}
            </button>
          ))}
        </div>
        <button type="button" onClick={() => add("SHELF")}>
          Na estante
        </button>
        <button type="submit" className="primary">
          Adicionar ao carrinho
        </button>
      </div>
      {recurrence === "periodic" && (
        <div className="addbar-periodic">
          <RecurrencePicker
            mode={recurrence}
            intervalDays={repeatDays}
            anchorIso={repeatAnchor}
            onModeChange={setRecurrence}
            onIntervalChange={setRepeatDays}
            onAnchorChange={setRepeatAnchor}
            compact
          />
        </div>
      )}
    </form>
  );
}
