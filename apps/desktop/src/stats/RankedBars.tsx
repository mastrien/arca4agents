import { projectColor } from "../api";
import { NO_PROJECT } from "./series";

export interface RankedRow {
  name: string;
  count: number;
  isNone: boolean;
}

export function groupCount(keys: (string | null)[]): RankedRow[] {
  const map = new Map<string, number>();
  for (const k of keys) map.set(k ?? "", (map.get(k ?? "") ?? 0) + 1);
  return [...map.entries()]
    .map(([name, count]) => ({ name: name || NO_PROJECT, count, isNone: !name }))
    .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}

export function percent(part: number, total: number): string {
  if (!total) return "0%";
  const p = (part / total) * 100;
  return p > 0 && p < 1 ? "<1%" : `${Math.round(p)}%`;
}

export function RankedBars({ rows, total, empty, neutral }: { rows: RankedRow[]; total: number; empty: string; neutral?: boolean }) {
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
