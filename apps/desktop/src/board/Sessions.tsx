import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useMemo, useState } from "react";
import { SessionView } from "../api";
import { ProjectDot } from "../ui/labels";

function groupSessions(sessions: SessionView[]): [string, SessionView[]][] {
  const map = new Map<string, SessionView[]>();
  for (const s of sessions) {
    const key = s.project ?? "";
    map.set(key, [...(map.get(key) ?? []), s]);
  }
  return [...map.entries()];
}

function SessionGroups({ groups }: { groups: [string, SessionView[]][] }) {
  return (
    <>
      {groups.map(([name, list]) => (
        <div key={name} className="session-group">
          <div className="session-project">
            {name ? (
              <>
                <ProjectDot name={name} />
                {name}
              </>
            ) : (
              "sem projeto"
            )}
          </div>
          {list.map((s) => (
            <div key={s.session_id} className={`session ${s.activity}`}>
              <span className="dot" />
              <div className="session-text">
                <div>
                  <strong>{s.agent}</strong> <span className="state">{s.activity_label}</span>
                </div>
                <div className="muted small">
                  {s.task_id && s.task_title ? `em #${s.task_id} ${s.task_title} · ` : ""}
                  {s.activity === "possibly_stopped" ? `último sinal ${s.last_seen_label}` : s.last_seen_label}
                </div>
                {s.origin && (
                  <div className="muted small session-origin" title={s.cwd}>
                    origem: {s.origin}
                  </div>
                )}
                {s.activity !== "ended" && <RemoteLink session={s} />}
              </div>
            </div>
          ))}
        </div>
      ))}
    </>
  );
}

export function Sessions({ sessions, windowMinutes }: { sessions: SessionView[]; windowMinutes: number }) {
  const [showOlder, setShowOlder] = useState(false);
  const recent = useMemo(() => sessions.filter((s) => s.is_recent), [sessions]);
  const older = useMemo(() => sessions.filter((s) => !s.is_recent), [sessions]);
  useEffect(() => {
    if (older.length === 0) setShowOlder(false);
  }, [older.length]);
  const visible = showOlder ? sessions : recent;
  const waiting = visible.filter((s) => s.activity === "waiting");
  const recentGroups = useMemo(() => groupSessions(recent), [recent]);
  const olderGroups = useMemo(() => groupSessions(older), [older]);

  return (
    <section className={`panel ${visible.length === 0 ? "is-empty" : ""}`}>
      <div className="panel-head">
        <h2>Agentes</h2>
        <span className="hint">janela de {windowMinutes} min</span>
      </div>

      {/* Como nas colunas: a lista rola dentro do card, com o cabeçalho fixo. */}
      <div className="panel-body">
        {waiting.map((s) => (
          <div key={s.session_id} className="attention">
            <span className="dot" />
            <div>
              <div>
                <strong>{s.agent}</strong> está esperando você
              </div>
              <div className="small" title={s.cwd}>
                {s.project ?? s.origin ?? "sem projeto"} · {s.last_seen_label}
              </div>
              <RemoteLink session={s} />
            </div>
          </div>
        ))}

        {recentGroups.length === 0 && (
          <p className="muted">
            {older.length > 0 ? "Nenhuma sessão nos últimos 7 dias." : "Nenhuma sessão recente."}
          </p>
        )}
        <SessionGroups groups={recentGroups} />

        {showOlder && olderGroups.length > 0 && (
          <>
            <div className="sessions-older-divider">Há 7 dias ou mais</div>
            <SessionGroups groups={olderGroups} />
          </>
        )}

        {older.length > 0 && (
          <button
            type="button"
            className="sessions-toggle"
            aria-expanded={showOlder}
            onClick={() => setShowOlder((v) => !v)}
          >
            {showOlder ? "Ver menos" : `Ver mais (${older.length})`}
          </button>
        )}
      </div>
    </section>
  );
}

// Abre a sessão no controle remoto nativo do agente (hoje, o Remote Control do Claude Code).
function RemoteLink({ session }: { session: SessionView }) {
  if (!session.remote_url) return null;
  const url = session.remote_url;
  return (
    <button className="link-button small" title={url} onClick={() => openUrl(url).catch(() => {})}>
      Abrir no Claude ↗
    </button>
  );
}
