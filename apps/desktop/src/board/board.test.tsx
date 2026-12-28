import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { localToday, toIsoDate } from "../RecurrencePicker";
import { fakeBackend } from "../test/backend";
import { board, project, session, suggestion, task, upcoming } from "../test/fixtures";
import { runNow } from "../test/run";
import { AddBar } from "./AddBar";
import { Card, DoneRow } from "./Card";
import { Column } from "./Column";
import { Sessions } from "./Sessions";
import { Suggestions } from "./Suggestions";
import { UpcomingStrip } from "./UpcomingStrip";

describe("AddBar", () => {
  function renderBar() {
    const onAdd = vi.fn(async () => true);
    render(<AddBar projects={[project()]} defaultProject="arca" onAdd={onAdd} />);
    return onAdd;
  }

  it("Shift+Enter manda para a estante, com prazo e projeto", async () => {
    const onAdd = renderBar();
    await userEvent.type(screen.getByLabelText("Prazo"), "+3d");
    await userEvent.type(screen.getByLabelText("Nova tarefa"), "Ler livro{Shift>}{Enter}{/Shift}");
    expect(onAdd).toHaveBeenCalledExactlyOnceWith({ title: "Ler livro", due: "+3d", project: "arca", daily: false, status: "SHELF" });
  });

  it("a periódica vai com intervalo e início, sem prazo", async () => {
    const onAdd = renderBar();
    await userEvent.click(screen.getAllByRole("button", { name: "Periódica" })[0]);
    expect(screen.queryByLabelText("Prazo")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "7d" }));
    await userEvent.type(screen.getByLabelText("Nova tarefa"), "Regar plantas{Enter}");
    expect(onAdd).toHaveBeenCalledWith({
      title: "Regar plantas",
      project: "arca",
      daily: false,
      repeat_every_days: 7,
      repeat_anchor: toIsoDate(localToday()),
      status: "CART",
    });
  });

  it("não adiciona sem título", async () => {
    const onAdd = renderBar();
    await userEvent.click(screen.getByRole("button", { name: "Na estante" }));
    expect(onAdd).not.toHaveBeenCalled();
  });
});

describe("Card", () => {
  function renderCard(changes: Parameters<typeof task>[0]) {
    const on = { moveTask: vi.fn(async () => {}), onEdit: vi.fn() };
    render(<Card task={task(changes)} run={runNow} showProject {...on} />);
    return on;
  }

  it("mostra projeto, prazo, bloqueio e quem está trabalhando", () => {
    renderCard({
      project: "arca",
      due_label: "hoje",
      due_state: "today",
      blocked_label: "bloqueada por #2",
      blockers: [
        { id: 2, title: "Medir", done: false },
        { id: 3, title: "Pronta", done: true },
      ],
      working_agents: ["codex"],
    });
    expect(screen.getByText("arca")).toBeTruthy();
    expect(screen.getByText("hoje").className).toContain("today");
    expect(screen.getByText("bloqueada por #2").title).toBe("#2 Medir");
    expect(screen.getByText("codex").parentElement?.textContent).toBe("codex trabalhando nisto");
  });

  it("só apaga depois de confirmar", async () => {
    const backend = fakeBackend();
    renderCard({ id: 4 });
    await userEvent.click(screen.getByRole("button", { name: "Apagar" }));
    expect(backend.calls("delete_task")).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: "Apagar?" }));
    expect(backend.calls("delete_task")).toEqual([{ id: 4 }]);
  });

  it("apaga pelo teclado: o foco fica no botão enquanto ele pede a confirmação", async () => {
    const backend = fakeBackend();
    renderCard({ id: 4 });
    screen.getByRole("button", { name: "Apagar" }).focus();
    await userEvent.keyboard("{Enter}");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Apagar?" }));
    expect(backend.calls("delete_task")).toEqual([]);
    await userEvent.keyboard("{Enter}");
    expect(backend.calls("delete_task")).toEqual([{ id: 4 }]);
  });

  it("sair do botão pelo teclado desfaz a confirmação", async () => {
    const backend = fakeBackend();
    renderCard({ id: 4 });
    const actions = screen.getByRole("button", { name: "Concluir" }).parentElement!;
    screen.getByRole("button", { name: "Apagar" }).focus();
    await userEvent.keyboard("{Enter}");
    expect(actions.className).toContain("confirming");
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Apagar" })).toBeTruthy();
    expect(actions.className).not.toContain("confirming");
    expect(backend.calls("delete_task")).toEqual([]);
  });

  it("as ações têm nome mesmo quando viram ícone, e a confirmação ocupa o lugar de Editar", async () => {
    renderCard({ status: "SHELF" });
    const names = () => screen.getAllByRole("button").map((b) => [b.getAttribute("aria-label") ?? b.textContent, b.title]);
    expect(names()).toEqual([["→ carrinho", "Levar ao carrinho"], ["Concluir", ""], ["Editar", "Editar"], ["Apagar", "Apagar"]]);
    const actions = screen.getByRole("button", { name: "Concluir" }).parentElement!;
    expect(actions.className).not.toContain("confirming");
    await userEvent.click(screen.getByRole("button", { name: "Apagar" }));
    expect(actions.className).toContain("confirming");
  });

  it("a vencida no carrinho pode ganhar mais dias", async () => {
    const backend = fakeBackend();
    const on = renderCard({ id: 4, status: "CART", expired_label: "há 9 dias no carrinho" });
    await userEvent.click(screen.getByRole("button", { name: "há 9 dias no carrinho" }));
    await userEvent.click(screen.getByRole("button", { name: "Devolver à estante" }));
    expect(on.moveTask).toHaveBeenCalledWith(4, "SHELF");
    await userEvent.click(screen.getByRole("button", { name: "Mais dias" }));
    expect(backend.calls("keep_task")).toEqual([{ id: 4 }]);
    expect(screen.queryByRole("button", { name: "Mais dias" })).toBeNull();
  });

  it("dois cliques abrem a edição", async () => {
    const on = renderCard({ daily: true, streak: 1 });
    await userEvent.dblClick(screen.getByText("Comprar café"));
    expect(on.onEdit).toHaveBeenCalled();
    expect(screen.getByLabelText("Sequência de 1 dia")).toBeTruthy();
  });

  it("a concluída mostra quando volta e pode ser reaberta", async () => {
    const moveTask = vi.fn(async () => {});
    const done = task({ status: "DONE", repeat_label: "a cada 7 dias", next_repeat_date: "23/12", agent: "codex", done_time: "10:30" });
    render(<DoneRow task={done} moveTask={moveTask} showProject={false} />);
    expect(screen.getByText("a cada 7 dias · próxima em 23/12 · por codex · 10:30")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "reabrir" }));
    expect(moveTask).toHaveBeenCalledWith(1, "CART");
  });
});

