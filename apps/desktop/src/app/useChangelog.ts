import { useCallback, useEffect, useState } from "react";
import { api, ChangelogView } from "../api";
import { errorText } from "../lib/errorText";

/** `onOpen` recebe a última versão lida antes de abrir, para destacar o que é novo. */
export function useChangelog(onOpen: (seenBeforeOpen: string | null) => void, setError: (error: string) => void) {
  const [changelog, setChangelog] = useState<ChangelogView | null>(null);

  useEffect(() => {
    api.changelog().then(setChangelog).catch(() => {});
  }, []);

  const openChangelog = useCallback(async () => {
    let data = changelog;
    if (!data) {
      try {
        data = await api.changelog();
        setChangelog(data);
      } catch (e) {
        setError(errorText(e));
        return;
      }
    }
    onOpen(data.seen_version);
    if (data.has_unread) {
      try {
        const marked = await api.markChangelogSeen(data.current_version);
        setChangelog((prev) => (prev ? { ...prev, has_unread: false, seen_version: marked } : prev));
      } catch {
        // Ignora falha pontual ao gravar estado de leitura.
      }
    }
  }, [changelog, onOpen, setError]);

  return { changelog, openChangelog };
}
