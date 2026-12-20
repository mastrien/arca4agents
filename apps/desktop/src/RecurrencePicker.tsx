import { useEffect, useMemo, useState } from "react";

export type RecurrenceMode = "none" | "daily" | "periodic";

export const REPEAT_PRESETS = [3, 7, 14, 15, 30];
export const MIN_REPEAT_DAYS = 2;
export const MAX_REPEAT_DAYS = 3650;
const MAX_CHIPS = 60;
const LARGE_INTERVAL_CHIPS = 31;

const WEEKDAYS_SHORT = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

export function localToday(): Date {
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate());
}

export function toIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function parseIsoDate(iso: string | null | undefined): Date | null {
  if (!iso) return null;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return null;
  const y = Number(m[1]);
  const mo = Number(m[2]) - 1;
  const d = Number(m[3]);
  const dt = new Date(y, mo, d);
  return dt.getFullYear() === y && dt.getMonth() === mo && dt.getDate() === d ? dt : null;
}

export function addDays(base: Date, days: number): Date {
  return new Date(base.getFullYear(), base.getMonth(), base.getDate() + days);
}

export function diffDays(a: Date, b: Date): number {
  const utcA = Date.UTC(a.getFullYear(), a.getMonth(), a.getDate());
  const utcB = Date.UTC(b.getFullYear(), b.getMonth(), b.getDate());
  return Math.round((utcA - utcB) / 86_400_000);
}

