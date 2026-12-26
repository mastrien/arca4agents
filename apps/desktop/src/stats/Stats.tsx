// Página de gráficos: tudo é calculado aqui a partir do histórico, das fotos diárias de
// estante/carrinho e do board sem filtro.
// É uma versão demonstrativa; o que sobreviver à avaliação vai também para o celular.
import { useEffect, useMemo, useState } from "react";
import { api, Board, HistoryView, StatusSnapshot } from "../api";
import { AgentTimePanel } from "./AgentTimePanel";
import { BarChart } from "./charts";
import { Granularity } from "./periods";
import { ProjectsPanel } from "./ProjectsPanel";
import { percent, RankedBars, RankedRow } from "./RankedBars";
import { projectChart, timeline } from "./series";
import { summarize } from "./summary";
import { TimelinePanel } from "./TimelinePanel";
import Usage from "./Usage";

export default function Stats({ onBack }: { onBack: () => void }) {
  const [history, setHistory] = useState<HistoryView[] | null>(null);
  const [snapshots, setSnapshots] = useState<StatusSnapshot[] | null>(null);
  const [board, setBoard] = useState<Board | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [granularity, setGranularity] = useState<Granularity>("week");
  const [includeDaily, setIncludeDaily] = useState(true);
  const [projectGranularity, setProjectGranularity] = useState<Granularity>("day");

  useEffect(() => {
    Promise.all([api.history(), api.statusSnapshots(), api.board({ authors: "all" })])
      .then(([h, s, b]) => {
        setHistory(h);
        setSnapshots(s);
        setBoard(b);
      })
      .catch((e) => setError(String(e)));
  }, []);

  const data = useMemo(
    () => (history && snapshots && board ? summarize(history, snapshots, board, includeDaily) : null),
    [history, snapshots, board, includeDaily],
  );
  const timelineBuckets = useMemo(() => data && snapshots && timeline(data.done, snapshots, data.today, granularity), [data, snapshots, granularity]);
  const projectBuckets = useMemo(() => data && projectChart(data.done, data.today, projectGranularity), [data, projectGranularity]);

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

      {data && timelineBuckets && projectBuckets && (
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
              <TimelinePanel buckets={timelineBuckets} trackedSince={data.trackedSince} granularity={granularity} onGranularity={setGranularity} />

              <ProjectsPanel chart={projectBuckets} granularity={projectGranularity} onGranularity={setProjectGranularity} />

              <section className="panel chart-panel">
                <div className="panel-head">
                  <h2>Por dia da semana</h2>
                  <span className="hint">desde o início</span>
                </div>
                <BarChart buckets={data.byWeekday} labelEvery={1} compact />
              </section>
            </div>

            <aside className="stats-side">
              <RankedPanel title="Carrinho por projeto" count={data.cartTotal} rows={data.cartByProject} total={data.cartTotal} empty="Carrinho vazio." />
              <RankedPanel title="Estante por projeto" count={data.shelfTotal} rows={data.shelfByProject} total={data.shelfTotal} empty="Estante vazia." />
              <RankedPanel title="Concluídas por projeto" hint="desde o início" rows={data.doneByProject} total={data.total} empty="Nada concluído ainda." />
              <RankedPanel title="Concluídas por autor da tarefa" hint="quem criou" rows={data.doneByAuthor} total={data.total} empty="Nada concluído ainda." neutral />
            </aside>
          </div>
        </>
      )}
    </div>
  );
}

function Tile({ label, value, note }: { label: string; value: number | string; note: string }) {
  return (
    <div className="tile">
      <span className="tile-label">{label}</span>
      <span className="tile-value">{value}</span>
      <span className="muted small">{note}</span>
    </div>
  );
}

interface RankedPanelProps {
  title: string;
  count?: number;
  hint?: string;
  rows: RankedRow[];
  total: number;
  empty: string;
  neutral?: boolean;
}

function RankedPanel({ title, count, hint, ...bars }: RankedPanelProps) {
  return (
    <section className="panel chart-panel">
      <div className="panel-head">
        <h2>{title}</h2>
        {count !== undefined && <span className="count">{count}</span>}
        {hint && <span className="hint">{hint}</span>}
      </div>
      <RankedBars {...bars} />
    </section>
  );
}
