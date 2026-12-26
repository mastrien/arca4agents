import { SyncStatus } from "../api";

/** `full` mostra o celular e a hora; `short`, só o estado; `tiny` encurta o estado mais longo. */
export type PillSize = "full" | "short" | "tiny";

export function SyncPill({ status, size, onClick }: { status: SyncStatus | null; size: PillSize; onClick?: () => void }) {
  if (!status) return null;
  const last = status.clients[0];
  let tone = "ok";
  let label = "Sincronizado";
  let detail = last ? `${last.name} · ${last.last_seen_label}` : "aguardando o celular";
  if (status.error) {
    tone = "warn";
    label = "Sincronização parou";
    detail = "abrir detalhes";
  } else if (!status.running) {
    tone = "off";
    label = "Sincronização desligada";
    detail = "";
  } else if (!last) {
    label = "Sincronização ligada";
  }
  const full = detail ? `${label} · ${detail}` : label;
  const text = size === "tiny" && tone === "off" ? "Sem sincronização" : label;
  return (
    <button type="button" className={`sync-pill ${tone}`} onClick={onClick} title={size === "full" ? undefined : full} aria-label={size === "full" ? undefined : full}>
      <span className="dot" />
      <strong>{text}</strong>
      {size === "full" && detail && <span className="muted">{detail}</span>}
    </button>
  );
}
