import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { fails, fakeBackend } from "../test/backend";
import { birthday, project, upcoming } from "../test/fixtures";
import Dates from "./Dates";

const people = [birthday(), birthday({ id: 2, name: "Caio", group: "Amigos", turning_age: null })];
const items = [
  upcoming({ id: 1, title: "Consulta", days_until: -1, due_state: "overdue" }),
  upcoming({ id: 2, title: "Entrega", kind: "task", days_until: 0, due_state: "today", project: "arca" }),
  upcoming({ id: 1, title: "Bia", kind: "birthday", days_until: 89, turning_age: 32 }),
];

async function openDates(answers: Parameters<typeof fakeBackend>[0] = {}, initialTab: "upcoming" | "birthdays" = "upcoming") {
  const backend = fakeBackend({ dates_overview: () => ({ today: "2026-12-16", upcoming: items, birthdays: people }), ...answers });
  const onBoardChanged = vi.fn();
  render(<Dates projects={[project()]} initialTab={initialTab} onBack={() => {}} onBoardChanged={onBoardChanged} />);
  await waitFor(() => expect(screen.queryByText(/^Carregando/)).toBeNull());
  return { backend, onBoardChanged };
}

const row = (title: string) => within(screen.getByText(title, { selector: ".dates-row-title" }).closest(".dates-row") as HTMLElement);

describe("próximas datas", () => {
  it("separa por distância e filtra por tipo", async () => {
    await openDates();
    expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Atrasados", "Hoje", "Mais adiante"]);
    await userEvent.click(screen.getByRole("button", { name: "Tarefas" }));
    expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Hoje"]);
  });

  it("o horizonte vai no pedido", async () => {
    const { backend } = await openDates();
    await userEvent.click(screen.getByRole("button", { name: "Até 30d" }));
    await waitFor(() => expect(backend.calls("dates_overview").map((c) => c.maxDays)).toEqual([undefined, 30]));
  });

  it("adiciona um evento e limpa o formulário", async () => {
    const { backend, onBoardChanged } = await openDates();
    const title = screen.getByPlaceholderText(/^Nova data ou evento/) as HTMLInputElement;
    expect(screen.getByRole("button", { name: "Adicionar" })).toHaveProperty("disabled", true);
    await userEvent.type(title, " Dentista ");
    await userEvent.click(screen.getByRole("button", { name: "+7d" }));
    await userEvent.click(screen.getByRole("button", { name: "Adicionar" }));
    await waitFor(() => expect(onBoardChanged).toHaveBeenCalled());
    expect(backend.calls("add_tracked_date")).toEqual([{ input: { title: "Dentista", date: "+7d" } }]);
    expect(title.value).toBe("");
  });

  it("uma data inválida mostra o erro e mantém o que foi digitado", async () => {
    await openDates({ add_tracked_date: fails("data inválida") });
    const title = screen.getByPlaceholderText(/^Nova data ou evento/) as HTMLInputElement;
    await userEvent.type(title, "Dentista");
    await userEvent.type(screen.getByPlaceholderText(/^Data \(hoje/), "xx{Enter}");
    expect(await screen.findByText("data inválida")).toBeTruthy();
    expect(title.value).toBe("Dentista");
  });

  it("dispensa o evento e conclui a tarefa", async () => {
    const { backend } = await openDates();
    await userEvent.click(row("Consulta").getByRole("button", { name: "Dispensar" }));
    await waitFor(() => expect(backend.calls("delete_tracked_date")).toEqual([{ id: 1 }]));
    await waitFor(() => expect(row("Entrega").getByRole("button", { name: "Concluir" })).toHaveProperty("disabled", false));
    await userEvent.click(row("Entrega").getByRole("button", { name: "Concluir" }));
    await waitFor(() => expect(backend.calls("move_task")).toEqual([{ id: 2, status: "DONE" }]));
  });

  it("edita o evento numa janela", async () => {
    const { backend } = await openDates();
    await userEvent.click(row("Consulta").getByRole("button", { name: "Editar" }));
    await userEvent.type(screen.getByLabelText("Título"), " médica");
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Editar data" })).toBeNull());
    expect(backend.calls("edit_tracked_date")).toEqual([{ id: 1, changes: { title: "Consulta médica", date: "2026-12-20", project: "", note: "" } }]);
  });
});

describe("aniversários", () => {
  it("agrupa em ordem alfabética, filtra e lista por proximidade", async () => {
    await openDates({}, "birthdays");
    expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Amigos", "Família"]);
    await userEvent.click(screen.getByRole("button", { name: "Família (1)" }));
    expect(screen.queryByText("Caio")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Por proximidade" }));
    expect(screen.getByRole("heading", { name: "Próximos aniversários" })).toBeTruthy();
    expect(screen.getByText("faz 32 anos")).toBeTruthy();
  });

  it("cadastra sem ano, já no grupo filtrado", async () => {
    const { backend } = await openDates({}, "birthdays");
    await userEvent.click(screen.getByRole("button", { name: "Família (1)" }));
    await userEvent.click(screen.getByRole("button", { name: "+ Aniversário" }));
    await userEvent.type(screen.getByLabelText("Nome"), "Duda");
    await userEvent.type(screen.getByLabelText(/^Data/), "março{Enter}");
    expect(screen.getByText("Use o formato DD/MM ou DD/MM/AAAA.")).toBeTruthy();
    expect(backend.calls("add_birthday")).toEqual([]);
    await userEvent.clear(screen.getByLabelText(/^Data/));
    await userEvent.type(screen.getByLabelText(/^Data/), "5/3{Enter}");
    await waitFor(() => expect(backend.calls("add_birthday")).toEqual([{ input: { name: "Duda", group: "Família", month: 3, day: 5 } }]));
  });

  it("na edição, tirar o ano manda zero para apagá-lo", async () => {
    const { backend } = await openDates({}, "birthdays");
    await userEvent.click(row("Bia").getByRole("button", { name: "Editar" }));
    await userEvent.clear(screen.getByLabelText(/^Data/));
    await userEvent.type(screen.getByLabelText(/^Data/), "15/03{Enter}");
    await waitFor(() => expect(backend.calls("edit_birthday")).toEqual([{ id: 1, changes: { name: "Bia", group: "Família", month: 3, day: 15, year: 0, note: "" } }]));
  });

  it("Esc fecha a janela, e apagar por ela também", async () => {
    const { backend } = await openDates({}, "birthdays");
    await userEvent.click(row("Bia").getByRole("button", { name: "Editar" }));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("heading", { name: "Editar aniversário" })).toBeNull();
    await userEvent.click(row("Bia").getByRole("button", { name: "Editar" }));
    await userEvent.click(within(screen.getByRole("heading", { name: "Editar aniversário" }).closest("form")!).getByRole("button", { name: "Apagar" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Editar aniversário" })).toBeNull());
    expect(backend.calls("delete_birthday")).toEqual([{ id: 1 }]);
  });
});
