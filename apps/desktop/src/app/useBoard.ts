import { useCallback, useEffect, useState } from "react";
import { api, Authors, Board, CartOverflow, Status, SyncStatus } from "../api";
import { errorText } from "../lib/errorText";

// O board é relido periodicamente: hooks, MCP, CLI e a sincronização escrevem no mesmo banco.
export const REFRESH_MS = 3000;

/** O quadro e a sincronização, relidos sozinhos, e as ações que passam por eles. */
export function useBoard(project: string, authors: Authors) {
  const [board, setBoard] = useState<Board | null>(null);
  const [sync, setSync] = useState<SyncStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [cartWarning, setCartWarning] = useState<CartOverflow | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [b, s] = await Promise.all([api.board({ project: project || undefined, authors }), api.syncStatus()]);
      setBoard(b);
      setSync(s);
    } catch (e) {
      setError(errorText(e));
    }
  }, [project, authors]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  // Toda ação passa por aqui: mostra o erro e relê o board.
  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      let failure: string | null = null;
      try {
        await action();
      } catch (e) {
        failure = errorText(e);
      }
      setError(failure);
      await refresh();
      return failure;
    },
    [refresh],
  );

  // Depois que uma tarefa entra no carrinho: mostra (ou tira) o aviso de limite.
  const checkCart = useCallback(async (id: number) => setCartWarning(await api.cartOverflow(id)), []);

  const moveTask = useCallback(
    async (id: number, status: Status) => {
      await run(async () => {
        await api.moveTask(id, status);
        if (status === "CART") await checkCart(id);
        else setCartWarning(null);
      });
    },
    [run, checkCart],
  );

  return { board, sync, error, setError, run, moveTask, checkCart, cartWarning, setCartWarning };
}