describe("Column", () => {
  const drop = (id: string, from: string) => ({
    dataTransfer: { getData: (key: string) => (key === "text/arca-task" ? id : from) },
  });

  it("soltar um cartão de outra coluna move a tarefa", () => {
    const moveTask = vi.fn(async () => {});
    render(
      <Column kind="cart" title="Carrinho" hint="" status="CART" tasks={[]} usage={{ cart_count: 8, cart_limit: 7 }} run={runNow} moveTask={moveTask} onEdit={() => {}} showProject />,
    );
    const column = screen.getByText("vazio").closest(".column")!;
    fireEvent.drop(column, drop("5", "CART"));
    expect(moveTask).not.toHaveBeenCalled();
    fireEvent.drop(column, drop("5", "SHELF"));
    expect(moveTask).toHaveBeenCalledExactlyOnceWith(5, "CART");
    expect(screen.getByText("8/7").className).toContain("over-limit");
  });
});

describe("Suggestions", () => {
  it("aprova com um clique", async () => {
    const backend = fakeBackend();
    render(<Suggestions board={board({ suggestions: [suggestion({ reason: "já está pronta", notes: "nova nota" })] })} run={runNow} checkCart={async () => {}} />);
    expect(screen.getByText("“já está pronta”")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Aprovar" }));
    expect(backend.calls("approve_suggestion")).toEqual([{ id: 7 }]);
  });

  it("a rejeição pede o motivo e pode ser cancelada", async () => {
    const backend = fakeBackend();
    render(<Suggestions board={board({ suggestions: [suggestion()] })} run={runNow} checkCart={async () => {}} />);
    await userEvent.click(screen.getByRole("button", { name: "Rejeitar" }));
    await userEvent.keyboard("{Escape}");
    await userEvent.click(screen.getByRole("button", { name: "Rejeitar" }));
    await userEvent.type(screen.getByLabelText(/Motivo da rejeição/), "ainda falta{Control>}{Enter}{/Control}");
    expect(backend.calls("reject_suggestion")).toEqual([{ id: 7, reason: "ainda falta" }]);
  });
});

describe("Sessions", () => {
  it("destaca quem espera e abre o link remoto", async () => {
    const backend = fakeBackend();
    const waiting = session({ activity: "waiting", activity_label: "esperando", remote_url: "https://claude.ai/code/x", task_id: 2, task_title: "Medir" });
    render(<Sessions sessions={[waiting]} windowMinutes={10} />);
    const attention = screen.getByText(/está esperando você/).closest(".attention") as HTMLElement;
    await userEvent.click(within(attention).getByRole("button", { name: "Abrir no Claude ↗" }));
    expect(backend.calls("plugin:opener|open_url")[0]).toMatchObject({ url: "https://claude.ai/code/x" });
    expect(screen.getByText("em #2 Medir · agora")).toBeTruthy();
  });

  it("as antigas só aparecem a pedido", async () => {
    render(<Sessions sessions={[session({ is_recent: false, project: null, origin: "terminal", activity: "possibly_stopped" })]} windowMinutes={10} />);
    expect(screen.getByText("Nenhuma sessão nos últimos 7 dias.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Ver mais (1)" }));
    expect(screen.getByText("origem: terminal")).toBeTruthy();
    expect(screen.getByText("último sinal agora")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Ver menos" }));
    expect(screen.queryByText("origem: terminal")).toBeNull();
  });
});

describe("UpcomingStrip", () => {
  it("mostra até seis datas e conta o resto", async () => {
    const onOpen = vi.fn();
    const items = Array.from({ length: 8 }, (_, i) => upcoming({ id: i, title: `Data ${i}`, kind: i === 0 ? "birthday" : "event" }));
    const { container } = render(<UpcomingStrip items={items} onOpen={onOpen} />);
    expect(container.querySelectorAll(".upcoming-strip-items > .upcoming-chip")).toHaveLength(7);
    expect(screen.getByText("+2")).toBeTruthy();
    await userEvent.click(screen.getByRole("button"));
    expect(onOpen).toHaveBeenCalled();
  });
});
