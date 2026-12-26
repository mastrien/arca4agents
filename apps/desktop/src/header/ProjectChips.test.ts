import { describe, expect, it } from "vitest";
import { fitProjects } from "./ProjectChips";

describe("fitProjects", () => {
  const widths = [100, 100, 100, 100];
  const fit = (available: number, active = -1) => fitProjects(widths, available, () => 50, 4, active);

  it("mostra todos quando cabem", () => {
    expect(fit(416)).toEqual([0, 1, 2, 3]);
  });

  it("guarda espaço para o botão com os que ficaram de fora", () => {
    expect(fit(415)).toEqual([0, 1, 2]);
    expect(fit(300)).toEqual([0, 1]);
  });

  it("o escolhido toma o último lugar se ficaria de fora", () => {
    expect(fit(300, 3)).toEqual([0, 3]);
    expect(fit(300, 1)).toEqual([0, 1]);
  });

  it("sem espaço para nada, só o escolhido fica", () => {
    expect(fit(10, 2)).toEqual([2]);
    expect(fit(10)).toEqual([]);
  });
});
