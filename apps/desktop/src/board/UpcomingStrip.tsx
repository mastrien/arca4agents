import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { UpcomingItemView } from "../api";
import { Icon } from "../ui/icons";

function UpcomingChip({ item }: { item: UpcomingItemView }) {
  return (
    <span className={`upcoming-chip kind-${item.kind} due-${item.due_state}`}>
      {item.kind === "birthday" && (
        <span className="upcoming-chip-icon">
          <Icon name="party" size={14} />
        </span>
      )}
      <span className="upcoming-chip-title">{item.title}</span>
      <span className="upcoming-chip-due">{item.due_label}</span>
    </span>
  );
}

export function UpcomingStrip({ items, onOpen }: { items: UpcomingItemView[]; onOpen: () => void }) {
  const candidates = useMemo(() => items.slice(0, 6), [items]);
  const containerRef = useRef<HTMLSpanElement | null>(null);
  const measureRef = useRef<HTMLSpanElement | null>(null);
  const moreMeasureRef = useRef<HTMLSpanElement | null>(null);
  const [fitCount, setFitCount] = useState<number>(() => Math.min(items.length, 4));

  useLayoutEffect(() => {
    const container = containerRef.current;
    const measure = measureRef.current;
    const moreEl = moreMeasureRef.current;
    if (!container || !measure || !moreEl) return;

    const recompute = () => {
      const available = container.clientWidth;
      const gap = 8;
      const children = Array.from(measure.children) as HTMLElement[];
      const moreWidth = moreEl.offsetWidth;
      let best = 0;
      for (let k = candidates.length; k >= 0; k--) {
        let chipsWidth = 0;
        for (let i = 0; i < k; i++) {
          chipsWidth += children[i]?.offsetWidth ?? 0;
        }
        if (k > 1) chipsWidth += (k - 1) * gap;
        const hasMore = k < items.length;
        const total = chipsWidth + (hasMore ? (k > 0 ? gap : 0) + moreWidth : 0);
        if (total <= available) {
          best = k;
          break;
        }
      }
      setFitCount((prev) => (prev === best ? prev : best));
    };

    recompute();
    const observer = new ResizeObserver(recompute);
    observer.observe(container);
    return () => observer.disconnect();
  }, [candidates, items.length]);

  const shown = candidates.slice(0, fitCount);
  const rest = items.length - shown.length;

  return (
    <button className="upcoming-strip" type="button" onClick={onOpen} title="Abrir Datas e Aniversários">
      <span className="upcoming-strip-label">
        <Icon name="calendar" size={16} />
        Próximas datas
      </span>
      <span className="upcoming-strip-items" ref={containerRef}>
        {shown.map((item) => (
          <UpcomingChip key={`${item.kind}-${item.id}`} item={item} />
        ))}
        {rest > 0 && <span className="upcoming-chip upcoming-chip-more">+{rest}</span>}
        <span className="upcoming-strip-measure" ref={measureRef} aria-hidden="true">
          {candidates.map((item) => (
            <UpcomingChip key={`m-${item.kind}-${item.id}`} item={item} />
          ))}
        </span>
        <span className="upcoming-strip-measure" aria-hidden="true">
          <span ref={moreMeasureRef} className="upcoming-chip upcoming-chip-more">
            +{items.length}
          </span>
        </span>
      </span>
      <span className="upcoming-strip-cta">Ver tudo →</span>
    </button>
  );
}
