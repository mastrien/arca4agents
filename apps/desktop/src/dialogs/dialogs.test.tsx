import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Run } from "../app/actions";
import { fails, fakeBackend } from "../test/backend";
import { history, project, syncStatus, task } from "../test/fixtures";
import { runNow } from "../test/run";
import { EditTask } from "./EditTask";
import { History } from "./History";
import { Projects } from "./Projects";
import { Review } from "./Review";
import { Sync } from "./Sync";

describe("EditTask", () => {
  it("só manda as notas e os bloqueios que mudaram", async () => {
    const backend = fakeBackend({ blocker_options: () => [{ id: 9, title: "Medir", project: "arca" }] });
    const onClose = vi.fn();
    const edited = task({ id: 4, notes: "antigas", blockers: [{ id: 2, title: "Pronta", done: true }] });
    render(<EditTask task={edited} projects={[project()]} onClose={onClose} run={runNow} />);
    await userEvent.selectOptions(await screen.findByLabelText(/Bloqueada por/), "9");
    await userEvent.click(screen.getByRole("button", { name: "Remover #2" }));
    await userEvent.type(screen.getByLabelText(/^Prazo/), "+3d");
    await userEvent.selectOptions(screen.getByLabelText("Projeto"), "arca");
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    expect(backend.calls("edit_task")).toEqual([
      {
        id: 4,
        changes: { title: "Comprar café", due: "+3d", project: "arca", daily: false, repeat_every_days: 0, notes: undefined, add_blockers: [9], remove_blockers: [2] },
      },
    ]);
    expect(onClose).toHaveBeenCalled();
  });

  it("a periódica troca o prazo pelo intervalo", async () => {
    const backend = fakeBackend();
    render(<EditTask task={task({ repeat_every_days: 7, repeat_anchor: "2026-12-20" })} projects={[]} onClose={() => {}} run={runNow} />);
    expect(screen.queryByLabelText(/^Prazo/)).toBeNull();
    await userEvent.type(screen.getByLabelText("Notas"), "regar pouco");
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    const { changes } = backend.calls("edit_task")[0] as { changes: object };
    expect(changes).toMatchObject({ repeat_every_days: 7, repeat_anchor: "2026-12-20", notes: "regar pouco" });
    expect(changes).not.toHaveProperty("due");
  });
});

describe("History", () => {
  it("mostra vinte por página", async () => {
    fakeBackend({ history: () => Array.from({ length: 45 }, (_, i) => history({ id: i, title: `Tarefa ${i + 1}` })) });
    render(<History onClose={() => {}} />);
    expect(await screen.findByText("Tarefa 20")).toBeTruthy();
    expect(screen.queryByText("Tarefa 21")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Última página" }));
    expect(screen.getByText("41–45 de 45")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "‹ Anterior" }));
    expect(screen.getByText("21–40 de 45")).toBeTruthy();
  });

  it("avisa quando ainda não há nada", async () => {
    fakeBackend({ history: () => [] });
    render(<History onClose={() => {}} />);
    expect(await screen.findByText("Nada concluído ainda.")).toBeTruthy();
  });
});

