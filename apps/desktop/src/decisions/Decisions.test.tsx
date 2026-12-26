import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { DecisionView } from "../api";
import { fails, fakeBackend } from "../test/backend";
import { decision, decisionSummary, project } from "../test/fixtures";
import Decisions from "./Decisions";

// O mermaid desenha medindo o texto na tela, o que o jsdom não faz.
const renderDiagram = vi.hoisted(() => vi.fn());
vi.mock("mermaid", () => ({ default: { initialize: () => {}, render: renderDiagram } }));

/** Uma única decisão, que os comandos de responder e reabrir vão trocando. */
async function openDecision(changes: Partial<DecisionView>, answers: Parameters<typeof fakeBackend>[0] = {}) {
  let current = decision(changes);
  const change = (next: Partial<DecisionView>) => (current = { ...current, ...next });
  const backend = fakeBackend({
    decisions: () => [decisionSummary({ title: current.title, state: current.state, kind: current.kind })],
    decision: () => current,
    resolve_decision: ({ input }) => change({ ...(input as Partial<DecisionView>), state: "DECIDED", decided_label: "agora" }),
    reopen_decision: () => change({ state: "PENDING", selected_options: [], approved: null }),
    ...answers,
  });
  const onBoardChanged = vi.fn();
  render(<Decisions projects={[project()]} onBack={() => {}} onBoardChanged={onBoardChanged} />);
  if (current.state !== "PENDING") await userEvent.click(screen.getByRole("button", { name: "Todas" }));
  await screen.findByRole("heading", { name: current.title });
  return { backend, onBoardChanged };
}

const click = (name: string | RegExp) => userEvent.click(screen.getByRole("button", { name }));

describe("responder", () => {
  it("escolha única: a segunda alternativa substitui a primeira", async () => {
    const { backend, onBoardChanged } = await openDecision({});
    expect(screen.getByRole("button", { name: "Registrar decisão" })).toHaveProperty("disabled", true);
    await click(/SQLite/);
    await click(/Postgres/);
    await userEvent.type(screen.getByLabelText("Anotações"), " já temos um ");
    await click("Registrar decisão");
    await waitFor(() => expect(onBoardChanged).toHaveBeenCalled());
    expect(backend.calls("resolve_decision")).toEqual([{ id: 1, input: { selected_options: ["b"], approved: null, notes: "já temos um" } }]);
    // Respondida, sai das pendentes.
    expect(await screen.findByText(/Tudo em dia!/)).toBeTruthy();
  });

  it("múltipla escolha: marca várias e desmarca", async () => {
    const { backend } = await openDecision({ allow_multiple: true });
    await click(/SQLite/);
    await click(/Postgres/);
    await click(/SQLite/);
    await click("Registrar decisão");
    expect(backend.calls("resolve_decision")[0]).toMatchObject({ input: { selected_options: ["b"] } });
  });

  it("só anotações bastam para responder", async () => {
    const { backend } = await openDecision({});
    await userEvent.type(screen.getByLabelText("Anotações"), "nenhum dos dois");
    await click("Registrar decisão");
    expect(backend.calls("resolve_decision")[0]).toMatchObject({ input: { selected_options: [], notes: "nenhum dos dois" } });
  });

  it("uma aprovação pode ser rejeitada", async () => {
    const { backend } = await openDecision({ kind: "APPROVAL", options: [] });
    await click("Rejeitar");
    expect(backend.calls("resolve_decision")).toEqual([{ id: 1, input: { selected_options: [], approved: false, notes: null } }]);
  });

  it("se não gravar, mostra o erro e mantém a escolha", async () => {
    await openDecision({}, { resolve_decision: fails("a decisão foi cancelada") });
    await click(/SQLite/);
    await click("Registrar decisão");
    expect(await screen.findByRole("button", { name: "a decisão foi cancelada" })).toBeTruthy();
    expect(screen.getByRole("button", { name: /SQLite/ }).className).toContain("selected");
  });
});

