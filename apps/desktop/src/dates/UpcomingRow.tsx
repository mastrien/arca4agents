import { BirthdayView, projectColor, UpcomingItemView, UpcomingKind } from "../api";
import { PartyHatIcon } from "./PartyHatIcon";

const KIND_LABELS: Record<UpcomingKind, string> = {
  event: "Evento",
  task: "Tarefa",
  birthday: "Aniversário",
};

export interface UpcomingActions {
  editEvent: (item: UpcomingItemView) => void;
  dismissEvent: (id: number) => void;
  completeTask: (id: number) => void;
  editBirthday: (b: BirthdayView) => void;
}

/** `birthday` é a pessoa por trás de um item de aniversário. */
export function UpcomingRow({ item, birthday, busy, actions }: { item: UpcomingItemView; birthday: BirthdayView | undefined; busy: boolean; actions: UpcomingActions }) {
  return (
    <div className="dates-row">
      <span className={`kind-badge kind-${item.kind}`}>
        {item.kind === "birthday" && <PartyHatIcon size={13} />}
        {KIND_LABELS[item.kind]}
      </span>
      <div className="dates-row-main">
        <div className="dates-row-top">
          <span className="dates-row-title">{item.title}</span>
          {item.project && (
            <span
              className="dates-pill"
              style={{ "--pill": projectColor(item.project) } as React.CSSProperties}
            >
              <span className="dot" />
              {item.project}
            </span>
          )}
          {item.group && <span className="dates-group-pill">{item.group}</span>}
          {item.turning_age !== null && (
            <span className="dates-meta">faz {item.turning_age} anos</span>
          )}
        </div>
        {item.note && <div className="dates-row-note">{item.note}</div>}
      </div>
      <span className="dates-date">{item.date_label}</span>
      <span className={`due ${item.due_state}`}>{item.due_label}</span>
      <div className="dates-row-actions">
        {item.kind === "event" && (
          <>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => actions.editEvent(item)}
            >
              Editar
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => actions.dismissEvent(item.id)}
              disabled={busy}
            >
              Dispensar
            </button>
          </>
        )}
        {item.kind === "task" && (
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={() => actions.completeTask(item.id)}
            disabled={busy}
          >
            Concluir
          </button>
        )}
        {item.kind === "birthday" && birthday && (
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={() => actions.editBirthday(birthday)}
          >
            Editar
          </button>
        )}
      </div>
    </div>
  );
}
