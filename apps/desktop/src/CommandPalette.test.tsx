import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { buildPaletteCommands, PaletteContext } from "./app/paletteCommands";
import { CommandPalette, filterPaletteCommands, PaletteCommand } from "./CommandPalette";
import { board, project, task } from "./test/fixtures";

const command = (label: string, changes: Partial<PaletteCommand> = {}): PaletteCommand => ({
  id: label,
  group: "Ir para",
  label,
  icon: "board",
  run: vi.fn(),
  ...changes,
});

const context = (changes: Partial<PaletteContext> = {}): PaletteContext => ({
  board: board(),
  project: "",
  authors: "all",
  themeMode: "system",
  pendingDecisions: 0,
  unreadChangelog: false,
  goTo: vi.fn(),
  openModal: vi.fn(),
  openDates: vi.fn(),
  openDecisions: vi.fn(),
  openChangelog: vi.fn(async () => {}),
  showAuthors: vi.fn(),
  showProject: vi.fn(),
  changeThemeMode: vi.fn(async () => {}),
  ...changes,
});

describe("filterPaletteCommands", () => {
  const commands = [command("Abrir Aniversários"), command("Aniversários"), command("Pagar luz", { group: "Tarefas ativas" })];

  it("ignora acentos e põe na frente quem começa com a busca", () => {
    expect(filterPaletteCommands(commands, "aniversar").map((c) => c.label)).toEqual(["Aniversários", "Abrir Aniversários"]);
  });

  it("sem busca, as tarefas ficam de fora", () => {
    expect(filterPaletteCommands(commands, " ")).toHaveLength(2);
    expect(filterPaletteCommands(commands, "luz")).toHaveLength(1);
  });

  it("todas as palavras precisam aparecer, em qualquer campo", () => {
    const withHint = [command("Projetos", { hint: "pastas", keywords: "politicas" })];
    expect(filterPaletteCommands(withHint, "pastas politicas")).toHaveLength(1);
    expect(filterPaletteCommands(withHint, "pastas celular")).toHaveLength(0);
  });
});

describe("buildPaletteCommands", () => {
  it("não repete identificadores", () => {
    const ids = buildPaletteCommands(context({ board: board({ projects: [project()], cart: [task({ status: "CART" })] }) })).map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("cada comando faz o que promete", () => {
    const ctx = context({ board: board({ projects: [project()], shelf: [task({ title: "Ler livro" })] }) });
    const commands = buildPaletteCommands(ctx);
    commands.forEach((c) => c.run());
    expect(ctx.goTo).toHaveBeenCalledWith("stats");
    expect(ctx.showProject).toHaveBeenCalledWith("arca");
    expect(ctx.showAuthors).toHaveBeenCalledWith("agents");
    expect(ctx.changeThemeMode).toHaveBeenCalledWith("dark");
    expect(ctx.openModal).toHaveBeenCalledWith({ kind: "edit", task: expect.objectContaining({ title: "Ler livro" }) });
  });

  it("antes do quadro carregar, ainda oferece a navegação", () => {
    expect(buildPaletteCommands(context({ board: null })).some((c) => c.id === "nav:board")).toBe(true);
  });
});

describe("CommandPalette", () => {
  it("as setas dão a volta na lista e o Enter executa", async () => {
    const commands = [command("Um"), command("Dois"), command("Três")];
    const onClose = vi.fn();
    render(<CommandPalette commands={commands} onClose={onClose} />);
    await userEvent.keyboard("{ArrowUp}");
    expect(screen.getByRole("option", { selected: true }).textContent).toBe("Três");
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
    expect(commands[1].run).toHaveBeenCalledOnce();
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("avisa quando nada foi encontrado e fecha com Esc", async () => {
    const onClose = vi.fn();
    render(<CommandPalette commands={[command("Um")]} onClose={onClose} />);
    await userEvent.keyboard("xyz{Enter}");
    expect(screen.getByText(/Nada encontrado para “xyz”/)).toBeTruthy();
    expect(onClose).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });
});
