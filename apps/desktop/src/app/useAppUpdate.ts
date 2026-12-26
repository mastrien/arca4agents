import { useCallback, useEffect, useState } from "react";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, Update } from "@tauri-apps/plugin-updater";
import { errorText } from "../lib/errorText";

// Procura uma versão nova no último release do GitHub ao abrir e a cada 6 h.
const UPDATE_CHECK_MS = 6 * 60 * 60 * 1000;

export function useAppUpdate() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [updateProgress, setUpdateProgress] = useState<string | null>(null);

  useEffect(() => {
    const look = () => check().then(setUpdate).catch(() => {}); // sem rede: tenta de novo depois
    look();
    const timer = setInterval(look, UPDATE_CHECK_MS);
    return () => clearInterval(timer);
  }, []);

  const installUpdate = useCallback(async () => {
    if (!update) return;
    let total = 0;
    let received = 0;
    setUpdateProgress("baixando…");
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          received += event.data.chunkLength;
          if (total) setUpdateProgress(`baixando ${Math.round((received / total) * 100)}%`);
        }
        if (event.event === "Finished") setUpdateProgress("instalando…");
      });
      await relaunch();
    } catch (e) {
      setUpdateProgress(`falhou: ${errorText(e)}`);
    }
  }, [update]);

  return { update, updateProgress, installUpdate };
}
