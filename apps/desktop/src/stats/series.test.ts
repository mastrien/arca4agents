import { describe, expect, it } from "vitest";
import { dayKey, parseDay, periods, startOfWeek } from "./periods";
import { DoneEntry, projectChart, seriesValue, snapshotAt, timeline } from "./series";

const today = parseDay("2026-12-16"); // uma quarta-feira
const done = (day: string, project: string | null = null): DoneEntry => ({ day, project, agent: null, daily: false });

describe("periods", () => {
  it("termina no período de hoje", () => {
    expect(periods(today, "day")).toHaveLength(30);
    expect(periods(today, "day")[29].key).toBe("2026-12-16");
    expect(periods(today, "week")).toHaveLength(12);
    expect(periods(today, "month").slice(-1)[0].tip).toBe("dez de 2026");
  });

  it("a semana começa na segunda", () => {
    expect(dayKey(startOfWeek(today))).toBe("2026-12-14");
    expect(dayKey(startOfWeek(parseDay("2026-12-20")))).toBe("2026-12-14");
  });

  it("o mês mostra o ano no começo da linha e em janeiro", () => {
    const labels = periods(parseDay("2026-03-10"), "month").map((p) => p.label);
    expect(labels[0]).toBe("abr 25");
    expect(labels).toContain("jan 26");
    expect(labels.slice(-1)[0]).toBe("mar");
  });
});

describe("timeline", () => {
  const snapshots = [
    { date: "2026-12-10", shelf: 5, cart: 2 },
    { date: "2026-12-15", shelf: 4, cart: 3 },
  ];

  it("um dia sem foto repete a anterior", () => {
    expect(snapshotAt(snapshots, "2026-12-14")?.shelf).toBe(5);
    expect(snapshotAt(snapshots, "2026-12-09")).toBeNull();
  });

  it("soma as concluídas do dia e usa a foto do fim do período", () => {
    const days = timeline([done("2026-12-16"), done("2026-12-16"), done("2026-12-15")], snapshots, today, "day");
    expect(days.slice(-1)[0]).toMatchObject({ done: 2, shelf: 4, cart: 3 });
    expect(days[0]).toMatchObject({ done: 0, shelf: null, cart: null });
    expect(seriesValue(days[0], "shelf")).toBe(0);
  });

  it("junta a semana inteira", () => {
    const weeks = timeline([done("2026-12-14"), done("2026-12-16"), done("2026-12-13")], snapshots, today, "week");
    expect(weeks.slice(-2).map((w) => w.done)).toEqual([1, 2]);
  });
});

describe("projectChart", () => {
  it("ordena pelo total e deixa sem projeto por último", () => {
    const chart = projectChart([done("2026-12-16"), done("2026-12-16", "b"), done("2026-12-15", "a"), done("2026-12-16", "a")], today, "day");
    expect(chart.series.map((s) => [s.label, s.total])).toEqual([["a", 2], ["b", 1], ["sem projeto", 1]]);
    expect(chart.buckets.slice(-1)[0].counts.get("a")).toBe(1);
  });

  it("no empate vale o nome, sem diferenciar maiúsculas", () => {
    const chart = projectChart([done("2026-12-16", "b"), done("2026-12-16", "C"), done("2026-12-16", "a")], today, "day");
    expect(chart.series.map((s) => s.label)).toEqual(["a", "b", "C"]);
  });

  it("acima de seis projetos, os menores viram outros", () => {
    const entries = ["a", "b", "c", "d", "e", "f", "g"].map((p) => done("2026-12-16", p));
    const chart = projectChart(entries, today, "day");
    expect(chart.series).toHaveLength(6);
    expect(chart.series.slice(-1)[0]).toMatchObject({ label: "outros (2)", total: 2 });
  });

  it("nenhuma cor se repete entre os projetos", () => {
    // "a" e "i" caem na mesma cor pela conta do nome.
    const chart = projectChart([done("2026-12-16", "a"), done("2026-12-16", "i")], today, "day");
    expect(new Set(chart.series.map((s) => s.color)).size).toBe(2);
  });

  it("ignora o que está fora do período", () => {
    expect(projectChart([done("2020-01-01", "a")], today, "day").series).toEqual([]);
  });
});
