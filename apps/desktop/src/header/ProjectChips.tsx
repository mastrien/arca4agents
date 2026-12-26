import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { ProjectView, selectableProjects } from "../api";
import { Icon } from "../ui/icons";
import { ProjectDot } from "../ui/labels";
import { MenuButton } from "../ui/MenuButton";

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

export function ProjectChips({ projects, project, onChange }: { projects: ProjectView[]; project: string; onChange: (name: string) => void }) {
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
