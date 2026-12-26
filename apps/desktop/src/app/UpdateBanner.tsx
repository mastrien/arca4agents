import { Update } from "@tauri-apps/plugin-updater";

export function UpdateBanner({
  update,
  progress,
  onInstall,
  onOpenChangelog,
}: {
  update: Update | null;
  progress: string | null;
  onInstall: () => void;
  onOpenChangelog: () => void;
}) {
  if (!update) return null;

  return (
    <div className="update">
      <span>
        Nova versão <strong>{update.version}</strong> disponível.
      </span>
      <button type="button" className="small" onClick={onOpenChangelog}>
        Ver novidades
      </button>
      {progress ? (
        <span className="muted">{progress}</span>
      ) : (
        <button type="button" className="primary small" onClick={onInstall}>
          Atualizar e reiniciar
        </button>
      )}
    </div>
  );
}
