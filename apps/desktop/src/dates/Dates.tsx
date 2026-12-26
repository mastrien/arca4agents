import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, BirthdayView, DatesOverview, ProjectView } from "../api";
import { BirthdayDialog, BirthdayFormState } from "./BirthdayDialog";
import { parseBirthdayInput } from "./birthdayDate";
import { BirthdaysTab } from "./BirthdaysTab";
import { EventDialog, EventFormState } from "./EventDialog";
import { EMPTY_EVENT, EventDraft, QuickAddEvent } from "./QuickAddEvent";
import { HorizonFilter, KindFilter, UpcomingTab } from "./UpcomingTab";

type Tab = "upcoming" | "birthdays";

export interface DatesFocusRequest {
  seq: number;
  target: "upcoming" | "birthdays" | "add-event" | "add-birthday";
}

interface DatesProps {
  projects: ProjectView[];
  onBack: () => void;
  onBoardChanged: () => void;
  initialTab?: Tab;
  focusRequest?: DatesFocusRequest;
}

export default function Dates({ projects, onBack, onBoardChanged, initialTab = "upcoming", focusRequest }: DatesProps) {
  const [tab, setTab] = useState<Tab>(initialTab);
  const [overview, setOverview] = useState<DatesOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // O que foi digitado e filtrado fica aqui para sobreviver à troca de aba.
  const [horizon, setHorizon] = useState<HorizonFilter>("all");
  const [kindFilter, setKindFilter] = useState<KindFilter>("all");
  const [newEvent, setNewEvent] = useState<EventDraft>(EMPTY_EVENT);
  const [groupFilter, setGroupFilter] = useState("");
  const [byDate, setByDate] = useState(false);

  const [bdayForm, setBdayForm] = useState<BirthdayFormState | null>(null);
  const [eventForm, setEventForm] = useState<EventFormState | null>(null);
  const [modalError, setModalError] = useState<string | null>(null);
  const eventTitleInputRef = useRef<HTMLInputElement | null>(null);
  const bdayNameInputRef = useRef<HTMLInputElement | null>(null);

  const load = useCallback(async () => {
    try {
      const maxDays = tab === "upcoming" && horizon !== "all" ? Number(horizon) : undefined;
      const data = await api.datesOverview(maxDays);
      setOverview(data);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, [tab, horizon]);

  useEffect(() => {
    load();
  }, [load]);

  const closeForms = useCallback(() => {
    setBdayForm(null);
    setEventForm(null);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeForms();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeForms]);

  const openAddBirthday = useCallback(() => {
    setModalError(null);
    setBdayForm({ mode: "add", name: "", group: groupFilter, dateText: "", note: "" });
  }, [groupFilter]);

  // Pedido vindo da paleta. Cada um traz um `seq` novo e só é atendido uma vez.
  const lastHandledSeqRef = useRef(0);
  useEffect(() => {
    if (!focusRequest || focusRequest.seq === 0 || focusRequest.seq === lastHandledSeqRef.current) return;
    lastHandledSeqRef.current = focusRequest.seq;
    const { target } = focusRequest;
    setTab(target === "birthdays" || target === "add-birthday" ? "birthdays" : "upcoming");
    closeForms();
    if (target === "add-birthday") openAddBirthday();
    if (target !== "add-event" && target !== "add-birthday") return;
    const inputRef = target === "add-event" ? eventTitleInputRef : bdayNameInputRef;
    requestAnimationFrame(() => {
      setTimeout(() => {
        inputRef.current?.focus();
        if (target === "add-event") inputRef.current?.select();
      }, 0);
    });
  }, [focusRequest, closeForms, openAddBirthday]);

  const distinctGroups = useMemo(() => {
    if (!overview) return [];
    const counts = new Map<string, number>();
    for (const b of overview.birthdays) {
      counts.set(b.group, (counts.get(b.group) ?? 0) + 1);
    }
    return Array.from(counts.entries()).sort((a, b) => a[0].localeCompare(b[0], "pt-BR"));
  }, [overview]);

  /** Grava, relê as datas e avisa o quadro. O erro vai para `onError`. */
  const save = async (action: () => Promise<unknown>, onError: (message: string) => void) => {
    setBusy(true);
    try {
      await action();
      await load();
      onBoardChanged();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const addEvent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newEvent.title.trim() || !newEvent.date.trim() || busy) return;
    setError(null);
    await save(async () => {
      await api.addTrackedDate({
        title: newEvent.title.trim(),
        date: newEvent.date.trim(),
        project: newEvent.project || undefined,
        note: newEvent.note.trim() || undefined,
      });
      setNewEvent(EMPTY_EVENT);
    }, setError);
  };

  const dismissEvent = (id: number) => save(() => api.deleteTrackedDate(id), setError);
  const completeTask = (id: number) => save(() => api.moveTask(id, "DONE"), setError);

  const openEditBirthday = (b: BirthdayView) => {
    setModalError(null);
    setBdayForm({ mode: "edit", id: b.id, name: b.name, group: b.group, dateText: b.date_label, note: b.note ?? "" });
  };

  const saveBirthday = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!bdayForm || busy) return;
    const parsed = parseBirthdayInput(bdayForm.dateText);
    if (!parsed) {
      setModalError("Use o formato DD/MM ou DD/MM/AAAA.");
      return;
    }
    setModalError(null);
    await save(async () => {
      await sendBirthday(bdayForm, parsed);
      setBdayForm(null);
    }, setModalError);
  };

  const deleteBirthday = (id: number) =>
    save(
      async () => {
        await api.deleteBirthday(id);
        setBdayForm(null);
      },
      (message) => {
        setModalError(message);
        setError(message);
      },
    );

  const saveEvent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!eventForm || busy) return;
    setModalError(null);
    await save(async () => {
      await api.editTrackedDate(eventForm.id, {
        title: eventForm.title.trim(),
        date: eventForm.date.trim(),
        project: eventForm.project,
        note: eventForm.note.trim(),
      });
      setEventForm(null);
    }, setModalError);
  };

  return (
    <div className="dates-page">
      <div className="stats-head">
        <button className="btn-ghost" type="button" onClick={onBack}>
          ← Quadro
        </button>
        <h2>Datas</h2>
        <div className="segmented" role="tablist" aria-label="Modo de visualização">
          <button
            type="button"
            className={tab === "upcoming" ? "active" : ""}
            onClick={() => setTab("upcoming")}
          >
            Próximas datas
          </button>
          <button
            type="button"
            className={tab === "birthdays" ? "active" : ""}
            onClick={() => setTab("birthdays")}
          >
            Aniversários
          </button>
        </div>
        {tab === "birthdays" && (
          <button className="btn-primary dates-head-cta" type="button" onClick={openAddBirthday}>
            + Aniversário
          </button>
        )}
      </div>

      {error && <div className="dates-error">{error}</div>}

      {tab === "upcoming" ? (
        <>
          <QuickAddEvent projects={projects} draft={newEvent} onChange={setNewEvent} onSubmit={addEvent} busy={busy} titleRef={eventTitleInputRef} />
          <UpcomingTab
            overview={overview}
            horizon={horizon}
            setHorizon={setHorizon}
            kindFilter={kindFilter}
            setKindFilter={setKindFilter}
            busy={busy}
            actions={{
              editEvent: (item) => {
                setModalError(null);
                setEventForm({ id: item.id, title: item.title, date: item.date, project: item.project ?? "", note: item.note ?? "" });
              },
              dismissEvent,
              completeTask,
              editBirthday: openEditBirthday,
            }}
          />
        </>
      ) : (
        <BirthdaysTab
          overview={overview}
          distinctGroups={distinctGroups}
          groupFilter={groupFilter}
          setGroupFilter={setGroupFilter}
          byDate={byDate}
          setByDate={setByDate}
          onEdit={openEditBirthday}
          onDelete={deleteBirthday}
        />
      )}

      {bdayForm && (
        <BirthdayDialog
          form={bdayForm}
          onChange={setBdayForm}
          groups={distinctGroups}
          error={modalError}
          busy={busy}
          nameRef={bdayNameInputRef}
          onSave={saveBirthday}
          onDelete={deleteBirthday}
          onClose={() => setBdayForm(null)}
        />
      )}

      {eventForm && (
        <EventDialog
          form={eventForm}
          onChange={setEventForm}
          projects={projects}
          error={modalError}
          busy={busy}
          onSave={saveEvent}
          onDismiss={(id) => {
            setEventForm(null);
            void dismissEvent(id);
          }}
          onClose={() => setEventForm(null)}
        />
      )}
    </div>
  );
}

type BirthdayDate = NonNullable<ReturnType<typeof parseBirthdayInput>>;

/** Na edição, texto vazio e ano 0 apagam o que havia; ao criar, o campo só não vai. */
function sendBirthday(form: BirthdayFormState, { month, day, year }: BirthdayDate): Promise<unknown> {
  const name = form.name.trim();
  if (form.id !== undefined) {
    return api.editBirthday(form.id, { name, group: form.group.trim(), month, day, year: year ?? 0, note: form.note.trim() });
  }
  return api.addBirthday({ name, group: form.group.trim() || undefined, month, day, year, note: form.note.trim() || undefined });
}
