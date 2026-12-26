// Gráficos de barras verticais e o que eles dividem: escala, eixos e tooltip.

import { Granularity } from "./periods";
import { Bucket, ProjectChartData, SERIES, Series, seriesValue, TimeBucket } from "./series";

// Escala do eixo: passos de 1, 2 ou 5 × 10^k, uns 4 intervalos.
export function niceScale(max: number): { top: number; ticks: number[] } {
  if (max <= 0) return { top: 4, ticks: [0, 2, 4] };
  const raw = max / 4;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = Math.max(1, [1, 2, 5, 10].map((m) => m * pow).find((s) => s >= raw) ?? pow * 10);
  const top = Math.ceil(max / step) * step;
  const ticks: number[] = [];
  for (let t = 0; t <= top; t += step) ticks.push(t);
  return { top, ticks };
}

// Eixo y, grade e rótulos do eixo x; cada filho é uma coluna (slot) do gráfico.
export function ChartFrame({ top, ticks, labels, labelEvery, compact, children }: { top: number; ticks: number[]; labels: string[]; labelEvery: number; compact?: boolean; children: React.ReactNode }) {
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
export function tipSide(i: number, n: number): string {
  return i < n * 0.2 ? "start" : i >= n * 0.8 ? "end" : "";
}

export function BarChart({ buckets, labelEvery, compact }: { buckets: Bucket[]; labelEvery: number; compact?: boolean }) {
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
export function StackedChart({ buckets, visible, labelEvery }: { buckets: TimeBucket[]; visible: Record<Series, boolean>; labelEvery: number }) {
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

export function GranularityPicker({ value, onChange }: { value: Granularity; onChange: (g: Granularity) => void }) {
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
export function ProjectChart({ chart, hidden, labelEvery }: { chart: ProjectChartData; hidden: Set<string>; labelEvery: number }) {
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
