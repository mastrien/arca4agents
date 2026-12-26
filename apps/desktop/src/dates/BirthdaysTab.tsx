import { useMemo } from "react";
import { BirthdayView, DatesOverview } from "../api";
import { PartyHatIcon } from "./PartyHatIcon";

interface BirthdaysTabProps {
  overview: DatesOverview | null;
  /** Grupos com a quantidade de pessoas, em ordem alfabética. */
  distinctGroups: [string, number][];
  groupFilter: string;
  setGroupFilter: (group: string) => void;
  byDate: boolean;
  setByDate: (byDate: boolean) => void;
  onEdit: (b: BirthdayView) => void;
  onDelete: (id: number) => void;
}

export function BirthdaysTab({ overview, distinctGroups, groupFilter, setGroupFilter, byDate, setByDate, onEdit, onDelete }: BirthdaysTabProps) {
  const filteredBirthdays = useMemo(() => {
    if (!overview) return [];
    if (!groupFilter) return overview.birthdays;
    return overview.birthdays.filter((b) => b.group === groupFilter);
  }, [overview, groupFilter]);

  const groupedBirthdays = useMemo(() => {
    const map = new Map<string, BirthdayView[]>();
    for (const b of filteredBirthdays) {
      const list = map.get(b.group);
      if (list) list.push(b);
      else map.set(b.group, [b]);
    }
    return Array.from(map.entries()).sort((a, b) => a[0].localeCompare(b[0], "pt-BR"));
  }, [filteredBirthdays]);

  return (
    <>
      <div className="dates-filters">
        <div className="dates-chips" role="group" aria-label="Filtrar por grupo">
          <button
            type="button"
            className={`chip ${groupFilter === "" ? "active" : ""}`}
            onClick={() => setGroupFilter("")}
          >
            Todos ({overview?.birthdays.length ?? 0})
          </button>
          {distinctGroups.map(([name, count]) => (
            <button
              key={name}
              type="button"
              className={`chip ${groupFilter === name ? "active" : ""}`}
              onClick={() => setGroupFilter(name)}
            >
              {name} ({count})
            </button>
          ))}
        </div>

        <div className="segmented" role="group" aria-label="Agrupamento">
          <button type="button" className={!byDate ? "active" : ""} onClick={() => setByDate(false)}>
            Por grupo
          </button>
          <button type="button" className={byDate ? "active" : ""} onClick={() => setByDate(true)}>
            Por proximidade
          </button>
        </div>
      </div>

      {!overview ? (
        <div className="panel dates-empty">Carregando aniversários…</div>
      ) : filteredBirthdays.length === 0 ? (
        <div className="panel dates-empty">
          Nenhum aniversário cadastrado ainda. Clique em <strong>+ Aniversário</strong> para começar.
        </div>
      ) : byDate ? (
        <section className="panel dates-group">
          <div className="panel-head">
            <h3>Próximos aniversários</h3>
            <span className="dates-count">{filteredBirthdays.length}</span>
          </div>
          <div className="dates-list">
            {filteredBirthdays.map((b) => (
              <BirthdayRow key={b.id} item={b} showGroup onEdit={onEdit} onDelete={onDelete} />
            ))}
          </div>
        </section>
      ) : (
        <div className="dates-sections">
          {groupedBirthdays.map(([group, people]) => (
            <section key={group} className="panel dates-group">
              <div className="panel-head">
                <h3>{group}</h3>
                <span className="dates-count">{people.length}</span>
              </div>
              <div className="dates-list">
                {people.map((b) => (
                  <BirthdayRow
                    key={b.id}
                    item={b}
                    showGroup={false}
                    onEdit={onEdit}
                    onDelete={onDelete}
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

function BirthdayRow({
  item,
  showGroup,
  onEdit,
  onDelete,
}: {
  item: BirthdayView;
  showGroup: boolean;
  onEdit: (b: BirthdayView) => void;
  onDelete: (id: number) => void;
}) {
  return (
    <div className="dates-row">
      <span className="birthday-row-icon">
        <PartyHatIcon size={16} />
      </span>
      <div className="dates-row-main">
        <div className="dates-row-top">
          <span className="dates-row-title">{item.name}</span>
          {showGroup && <span className="dates-group-pill">{item.group}</span>}
          {item.turning_age !== null && <span className="dates-meta">faz {item.turning_age} anos</span>}
        </div>
        {item.note && <div className="dates-row-note">{item.note}</div>}
      </div>
      <span className="dates-date">{item.date_label}</span>
      <span className={`due ${item.due_state === "today" ? "today" : ""}`}>{item.due_label}</span>
      <div className="dates-row-actions">
        <button type="button" className="btn-ghost btn-sm" onClick={() => onEdit(item)}>
          Editar
        </button>
        <button type="button" className="btn-ghost btn-sm" onClick={() => onDelete(item.id)}>
          Apagar
        </button>
      </div>
    </div>
  );
}
