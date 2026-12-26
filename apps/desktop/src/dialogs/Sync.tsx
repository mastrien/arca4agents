import { useCallback, useEffect, useState } from "react";
import { api, SyncStatus } from "../api";
import { REFRESH_MS } from "../app/useBoard";
import { errorText } from "../lib/errorText";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/icons";

export function Sync({ onClose }: { onClose: () => void }) {
  const [status, setStatus] = useState<SyncStatus | null>(null);
  const [pairing, setPairing] = useState<{ svg: string; code: string } | null>(null);
  const [confirmRotate, setConfirmRotate] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const s = await api.syncStatus();
      setStatus(s);
      setPairing(s.running ? await api.pairing() : null);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  useEffect(() => {
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => clearInterval(timer);
  }, [load]);

  if (!status) return null;

  return (
    <Dialog title="Sincronização" subtitle="só na rede de casa" onClose={onClose} wide>
      {error && <div className="error">{error}</div>}
      {status.error && <div className="error">O servidor parou: {status.error}</div>}

      <label className="toggle-row">
        <span className="toggle-text">
          <strong>Este PC recebe sincronizações</strong>
          <span className="muted">
            Escutando na porta <span className="mono">{status.port}</span> · o celular sincroniza ao abrir e a cada minuto
          </span>
        </span>
        <input
          type="checkbox"
          className="switch"
          checked={status.running}
          onChange={async (e) => {
            await api.setSyncEnabled(e.target.checked);
            load();
          }}
        />
      </label>

      {pairing && (
        <div className="pairing">
          <div className="qr" role="img" aria-label="QR code de pareamento" dangerouslySetInnerHTML={{ __html: pairing.svg }} />
          <div className="pairing-text">
            <h3>Parear o celular</h3>
            <ol>
              <li>
                No celular, abra o Arca › Mais › <strong>Ler QR code do PC</strong>.
              </li>
              <li>Os dois aparelhos precisam estar no mesmo Wi-Fi.</li>
              <li>Depois disso, sincroniza sozinho.</li>
            </ol>
            <div className="addresses">
              <span className="label">Endereços deste PC</span>
              <div>
                {status.urls.length === 0 && <span className="muted">nenhum encontrado</span>}
                {status.urls.map((u) => (
                  <span key={u} className="address mono">
                    {u.replace(/^https?:\/\//, "")}
                  </span>
                ))}
              </div>
            </div>
            <details>
              <summary>
                Código em texto, para <span className="mono">arca sync pair</span> em outro PC
              </summary>
              <textarea className="mono" readOnly value={pairing.code} rows={4} onFocus={(e) => e.target.select()} />
            </details>
          </div>
        </div>
      )}

      <h3>Aparelhos que sincronizaram</h3>
      {status.clients.length === 0 && <p className="muted">Nenhum desde que o app abriu.</p>}
      {status.clients.map((c) => (
        <div key={c.name} className="client">
          <Icon name="phone" size={20} />
          <div className="client-text">
            <span>{c.name}</span>
            <span className="muted small">última sincronização {c.last_seen_label}</span>
          </div>
        </div>
      ))}

      <details className="log-details">
        <summary>Atividade</summary>
        <div className="log mono">{status.log.length === 0 ? <span className="muted">Nada ainda.</span> : [...status.log].reverse().map((l, i) => <div key={i}>{l}</div>)}</div>
      </details>

      <div className="danger-zone">
        <span className="muted">Perdeu o celular? Um novo token desfaz todos os pareamentos.</span>
        {confirmRotate ? (
          <button
            className="danger"
            onClick={async () => {
              await api.rotateToken();
              setConfirmRotate(false);
              load();
            }}
            onMouseLeave={() => setConfirmRotate(false)}
          >
            Confirmar novo token
          </button>
        ) : (
          <button className="warn" onClick={() => setConfirmRotate(true)}>
            Gerar novo token
          </button>
        )}
      </div>
    </Dialog>
  );
}
