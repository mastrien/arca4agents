import { describe, expect, it } from "vitest";
import { api, PROJECT_COLORS, projectColor, selectableProjects } from "./api";
import { fakeBackend } from "./test/backend";
import { project } from "./test/fixtures";

describe("selectableProjects", () => {
  const projects = [project({ id: 1, name: "arca" }), project({ id: 2, name: "velho", muted: true })];

  it("esconde os silenciados", () => {
    expect(selectableProjects(projects).map((p) => p.name)).toEqual(["arca"]);
  });

  it("mantém o silenciado que já estava escolhido", () => {
    expect(selectableProjects(projects, "velho").map((p) => p.name)).toEqual(["arca", "velho"]);
  });
});

describe("projectColor", () => {
  it("dá sempre a mesma cor da paleta para o mesmo nome", () => {
    expect(projectColor("arca")).toBe(projectColor("arca"));
    expect(PROJECT_COLORS).toContain(projectColor("um nome bem comprido, com acentuação"));
  });

  it("segue a mesma conta do celular", () => {
    // "a" vale 97, e 97 % 8 = 1.
    expect(projectColor("a")).toBe(PROJECT_COLORS[1]);
    expect(projectColor("")).toBe(PROJECT_COLORS[0]);
  });
});

describe("chamadas ao backend", () => {
  it("a rejeição manda o motivo aparado, ou nulo se estiver em branco", async () => {
    const backend = fakeBackend();
    await api.reject(7, "  já foi feita ");
    await api.reject(8, "   ");
    await api.reject(9);
    expect(backend.calls("reject_suggestion")).toEqual([
      { id: 7, reason: "já foi feita" },
      { id: 8, reason: null },
      { id: 9, reason: null },
    ]);
  });

  it("as decisões pedem só as pendentes por padrão", async () => {
    const backend = fakeBackend();
    await api.decisions();
    await api.decisions("arca", true);
    expect(backend.calls("decisions")).toEqual([
      { project: null, includeAll: false },
      { project: "arca", includeAll: true },
    ]);
  });
});
