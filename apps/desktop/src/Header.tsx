// Cabeçalho do app: marca, versão, sincronização e áreas na primeira linha; projetos e autores na
// segunda (só no quadro). Nas duas linhas, o que não cabe na janela vai para um menu com o nome.
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Authors, Board, ProjectView, selectableProjects, SyncStatus } from "./api";
import { ArcaMark, Icon, IconName, ProjectDot } from "./App";

export type View = "board" | "stats" | "dates" | "decisions" | "settings";

// ---------- Menu ----------

interface MenuItem {
  id: string;
  label: React.ReactNode;
  /** Presente quando o item é uma escolha (projetos) e não um atalho. */
  checked?: boolean;
  ariaLabel?: string;
  run: () => void;
}

/** Botão que abre uma lista. Setas, Home e End andam nos itens; Esc fecha e devolve o foco. */
function MenuButton({ className, ariaLabel, menuLabel, items, children }: { className: string; ariaLabel?: string; menuLabel: string; items: MenuItem[]; children: React.ReactNode }) {
  const [open, setOpen] = useState(false);
  const menuId = useId();
  const rootRef = useRef<HTMLSpanElement | null>(null);
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const focusLastRef = useRef(false);

  const options = () => Array.from(menuRef.current?.querySelectorAll<HTMLButtonElement>("button") ?? []);

  useEffect(() => {
    if (!open) return;
    const all = options();
    (focusLastRef.current ? all[all.length - 1] : (all.find((b) => b.getAttribute("aria-checked") === "true") ?? all[0]))?.focus();
    const onPointerDown = (e: PointerEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [open]);

  const show = (last = false) => {
    focusLastRef.current = last;
    setOpen(true);
  };

  const onMenuKey = (e: React.KeyboardEvent) => {
    const all = options();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const target =
      e.key === "ArrowDown" ? (at + 1) % all.length
      : e.key === "ArrowUp" ? (at - 1 + all.length) % all.length
      : e.key === "Home" ? 0
      : e.key === "End" ? all.length - 1
      : null;
    if (target !== null) {
      e.preventDefault();
      all[target]?.focus();
    } else if (e.key === "Escape") {
      e.preventDefault();
      setOpen(false);
      buttonRef.current?.focus();
    }
  };

  return (
    <span
      className="menu"
      ref={rootRef}
      onBlur={(e) => {
        // Tab para fora fecha. Sem relatedTarget é clique em área sem foco, tratado no pointerdown.
        if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
    >
      <button
        type="button"
        ref={buttonRef}
        className={`${className} ${open ? "open" : ""}`}
        aria-label={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={(e) => {
          if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          show(e.key === "ArrowUp");
        }}
      >
        {children}
      </button>
      {open && (
        <div className="menu-list" role="menu" id={menuId} aria-label={menuLabel} ref={menuRef} onKeyDown={onMenuKey}>
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              tabIndex={-1}
              role={item.checked === undefined ? "menuitem" : "menuitemradio"}
              aria-checked={item.checked}
              aria-label={item.ariaLabel}
              className={item.checked ? "active" : ""}
              onClick={() => {
                setOpen(false);
                buttonRef.current?.focus();
                item.run();
              }}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </span>
  );
}

// ---------- Sincronização ----------

/** `full` mostra o celular e a hora; `short`, só o estado; `tiny` encurta o estado mais longo. */
type PillSize = "full" | "short" | "tiny";

function SyncPill({ status, size, onClick }: { status: SyncStatus | null; size: PillSize; onClick?: () => void }) {
  if (!status) return null;
  const last = status.clients[0];
  let tone = "ok";
  let label = "Sincronizado";
  let detail = last ? `${last.name} · ${last.last_seen_label}` : "aguardando o celular";
  if (status.error) {
    tone = "warn";
    label = "Sincronização parou";
    detail = "abrir detalhes";
  } else if (!status.running) {
    tone = "off";
    label = "Sincronização desligada";
    detail = "";
  } else if (!last) {
    label = "Sincronização ligada";
  }
  const full = detail ? `${label} · ${detail}` : label;
  const text = size === "tiny" && tone === "off" ? "Sem sincronização" : label;
  return (
    <button type="button" className={`sync-pill ${tone}`} onClick={onClick} title={size === "full" ? undefined : full} aria-label={size === "full" ? undefined : full}>
      <span className="dot" />
      <strong>{text}</strong>
      {size === "full" && detail && <span className="muted">{detail}</span>}
    </button>
  );
}

// ---------- Primeira linha ----------

type AreaId = "projects" | "history" | "dates" | "decisions" | "stats";

interface Area {
  id: AreaId;
  label: string;
  icon: IconName;
  /** Nome completo para leitor de tela e dica, com o aviso junto. */
  name: string;
  active?: boolean;
  dot?: boolean;
  count?: number;
  open: () => void;
}

// O que aparece em cada nível, do mais largo ao mais estreito. Os nomes nunca somem: o que sai da
// linha vai para "Mais", começando pelo que não tem aviso (histórico e gráficos).
const LEVELS: { pill: PillSize; inMore: AreaId[] }[] = [
  { pill: "full", inMore: [] },
  { pill: "short", inMore: [] },
  { pill: "short", inMore: ["history", "stats"] },
  { pill: "tiny", inMore: ["projects", "history", "dates", "stats"] },
];

function AreaContent({ area }: { area: Area }) {
  return (
    <>
      <Icon name={area.icon} size={17} />
      {area.label}
      {area.dot && <span className="area-dot" aria-hidden="true" />}
      {!!area.count && (
        <span className="area-count" aria-hidden="true">
          {area.count > 9 ? "9+" : area.count}
        </span>
      )}
    </>
  );
}

function Actions({ level, sync, areas, settingsActive, onOpenSync, onToggleSettings }: { level: number; sync: SyncStatus | null; areas: Area[]; settingsActive: boolean; onOpenSync: () => void; onToggleSettings: () => void }) {
  const { pill, inMore } = LEVELS[level];
  const out = areas.filter((a) => !inMore.includes(a.id));
  const more = areas.filter((a) => inMore.includes(a.id));
  const moreHasDot = more.some((a) => a.dot);
  return (
    <>
      <SyncPill status={sync} size={pill} onClick={onOpenSync} />
      <span className="topbar-divider" aria-hidden="true" />
      <nav className="areas" aria-label="Áreas do Arca">
        {out.map((area) => (
          <button key={area.id} type="button" className={`area ${area.active ? "active" : ""}`} aria-label={area.name} title={area.name} aria-pressed={area.active} onClick={area.open}>
            <AreaContent area={area} />
          </button>
        ))}
        {more.length > 0 && (
          <MenuButton
            className={`area ${more.some((a) => a.active) ? "active" : ""}`}
            ariaLabel={moreHasDot ? "Mais, há data para hoje ou atrasada" : undefined}
            menuLabel="Mais áreas"
            items={more.map((area) => ({ id: area.id, label: <AreaContent area={area} />, ariaLabel: area.name, run: area.open }))}
          >
            <Icon name="menu" size={17} />
            Mais
            {moreHasDot && <span className="area-dot" aria-hidden="true" />}
          </MenuButton>
        )}
        <button type="button" className={`icon ${settingsActive ? "active" : ""}`} aria-label="Configurações" title="Configurações" aria-pressed={settingsActive} onClick={onToggleSettings}>
          <Icon name="settings" />
        </button>
      </nav>
    </>
  );
}

/** Mede cópias escondidas de cada nível e usa o primeiro que cabe. */
function FittedActions(props: Omit<React.ComponentProps<typeof Actions>, "level">) {
  const slotRef = useRef<HTMLDivElement | null>(null);
  const measureRef = useRef<HTMLDivElement | null>(null);
  const [level, setLevel] = useState(0);

  useLayoutEffect(() => {
    const slot = slotRef.current;
    const measure = measureRef.current;
    if (!slot || !measure) return;
    const rows = Array.from(measure.children) as HTMLElement[];
    const recompute = () => {
      const fits = rows.findIndex((row) => row.getBoundingClientRect().width <= slot.clientWidth);
      setLevel(fits === -1 ? LEVELS.length - 1 : fits);
    };
    recompute();
    const observer = new ResizeObserver(recompute);
    observer.observe(slot);
    rows.forEach((row) => observer.observe(row)); // o texto da sincronização muda sozinho
    return () => observer.disconnect();
  }, []);

  return (
    <div className="topbar-actions" ref={slotRef}>
      <Actions {...props} level={level} />
      <div className="topbar-measure" aria-hidden="true" ref={measureRef}>
        {LEVELS.map((_, i) => (
          <div key={i} className="topbar-measure-row">
            <Actions {...props} level={i} />
          </div>
        ))}
      </div>
    </div>
  );
}

// ---------- Projetos ----------

/**
 * Quais projetos cabem na linha, mantendo a ordem. O escolhido sempre aparece: se ele ficaria de
 * fora, toma o último lugar e quem estava ali vai para a lista.
 */
export function fitProjects(widths: number[], available: number, moreWidth: (hidden: number) => number, gap: number, active: number): number[] {
  const all = widths.map((_, i) => i);
  const used = (picked: number[]) => picked.reduce((sum, i) => sum + widths[i] + gap, 0);
  if (used(all) <= available) return all;
  for (let k = widths.length - 1; k > 0; k--) {
    const picked = active >= k ? [...all.slice(0, k - 1), active] : all.slice(0, k);
    if (used(picked) + moreWidth(widths.length - picked.length) <= available) return picked;
  }
  return active >= 0 ? [active] : [];
}

const CHIP_GAP = 4;

function MoreLabel({ count }: { count: number }) {
  return (
    <>
      {count === 1 ? "+1 projeto" : `+${count} projetos`}
      <Icon name="chevron" size={13} />
    </>
  );
}

function ProjectChips({ projects, project, onChange }: { projects: ProjectView[]; project: string; onChange: (name: string) => void }) {
  const options = useMemo(() => selectableProjects(projects, project), [projects, project]);
  const active = options.findIndex((p) => p.name === project);
  const slotRef = useRef<HTMLDivElement | null>(null);
  const measureRef = useRef<HTMLDivElement | null>(null);
  const [shown, setShown] = useState<number[]>([]);
  const names = options.map((p) => p.name).join("\n");

  useLayoutEffect(() => {
    const slot = slotRef.current;
    const measure = measureRef.current;
    if (!slot || !measure) return;
    const row = measure.firstElementChild as HTMLElement;
    const recompute = () => {
      const [all, moreUpTo9, more, ...chips] = (Array.from(row.children) as HTMLElement[]).map((el) => el.getBoundingClientRect().width);
      const padding = 6; // 3 px de cada lado em .chips
      const next = fitProjects(chips, slot.clientWidth - padding - all, (hidden) => (hidden > 9 ? more : moreUpTo9), CHIP_GAP, active);
      setShown((prev) => (prev.join() === next.join() ? prev : next));
    };
    recompute();
    const observer = new ResizeObserver(recompute);
    observer.observe(slot);
    observer.observe(row);
    return () => observer.disconnect();
  }, [names, active]);

  const visible = shown.filter((i) => i < options.length);
  const rest = options.filter((_, i) => !visible.includes(i));
  const chip = (p: ProjectView) => (
    <button key={p.id} type="button" className={project === p.name ? "active" : ""} aria-pressed={project === p.name} title={p.name} onClick={() => onChange(p.name)}>
      <ProjectDot name={p.name} />
      <span className="chip-name">{p.name}</span>
    </button>
  );
  return (
    <div className="topbar-projects" ref={slotRef}>
      <nav className="chips" aria-label="Filtrar por projeto">
        <button type="button" className={project === "" ? "active" : ""} aria-pressed={project === ""} onClick={() => onChange("")}>
          Todos
        </button>
        {visible.map((i) => chip(options[i]))}
        {rest.length > 0 && (
          <MenuButton
            className="chip-more"
            menuLabel="Outros projetos"
            items={rest.map((p) => ({
              id: String(p.id),
              checked: false,
              label: (
                <>
                  <ProjectDot name={p.name} />
                  {p.name}
                </>
              ),
              run: () => onChange(p.name),
            }))}
          >
            <MoreLabel count={rest.length} />
          </MenuButton>
        )}
      </nav>
      <div className="topbar-measure" aria-hidden="true" ref={measureRef}>
        <div className="chips topbar-measure-row">
          <button type="button">Todos</button>
          <button type="button">
            <MoreLabel count={9} />
          </button>
          <button type="button">
            <MoreLabel count={99} />
          </button>
          {options.map(chip)}
        </div>
      </div>
    </div>
  );
}

const AUTHORS_LABEL: [Authors, string][] = [
  ["user", "Minhas"],
  ["all", "+ agentes"],
  ["agents", "Só agentes"],
];

// ---------- Cabeçalho ----------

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