export function formatDayMonth(d: Date): string {
  return `${String(d.getDate()).padStart(2, "0")}/${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export function nextPeriodicOnOrAfter(anchor: Date, intervalDays: number, from: Date): Date {
  if (diffDays(anchor, from) >= 0) return anchor;
  const elapsed = diffDays(from, anchor);
  const k = Math.floor((elapsed + intervalDays - 1) / intervalDays);
  return addDays(anchor, k * intervalDays);
}

export function clampRepeatDays(raw: number): number {
  if (!Number.isFinite(raw)) return 15;
  return Math.max(MIN_REPEAT_DAYS, Math.min(MAX_REPEAT_DAYS, Math.trunc(raw)));
}

function chipLabel(d: Date, offset: number): string {
  if (offset === 0) return `Hoje · ${formatDayMonth(d)}`;
  if (offset === 1) return `Amanhã · ${formatDayMonth(d)}`;
  return `${WEEKDAYS_SHORT[d.getDay()]} · ${formatDayMonth(d)}`;
}

interface RecurrencePickerProps {
  mode: RecurrenceMode;
  intervalDays: number;
  anchorIso: string;
  onModeChange: (mode: RecurrenceMode) => void;
  onIntervalChange: (days: number) => void;
  onAnchorChange: (iso: string) => void;
  compact?: boolean;
}

export function RecurrencePicker({
  mode,
  intervalDays,
  anchorIso,
  onModeChange,
  onIntervalChange,
  onAnchorChange,
  compact = false,
}: RecurrencePickerProps) {
  const today = useMemo(() => localToday(), []);
  const todayIso = toIsoDate(today);
  const validDays = clampRepeatDays(intervalDays);
  const maxIso = toIsoDate(addDays(today, validDays - 1));
  const [draftInterval, setDraftInterval] = useState(() => String(intervalDays));

  useEffect(() => {
    setDraftInterval(String(intervalDays));
  }, [intervalDays]);

  const effectiveStart = useMemo(() => {
    const parsed = parseIsoDate(anchorIso);
    if (!parsed) return today;
    const onGrid = nextPeriodicOnOrAfter(parsed, validDays, today);
    const offset = diffDays(onGrid, today);
    if (offset >= 0 && offset < validDays) return onGrid;
    return parsed;
  }, [anchorIso, today, validDays]);

  const effectiveStartIso = toIsoDate(effectiveStart);

  const chipCount = validDays <= MAX_CHIPS ? validDays : LARGE_INTERVAL_CHIPS;
  const rangeDays = useMemo(
    () => Array.from({ length: chipCount }, (_, i) => ({ offset: i, date: addDays(today, i), iso: toIsoDate(addDays(today, i)) })),
    [today, chipCount],
  );

  const upcomingPreview = useMemo(
    () => [1, 2, 3].map((k) => formatDayMonth(addDays(effectiveStart, k * validDays))),
    [effectiveStart, validDays],
  );

  const selectInterval = (days: number) => {
    const next = clampRepeatDays(days);
    onIntervalChange(next);
    const parsed = parseIsoDate(anchorIso);
    if (!parsed) {
      onAnchorChange(todayIso);
      return;
    }
    const offset = diffDays(parsed, today);
    if (offset < 0 || offset >= next) {
      onAnchorChange(todayIso);
    }
  };

  return (
    <div className={`recurrence-picker ${compact ? "is-compact" : ""}`}>
      <div className="recurrence-head">
        <span className="recurrence-label">Repetição</span>
        <div className="segmented recurrence-modes" role="group" aria-label="Modo de repetição">
          {(
            [
              ["none", "Não repete"],
              ["daily", "Diária"],
              ["periodic", "Periódica"],
            ] as [RecurrenceMode, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={mode === value ? "active" : ""}
              onClick={() => {
                onModeChange(value);
                if (value === "periodic" && !parseIsoDate(anchorIso)) {
                  onAnchorChange(todayIso);
                }
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {mode === "periodic" && (
        <div className="recurrence-body">
          <div className="recurrence-interval-row">
            <label className="field recurrence-interval-field">
              A cada
              <input
                type="number"
                className="mono"
                min={MIN_REPEAT_DAYS}
                max={MAX_REPEAT_DAYS}
                value={draftInterval}
                aria-label="Intervalo em dias"
                onChange={(e) => {
                  const raw = e.target.value;
                  setDraftInterval(raw);
                  if (raw.trim() === "") return;
                  const n = Number(raw);
                  if (Number.isFinite(n)) onIntervalChange(n);
                }}
                onBlur={() => {
                  const raw = draftInterval.trim();
                  const next = raw === "" ? clampRepeatDays(intervalDays) : clampRepeatDays(Number(raw));
                  setDraftInterval(String(next));
                  selectInterval(next);
                }}
              />
              dias
            </label>
            <div className="recurrence-presets" role="group" aria-label="Atalhos de intervalo">
              {REPEAT_PRESETS.map((days) => (
                <button
                  key={days}
                  type="button"
                  className={`recurrence-chip ${validDays === days ? "active" : ""}`}
                  onClick={() => selectInterval(days)}
                >
                  {days}d
                </button>
              ))}
            </div>
          </div>

          <div className="recurrence-start-head">
            <span className="recurrence-sublabel">Quando começa (próximos {validDays} dias)</span>
            {validDays > MAX_CHIPS && (
              <input
                type="date"
                className="mono recurrence-date-input"
                min={todayIso}
                max={maxIso}
                value={effectiveStartIso >= todayIso && effectiveStartIso <= maxIso ? effectiveStartIso : todayIso}
                aria-label="Escolher data inicial"
                onChange={(e) => {
                  if (e.target.value) onAnchorChange(e.target.value);
                }}
              />
            )}
          </div>

          <div className="recurrence-days" role="group" aria-label="Escolha o dia de início">
            {rangeDays.map(({ offset, date, iso }) => (
              <button
                key={iso}
                type="button"
                className={`recurrence-day ${effectiveStartIso === iso ? "active" : ""}`}
                onClick={() => onAnchorChange(iso)}
              >
                {chipLabel(date, offset)}
              </button>
            ))}
          </div>

          <div className="recurrence-preview muted small">
            Começa em <strong className="mono">{formatDayMonth(effectiveStart)}</strong> · Próximas:{" "}
            <span className="mono">{upcomingPreview.join(", ")}</span>
          </div>
        </div>
      )}
    </div>
  );
}
