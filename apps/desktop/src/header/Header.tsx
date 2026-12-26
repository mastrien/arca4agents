// Cabeçalho do app: marca, versão, sincronização e áreas na primeira linha; projetos e autores na
// segunda (só no quadro). Nas duas linhas, o que não cabe na janela vai para um menu com o nome.
import { Authors, Board, SyncStatus } from "../api";
import { ArcaMark } from "../ui/icons";
import { Area, FittedActions } from "./Actions";
import { ProjectChips } from "./ProjectChips";

export type View = "board" | "stats" | "dates" | "decisions" | "settings";

const AUTHORS_LABEL: [Authors, string][] = [
  ["user", "Minhas"],
  ["all", "+ agentes"],
  ["agents", "Só agentes"],
];

export default function Header({
  board,
  sync,
  view,
  onView,
  project,
  onProject,
  authors,
  onAuthors,
  version,
  unreadChangelog,
  onOpenChangelog,
  onOpenProjects,
  onOpenHistory,
  onOpenSync,
}: {
  board: Board;
  sync: SyncStatus | null;
  view: View;
  /** Pede uma tela; pedir a que já está aberta volta ao quadro. */
  onView: (view: View) => void;
  project: string;
  onProject: (name: string) => void;
  authors: Authors;
  onAuthors: (authors: Authors) => void;
  version: string | undefined;
  unreadChangelog: boolean;
  onOpenChangelog: () => void;
  onOpenProjects: () => void;
  onOpenHistory: () => void;
  onOpenSync: () => void;
}) {
  const dueNow = board.upcoming_soon.some((i) => i.due_state === "overdue" || i.due_state === "today");
  const pending = board.pending_decisions.length;
  const areas: Area[] = [
    { id: "projects", label: "Projetos", name: "Projetos", icon: "folder", open: onOpenProjects },
    { id: "history", label: "Histórico", name: "Histórico", icon: "history", open: onOpenHistory },
    {
      id: "dates",
      label: "Datas",
      name: dueNow ? "Datas e aniversários, há data para hoje ou atrasada" : "Datas e aniversários",
      icon: "calendar",
      active: view === "dates",
      dot: dueNow,
      open: () => onView("dates"),
    },
    {
      id: "decisions",
      label: "Decisões",
      name: pending > 0 ? `Decisões, ${pending} ${pending === 1 ? "pendente" : "pendentes"}` : "Decisões",
      icon: "decision",
      active: view === "decisions",
      count: pending,
      open: () => onView("decisions"),
    },
    { id: "stats", label: "Gráficos", name: "Gráficos", icon: "chart", active: view === "stats", open: () => onView("stats") },
  ];

  return (
    <header className="topbar">
      <div className="topbar-row">
        <div className="brand">
          <ArcaMark />
          <span className="wordmark">
            Arca<span>4agents</span>
          </span>
          {version && (
            <button
              type="button"
              className="version-btn"
              onClick={onOpenChangelog}
              title={unreadChangelog ? "Novidades desta versão (não lido)" : "Ver novidades (patch notes)"}
              aria-label={unreadChangelog ? "Ver novidades desta versão" : "Ver novidades"}
            >
              <span className="version">v{version}</span>
              {unreadChangelog && <span className="version-dot" aria-hidden="true" />}
            </button>
          )}
        </div>
        <FittedActions sync={sync} areas={areas} settingsActive={view === "settings"} onOpenSync={onOpenSync} onToggleSettings={() => onView("settings")} />
      </div>

      {view === "board" && (
        <div className="topbar-row">
          <ProjectChips projects={board.projects} project={project} onChange={onProject} />
          <div className="segmented" role="group" aria-label="Autores">
            {AUTHORS_LABEL.map(([value, label]) => (
              <button key={value} type="button" className={authors === value ? "active" : ""} aria-pressed={authors === value} onClick={() => onAuthors(value)}>
                {label}
              </button>
            ))}
          </div>
        </div>
      )}
    </header>
  );
}
