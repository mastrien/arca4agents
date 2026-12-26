import { useEffect } from "react";

export type LightboxContent = { kind: "svg"; svg: string; title: string } | { kind: "img"; src: string; title: string };

/** Anexo ampliado por cima da tela. Esc ou clique fora fecham. */
export function Lightbox({ content, onClose }: { content: LightboxContent; onClose: () => void }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="decision-lightbox-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={content.title}
      onClick={onClose}
    >
      <div className="decision-lightbox-card" onClick={(e) => e.stopPropagation()}>
        <div className="decision-lightbox-head">
          <strong>{content.title}</strong>
          <button type="button" className="small" onClick={onClose}>
            Fechar
          </button>
        </div>
        <div className="decision-lightbox-body">
          {content.kind === "svg" ? (
            <div className="decision-mermaid-box" dangerouslySetInnerHTML={{ __html: content.svg }} />
          ) : (
            <img src={content.src} alt={content.title} />
          )}
        </div>
      </div>
    </div>
  );
}
