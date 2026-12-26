// Datas e períodos dos gráficos, sempre no fuso local e sem horas.

export type Granularity = "day" | "week" | "month";

const MONTHS = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
export const WEEKDAYS = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];
export function parseDay(s: string): Date {
  const [y, m, d] = s.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function dayKey(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

export function startOfWeek(d: Date): Date {
  return addDays(d, -((d.getDay() + 6) % 7)); // semana começa na segunda
}

export function ddmm(d: Date): string {
  return `${String(d.getDate()).padStart(2, "0")}/${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export interface Period {
  label: string;
  tip: string;
  key: string; // o mesmo que `periodKey` devolve para qualquer dia do período
  end: Date; // último dia do período
}

export function periodKey(d: Date, granularity: Granularity): string {
  return granularity === "day" ? dayKey(d) : granularity === "week" ? dayKey(startOfWeek(d)) : `${d.getFullYear()}-${d.getMonth()}`;
}

// 30 dias, 12 semanas ou 12 meses, terminando no período de hoje.
export function periods(today: Date, granularity: Granularity): Period[] {
  const out: Period[] = [];
  if (granularity === "day") {
    for (let i = 29; i >= 0; i--) {
      const d = addDays(today, -i);
      out.push({ label: ddmm(d), tip: `${WEEKDAYS[(d.getDay() + 6) % 7]}, ${ddmm(d)}`, key: periodKey(d, granularity), end: d });
    }
  } else if (granularity === "week") {
    const current = startOfWeek(today);
    for (let i = 11; i >= 0; i--) {
      const d = addDays(current, -7 * i);
      out.push({ label: ddmm(d), tip: `semana de ${ddmm(d)} a ${ddmm(addDays(d, 6))}`, key: periodKey(d, granularity), end: addDays(d, 6) });
    }
  } else {
    for (let i = 11; i >= 0; i--) {
      const d = new Date(today.getFullYear(), today.getMonth() - i, 1);
      const label = d.getMonth() === 0 || i === 11 ? `${MONTHS[d.getMonth()]} ${String(d.getFullYear()).slice(2)}` : MONTHS[d.getMonth()];
      out.push({ label, tip: `${MONTHS[d.getMonth()]} de ${d.getFullYear()}`, key: periodKey(d, granularity), end: new Date(d.getFullYear(), d.getMonth() + 1, 0) });
    }
  }
  return out;
}

export const LABEL_EVERY: Record<Granularity, number> = { day: 5, week: 2, month: 1 };
