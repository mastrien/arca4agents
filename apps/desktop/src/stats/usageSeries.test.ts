import { describe, expect, it } from "vitest";
import { usageSample } from "../test/fixtures";
import { buildSeries, dayLabel, duration, hhmm, isHidden, parseTime, toggle, valueAt, windowLabel } from "./usageSeries";

const at = parseTime;

describe("rótulos", () => {
  it("mostra a duração na maior unidade que couber", () => {
    const minute = 60_000;
    expect([0, 45, 125, 1500].map((m) => duration(m * minute))).toEqual(["0min", "45min", "2h 5min", "1d 1h"]);
    expect(duration(-minute)).toBe("0min");
  });

  it("dá nome às janelas pelo tamanho", () => {
    expect(windowLabel("primary", 300)).toBe("5 h");
    expect(windowLabel("seven_day_opus", 10080)).toBe("7 dias · opus");
    expect(windowLabel("gemini:weekly", 90)).toBe("90 min · gemini");
    expect(windowLabel("mensal", null)).toBe("mensal");
  });

  it("mostra hora e dia locais", () => {
    expect(hhmm(at("2026-12-16 09:05:00"))).toBe("09:05");
    expect(dayLabel(at("2026-12-16"))).toBe("qua 16/12");
  });
});

describe("buildSeries", () => {
  it("a cota zera na virada que caiu entre duas leituras", () => {
    const [s] = buildSeries(
      [
        usageSample({ used_percent: 80, sampled_at: "2026-12-16 10:00:00", resets_at: "2026-12-16 11:00:00" }),
        usageSample({ used_percent: 5, sampled_at: "2026-12-16 12:00:00", resets_at: "2026-12-16 16:00:00" }),
      ],
      at("2026-12-16 13:00:00"),
    );
    expect(s.title).toBe("Codex · 5 h");
    expect(s.points.map((p) => p.v)).toEqual([80, 0, 5]);
    expect(valueAt(s.points, at("2026-12-16 11:30:00"))).toBe(0);
    expect(valueAt(s.points, at("2026-12-16 09:00:00"))).toBeNull();
  });

  it("ordena por agente e depois pelo tamanho da janela", () => {
    const series = buildSeries(
      [
        usageSample({ window_key: "secondary", window_minutes: 10080 }),
        usageSample(),
        usageSample({ agent: "claude-code", window_key: "five_hour" }),
      ],
      at("2026-12-16 13:00:00"),
    );
    expect(series.map((s) => s.title)).toEqual(["Claude Code · 5 h", "Codex · 5 h", "Codex · 7 dias"]);
  });
});

describe("cotas ocultas", () => {
  it("esconde o agente inteiro ou só uma janela", () => {
    expect(isHidden(["codex"], "codex", "primary")).toBe(true);
    expect(isHidden(["codex|primary"], "codex", "primary")).toBe(true);
    expect(isHidden(["codex|primary"], "codex", "secondary")).toBe(false);
  });

  it("alternar põe e tira", () => {
    expect(toggle([], "codex")).toEqual(["codex"]);
    expect(toggle(["codex", "x"], "codex")).toEqual(["x"]);
  });
});
