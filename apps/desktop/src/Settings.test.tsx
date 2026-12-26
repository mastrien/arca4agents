import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Board, SyncStatus } from "./api";
import Settings from "./Settings";
import { fakeBackend } from "./test/backend";
import { board, syncStatus } from "./test/fixtures";
import { runNow } from "./test/run";

function renderSettings(changes: Partial<Board> = {}, sync: SyncStatus | null = syncStatus()) {
  const on = { onBack: vi.fn(), onOpenSync: vi.fn(), onThemeMode: vi.fn(), onCartLimit: vi.fn(), onOpenChangelog: vi.fn() };
  render(<Settings sync={sync} board={board(changes)} themeMode="system" version="1.2.3" run={runNow} {...on} />);
  return on;
}

describe("limite do carrinho", () => {
  it("ligar usa o valor inicial", async () => {
    const on = renderSettings();
    await userEvent.click(screen.getByRole("checkbox", { name: "Limite do carrinho" }));
    expect(on.onCartLimit).toHaveBeenCalledWith(7);
  });

  it("só grava ao confirmar, e um valor fora da faixa volta atrás", async () => {
    const on = renderSettings({ cart_limit: 5 });
    const input = screen.getByRole("spinbutton", { name: "Limite do carrinho, em tarefas" }) as HTMLInputElement;
    await userEvent.clear(input);
    await userEvent.type(input, "12");
    expect(on.onCartLimit).not.toHaveBeenCalled();
    await userEvent.keyboard("{Enter}");
    expect(on.onCartLimit).toHaveBeenCalledWith(12);
    await userEvent.clear(input);
    await userEvent.type(input, "100");
    await userEvent.tab();
    expect(input.value).toBe("5");
    expect(on.onCartLimit).toHaveBeenCalledTimes(1);
  });
});

describe("tarefas", () => {
  it("devolver sozinha mostra quantas já venceram", async () => {
    const backend = fakeBackend({ set_cart_auto_return: () => "3 tarefas já passaram do prazo." });
    renderSettings({ cart_lifetime: 7, cart_auto_return: true });
    await userEvent.click(screen.getByRole("checkbox", { name: /Devolver sozinha/ }));
    expect(backend.calls("set_cart_auto_return")).toEqual([{ enabled: false }]);
    expect(await screen.findByText("3 tarefas já passaram do prazo.")).toBeTruthy();
  });

  it("grava ordem, revisão e tempo de vida", async () => {
    const backend = fakeBackend();
    renderSettings({ cart_lifetime: 7 });
    await userEvent.click(screen.getByRole("button", { name: "Prazo" }));
    await userEvent.type(screen.getByRole("spinbutton", { name: /Revisão da estante/ }), "0");
    await userEvent.click(screen.getByRole("checkbox", { name: "Tempo de vida no carrinho" }));
    expect(backend.calls("set_task_sort")).toEqual([{ sort: "due" }]);
    expect(backend.calls("set_review_weeks")).toEqual([{ weeks: 40 }]);
    expect(backend.calls("set_cart_lifetime")).toEqual([{ days: null }]);
  });
});

describe("sincronização e privacidade", () => {
  it.each([
    [syncStatus({ error: "porta ocupada" }), "porta ocupada"],
    [syncStatus({ clients: [{ name: "celular", last_seen_label: "há 1 min" }] }), "Última sincronização há 1 min."],
    [syncStatus(), "Nenhum sincronizou desde que o app abriu."],
    [syncStatus({ running: false }), "Ligue a sincronização para parear."],
  ])("descreve o último aparelho (%#)", (sync, text) => {
    renderSettings({}, sync);
    expect(screen.getByText(text)).toBeTruthy();
  });

  it("liga e desliga o servidor e o privado por padrão", async () => {
    const backend = fakeBackend();
    renderSettings();
    await userEvent.click(screen.getByRole("checkbox", { name: /Este PC recebe/ }));
    await userEvent.click(screen.getByRole("checkbox", { name: /Privado por padrão/ }));
    expect(backend.calls("set_sync_enabled")).toEqual([{ enabled: false }]);
    expect(backend.calls("set_private_default")).toEqual([{ enabled: true }]);
  });

  it("os botões abrem as outras telas", async () => {
    const on = renderSettings();
    await userEvent.click(screen.getByRole("button", { name: "Parear e ver detalhes" }));
    await userEvent.click(screen.getByRole("button", { name: "Ver novidades" }));
    await userEvent.click(screen.getByRole("button", { name: "Claro" }));
    expect(on.onOpenSync).toHaveBeenCalled();
    expect(on.onOpenChangelog).toHaveBeenCalled();
    expect(on.onThemeMode).toHaveBeenCalledWith("light");
  });
});
