// Página de gráficos: tudo é calculado aqui a partir do histórico, das fotos diárias de
// estante/carrinho e do board sem filtro.
// É uma versão demonstrativa; o que sobreviver à avaliação vai também para o celular.
import { useEffect, useMemo, useState } from "react";
import { AgentTime, AgentTimeCell, api, Board, HistoryView, PROJECT_COLORS, projectColor, StatusSnapshot } from "./api";
import Usage from "./Usage";

type Granularity = "day" | "week" | "month";

interface DoneEntry {
  day: string; // AAAA-MM-DD
  project: string | null;
  agent: string | null;
  daily: boolean;
}

// Uma série do gráfico de concluídas por projeto: um projeto, "sem projeto" ou "outros".
interface ProjectSeries {
  key: string;
  label: string;
  color: string;
  total: number; // concluídas no período inteiro (ordem da pilha)
}

interface ProjectBucket {
  label: string;
  tip: string;
  counts: Map<string, number>; // chave da série → concluídas no período
}

const MONTHS = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
const WEEKDAYS = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];
const NO_PROJECT = "sem projeto";

// ---------- Datas (sempre no fuso local, sem horas) ----------

function parseDay(s: string): Date {
  const [y, m, d] = s.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}

function dayKey(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
}

function startOfWeek(d: Date): Date {
  return addDays(d, -((d.getDay() + 6) % 7)); // semana começa na segunda
}

function ddmm(d: Date): string {
  return `${String(d.getDate()).padStart(2, "0")}/${String(d.getMonth() + 1).padStart(2, "0")}`;
}

interface Bucket {
  label: string; // eixo
  tip: string; // tooltip
  count: number;
}

type Series = "shelf" | "cart" | "done";

// Ordem da pilha, de baixo para cima. As cores (slots 1-3 da paleta validada) ficam no CSS.
const SERIES: { key: Series; label: string }[] = [
  { key: "shelf", label: "Estante" },
  { key: "cart", label: "Carrinho" },
  { key: "done", label: "Concluídas" },
];

interface TimeBucket {
  label: string;
  tip: string;
  done: number; // concluídas durante o período
  shelf: number | null; // tamanho no fim do período; null antes da primeira foto
  cart: number | null;
}

function seriesValue(b: TimeBucket, key: Series): number {
  return (key === "done" ? b.done : b[key]) ?? 0;
}

// Estado da lista no fim do dia `key`: a foto desse dia ou a última antes dele, porque um dia
// sem foto é um dia sem escritas nas tarefas.
function snapshotAt(snapshots: StatusSnapshot[], key: string): StatusSnapshot | null {
  let found: StatusSnapshot | null = null;
  for (const s of snapshots) {
    if (s.date > key) break;
    found = s;
  }
  return found;
}

// ---------- Períodos (os dois gráficos ao longo do tempo usam os mesmos) ----------

interface Period {
  label: string;
  tip: string;
  key: string; // o mesmo que `periodKey` devolve para qualquer dia do período
  end: Date; // último dia do período
}

function periodKey(d: Date, granularity: Granularity): string {
  return granularity === "day" ? dayKey(d) : granularity === "week" ? dayKey(startOfWeek(d)) : `${d.getFullYear()}-${d.getMonth()}`;
}