describe("Projects", () => {
  function renderProjects(projects = [project()], privateDefault = false) {
    render(<Projects projects={projects} privateDefault={privateDefault} onClose={() => {}} run={runNow} />);
  }

  it("cria com a política escolhida e o padrão de privacidade", async () => {
    const backend = fakeBackend();
    renderProjects([], true);
    const form = within(screen.getByLabelText("Nome do novo projeto").closest("form")!);
    await userEvent.selectOptions(form.getByLabelText("Política de agentes"), "ALL");
    await userEvent.type(form.getByLabelText("Nome do novo projeto"), "casa{Enter}");
    expect(backend.calls("add_project")).toEqual([{ name: "casa", policy: "ALL", private: true }]);
  });

  it("edita nome, janela, privacidade e silêncio", async () => {
    const backend = fakeBackend();
    renderProjects();
    await userEvent.type(screen.getByLabelText("Nome do projeto"), "2");
    await userEvent.type(screen.getByLabelText("Janela de atividade em minutos"), "3x0");
    await userEvent.tab();
    await userEvent.click(screen.getByRole("button", { name: "Público" }));
    await userEvent.click(screen.getByRole("button", { name: "Silenciar" }));
    expect(backend.calls("edit_project").map((c) => c.changes)).toEqual([{ name: "arca2" }, { active_window: 30 }, { private: true }, { muted: true }]);
  });

  it("vincula a pasta escolhida e desvincula", async () => {
    const backend = fakeBackend({ "plugin:dialog|open": () => "/home/ana/novo" });
    renderProjects([project({ folders: ["/home/ana/arca"] })]);
    await userEvent.click(screen.getByRole("button", { name: "+ pasta" }));
    await waitFor(() => expect(backend.calls("link_folder")).toEqual([{ id: 1, folder: "/home/ana/novo" }]));
    await userEvent.click(screen.getByRole("button", { name: "Desvincular /home/ana/arca" }));
    expect(backend.calls("unlink_folder")).toEqual([{ folder: "/home/ana/arca" }]);
  });

  it("cancelar a escolha da pasta não vincula nada", async () => {
    const backend = fakeBackend();
    renderProjects();
    await userEvent.click(screen.getByRole("button", { name: "+ pasta" }));
    await waitFor(() => expect(backend.calls("plugin:dialog|open")).toHaveLength(1));
    expect(backend.calls("link_folder")).toEqual([]);
  });

  it("separa os silenciados e só apaga depois de confirmar", async () => {
    const backend = fakeBackend();
    renderProjects([project({ muted: true })]);
    expect(screen.getByRole("heading", { name: /Silenciados/ })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Apagar" }));
    expect(backend.calls("delete_project")).toEqual([]);
    await userEvent.click(screen.getByRole("button", { name: /Apagar\?/ }));
    expect(backend.calls("delete_project")).toEqual([{ id: 1 }]);
  });
});

describe("Review", () => {
  const items = [1, 2, 3].map((id) => ({ task: task({ id, title: `Parada ${id}` }), idle_label: "sem mudança há 6 semanas" }));

  it("passa por uma tarefa de cada vez", async () => {
    const backend = fakeBackend({ start_review: () => items });
    const checkCart = vi.fn(async () => {});
    render(<Review onClose={() => {}} run={runNow} checkCart={checkCart} />);
    await screen.findByText("Parada 1");
    await userEvent.click(screen.getByRole("button", { name: "Manter" }));
    await screen.findByText("Parada 2");
    await userEvent.click(screen.getByRole("button", { name: "Levar ao carrinho" }));
    await screen.findByText("Parada 3");
    await userEvent.click(screen.getByRole("button", { name: "Apagar" }));
    await userEvent.click(screen.getByRole("button", { name: "Apagar de vez?" }));
    expect(await screen.findByText("Revisão concluída.")).toBeTruthy();
    expect(backend.calls("keep_on_shelf")).toEqual([{ id: 1 }]);
    expect(backend.calls("move_task")).toEqual([{ id: 2, status: "CART" }]);
    expect(checkCart).toHaveBeenCalledWith(2);
    expect(backend.calls("delete_task")).toEqual([{ id: 3 }]);
  });

  it("se a ação falhar, continua na mesma tarefa", async () => {
    fakeBackend({ start_review: () => items, keep_on_shelf: fails("falhou") });
    const run: Run = async (action) => void (await action().catch(() => {}));
    render(<Review onClose={() => {}} run={run} checkCart={async () => {}} />);
    await screen.findByText("Parada 1");
    await userEvent.click(screen.getByRole("button", { name: "Manter" }));
    expect(screen.getByText("Parada 1")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Pular" }));
    expect(screen.getByText("Parada 2")).toBeTruthy();
  });
});

describe("Sync", () => {
  const pairing = () => ({ svg: "<svg></svg>", code: "codigo-de-pareamento" });

  it("mostra o pareamento, os aparelhos e a atividade mais nova primeiro", async () => {
    fakeBackend({ pairing, sync_status: () => syncStatus({ clients: [{ name: "celular", last_seen_label: "há 1 min" }], log: ["primeira", "segunda"] }) });
    render(<Sync onClose={() => {}} />);
    expect(await screen.findByDisplayValue("codigo-de-pareamento")).toBeTruthy();
    expect(screen.getByText("192.168.0.2:7377")).toBeTruthy();
    expect(screen.getByText("última sincronização há 1 min")).toBeTruthy();
    const log = screen.getByText("primeira").parentElement!;
    expect(Array.from(log.children, (line) => line.textContent)).toEqual(["segunda", "primeira"]);
  });

  it("desligada, não pede o código e pode ser religada", async () => {
    const backend = fakeBackend({ pairing, sync_status: () => syncStatus({ running: false, error: "porta ocupada" }) });
    render(<Sync onClose={() => {}} />);
    expect(await screen.findByText("O servidor parou: porta ocupada")).toBeTruthy();
    expect(backend.calls("pairing")).toEqual([]);
    await userEvent.click(screen.getByRole("checkbox"));
    expect(backend.calls("set_sync_enabled")).toEqual([{ enabled: true }]);
  });

  it("trocar o token exige confirmação", async () => {
    const backend = fakeBackend({ pairing });
    render(<Sync onClose={() => {}} />);
    await userEvent.click(await screen.findByRole("button", { name: "Gerar novo token" }));
    expect(backend.calls("rotate_token")).toHaveLength(0);
    await userEvent.click(screen.getByRole("button", { name: "Confirmar novo token" }));
    expect(backend.calls("rotate_token")).toHaveLength(1);
  });
});
