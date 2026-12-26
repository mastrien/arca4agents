import { DecisionAttachmentView } from "../api";
import { LightboxContent } from "./Lightbox";
import { MermaidDiagram } from "./MermaidDiagram";

export function Attachments({ attachments, onExpand }: { attachments: DecisionAttachmentView[]; onExpand: (content: LightboxContent) => void }) {
  if (attachments.length === 0) return null;
  return (
    <div className="decision-attachments">
      <div className="decision-section-label">Anexos ({attachments.length})</div>
      {attachments.map((att) =>
        att.kind === "MERMAID" && att.content_text ? (
          <MermaidDiagram
            key={att.id}
            code={att.content_text}
            label={att.label}
            onExpand={(svg) => onExpand({ kind: "svg", svg, title: att.label ?? "Diagrama Mermaid" })}
          />
        ) : (
          <ImageAttachment
            key={att.id}
            attachment={att}
            onExpand={(src, title) => onExpand({ kind: "img", src, title })}
          />
        ),
      )}
    </div>
  );
}

function ImageAttachment({
  attachment,
  onExpand,
}: {
  attachment: DecisionAttachmentView;
  onExpand: (src: string, title: string) => void;
}) {
  if (!attachment.data_base64 || !attachment.mime_type) return null;
  const src = `data:${attachment.mime_type};base64,${attachment.data_base64}`;
  const title = attachment.label ?? "Imagem anexada";
  return (
    <div className="decision-attachment">
      <div className="decision-attachment-head">
        <span className="decision-attachment-title">
          <span className="decision-kind-pill image">Imagem</span>
          {title}
        </span>
        <button type="button" className="small" onClick={() => onExpand(src, title)}>
          Ampliar
        </button>
      </div>
      <div className="decision-image-box">
        <img src={src} alt={title} onClick={() => onExpand(src, title)} />
      </div>
    </div>
  );
}
