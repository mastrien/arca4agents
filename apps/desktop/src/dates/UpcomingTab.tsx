import { useMemo } from "react";
import { DatesOverview, UpcomingItemView, UpcomingKind } from "../api";
import { UpcomingActions, UpcomingRow } from "./UpcomingRow";

export type HorizonFilter = "all" | "7" | "30" | "90";
export type KindFilter = "all" | UpcomingKind;

function horizonSections(items: UpcomingItemView[]): { title: string; items: UpcomingItemView[] }[] {
  const buckets: { title: string; match: (days: number) => boolean }[] = [
    { title: "Atrasados", match: (d) => d < 0 },
    { title: "Hoje", match: (d) => d === 0 },
    { title: "Próximos 7 dias", match: (d) => d >= 1 && d <= 7 },
    { title: "Este mês", match: (d) => d >= 8 && d <= 30 },
    { title: "Mais adiante", match: (d) => d > 30 },
  ];
  return buckets
    .map((b) => ({ title: b.title, items: items.filter((item) => b.match(item.days_until)) }))
    .filter((b) => b.items.length > 0);
}

interface UpcomingTabProps {
  overview: DatesOverview | null;
  horizon: HorizonFilter;
  setHorizon: (horizon: HorizonFilter) => void;
  kindFilter: KindFilter;
  setKindFilter: (kind: KindFilter) => void;
  busy: boolean;
  actions: UpcomingActions;
}

export function UpcomingTab({ overview, horizon, setHorizon, kindFilter, setKindFilter, busy, actions }: UpcomingTabProps) {
  const filteredUpcoming = useMemo(() => {
    if (!overview) return [];
    if (kindFilter === "all") return overview.upcoming;
    return overview.upcoming.filter((item) => item.kind === kindFilter);
  }, [overview, kindFilter]);

  const sections = useMemo(() => horizonSections(filteredUpcoming), [filteredUpcoming]);

  return (
    <>
      <div className="dates-filters">
        <div className="dates-chips" role="group" aria-label="Horizonte">
          {(
            [
              ["all", "Todos"],
              ["7", "Até 7d"],
              ["30", "Até 30d"],
              ["90", "Até 90d"],
            ] as [HorizonFilter, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={`chip ${horizon === value ? "active" : ""}`}
              onClick={() => setHorizon(value)}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="dates-chips" role="group" aria-label="Tipo">
          {(
            [
              ["all", "Tudo"],
              ["event", "Eventos"],
              ["task", "Tarefas"],
              ["birthday", "Aniversários"],
            ] as [KindFilter, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={`chip ${kindFilter === value ? "active" : ""}`}
              onClick={() => setKindFilter(value)}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {!overview ? (
        <div className="panel dates-empty">Carregando datas…</div>
      ) : sections.length === 0 ? (
        <div className="panel dates-empty">
          Nenhuma data próxima nesse filtro. Adicione um evento acima ou defina prazos nas tarefas.
        </div>
      ) : (
        <div className="dates-sections">
          {sections.map((section) => (
            <section key={section.title} className="panel dates-group">
              <div className="panel-head">
                <h3>{section.title}</h3>
                <span className="dates-count">{section.items.length}</span>
              </div>
              <div className="dates-list">
                {section.items.map((item) => (
                  <UpcomingRow
                    key={`${item.kind}-${item.id}`}
                    item={item}
                    birthday={item.kind === "birthday" ? overview.birthdays.find((b) => b.id === item.id) : undefined}
                    busy={busy}
                    actions={actions}
                  />
                ))}
              </div>
            </section>
          ))}
        </div>
      )}
    </>
  );
}
