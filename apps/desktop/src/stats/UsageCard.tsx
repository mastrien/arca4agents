import { useMemo, useState } from "react";
import { Range } from "./Usage";
import { dayLabel, duration, hhmm, p2, parseTime, Point, Series, valueAt } from "./usageSeries";

const HIGH = 80; // a partir daqui o card avisa que está perto do limite

export function UsageCard({ series, from, now, range }: { series: Series; from: number; now: number; range: Range }) {
  const { latest } = series;
  const reset = latest.resets_at ? parseTime(latest.resets_at) : null;
  const resetPassed = reset !== null && reset <= now;
  // Depois da virada a cota está em 0 até a próxima leitura.
  const current = resetPassed ? 0 : latest.used_percent;
  const high = current >= HIGH;
  const read = parseTime(latest.sampled_at);

  return (
    <div className="usage-card">
      <div className="usage-card-head">
        <span className="tile-label">{series.title}</span>
        {high && <span className="usage-warn">▲ perto do limite</span>}
      </div>
      <div className="usage-value">
        <span className="tile-value">{Math.round(current)}%</span>
        <span className="muted small">
          {reset === null ? "" : resetPassed ? `zerou às ${hhmm(reset)}` : `zera em ${duration(reset - now)}`}
        </span>
      </div>
      <div className="usage-meter" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(current)} aria-label={series.title}>
        <span className={high ? "high" : ""} style={{ width: `${Math.min(100, current)}%` }} />
      </div>
      <StepChart points={series.points} from={from} now={now} range={range} label={series.title} />
      <span className="muted small">lido há {duration(now - read)}</span>
    </div>
  );
}

const W = 300;
const H = 90;

function StepChart({ points, from, now, range, label }: { points: Point[]; from: number; now: number; range: Range; label: string }) {
  const [hover, setHover] = useState<number | null>(null); // fração 0-1 do eixo x
  const x = (t: number) => ((t - from) / (now - from)) * W;
  const y = (v: number) => H - (Math.min(100, Math.max(0, v)) / 100) * H;

  // Começa no valor de antes do período (se houver) e vai em degraus até agora.
  const startValue = valueAt(points, from);
  const inside = points.filter((p) => p.t > from && p.t <= now);
  const steps: Point[] = [...(startValue !== null ? [{ t: from, v: startValue }] : []), ...inside];
  let d = "";
  steps.forEach((p, i) => {
    d += i === 0 ? `M${x(p.t)},${y(p.v)}` : `H${x(p.t)}V${y(p.v)}`;
  });
  if (steps.length) d += `H${W}`;
  const area = steps.length ? `${d}V${H}H${x(steps[0].t)}Z` : "";

  const ticks = useMemo(() => {
    // Três rótulos (início, meio, agora): os cards são estreitos.
    return [0, 0.5, 1].map((k) => {
      const t = from + (now - from) * k;
      const d = new Date(t);
      return { t, label: k === 1 ? "agora" : range === "day" ? hhmm(t) : `${p2(d.getDate())}/${p2(d.getMonth() + 1)}` };
    });
  }, [from, now, range]);

  const hoverT = hover === null ? null : from + hover * (now - from);
  const hoverV = hoverT === null ? null : valueAt(points, hoverT);

  return (
    <div className="step-chart">
      <div className="step-y" aria-hidden="true">
        <span style={{ bottom: "100%" }}>100</span>
        <span style={{ bottom: "50%" }}>50</span>
        <span style={{ bottom: "0%" }}>0</span>
      </div>
      <div
        className="step-plot"
        tabIndex={0}
        aria-label={`${label}: linha do percentual usado no período`}
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setHover(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)));
        }}
        onMouseLeave={() => setHover(null)}
      >
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true">
          <line className="step-grid" x1={0} x2={W} y1={y(50)} y2={y(50)} vectorEffect="non-scaling-stroke" />
          <line className="step-grid" x1={0} x2={W} y1={y(HIGH)} y2={y(HIGH)} vectorEffect="non-scaling-stroke" />
          <line className="step-base" x1={0} x2={W} y1={H} y2={H} vectorEffect="non-scaling-stroke" />
          {area && <path className="step-area" d={area} />}
          {d && <path className="step-line" d={d} vectorEffect="non-scaling-stroke" />}
          {hover !== null && <line className="step-cross" x1={hover * W} x2={hover * W} y1={0} y2={H} vectorEffect="non-scaling-stroke" />}
        </svg>
        {hover !== null && hoverV !== null && <span className="step-dot" style={{ left: `${hover * 100}%`, top: `${(y(hoverV) / H) * 100}%` }} />}
        {hover !== null && hoverT !== null && (
          <div className={`bar-tip step-tip ${hover < 0.25 ? "start" : hover > 0.75 ? "end" : ""}`} style={hover >= 0.25 && hover <= 0.75 ? { left: `${hover * 100}%` } : undefined} role="tooltip">
            <div>
              <strong>{hoverV === null ? "sem leitura" : `${Math.round(hoverV)}%`}</strong>
            </div>
            <span>
              {dayLabel(hoverT)} {hhmm(hoverT)}
            </span>
          </div>
        )}
        {!d && <span className="step-empty muted small">sem leituras neste período</span>}
      </div>
      <div />
      <div className="step-x" aria-hidden="true">
        {ticks.map((t, i) => (
          <span key={i}>{t.label}</span>
        ))}
      </div>
    </div>
  );
}
