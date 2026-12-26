import { useState } from "react";
import { GranularityPicker, StackedChart } from "./charts";
import { SERIES, Series, TimeBucket } from "./series";
import { Granularity, LABEL_EVERY } from "./periods";

interface TimelinePanelProps {
  buckets: TimeBucket[];
  /** Dia da primeira foto de estante e carrinho. */
  trackedSince: string | null;
  granularity: Granularity;
  onGranularity: (granularity: Granularity) => void;
}

export function TimelinePanel({ buckets, trackedSince, granularity, onGranularity }: TimelinePanelProps) {
  const [visible, setVisible] = useState<Record<Series, boolean>>({ shelf: true, cart: true, done: true });
  return (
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
        <GranularityPicker value={granularity} onChange={onGranularity} />
      </div>
      <StackedChart buckets={buckets} visible={visible} labelEvery={LABEL_EVERY[granularity]} />
      {trackedSince && (visible.shelf || visible.cart) && (
        <p className="muted small chart-note">
          Estante e carrinho: tamanho da lista no fim de cada período, registrado desde {trackedSince.split("-").reverse().join("/")}. Concluídas: histórico
          inteiro.
        </p>
      )}
    </section>
  );
}