// 30 dias, 12 semanas ou 12 meses, terminando no período de hoje.
function periods(today: Date, granularity: Granularity): Period[] {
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

const LABEL_EVERY: Record<Granularity, number> = { day: 5, week: 2, month: 1 };

function timeline(entries: DoneEntry[], snapshots: StatusSnapshot[], today: Date, granularity: Granularity): TimeBucket[] {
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

// ---------- Concluídas por projeto ----------

const MAX_PROJECT_SERIES = 6;
const NONE_KEY = "\u0000sem";
const OTHERS_KEY = "\u0000outros";
// O cinza da paleta se confunde com "sem projeto" e "outros": só vale quando é a cor própria.
const FALLBACK_COLORS = PROJECT_COLORS.filter((c) => c !== "#5A615C");

// Séries e colunas do gráfico. A ordem da pilha é a mesma em todas as colunas: o projeto com mais
// concluídas no período fica embaixo; "outros" e "sem projeto" ficam em cima. As cores são
// distintas dentro do gráfico: cada projeto fica com a sua cor de sempre se ela estiver livre,
// senão com a próxima livre (a cor vem de um hash do nome, e projetos diferentes colidem).
function projectChart(entries: DoneEntry[], today: Date, granularity: Granularity): { series: ProjectSeries[]; buckets: ProjectBucket[] } {
  const ps = periods(today, granularity);
  const inRange = new Set(ps.map((p) => p.key));
  const entriesIn = entries.filter((e) => inRange.has(periodKey(parseDay(e.day), granularity)));

  const totals = new Map<string, number>();
  for (const e of entriesIn) if (e.project) totals.set(e.project, (totals.get(e.project) ?? 0) + 1);
  // Empate: nome em minúsculas por unidade de código, igual ao celular (localeCompare daria outra
  // ordem lá, e as cores dos projetos empatados trocariam entre os aparelhos).
  const byName = (a: string, b: string) => (a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : a < b ? -1 : a > b ? 1 : 0);
  const ranked = [...totals.entries()].sort((a, b) => b[1] - a[1] || byName(a[0], b[0]));
  const named = ranked.slice(0, ranked.length > MAX_PROJECT_SERIES ? MAX_PROJECT_SERIES - 1 : MAX_PROJECT_SERIES);
  const shownNames = new Set(named.map(([name]) => name));
  const seriesOf = (project: string | null) => (!project ? NONE_KEY : shownNames.has(project) ? project : OTHERS_KEY);

  const used = new Set<string>();
  const series: ProjectSeries[] = named.map(([name, total]) => {
    let color = projectColor(name);
    if (used.has(color)) color = FALLBACK_COLORS.find((c) => !used.has(c)) ?? color;
    used.add(color);
    return { key: name, label: name, color, total };
  });
  const othersTotal = entriesIn.filter((e) => seriesOf(e.project) === OTHERS_KEY).length;
  if (othersTotal) series.push({ key: OTHERS_KEY, label: `outros (${ranked.length - named.length})`, color: "var(--others)", total: othersTotal });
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

// Escala do eixo: passos de 1, 2 ou 5 × 10^k, uns 4 intervalos.
function niceScale(max: number): { top: number; ticks: number[] } {
  if (max <= 0) return { top: 4, ticks: [0, 2, 4] };
  const raw = max / 4;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = Math.max(1, [1, 2, 5, 10].map((m) => m * pow).find((s) => s >= raw) ?? pow * 10);
  const top = Math.ceil(max / step) * step;
  const ticks: number[] = [];
  for (let t = 0; t <= top; t += step) ticks.push(t);
  return { top, ticks };
}

function percent(part: number, total: number): string {
  if (!total) return "0%";
  const p = (part / total) * 100;
  return p > 0 && p < 1 ? "<1%" : `${Math.round(p)}%`;
}

// ---------- Página ----------

export default function Stats({ onBack }: { onBack: () => void }) {
  const [history, setHistory] = useState<HistoryView[] | null>(null);
  const [snapshots, setSnapshots] = useState<StatusSnapshot[] | null>(null);
  const [board, setBoard] = useState<Board | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [granularity, setGranularity] = useState<Granularity>("week");
  const [includeDaily, setIncludeDaily] = useState(true);
  const [visible, setVisible] = useState<Record<Series, boolean>>({ shelf: true, cart: true, done: true });
  const [projectGranularity, setProjectGranularity] = useState<Granularity>("day");
  const [hiddenProjects, setHiddenProjects] = useState<Set<string>>(new Set());

  useEffect(() => {
    Promise.all([api.history(), api.statusSnapshots(), api.board({ authors: "all" })])
      .then(([h, s, b]) => {
        setHistory(h);
        setSnapshots(s);
        setBoard(b);
      })
      .catch((e) => setError(String(e)));
  }, []);

  const data = useMemo(() => {
    if (!history || !snapshots || !board) return null;
    const today = parseDay(board.today);
    // O histórico só recebe as concluídas na virada do dia; as de hoje vêm do board.
    const all: DoneEntry[] = [
      ...history.map((h) => ({ day: h.date.slice(0, 10), project: h.project, agent: h.agent, daily: h.daily })),
      ...board.done.map((t) => ({ day: board.today, project: t.project, agent: t.agent, daily: t.daily })),
    ];
    const done = includeDaily ? all : all.filter((e) => !e.daily);

    const thisWeek = dayKey(startOfWeek(today));
    const lastWeek = dayKey(addDays(startOfWeek(today), -7));
    const weekKey = (e: DoneEntry) => dayKey(startOfWeek(parseDay(e.day)));
    const eightWeeksAgo = dayKey(addDays(startOfWeek(today), -56));

    const days = new Set(done.map((e) => e.day));
    let streak = 0;
    let cursor = days.has(board.today) ? today : addDays(today, -1); // hoje ainda pode entrar
    while (days.has(dayKey(cursor))) {
      streak++;
      cursor = addDays(cursor, -1);
    }

    const byWeekday = WEEKDAYS.map((label, i) => ({ label, tip: label, count: 0, i }));
    for (const e of done) byWeekday[(parseDay(e.day).getDay() + 6) % 7].count++;

    return {
      total: done.length,
      thisWeek: done.filter((e) => weekKey(e) === thisWeek).length,
      lastWeek: done.filter((e) => weekKey(e) === lastWeek).length,
      weeklyAverage: done.filter((e) => e.day >= eightWeeksAgo && weekKey(e) !== thisWeek).length / 8,
      streak,
      byAgent: done.filter((e) => e.agent).length,
      timeline: timeline(done, snapshots, today, granularity),
      projectChart: projectChart(done, today, projectGranularity),
      trackedSince: snapshots[0]?.date ?? null,
      byWeekday,
      doneByProject: groupCount(done.map((e) => e.project)),
      doneByAuthor: groupCount(done.map((e) => e.agent ?? "você")),
      cartByProject: groupCount(board.cart.map((t) => t.project)),
      shelfByProject: groupCount(board.shelf.map((t) => t.project)),
      cartTotal: board.cart.length,
      shelfTotal: board.shelf.length,
    };
  }, [history, snapshots, board, granularity, projectGranularity, includeDaily]);

  return (
    <div className="stats">
      <div className="stats-head">
        <button type="button" className="btn-ghost" onClick={onBack}>← Quadro</button>
        <h1>Gráficos</h1>
        <span className="muted small">versão de avaliação: diga o que fica e o que sai</span>
        <label className="field stats-daily">
          <input type="checkbox" checked={includeDaily} onChange={(e) => setIncludeDaily(e.target.checked)} />
          contar diárias
        </label>
      </div>

      {error && <div className="error">{error}</div>}
      {!data && !error && <p className="muted">Carregando…</p>}

      {data && (
        <>
          <section className="tiles" aria-label="Resumo">
            <Tile label="Esta semana" value={data.thisWeek} note={`semana passada: ${data.lastWeek}`} />
            <Tile label="Média por semana" value={data.weeklyAverage.toLocaleString("pt-BR", { maximumFractionDigits: 1 })} note="últimas 8 semanas completas" />
            <Tile label="Sequência" value={data.streak} note={data.streak === 1 ? "dia seguido concluindo algo" : "dias seguidos concluindo algo"} />
            <Tile label="Concluídas no total" value={data.total} note={`${percent(data.byAgent, data.total)} criadas por agentes`} />
            <Tile label="Abertas" value={data.cartTotal + data.shelfTotal} note={`${data.cartTotal} no carrinho · ${data.shelfTotal} na estante`} />
          </section>

          <Usage />

          <AgentTimePanel />

          {/* Esquerda: os gráficos de barras verticais. Direita: todos os cards de percentual, empilhados. */}
          <div className="stats-layout">
            <div className="stats-main">
              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Ao longo do tempo</h2>
                  <div className="series-toggles" role="group" aria-label="Categorias">
                    {SERIES.map((s) => (
                      <button
                        key={s.key}
                        className={`series-toggle ${visible[s.key] ? "on" : ""}`}
                        aria-pressed={visible[s.key]}
                        onClick={() => setVisible({ ...visible, [s.key]: !visible[s.key] })}
                      >
                        <span className={`swatch ${s.key}`} />
                        {s.label}
                      </button>
                    ))}
                  </div>
                  <GranularityPicker value={granularity} onChange={setGranularity} />
                </div>
                <StackedChart buckets={data.timeline} visible={visible} labelEvery={LABEL_EVERY[granularity]} />
                {data.trackedSince && (visible.shelf || visible.cart) && (
                  <p className="muted small chart-note">
                    Estante e carrinho: tamanho da lista no fim de cada período, registrado desde {data.trackedSince.split("-").reverse().join("/")}. Concluídas: histórico
                    inteiro.
                  </p>
                )}
              </section>

              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Projetos ao longo do tempo</h2>
                  <div className="series-toggles" role="group" aria-label="Projetos">
                    {data.projectChart.series.map((s) => (
                      <button
                        key={s.key}
                        className={`series-toggle ${hiddenProjects.has(s.key) ? "" : "on"}`}
                        aria-pressed={!hiddenProjects.has(s.key)}
                        title={`${s.total} no período`}
                        onClick={() => {
                          const next = new Set(hiddenProjects);
                          if (!next.delete(s.key)) next.add(s.key);
                          setHiddenProjects(next);
                        }}
                      >
                        <span className="swatch" style={{ background: s.color }} />
                        {s.label}
                      </button>
                    ))}
                  </div>
                  <GranularityPicker value={projectGranularity} onChange={setProjectGranularity} />
                </div>
                {data.projectChart.series.length === 0 ? (
                  <p className="muted">Nenhuma concluída no período.</p>
                ) : (
                  <ProjectChart chart={data.projectChart} hidden={hiddenProjects} labelEvery={LABEL_EVERY[projectGranularity]} />
                )}
              </section>

              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Por dia da semana</h2>
                  <span className="hint">desde o início</span>
                </div>
                <BarChart buckets={data.byWeekday} labelEvery={1} compact />
              </section>
            </div>

            <aside className="stats-side">
              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Carrinho por projeto</h2>
                  <span className="count">{data.cartTotal}</span>
                </div>
                <RankedBars rows={data.cartByProject} total={data.cartTotal} empty="Carrinho vazio." />
              </section>
              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Estante por projeto</h2>
                  <span className="count">{data.shelfTotal}</span>
                </div>
                <RankedBars rows={data.shelfByProject} total={data.shelfTotal} empty="Estante vazia." />
              </section>
              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Concluídas por projeto</h2>
                  <span className="hint">desde o início</span>
                </div>
                <RankedBars rows={data.doneByProject} total={data.total} empty="Nada concluído ainda." />
              </section>
              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Concluídas por autor da tarefa</h2>
                  <span className="hint">quem criou</span>
                </div>
                <RankedBars rows={data.doneByAuthor} total={data.total} empty="Nada concluído ainda." neutral />
              </section>
            </aside>
          </div>
        </>
      )}
    </div>
  );
}

function groupCount(keys: (string | null)[]): { name: string; count: number; isNone: boolean }[] {
  const map = new Map<string, number>();
  for (const k of keys) map.set(k ?? "", (map.get(k ?? "") ?? 0) + 1);
  return [...map.entries()]
    .map(([name, count]) => ({ name: name || NO_PROJECT, count, isNone: !name }))
    .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}

// ---------- Peças ----------

function Tile({ label, value, note }: { label: string; value: number | string; note: string }) {
  return (
    <div className="tile">
      <span className="tile-label">{label}</span>
      <span className="tile-value">{value}</span>
      <span className="muted small">{note}</span>
    </div>
  );
}

// Eixo y, grade e rótulos do eixo x; cada filho é uma coluna (slot) do gráfico.
function ChartFrame({ top, ticks, labels, labelEvery, compact, children }: { top: number; ticks: number[]; labels: string[]; labelEvery: number; compact?: boolean; children: React.ReactNode }) {
  // Rótulos contados a partir do fim: a coluna mais recente sempre tem o seu.
  const showLabel = (i: number) => (labels.length - 1 - i) % labelEvery === 0;
  return (
    <div className={`bar-chart ${compact ? "compact" : ""}`}>
      <div className="bar-y" aria-hidden="true">
        {[...ticks].reverse().map((t) => (
          <span key={t} style={{ bottom: `${(t / top) * 100}%` }}>
            {t}
          </span>
        ))}
      </div>
      <div className="bar-plot">
        {ticks.map((t) => (
          <div key={t} className={`bar-grid ${t === 0 ? "base" : ""}`} style={{ bottom: `${(t / top) * 100}%` }} />
        ))}
        <div className="bar-row">{children}</div>
      </div>
      <div />
      <div className="bar-x" aria-hidden="true">
        {labels.map((label, i) => (
          <span key={i}>{showLabel(i) ? label : ""}</span>
        ))}
      </div>
    </div>
  );
}

// Nas pontas o tooltip abre para dentro, para não sair do painel.
function tipSide(i: number, n: number): string {
  return i < n * 0.2 ? "start" : i >= n * 0.8 ? "end" : "";
}

function BarChart({ buckets, labelEvery, compact }: { buckets: Bucket[]; labelEvery: number; compact?: boolean }) {
  const { top, ticks } = niceScale(Math.max(...buckets.map((b) => b.count)));
  return (
    <ChartFrame top={top} ticks={ticks} labels={buckets.map((b) => b.label)} labelEvery={labelEvery} compact={compact}>
      {buckets.map((b, i) => (
        <div key={i} className="bar-slot" tabIndex={0} aria-label={`${b.tip}: ${b.count}`}>
          <div className="bar" style={{ height: `${(b.count / top) * 100}%` }} />
          <div className={`bar-tip ${tipSide(i, buckets.length)}`} role="tooltip">
            <div>
              <strong>{b.count}</strong> {b.count === 1 ? "concluída" : "concluídas"}
            </div>
            <span>{b.tip}</span>
          </div>
        </div>
      ))}
    </ChartFrame>
  );
}

// Uma coluna por período, com as categorias visíveis empilhadas (estante embaixo).
function StackedChart({ buckets, visible, labelEvery }: { buckets: TimeBucket[]; visible: Record<Series, boolean>; labelEvery: number }) {
  const shown = SERIES.filter((s) => visible[s.key]);
  const totals = buckets.map((b) => shown.reduce((sum, s) => sum + seriesValue(b, s.key), 0));
  const { top, ticks } = niceScale(Math.max(0, ...totals));
  const shownValue = (b: TimeBucket, key: Series) => (key !== "done" && b[key] === null ? "sem registro" : String(seriesValue(b, key)));
  return (
    <ChartFrame top={top} ticks={ticks} labels={buckets.map((b) => b.label)} labelEvery={labelEvery}>
      {buckets.map((b, i) => (
        <div key={i} className="bar-slot" tabIndex={0} aria-label={`${b.tip}: ${shown.map((s) => `${s.label} ${shownValue(b, s.key)}`).join(", ")}`}>
          <div className="stack" style={{ height: `${(totals[i] / top) * 100}%` }}>
            {shown
              .filter((s) => seriesValue(b, s.key) > 0)
              .map((s) => (
                <div key={s.key} className={`seg ${s.key}`} style={{ flexGrow: seriesValue(b, s.key) }} />
              ))}
          </div>
          {shown.length > 0 && (
            <div className={`bar-tip ${tipSide(i, buckets.length)}`} role="tooltip">
              <span>{b.tip}</span>
              {[...shown].reverse().map((s) => (
                <div key={s.key} className="tip-row">
                  <span className={`swatch ${s.key}`} />
                  {s.label}
                  <strong>{shownValue(b, s.key)}</strong>
                </div>
              ))}
            </div>
          )}
        </div>
      ))}
    </ChartFrame>
  );
}

function GranularityPicker({ value, onChange }: { value: Granularity; onChange: (g: Granularity) => void }) {
  return (
    <div className="segmented small-seg" role="group" aria-label="Agrupar por">
      {(
        [
          ["day", "Dia"],
          ["week", "Semana"],
          ["month", "Mês"],
        ] as [Granularity, string][]
      ).map(([g, label]) => (
        <button key={g} className={value === g ? "active" : ""} onClick={() => onChange(g)}>
          {label}
        </button>
      ))}
    </div>
  );
}

// Uma coluna por período, com os projetos visíveis empilhados sempre na mesma ordem (o maior
// embaixo). Altura proporcional ao total visível, como no gráfico "Ao longo do tempo".
function ProjectChart({ chart, hidden, labelEvery }: { chart: { series: ProjectSeries[]; buckets: ProjectBucket[] }; hidden: Set<string>; labelEvery: number }) {
  const shown = chart.series.filter((s) => !hidden.has(s.key));
  const totals = chart.buckets.map((b) => shown.reduce((sum, s) => sum + (b.counts.get(s.key) ?? 0), 0));
  const { top, ticks } = niceScale(Math.max(0, ...totals));
  return (
    <ChartFrame top={top} ticks={ticks} labels={chart.buckets.map((b) => b.label)} labelEvery={labelEvery}>
      {chart.buckets.map((b, i) => {
        const rows = shown.filter((s) => (b.counts.get(s.key) ?? 0) > 0);
        return (
          <div key={i} className="bar-slot" tabIndex={0} aria-label={`${b.tip}: ${totals[i]} ${totals[i] === 1 ? "concluída" : "concluídas"}`}>
            <div className="stack" style={{ height: `${(totals[i] / top) * 100}%` }}>
              {rows.map((s) => (
                <div key={s.key} className="seg" style={{ flexGrow: b.counts.get(s.key), background: s.color }} />
              ))}
            </div>
            <div className={`bar-tip ${tipSide(i, chart.buckets.length)}`} role="tooltip">
              <span>
                {b.tip} · {totals[i]} {totals[i] === 1 ? "concluída" : "concluídas"}
              </span>
              {[...rows].reverse().map((s) => (
                <div key={s.key} className="tip-row">
                  <span className="swatch" style={{ background: s.color }} />
                  {s.label}
                  <strong>{b.counts.get(s.key)}</strong>
                </div>
              ))}
            </div>
          </div>
        );
      })}
    </ChartFrame>
  );
}

// Horas de trabalho e de espera dos agentes por semana. Clicar num projeto da tabela mostra só ele.
function AgentTimePanel() {
  const [time, setTime] = useState<AgentTime | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);

  useEffect(() => {
    api.agentTime().then(setTime, (e) => setError(String(e)));
  }, []);

  if (error) return <div className="error">{error}</div>;
  if (!time) return null;
  const series = time.projects.find((p) => p.label === selected) ?? time.all;
  const { top, ticks } = niceScale(Math.max(0, ...series.weeks.map((w) => w.worked_hours + w.waited_hours)));
  const rows = [time.all, ...time.projects];
  return (
    <section className="panel chart-panel">
      <div className="panel-head">
        <h2>Tempo dos agentes</h2>
        <span className="hint">
          {series === time.all ? "todos os projetos" : series.label} · últimas {time.weeks.length} semanas
        </span>
      </div>
      {time.since === null ? (
        <p className="muted">Nenhum período registrado ainda. O registro começa quando um agente com os hooks do Arca trabalhar neste computador.</p>
      ) : (
        <>
          <ChartFrame top={top} ticks={ticks} labels={time.weeks.map((w) => ddmm(parseDay(w)))} labelEvery={LABEL_EVERY.week}>
            {series.weeks.map((w, i) => {
              const monday = parseDay(time.weeks[i]);
              const tip = `semana de ${ddmm(monday)} a ${ddmm(addDays(monday, 6))}`;
              return (
                <div key={i} className="bar-slot" tabIndex={0} aria-label={`${tip}: ${agentTimeFacts(w).map(([k, v]) => `${k} ${v}`).join(", ")}`}>
                  <div className="stack" style={{ height: `${((w.worked_hours + w.waited_hours) / top) * 100}%` }}>
                    {w.worked_hours > 0 && <div className="seg done" style={{ flexGrow: w.worked_hours }} />}
                    {w.waited_hours > 0 && <div className="seg cart" style={{ flexGrow: w.waited_hours }} />}
                  </div>
                  <div className={`bar-tip ${tipSide(i, series.weeks.length)}`} role="tooltip">
                    <span>{tip}</span>
                    {agentTimeFacts(w).map(([label, value]) => (
                      <div key={label} className="tip-row">
                        {label}
                        <strong>{value}</strong>
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
          </ChartFrame>
          <table className="agent-time">
            <thead>
              <tr>
                <th>Projeto</th>
                <th><span className="swatch done" /> Trabalhando</th>
                <th><span className="swatch cart" /> Esperando você</th>
                <th>Resposta (mediana)</th>
                <th>Decisões respondidas</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p === time.all ? "\u0000todos" : p.label} className={p === series ? "on" : ""}>
                  <td>
                    <button type="button" aria-pressed={p === series} onClick={() => setSelected(p === time.all ? null : p.label)}>
                      {p.label}
                    </button>
                  </td>
                  {agentTimeFacts(p.total).map(([label, value]) => (
                    <td key={label}>{value}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted small chart-note">
            Registrado desde {time.since.split("-").reverse().join("/")}. São horas de agente: dois agentes ao mesmo tempo somam. Cada espera conta no máximo 2 horas
            no total; a mediana usa o tempo inteiro.
          </p>
        </>
      )}
    </section>
  );
}

function agentTimeFacts(c: AgentTimeCell): [string, string][] {
  return [
    ["Trabalhando", c.worked_label],
    ["Esperando você", c.waited_label],
    ["Resposta (mediana)", c.median_wait_label ?? "—"],
    ["Decisões respondidas", String(c.decisions)],
  ];
}

function RankedBars({ rows, total, empty, neutral }: { rows: { name: string; count: number; isNone: boolean }[]; total: number; empty: string; neutral?: boolean }) {
  if (rows.length === 0) return <p className="muted">{empty}</p>;
  const max = Math.max(...rows.map((r) => r.count));
  return (
    <div className="ranked">
      {rows.map((r) => {
        const color = neutral ? "var(--accent)" : r.isNone ? "var(--idle)" : projectColor(r.name);
        return (
          <div key={r.name} className="ranked-row" title={`${r.name}: ${r.count} (${percent(r.count, total)})`}>
            <span className={`ranked-name ${r.isNone ? "muted" : ""}`}>
              {!neutral && <span className="project-dot" style={{ background: color }} />}
              {r.name}
            </span>
            <span className="ranked-track">
              <span className="ranked-fill" style={{ width: `${(r.count / max) * 100}%`, background: color }} />
            </span>
            <span className="ranked-value mono">
              {percent(r.count, total)} <span className="muted">· {r.count}</span>
            </span>
          </div>
        );
      })}
    </div>
  );
}
