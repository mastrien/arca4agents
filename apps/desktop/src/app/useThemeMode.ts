import { useCallback, useEffect, useRef, useState } from "react";
import { api, ThemeMode } from "../api";
import { errorText } from "../lib/errorText";

const THEME_KEY = "arca.theme";

function normalizeThemeMode(raw: string | null | undefined): ThemeMode {
  return raw === "light" || raw === "dark" || raw === "system" ? raw : "system";
}

function applyResolvedTheme(mode: ThemeMode) {
  const media = window.matchMedia?.("(prefers-color-scheme: dark)");
  const resolved = mode === "system" ? (media?.matches ? "dark" : "light") : mode;
  document.documentElement.dataset.theme = resolved;
}

/** O tema fica no banco; a cópia no localStorage evita a tela piscar ao abrir. */
export function useThemeMode(setError: (error: string | null) => void) {
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => normalizeThemeMode(localStorage.getItem(THEME_KEY)));
  // Cada troca ganha um número: uma resposta atrasada não desfaz a escolha mais nova.
  const themeSeqRef = useRef(0);

  useEffect(() => {
    const mountThemeSeq = themeSeqRef.current;
    api
      .themeMode()
      .then((mode) => {
        if (themeSeqRef.current === mountThemeSeq) {
          setThemeMode(normalizeThemeMode(mode));
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    localStorage.setItem(THEME_KEY, themeMode);
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => applyResolvedTheme(themeMode);
    apply();
    if (themeMode === "system" && media) {
      media.addEventListener("change", apply);
      return () => media.removeEventListener("change", apply);
    }
  }, [themeMode]);

  const changeThemeMode = useCallback(
    async (next: ThemeMode) => {
      const previous = themeMode;
      const seq = ++themeSeqRef.current;
      setThemeMode(next);
      try {
        const saved = normalizeThemeMode(await api.setThemeMode(next));
        if (themeSeqRef.current === seq) {
          setThemeMode(saved);
          applyResolvedTheme(saved);
          setError(null);
        }
      } catch (e) {
        if (themeSeqRef.current === seq) {
          setThemeMode(previous);
          setError(errorText(e));
        }
      }
    },
    [themeMode, setError],
  );

  return { themeMode, changeThemeMode };
}
