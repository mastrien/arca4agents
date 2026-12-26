// Cota de uso dos agentes: um card por janela de limite (Claude Code 5h/7d, Codex, Antigravity ...), com o
// valor atual, quando zera e a linha em degraus ao longo do tempo. Uma série por gráfico, então
// sem legenda: o título do card diz o que é.
import { useEffect, useMemo, useState } from "react";
import { api, UsageSample } from "../api";
import { UsageCard } from "./UsageCard";
import { AGENT_NAMES, buildSeries, isHidden, Series, toggle, windowLabel } from "./usageSeries";

export type Range = "day" | "week" | "month";

const RANGES: { key: Range; label: string; hours: number }[] = [
  { key: "day", label: "24 h", hours: 24 },
  { key: "week", label: "7 dias", hours: 24 * 7 },
  { key: "month", label: "30 dias", hours: 24 * 30 },
];

export default function Usage() {
  const [samples, setSamples] = useState<UsageSample[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [readErrors, setReadErrors] = useState<string[]>([]);
  const [hidden, setHidden] = useState<string[]>([]);
  const [choosing, setChoosing] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [range, setRange] = useState<Range>("week");
  const [now, setNow] = useState(Date.now());

  const load = () =>
    api
      .usageSamples(30)
      .then((s) => {
        setSamples(s);
        setNow(Date.now());
      })
      .catch((e) => setError(String(e)));

  // Codex e Antigravity são lidos pelo app; o Claude Code manda a cota pela statusline.
  // Um agente oculto por inteiro não é lido (nem mostra erro de leitura).
  const refreshAgents = (hiddenNow: string[] = hidden) => {
    const sources = (
      [
        ["codex", "Codex", api.refreshCodexUsage],
        ["antigravity", "Antigravity", api.refreshAntigravityUsage],
      ] as [string, string, () => Promise<void>][]
    )
      .filter(([agent]) => !hiddenNow.includes(agent))
      .map(([, name, read]) => [name, read] as [string, () => Promise<void>]);
    setReadErrors([]);
    if (sources.length === 0) return;
    setRefreshing(true);
    Promise.allSettled(sources.map(([, read]) => read())).then((results) => {
      setReadErrors(results.flatMap((r, i) => (r.status === "rejected" ? [`${sources[i][0]}: ${String(r.reason)}`] : [])));
      setRefreshing(false);
      load();
    });
  };

  useEffect(() => {
    load();
    api
      .usageHidden()
      .catch(() => [] as string[])
      .then((h) => {
        setHidden(h);
        refreshAgents(h);
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const series = useMemo(() => (samples ? buildSeries(samples, now) : []), [samples, now]);
  const visible = series.filter((s) => !isHidden(hidden, s.agent, s.latest.window_key));
  // Agentes ocultos por inteiro sem leituras no período: o app para de ler um agente oculto, então
  // ele some das leituras, e sem esta lista não haveria como mostrá-lo de novo.
  const hiddenWithoutSeries = hidden.filter((k) => !k.includes("|") && !series.some((s) => s.agent === k));
  const hiddenCount = series.length - visible.length + hiddenWithoutSeries.length;
  // Agentes na ordem dos cards, cada um com as suas janelas; depois os ocultos sem leituras.
  const agents = useMemo(() => {
    const map = new Map<string, Series[]>();
    for (const s of series) map.set(s.agent, [...(map.get(s.agent) ?? []), s]);
    for (const agent of hiddenWithoutSeries) map.set(agent, []);
    return [...map.entries()];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [series, hiddenWithoutSeries.join()]);
  // O app só lê Codex e Antigravity; com os dois ocultos não há o que ler.
  const readable = ["codex", "antigravity"].some((agent) => !hidden.includes(agent));

  const saveHidden = (next: string[]) => {
    setHidden(next);
    api
      .setUsageHidden(next)
      .then(setHidden)
      .catch((e) => setError(String(e)));
  };

  const hours = RANGES.find((r) => r.key === range)!.hours;
  const from = now - hours * 3600 * 1000;

  return (
    <section className="panel chart-panel usage-panel">
      <div className="panel-head">
        <h2>Cota dos agentes</h2>
        <span className="hint">percentual usado de cada janela de limite</span>
        <div className="segmented small-seg" role="group" aria-label="Período">
          {RANGES.map((r) => (
            <button key={r.key} className={range === r.key ? "active" : ""} onClick={() => setRange(r.key)}>
              {r.label}
            </button>
          ))}
        </div>
        <button className="small" onClick={() => refreshAgents()} disabled={refreshing || !readable} title="Lê a cota do Codex e do Antigravity">
          {refreshing ? "Lendo…" : "Ler agora"}
        </button>
        {(series.length > 0 || hidden.length > 0) && (
          <button className={choosing ? "small active" : "small"} onClick={() => setChoosing(!choosing)} aria-expanded={choosing}>
            {choosing ? "Pronto" : hiddenCount > 0 ? `Escolher cotas · ${hiddenCount} oculta${hiddenCount > 1 ? "s" : ""}` : "Escolher cotas"}
          </button>
        )}
      </div>

      {choosing && (
        <div className="usage-choose" role="group" aria-label="Cotas visíveis nos gráficos">
          <p className="muted small">Desmarque o que não quer ver. Um agente desmarcado inteiro também deixa de ser lido pelo app.</p>
          {agents.map(([agent, list]) => {
            const agentHidden = hidden.includes(agent);
            return (
              <div key={agent} className="usage-choose-agent">
                <label className="usage-choose-name">
                  <input type="checkbox" checked={!agentHidden} onChange={() => saveHidden(toggle(hidden, agent))} />
                  {AGENT_NAMES[agent] ?? agent}
                </label>
                {list.length === 0 && <span className="muted small">sem leituras recentes</span>}
                {list.map((s) => (
                  <label key={s.id} className={agentHidden ? "muted" : ""}>
                    <input
                      type="checkbox"
                      disabled={agentHidden}
                      checked={!isHidden(hidden, s.agent, s.latest.window_key)}
                      onChange={() => saveHidden(toggle(hidden, `${s.agent}|${s.latest.window_key}`))}
                    />
                    {windowLabel(s.latest.window_key, s.latest.window_minutes)}
                  </label>
                ))}
              </div>
            );
          })}
        </div>
      )}

      {error && <div className="error">{error}</div>}
      {samples && series.length === 0 && (
        <p className="muted">
          Nenhuma leitura ainda. O Claude Code manda a cota pela statusline (<code>arca usage statusline</code>); o Codex e o Antigravity (<code>agy usage</code>) são lidos pelo app a cada 15 min.
        </p>
      )}

      {series.length > 0 && visible.length === 0 && !choosing && <p className="muted">Todas as cotas estão ocultas. Use “Escolher cotas” para mostrar de novo.</p>}
      {visible.length > 0 && (
        <div className="usage-grid">
          {visible.map((s) => (
            <UsageCard key={s.id} series={s} from={from} now={now} range={range} />
          ))}
        </div>
      )}
      {readErrors.map((e) => (
        <p key={e} className="muted small chart-note">
          {e}
        </p>
      ))}
    </section>
  );
}
