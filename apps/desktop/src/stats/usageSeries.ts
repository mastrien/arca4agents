// As leituras de cota viram séries em degraus, uma por janela de limite.
import { UsageSample } from "../api";

export const AGENT_NAMES: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex", antigravity: "Antigravity" };
export const WEEKDAYS = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

export function parseTime(s: string): number {
  const [d, t = "00:00:00"] = s.split(" ");
  const [y, m, day] = d.split("-").map(Number);
  const [h, min, sec] = t.split(":").map(Number);
  return new Date(y, m - 1, day, h, min, sec).getTime();
}

export const p2 = (n: number) => String(n).padStart(2, "0");

export function hhmm(t: number): string {
  const d = new Date(t);
  return `${p2(d.getHours())}:${p2(d.getMinutes())}`;
}

export function dayLabel(t: number): string {
  const d = new Date(t);
  return `${WEEKDAYS[d.getDay()]} ${p2(d.getDate())}/${p2(d.getMonth() + 1)}`;
}

export function duration(ms: number): string {
  const minutes = Math.max(0, Math.round(ms / 60000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${mins}min`;
  return `${mins}min`;
}

export function windowLabel(key: string, minutes: number | null): string {
  if (minutes === null) return key;
  const base = minutes % 1440 === 0 ? `${minutes / 1440} dias` : minutes % 60 === 0 ? `${minutes / 60} h` : `${minutes} min`;
  const extra = key.includes(":") ? key.split(":")[0] : key.startsWith("seven_day_") ? key.slice("seven_day_".length) : null;
  return extra ? `${base} · ${extra}` : base;
}

export interface Point {
  t: number;
  v: number;
}

export interface Series {
  id: string;
  agent: string;
  title: string;
  windowMinutes: number;
  latest: UsageSample;
  // Degraus: o valor de cada ponto vale até o próximo. As viradas conhecidas (resets_at)
  // entram como pontos em 0, porque a cota zera de fato nessa hora.
  points: Point[];
}

export function buildSeries(samples: UsageSample[], now: number): Series[] {
  const groups = new Map<string, UsageSample[]>();
  for (const s of samples) {
    const id = `${s.agent}|${s.window_key}`;
    groups.set(id, [...(groups.get(id) ?? []), s]);
  }
  const out: Series[] = [];
  for (const [id, list] of groups) {
    const points: Point[] = [];
    list.forEach((s, i) => {
      const t = parseTime(s.sampled_at);
      points.push({ t, v: s.used_percent });
      const reset = s.resets_at ? parseTime(s.resets_at) : null;
      const next = i + 1 < list.length ? parseTime(list[i + 1].sampled_at) : now;
      if (reset !== null && reset > t && reset < next) points.push({ t: reset, v: 0 });
    });
    const latest = list[list.length - 1];
    out.push({
      id,
      agent: latest.agent,
      title: `${AGENT_NAMES[latest.agent] ?? latest.agent} · ${windowLabel(latest.window_key, latest.window_minutes)}`,
      windowMinutes: latest.window_minutes ?? Number.MAX_SAFE_INTEGER,
      latest,
      points,
    });
  }
  // Agente, depois o grupo da chave (`gemini:weekly`, `x:primary`), depois o tamanho da janela.
  const group = (s: Series) => (s.latest.window_key.includes(":") ? s.latest.window_key.split(":")[0] : "");
  return out.sort((a, b) => a.agent.localeCompare(b.agent) || group(a).localeCompare(group(b)) || a.windowMinutes - b.windowMinutes);
}

// Valor em `t`: o último ponto em ou antes dele; null antes da primeira leitura.
export function valueAt(points: Point[], t: number): number | null {
  let found: number | null = null;
  for (const p of points) {
    if (p.t > t) break;
    found = p.v;
  }
  return found;
}

// Cada item oculta um agente inteiro (`codex`) ou uma janela dele (`antigravity|gemini:weekly`).
// Mesma regra de `usage::is_hidden` no núcleo.
export function isHidden(hidden: string[], agent: string, windowKey: string): boolean {
  return hidden.some((k) => k === agent || k === `${agent}|${windowKey}`);
}

export function toggle(list: string[], key: string): string[] {
  return list.includes(key) ? list.filter((k) => k !== key) : [...list, key];
}
