import { useEffect, useState } from "react";
import { AgentTime, AgentTimeCell, api } from "../api";
import { ChartFrame, niceScale, tipSide } from "./charts";
import { addDays, ddmm, LABEL_EVERY, parseDay } from "./periods";

// Horas de trabalho e de espera dos agentes por semana. Clicar num projeto da tabela mostra só ele.
export function AgentTimePanel() {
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
