// Séries dos gráficos ao longo do tempo: estante, carrinho e concluídas, e concluídas por projeto.

import { PROJECT_COLORS, projectColor, StatusSnapshot } from "../api";
import { dayKey, Granularity, parseDay, periodKey, periods } from "./periods";

export const NO_PROJECT = "sem projeto";

export interface DoneEntry {
  day: string; // AAAA-MM-DD
  project: string | null;
  agent: string | null;
  daily: boolean;
}

// Uma série do gráfico de concluídas por projeto: um projeto, "sem projeto" ou "outros".
export interface ProjectSeries {
  key: string;
  label: string;
  color: string;
  total: number; // concluídas no período inteiro (ordem da pilha)
}

export interface ProjectBucket {
  label: string;
  tip: string;
  counts: Map<string, number>; // chave da série → concluídas no período
}

export interface Bucket {
  label: string; // eixo
  tip: string; // tooltip
  count: number;
}

export type Series = "shelf" | "cart" | "done";

// Ordem da pilha, de baixo para cima. As cores (slots 1-3 da paleta validada) ficam no CSS.
export const SERIES: { key: Series; label: string }[] = [
  { key: "shelf", label: "Estante" },
  { key: "cart", label: "Carrinho" },
  { key: "done", label: "Concluídas" },
];

export interface TimeBucket {
  label: string;
  tip: string;
  done: number; // concluídas durante o período
  shelf: number | null; // tamanho no fim do período; null antes da primeira foto
  cart: number | null;
}

export function seriesValue(b: TimeBucket, key: Series): number {
  return (key === "done" ? b.done : b[key]) ?? 0;
}

// Estado da lista no fim do dia `key`: a foto desse dia ou a última antes dele, porque um dia
// sem foto é um dia sem escritas nas tarefas.
export function snapshotAt(snapshots: StatusSnapshot[], key: string): StatusSnapshot | null {
  let found: StatusSnapshot | null = null;
  for (const s of snapshots) {
    if (s.date > key) break;
    found = s;
  }
  return found;
}

export function timeline(entries: DoneEntry[], snapshots: StatusSnapshot[], today: Date, granularity: Granularity): TimeBucket[] {
  const counts = new Map<string, number>();
  for (const e of entries) {
    const k = periodKey(parseDay(e.day), granularity);
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  // A foto de estante/carrinho vale para o último dia do período (no máximo hoje).
  return periods(today, granularity).map((p) => {
    const snap = snapshotAt(snapshots, dayKey(p.end > today ? today : p.end));
    return { label: p.label, tip: p.tip, done: counts.get(p.key) ?? 0, shelf: snap?.shelf ?? null, cart: snap?.cart ?? null };
  });
}

export interface ProjectChartData {
  series: ProjectSeries[];
  buckets: ProjectBucket[];
}

const MAX_PROJECT_SERIES = 6;
const NONE_KEY = "\u0000sem";
const OTHERS_KEY = "\u0000outros";
// O cinza da paleta se confunde com "sem projeto" e "outros": só vale quando é a cor própria.
const FALLBACK_COLORS = PROJECT_COLORS.filter((c) => c !== "#5A615C");

// Séries e colunas do gráfico. A ordem da pilha é a mesma em todas as colunas: o projeto com mais
// concluídas no período fica embaixo; "outros" e "sem projeto" ficam em cima. As cores são
// distintas dentro do gráfico: cada projeto fica com a sua cor de sempre se ela estiver livre,
// senão com a próxima livre (a cor vem de um hash do nome, e projetos diferentes colidem).
export function projectChart(entries: DoneEntry[], today: Date, granularity: Granularity): ProjectChartData {
  const ps = periods(today, granularity);
  const inRange = new Set(ps.map((p) => p.key));
  const entriesIn = entries.filter((e) => inRange.has(periodKey(parseDay(e.day), granularity)));

  const { named, othersCount } = rankProjects(entriesIn);
  const shownNames = new Set(named.map(([name]) => name));
  const seriesOf = (project: string | null) => (!project ? NONE_KEY : shownNames.has(project) ? project : OTHERS_KEY);

  const series = namedSeries(named);
  const othersTotal = entriesIn.filter((e) => seriesOf(e.project) === OTHERS_KEY).length;
  if (othersTotal) series.push({ key: OTHERS_KEY, label: `outros (${othersCount})`, color: "var(--others)", total: othersTotal });
  const noneTotal = entriesIn.filter((e) => !e.project).length;
  if (noneTotal) series.push({ key: NONE_KEY, label: NO_PROJECT, color: "var(--idle)", total: noneTotal });

  const byPeriod = new Map<string, Map<string, number>>();
  for (const e of entriesIn) {
    const k = periodKey(parseDay(e.day), granularity);
    const counts = byPeriod.get(k) ?? new Map<string, number>();
    const s = seriesOf(e.project);
    counts.set(s, (counts.get(s) ?? 0) + 1);
    byPeriod.set(k, counts);
  }
  const buckets = ps.map((p) => ({ label: p.label, tip: p.tip, counts: byPeriod.get(p.key) ?? new Map<string, number>() }));
  return { series, buckets };
}

/** Os projetos com série própria, do que tem mais concluídas para o que tem menos, e quantos ficaram de fora. */
function rankProjects(entries: DoneEntry[]): { named: [string, number][]; othersCount: number } {
  const totals = new Map<string, number>();
  for (const e of entries) if (e.project) totals.set(e.project, (totals.get(e.project) ?? 0) + 1);
  // Empate: nome em minúsculas por unidade de código, igual ao celular (localeCompare daria outra
  // ordem lá, e as cores dos projetos empatados trocariam entre os aparelhos).
  const byName = (a: string, b: string) => (a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : a < b ? -1 : a > b ? 1 : 0);
  const ranked = [...totals.entries()].sort((a, b) => b[1] - a[1] || byName(a[0], b[0]));
  const named = ranked.slice(0, ranked.length > MAX_PROJECT_SERIES ? MAX_PROJECT_SERIES - 1 : MAX_PROJECT_SERIES);
  return { named, othersCount: ranked.length - named.length };
}

function namedSeries(named: [string, number][]): ProjectSeries[] {
  const used = new Set<string>();
  return named.map(([name, total]) => {
    let color = projectColor(name);
    if (used.has(color)) color = FALLBACK_COLORS.find((c) => !used.has(c)) ?? color;
    used.add(color);
    return { key: name, label: name, color, total };
  });
}
