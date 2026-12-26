import { useLayoutEffect, useRef, useState } from "react";
import { SyncStatus } from "../api";
import { Icon, IconName } from "../ui/icons";
import { MenuButton } from "../ui/MenuButton";
import { PillSize, SyncPill } from "./SyncPill";

type AreaId = "projects" | "history" | "dates" | "decisions" | "stats";

export interface Area {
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
export function FittedActions(props: Omit<React.ComponentProps<typeof Actions>, "level">) {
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
