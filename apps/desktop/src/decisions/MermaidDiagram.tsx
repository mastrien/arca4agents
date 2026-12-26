import { useEffect, useState } from "react";
import { errorText } from "../lib/errorText";

let mermaidSeq = 0;
let mermaidQueue: Promise<void> = Promise.resolve();

function renderMermaidSerialized(id: string, code: string, isDark: boolean): Promise<string> {
  const job = mermaidQueue.then(async () => {
    const mod = await import("mermaid");
    const mermaid = mod.default;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: isDark ? "dark" : "default",
    });
    const result = await mermaid.render(id, code);
    return result.svg;
  });
  mermaidQueue = job.then(
    () => undefined,
    () => undefined,
  );
  return job;
}

function useDocumentDarkTheme(): boolean {
  const [dark, setDark] = useState(() => document.documentElement.dataset.theme === "dark");
  useEffect(() => {
    const observer = new MutationObserver(() => {
      setDark(document.documentElement.dataset.theme === "dark");
    });
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => observer.disconnect();
  }, []);
  return dark;
}

export function MermaidDiagram({
  code,
  label,
  onExpand,
}: {
  code: string;
  label: string | null;
  onExpand?: (svg: string, code: string) => void;
}) {
  const isDark = useDocumentDarkTheme();
  const [svg, setSvg] = useState<string | null>(null);
  const [renderError, setRenderError] = useState<string | null>(null);
  const [showCode, setShowCode] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setRenderError(null);
    const id = `arca-mermaid-${++mermaidSeq}`;
    renderMermaidSerialized(id, code, isDark)
      .then((rendered) => {
        if (!cancelled) setSvg(rendered);
      })
      .catch((err) => {
        if (!cancelled) {
          setSvg(null);
          setRenderError(errorText(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [code, isDark]);

  return (
    <div className="decision-attachment">
      <div className="decision-attachment-head">
        <span className="decision-attachment-title">
          <span className="decision-kind-pill mermaid">Mermaid</span>
          {label ?? "Diagrama"}
        </span>
        <div className="decision-attachment-actions">
          <button type="button" className="small" onClick={() => setShowCode((v) => !v)}>
            {showCode ? "Ver diagrama" : "Ver código"}
          </button>
          {svg && !showCode && onExpand && (
            <button type="button" className="small" onClick={() => onExpand(svg, code)}>
              Ampliar
            </button>
          )}
        </div>
      </div>

      {showCode || renderError ? (
        <div className="decision-code-wrap">
          {renderError && (
            <div className="decision-render-error">Não foi possível renderizar o diagrama: {renderError}</div>
          )}
          <pre className="mono decision-code">{code}</pre>
        </div>
      ) : svg ? (
        <div
          className="decision-mermaid-box"
          onClick={() => onExpand?.(svg, code)}
          role={onExpand ? "button" : undefined}
          tabIndex={onExpand ? 0 : undefined}
          onKeyDown={(e) => {
            if (onExpand && (e.key === "Enter" || e.key === " ")) {
              e.preventDefault();
              onExpand(svg, code);
            }
          }}
          dangerouslySetInnerHTML={{ __html: svg }}
        />
      ) : (
        <div className="muted small decision-loading-box">Renderizando diagrama…</div>
      )}
    </div>
  );
}
