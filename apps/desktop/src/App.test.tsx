// O app inteiro sobre um backend de mentira: o que a pessoa vê e o que chega aos comandos.
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import { REFRESH_MS } from "./app/useBoard";
import { fails, fakeBackend } from "./test/backend";
import { board, changelog, decision, decisionSummary, project, suggestion, task, upcoming } from "./test/fixtures";

async function openApp() {
  render(<App />);
  await screen.findByRole("heading", { name: "Carrinho" });
}

describe("quadro", () => {
  it("mostra cada tarefa na sua coluna", async () => {
    fakeBackend({
      board: () =>
        board({
          shelf: [task({ id: 1, title: "Ler livro" })],
          cart: [task({ id: 2, title: "Pagar luz", status: "CART" })],
          done: [task({ id: 3, title: "Lavar louça", status: "DONE", daily: true, streak: 3 })],
        }),
    });
    await openApp();
    const column = (name: string) => within(screen.getByRole("heading", { name }).closest(".column") as HTMLElement);
    expect(column("Estante").getByText("Ler livro")).toBeTruthy();
    expect(column("Carrinho").getByText("Pagar luz")).toBeTruthy();
    expect(column("Feito hoje").getByText(/volta amanhã/)).toBeTruthy();
  });

  it("adiciona ao carrinho, confere o limite e relê o quadro", async () => {
    const backend = fakeBackend({ add_task: () => 5 });
    await openApp();
    const before = backend.calls("board").length;
    await userEvent.type(screen.getByLabelText("Nova tarefa"), "Comprar pão{Enter}");
    await waitFor(() => expect(backend.calls("board").length).toBeGreaterThan(before));
    expect(backend.calls("add_task")).toEqual([{ input: { title: "Comprar pão", daily: false, status: "CART" } }]);
    expect(backend.calls("cart_overflow")).toEqual([{ id: 5 }]);
    expect((screen.getByLabelText("Nova tarefa") as HTMLInputElement).value).toBe("");
  });

  it("avisa quando o carrinho passa do limite e devolve a mais antiga", async () => {
    const full = board({ shelf: [task({ id: 1 })], cart_limit: 1, cart_count: 2 });
    const backend = fakeBackend({
      board: () => full,
      cart_overflow: () => ({ message: "Carrinho com 2 de 1.", task_id: 9, task_title: "Antiga" }),
    });
    await openApp();
    await userEvent.click(screen.getByRole("button", { name: "→ carrinho" }));
    const warning = await screen.findByRole("status");
    expect(warning.textContent).toContain("A mais antiga é “Antiga”");
    await userEvent.click(within(warning).getByRole("button", { name: "Devolver à estante" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(backend.calls("move_task")).toEqual([
      { id: 1, status: "CART" },
      { id: 9, status: "SHELF" },
    ]);
  });

  it("aprovar uma ida ao carrinho cheio também avisa", async () => {
    const pending = suggestion({ id: 7, task_id: 4, enters_cart: true });
    const order: string[] = [];
    const backend = fakeBackend({
      board: () => board({ suggestions: [pending, suggestion({ id: 8, task_id: 5 })], cart_limit: 1, cart_count: 2 }),
      cart_overflow: () => {
        order.push("confere");
        return { message: "Carrinho com 2 de 1.", task_id: 9, task_title: "Antiga" };
      },
      approve_suggestion: () => {
        order.push("aprova");
        return null;
      },
    });
    await openApp();
    const [move, other] = screen.getAllByRole("button", { name: "Aprovar" });
    await userEvent.click(other);
    expect(backend.calls("cart_overflow")).toEqual([]);
    await userEvent.click(move);
    expect((await screen.findByRole("status")).textContent).toContain("A mais antiga é “Antiga”");
    expect(backend.calls("approve_suggestion")).toEqual([{ id: 8 }, { id: 7 }]);
    expect(backend.calls("cart_overflow")).toEqual([{ id: 4 }]);
    // Antes de aprovar, a tarefa ainda não conta.
    expect(order).toEqual(["aprova", "aprova", "confere"]);
  });

  it("se a nova tarefa não entra, o que foi digitado fica", async () => {
    const backend = fakeBackend({ add_task: fails("Prazo inválido: 'depois'") });
    await openApp();
    await userEvent.type(screen.getByLabelText("Prazo"), "depois");
    await userEvent.type(screen.getByLabelText("Nova tarefa"), "Comprar pão{Enter}");
    expect(await screen.findByRole("button", { name: "Prazo inválido: 'depois'" })).toBeTruthy();
    expect((screen.getByLabelText("Nova tarefa") as HTMLInputElement).value).toBe("Comprar pão");
    // Entrou, mas a conferência do limite falhou: limpa, para não criar a tarefa duas vezes.
    backend.answer("add_task", () => 5);
    backend.answer("cart_overflow", fails("banco ocupado"));
    await userEvent.click(screen.getByRole("button", { name: "Adicionar ao carrinho" }));
    expect(await screen.findByRole("button", { name: "banco ocupado" })).toBeTruthy();
    expect((screen.getByLabelText("Nova tarefa") as HTMLInputElement).value).toBe("");
  });

  it("se a edição não salva, a janela continua com o que foi digitado e mostra o motivo", async () => {
    const backend = fakeBackend({ board: () => board({ shelf: [task()] }), edit_task: fails("Prazo inválido: 'semana que vem'") });
    await openApp();
    await userEvent.click(screen.getByRole("button", { name: "Editar" }));
    const dialog = within(await screen.findByRole("dialog"));
    await userEvent.type(dialog.getByLabelText("Notas"), "um texto longo");
    await userEvent.type(dialog.getByLabelText(/^Prazo/), "semana que vem");
    // Numa janela baixa, o motivo fica abaixo da parte visível: cada tentativa rola até ele.
    const scrolled = vi.spyOn(Element.prototype, "scrollIntoView");
    await userEvent.click(dialog.getByRole("button", { name: "Salvar" }));
    await userEvent.click(dialog.getByRole("button", { name: "Salvar" }));
    expect(scrolled.mock.contexts.filter((element) => (element as Element).matches("[role=alert]"))).toHaveLength(2);
    expect((await dialog.findByRole("alert")).textContent).toBe("Prazo inválido: 'semana que vem'");
    expect((dialog.getByLabelText("Notas") as HTMLTextAreaElement).value).toBe("um texto longo");
    backend.answer("edit_task", () => null);
    await userEvent.click(dialog.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("mostra o erro de uma ação e o esconde ao clicar", async () => {
    fakeBackend({ board: () => board({ shelf: [task()] }), move_task: fails("tarefa não encontrada") });
    await openApp();
    await userEvent.click(screen.getByRole("button", { name: "Concluir" }));
    await userEvent.click(await screen.findByRole("button", { name: "tarefa não encontrada" }));
    expect(screen.queryByText("tarefa não encontrada")).toBeNull();
  });

  it("sem banco, mostra o erro no lugar do quadro", async () => {
    fakeBackend({ board: fails("banco indisponível") });
    render(<App />);
    expect(await screen.findByText("banco indisponível")).toBeTruthy();
  });

  it("relê sozinho o que outros programas escreveram", async () => {
    vi.useFakeTimers();
    const backend = fakeBackend();
    render(<App />);
    await act(() => vi.advanceTimersByTimeAsync(0));
    backend.answer("board", () => board({ cart: [task({ title: "Veio do celular", status: "CART" })] }));
    await act(() => vi.advanceTimersByTimeAsync(REFRESH_MS));
    expect(screen.getByText("Veio do celular")).toBeTruthy();
  });
});

describe("filtros", () => {
  it("projeto e autores vão no pedido do quadro, e os autores ficam guardados", async () => {
    const backend = fakeBackend({ board: () => board({ projects: [project()] }) });
    await openApp();
    await userEvent.click(within(screen.getByRole("navigation", { name: "Filtrar por projeto" })).getByRole("button", { name: "arca" }));
    await userEvent.click(screen.getByRole("button", { name: "Só agentes" }));
    await waitFor(() => expect(backend.calls("board").slice(-1)[0]).toEqual({ filter: { project: "arca", authors: "agents" } }));
    expect(localStorage.getItem("arca.authors")).toBe("agents");
  });
});

describe("navegação", () => {
  it("abre cada área pelo cabeçalho e volta ao quadro", async () => {
    fakeBackend({
      board: () => board({ upcoming_soon: [upcoming({ due_state: "today" })] }),
      dates_overview: () => ({ today: "2026-12-16", upcoming: [], birthdays: [] }),
      decisions: () => [],
      history: () => [],
      status_snapshots: () => [],
      usage_samples: () => [],
      usage_hidden: () => [],
    });
    await openApp();
    const areas = within(screen.getByRole("navigation", { name: "Áreas do Arca" }));
    for (const [button, heading] of [
      ["Datas e aniversários, há data para hoje ou atrasada", "Datas"],
      ["Decisões", "Decisões"],
      ["Gráficos", "Gráficos"],
      ["Configurações", "Configurações"],
    ]) {
      await userEvent.click(areas.getByRole("button", { name: button }));
      expect(await screen.findByRole("heading", { name: heading })).toBeTruthy();
      await userEvent.click(screen.getByRole("button", { name: "← Quadro" }));
      expect(screen.getByRole("heading", { name: "Carrinho" })).toBeTruthy();
    }
  });

  it("o aviso do painel abre a decisão pendente", async () => {
    fakeBackend({
      board: () => board({ pending_decisions: [decisionSummary({ id: 4 })] }),
      decisions: () => [decisionSummary({ id: 3, title: "Outra" }), decisionSummary({ id: 4 })],
      decision: ({ id }) => decision({ id: id as number, title: id === 4 ? "Qual banco usar?" : "Outra" }),
    });
    await openApp();
    await userEvent.click(screen.getByRole("button", { name: /1 decisão pendente/ }));
    expect(await screen.findByRole("heading", { name: "Qual banco usar?" })).toBeTruthy();
  });

  it("Ctrl+K abre a paleta, e o comando escolhido leva ao formulário", async () => {
    fakeBackend({ dates_overview: () => ({ today: "2026-12-16", upcoming: [], birthdays: [] }) });
    await openApp();
    await userEvent.keyboard("{Control>}k{/Control}");
    await userEvent.type(screen.getByRole("combobox", { name: /Digite o que deseja/ }), "novo aniversario{Enter}");
    expect(await screen.findByRole("heading", { name: "Novo aniversário" })).toBeTruthy();
    expect(screen.queryByRole("dialog", { name: "Atalhos rápidos" })).toBeNull();
  });
});

describe("versão", () => {
  it("abrir as novidades marca a versão como lida", async () => {
    const backend = fakeBackend({
      changelog: () => changelog({ has_unread: true, seen_version: "1.2.2" }),
      mark_changelog_seen: ({ version }) => version,
    });
    await openApp();
    await userEvent.click(await screen.findByRole("button", { name: "Ver novidades desta versão" }));
    expect(await screen.findByRole("dialog", { name: "Novidades" })).toBeTruthy();
    expect(backend.calls("mark_changelog_seen")).toEqual([{ version: "1.2.3" }]);
    expect(await screen.findByRole("button", { name: "Ver novidades" })).toBeTruthy();
  });

  it("uma versão nova aparece no aviso, e a falha ao baixar também", async () => {
    fakeBackend({
      "plugin:updater|check": () => ({ rid: 1, currentVersion: "1.2.3", version: "1.3.0", rawJson: {} }),
      "plugin:updater|download_and_install": fails("sem rede"),
    });
    await openApp();
    await userEvent.click(await screen.findByRole("button", { name: "Atualizar e reiniciar" }));
    expect(await screen.findByText("falhou: sem rede")).toBeTruthy();
  });
});

describe("tema", () => {
  it("troca o tema da página e volta atrás se não gravar", async () => {
    const backend = fakeBackend();
    await openApp();
    await userEvent.click(screen.getByRole("button", { name: "Configurações" }));
    await userEvent.click(screen.getByRole("button", { name: "Escuro" }));
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
    backend.answer("set_theme_mode", fails("disco cheio"));
    await userEvent.click(screen.getByRole("button", { name: "Claro" }));
    expect(await screen.findByRole("button", { name: "disco cheio" })).toBeTruthy();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });
});
