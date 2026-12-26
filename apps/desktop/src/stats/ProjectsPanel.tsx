import { useState } from "react";
import { GranularityPicker, ProjectChart } from "./charts";
import { Granularity, LABEL_EVERY } from "./periods";
import { ProjectChartData } from "./series";

interface ProjectsPanelProps {
  chart: ProjectChartData;
  granularity: Granularity;
  onGranularity: (granularity: Granularity) => void;
}

export function ProjectsPanel({ chart, granularity, onGranularity }: ProjectsPanelProps) {
  const [hidden, setHidden] = useState<Set<string>>(new Set());
  return (
    <section className="panel chart-panel">
      <div className="panel-head">
        <h2>Projetos ao longo do tempo</h2>
        <div className="series-toggles" role="group" aria-label="Projetos">
          {chart.series.map((s) => (
            <button
              key={s.key}
              className={`series-toggle ${hidden.has(s.key) ? "" : "on"}`}
              aria-pressed={!hidden.has(s.key)}
              title={`${s.total} no período`}
              onClick={() => {
                const next = new Set(hidden);
                if (!next.delete(s.key)) next.add(s.key);
                setHidden(next);
              }}
            >
              <span className="swatch" style={{ background: s.color }} />
              {s.label}
            </button>
          ))}
        </div>
        <GranularityPicker value={granularity} onChange={onGranularity} />
      </div>
      {chart.series.length === 0 ? (
        <p className="muted">Nenhuma concluída no período.</p>
      ) : (
        <ProjectChart chart={chart} hidden={hidden} labelEvery={LABEL_EVERY[granularity]} />
      )}
    </section>
  );
}
