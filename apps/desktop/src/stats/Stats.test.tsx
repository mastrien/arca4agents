import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AgentTimeCell } from "../api";
import { fails, fakeBackend } from "../test/backend";
import { board, history, task, usageSample } from "../test/fixtures";
import { AgentTimePanel } from "./AgentTimePanel";
import Stats from "./Stats";
import Usage from "./Usage";

const panel = (title: string) => within(screen.getByRole("heading", { name: title }).closest("section") as HTMLElement);

describe("Stats", () => {
  const answers = {
    board: () => board({ cart: [task({ project: "arca" })], shelf: [task(), task()] }),
    history: () => [history({ project: "arca" }), history({ id: 2, daily: true, agent: "codex" })],
    status_snapshots: () => [{ date: "2026-12-01", shelf: 2, cart: 1 }],
    usage_samples: () => [],
    usage_hidden: () => [],
  };
  const tile = (label: string) => screen.getByText(label, { selector: ".tile-label" }).closest(".tile")!.textContent;

  it("resume o quadro e o histórico, com ou sem as diárias", async () => {
    fakeBackend(answers);
    render(<Stats onBack={() => {}} />);
    await screen.findByRole("heading", { name: "Ao longo do tempo" });
    expect(tile("Concluídas no total")).toContain("2");
    expect(tile("Abertas")).toContain("1 no carrinho · 2 na estante");
    await userEvent.click(screen.getByRole("checkbox", { name: "contar diárias" }));
    expect(tile("Concluídas no total")).toContain("1");
  });

  it("esconder uma categoria ou um projeto desmarca o botão", async () => {
    fakeBackend(answers);
    render(<Stats onBack={() => {}} />);
    await screen.findByRole("heading", { name: "Ao longo do tempo" });
    for (const [title, name] of [["Ao longo do tempo", "Estante"], ["Projetos ao longo do tempo", "arca"]]) {
      await userEvent.click(panel(title).getByRole("button", { name }));
      expect(panel(title).getByRole("button", { name }).getAttribute("aria-pressed")).toBe("false");
    }
  });

  it("mostra o erro se não conseguir ler", async () => {
    fakeBackend({ ...answers, history: fails("banco indisponível") });
    render(<Stats onBack={() => {}} />);
    expect(await screen.findByText("banco indisponível")).toBeTruthy();
  });
});

describe("Usage", () => {
  // Só o relógio: os temporizadores de verdade deixam as respostas chegarem.
  beforeEach(() => void vi.useFakeTimers({ now: new Date(2026, 11, 16, 12, 0), toFake: ["Date"] }));

  it("mostra o valor de agora e avisa perto do limite", async () => {
    fakeBackend({
      usage_hidden: () => [],
      usage_samples: () => [
        usageSample({ used_percent: 85, resets_at: "2026-12-16 14:30:00" }),
        usageSample({ agent: "claude-code", window_key: "five_hour", used_percent: 90, resets_at: "2026-12-16 11:00:00" }),
      ],
    });
    render(<Usage />);
    expect((await screen.findByRole("meter", { name: "Codex · 5 h" })).getAttribute("aria-valuenow")).toBe("85");
    expect(screen.getByText("zera em 2h 30min")).toBeTruthy();
    expect(screen.getAllByText("▲ perto do limite")).toHaveLength(1);
    // A janela do Claude Code já virou: a cota zerou mesmo sem leitura nova.
    expect(screen.getByRole("meter", { name: "Claude Code · 5 h" }).getAttribute("aria-valuenow")).toBe("0");
  });

  it("um agente oculto não é lido e pode voltar", async () => {
    const backend = fakeBackend({ usage_hidden: () => ["codex"], usage_samples: () => [], set_usage_hidden: ({ keys }) => keys });
    render(<Usage />);
    await waitFor(() => expect(backend.calls("refresh_antigravity_usage")).toHaveLength(1));
    expect(backend.calls("refresh_codex_usage")).toHaveLength(0);
    await userEvent.click(await screen.findByRole("button", { name: "Escolher cotas · 1 oculta" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
    expect(backend.calls("set_usage_hidden")).toEqual([{ keys: [] }]);
  });

  it("a falha ao ler um agente não esconde o outro", async () => {
    fakeBackend({ usage_hidden: () => [], usage_samples: () => [usageSample()], refresh_antigravity_usage: fails("agy não encontrado") });
    render(<Usage />);
    expect(await screen.findByText("Antigravity: agy não encontrado")).toBeTruthy();
    expect(screen.getByRole("meter", { name: "Codex · 5 h" })).toBeTruthy();
  });
});

describe("AgentTimePanel", () => {
  const cell = (hours: number): AgentTimeCell => ({
    worked_hours: hours,
    waited_hours: 1,
    worked_label: `${hours} h`,
    waited_label: "1 h",
    median_wait_label: null,
    decisions: 2,
  });
  const series = (label: string, hours: number) => ({ label, weeks: [cell(hours)], total: cell(hours) });

  it("clicar num projeto mostra só ele", async () => {
    fakeBackend({ agent_time: () => ({ since: "2026-12-01", weeks: ["2026-12-14"], all: series("Todos", 5), projects: [series("arca", 3)] }) });
    render(<AgentTimePanel />);
    expect(await screen.findByText(/todos os projetos/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "arca" }));
    expect(screen.getByText(/arca · últimas 1 semanas/)).toBeTruthy();
    expect(screen.getByText(/Registrado desde 01\/12\/2026/)).toBeTruthy();
  });

  it("sem registro, explica quando começa", async () => {
    fakeBackend({ agent_time: () => ({ since: null, weeks: [], all: { label: "Todos", weeks: [], total: cell(0) }, projects: [] }) });
    render(<AgentTimePanel />);
    expect(await screen.findByText(/Nenhum período registrado ainda/)).toBeTruthy();
  });
});
