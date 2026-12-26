import { Fragment } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Update } from "@tauri-apps/plugin-updater";
import { ChangelogView } from "./api";
import { Dialog } from "./ui/Dialog";

const RELEASES_URL = "https://github.com/mastrien/arca4agents/releases";

function parseSemver(raw: string): [number, number, number] | null {
  const clean = raw.trim().replace(/^v/i, "").split("-")[0];
  const parts = clean.split(".");
  if (parts.length !== 3) return null;
  const nums = parts.map((p) => Number(p));
  if (nums.some((n) => !Number.isInteger(n) || n < 0)) return null;
  return [nums[0], nums[1], nums[2]];
}

export function isNewerVersion(candidate: string, reference: string): boolean {
  const a = parseSemver(candidate);
  const b = parseSemver(reference);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] > b[i];
  }
  return false;
}

export function formatIsoDate(iso: string): string {
  const [y, m, d] = iso.slice(0, 10).split("-");
  return y && m && d ? `${d}/${m}/${y}` : iso;
}

export function renderInlineText(text: string): React.ReactNode {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
  return parts.map((part, idx) => {
    if (part.length >= 2 && part.startsWith("`") && part.endsWith("`")) {
      return (
        <code key={idx} className="changelog-code mono">
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.length >= 4 && part.startsWith("**") && part.endsWith("**")) {
      return (
        <strong key={idx} className="changelog-lead">
          {part.slice(2, -2)}
        </strong>
      );
    }
    return <Fragment key={idx}>{part}</Fragment>;
  });
}

function renderUpdateBody(body: string): React.ReactNode {
  const blocks: React.ReactNode[] = [];
  let bullets: string[] = [];

  const flushBullets = (key: string) => {
    if (bullets.length === 0) return;
    blocks.push(
      <ul key={key} className="changelog-items">
        {bullets.map((line, i) => (
          <li key={i}>{renderInlineText(line)}</li>
        ))}
      </ul>,
    );
    bullets = [];
  };

  const lines = body.split(/\r?\n/);
  lines.forEach((raw, idx) => {
    const trimmed = raw.trim();
    if (!trimmed) {
      flushBullets(`ul-${idx}`);
      return;
    }
    if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
      bullets.push(trimmed.slice(2).trimStart());
    } else {
      flushBullets(`ul-${idx}`);
      blocks.push(
        <p key={`p-${idx}`} className="changelog-update-line">
          {renderInlineText(trimmed)}
        </p>,
      );
    }
  });
  flushBullets("ul-end");
  return <div className="changelog-update-body">{blocks}</div>;
}

export function ChangelogModal({
  data,
  seenBeforeOpen,
  installedVersion,
  availableUpdate,
  updateProgress,
  onInstallUpdate,
  onClose,
}: {
  data: ChangelogView | null;
  seenBeforeOpen: string | null;
  installedVersion: string | null;
  availableUpdate: Update | null;
  updateProgress: string | null;
  onInstallUpdate: () => void;
  onClose: () => void;
}) {
  const activeVersion = installedVersion ?? data?.current_version ?? null;

  return (
    <Dialog title="Novidades" subtitle={activeVersion ? `v${activeVersion}` : undefined} onClose={onClose} wide>
      {availableUpdate && (
        <div className="changelog-update">
          <div className="changelog-update-head">
            <div>
              <strong>Nova versão v{availableUpdate.version} disponível</strong>
              {availableUpdate.body && renderUpdateBody(availableUpdate.body)}
            </div>
            {updateProgress ? (
              <span className="muted small">{updateProgress}</span>
            ) : (
              <button type="button" className="primary small" onClick={onInstallUpdate}>
                Atualizar e reiniciar
              </button>
            )}
          </div>
        </div>
      )}

      {!data ? (
        <p className="muted">Carregando novidades…</p>
      ) : data.releases.length === 0 ? (
        <p className="muted">Nenhuma nota de versão registrada ainda.</p>
      ) : (
        <div className="changelog-list">
          {data.releases.map((entry) => {
            const isCurrent = !entry.unreleased && entry.version === data.current_version;
            const isNew =
              !entry.unreleased &&
              !!seenBeforeOpen &&
              isNewerVersion(entry.version, seenBeforeOpen) &&
              !isNewerVersion(entry.version, data.current_version);

            return (
              <article
                key={entry.unreleased ? `unreleased-${entry.label}` : entry.version}
                className={`changelog-release ${isCurrent ? "is-current" : ""}`}
              >
                <header className="changelog-release-head">
                  <div className="changelog-release-title">
                    <span className="mono">{entry.label}</span>
                    {entry.unreleased && <span className="changelog-badge upcoming">em breve</span>}
                    {isCurrent && <span className="changelog-badge current">atual</span>}
                    {!isCurrent && isNew && <span className="changelog-badge new">novo</span>}
                  </div>
                  {entry.date && <time className="muted small mono">{formatIsoDate(entry.date)}</time>}
                </header>
                <ul className="changelog-items">
                  {entry.items.map((item, idx) => (
                    <li key={idx}>
                      {item.lead && <strong className="changelog-lead">{item.lead}: </strong>}
                      <span>{renderInlineText(item.text)}</span>
                    </li>
                  ))}
                </ul>
              </article>
            );
          })}
        </div>
      )}

      <div className="changelog-footer">
        <span className="muted small">
          {activeVersion ? `Versão instalada: v${activeVersion}` : "Notas embutidas no app"}
        </span>
        <button type="button" className="small" onClick={() => openUrl(RELEASES_URL).catch(() => {})}>
          Todas as versões no GitHub ↗
        </button>
      </div>
    </Dialog>
  );
}