describe("decisão respondida", () => {
  const decided = { state: "DECIDED", selected_options: ["a"], notes: "simples", decided_label: "há 1 h" } as const;

  it("mostra a resposta e permite editar", async () => {
    const { backend } = await openDecision({ ...decided, selected_options: ["a"] });
    const recorded = within(screen.getByText("Decisão registrada").parentElement!);
    expect(recorded.getByText("SQLite")).toBeTruthy();
    expect(recorded.getByText("simples")).toBeTruthy();
    await click("Editar decisão");
    await click(/Postgres/);
    await click("Registrar decisão");
    await waitFor(() => expect(screen.queryByRole("button", { name: "Cancelar edição" })).toBeNull());
    expect(backend.calls("resolve_decision")[0]).toMatchObject({ input: { selected_options: ["b"], notes: "simples" } });
  });

  it("reabrir volta a mostrar o formulário", async () => {
    await openDecision({ kind: "APPROVAL", options: [], state: "DECIDED", approved: true });
    expect(screen.getByText("Aprovada")).toBeTruthy();
    await click("Reabrir");
    expect(await screen.findByRole("button", { name: "Aprovar" })).toBeTruthy();
  });

  it("a cancelada só informa", async () => {
    await openDecision({ state: "CANCELLED" });
    expect(screen.getByText(/foi cancelada pelo agente/)).toBeTruthy();
    expect(screen.queryByLabelText("Anotações")).toBeNull();
  });
});

describe("lista", () => {
  it("excluir confirma antes e passa para a próxima", async () => {
    let rows = [decisionSummary({ id: 1, title: "Primeira" }), decisionSummary({ id: 2, title: "Segunda" })];
    const backend = fakeBackend({
      decisions: () => rows,
      decision: ({ id }) => decision({ id: id as number, title: rows.find((r) => r.id === id)!.title }),
      delete_decision: ({ id }) => {
        rows = rows.filter((r) => r.id !== id);
      },
    });
    render(<Decisions projects={[]} onBack={() => {}} onBoardChanged={() => {}} />);
    await screen.findByRole("heading", { name: "Primeira" });
    expect(screen.getByText("2 decisões aguardando sua resposta.")).toBeTruthy();
    await click("Excluir");
    await click("Confirmar exclusão");
    expect(await screen.findByRole("heading", { name: "Segunda" })).toBeTruthy();
    expect(backend.calls("delete_decision")).toEqual([{ id: 1 }]);
  });

  it("os filtros de estado e projeto vão no pedido", async () => {
    const { backend } = await openDecision({});
    await click("Resolvidas");
    expect(await screen.findByText("Nenhuma decisão encontrada para este filtro.")).toBeTruthy();
    await userEvent.selectOptions(screen.getByLabelText("Filtrar por projeto"), "arca");
    await waitFor(() => expect(backend.calls("decisions").slice(-1)[0]).toEqual({ project: "arca", includeAll: true }));
  });
});

describe("anexos", () => {
  const attachment = { id: 1, label: null, mime_type: null, content_text: null, data_base64: null };

  it("a imagem amplia, e Esc fecha", async () => {
    await openDecision({ attachments: [{ ...attachment, kind: "IMAGE", label: "Tela", mime_type: "image/png", data_base64: "AAAA" }] });
    expect(screen.getByRole("img", { name: "Tela" }).getAttribute("src")).toBe("data:image/png;base64,AAAA");
    await click("Ampliar");
    expect(screen.getByRole("dialog", { name: "Tela" })).toBeTruthy();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Tela" })).toBeNull();
  });

  it("o diagrama é desenhado e mostra o código a pedido", async () => {
    renderDiagram.mockResolvedValue({ svg: "<svg><title>fluxo</title></svg>" });
    await openDecision({ attachments: [{ ...attachment, kind: "MERMAID", content_text: "graph TD; A-->B" }] });
    expect(await screen.findByTitle("fluxo")).toBeTruthy();
    await click("Ver código");
    expect(screen.getByText("graph TD; A-->B")).toBeTruthy();
  });

  it("um diagrama inválido mostra o erro e o código", async () => {
    renderDiagram.mockRejectedValue(new Error("sintaxe"));
    await openDecision({ attachments: [{ ...attachment, kind: "MERMAID", content_text: "graph ??" }] });
    expect(await screen.findByText(/Não foi possível renderizar o diagrama: sintaxe/)).toBeTruthy();
    expect(screen.getByText("graph ??")).toBeTruthy();
  });
});
