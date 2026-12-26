import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { PaletteButton } from "../CommandPalette";
import { ArcaMark } from "../ui/icons";

export function WindowTitleBar({ onOpenPalette }: { onOpenPalette: () => void }) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    try {
      const appWindow = getCurrentWindow();
      appWindow
        .isMaximized()
        .then((value) => {
          if (active) setMaximized(value);
        })
        .catch(() => {});
      appWindow
        .onResized(() => {
          appWindow
            .isMaximized()
            .then((value) => {
              if (active) setMaximized(value);
            })
            .catch(() => {});
        })
        .then((fn) => {
          if (active) unlisten = fn;
          else fn();
        })
        .catch(() => {});
    } catch {
      // Ignora fora do runtime do Tauri (ex.: preview em navegador).
    }
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const runWindowAction = (action: (win: ReturnType<typeof getCurrentWindow>) => Promise<void>) => {
    try {
      action(getCurrentWindow()).catch(() => {});
    } catch {
      // Ignora fora do runtime do Tauri.
    }
  };

  return (
    <div className="window-titlebar" data-tauri-drag-region>
      <div className="window-titlebar__brand" data-tauri-drag-region>
        <ArcaMark size={16} />
        <span className="window-titlebar__title" data-tauri-drag-region>
          Arca4agents
        </span>
      </div>

      <div className="window-titlebar__spacer" data-tauri-drag-region />

      <PaletteButton onOpen={onOpenPalette} />

      <div className="window-controls">
        <button
          type="button"
          className="window-control"
          aria-label="Minimizar"
          title="Minimizar"
          onClick={() => runWindowAction((w) => w.minimize())}
        >
          <svg width={10} height={10} viewBox="0 0 10 10" aria-hidden="true">
            <line x1="0" y1="5" x2="10" y2="5" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button
          type="button"
          className="window-control"
          aria-label={maximized ? "Restaurar" : "Maximizar"}
          title={maximized ? "Restaurar" : "Maximizar"}
          onClick={() => runWindowAction((w) => w.toggleMaximize())}
        >
          {maximized ? (
            <svg width={10} height={10} viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
              <rect x="0.5" y="2.5" width="7" height="7" />
              <path d="M2.5 2.5V0.5H9.5V7.5H7.5" />
            </svg>
          ) : (
            <svg width={10} height={10} viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
              <rect x="0.5" y="0.5" width="9" height="9" />
            </svg>
          )}
        </button>
        <button
          type="button"
          className="window-control close"
          aria-label="Fechar"
          title="Fechar"
          onClick={() => runWindowAction((w) => w.close())}
        >
          <svg width={10} height={10} viewBox="0 0 10 10" stroke="currentColor" strokeWidth="1.1" aria-hidden="true">
            <line x1="1" y1="1" x2="9" y2="9" />
            <line x1="9" y1="1" x2="1" y2="9" />
          </svg>
        </button>
      </div>
    </div>
  );
}
