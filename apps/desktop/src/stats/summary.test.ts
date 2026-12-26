import { describe, expect, it } from "vitest";
import { board, history, task } from "../test/fixtures";
import { summarize } from "./summary";

describe("summarize", () => {
  const past = [
    history({ date: "2026-12-15", agent: "codex", project: "arca" }),
    history({ date: "2026-12-14", daily: true }),
    history({ date: "2026-12-08" }),
  ];
  const now = board({ done: [task({ status: "DONE" })], cart: [task({ project: "arca" })], shelf: [task(), task()] });

  it("junta o histórico com as concluídas de hoje", () => {
    const s = summarize(past, [{ date: "2026-12-01", shelf: 1, cart: 1 }], now, true);
    expect(s).toMatchObject({ total: 4, thisWeek: 3, lastWeek: 1, weeklyAverage: 1 / 8, streak: 3, byAgent: 1 });
    expect(s).toMatchObject({ cartTotal: 1, shelfTotal: 2, trackedSince: "2026-12-01" });
    expect(s.byWeekday.map((d) => d.count)).toEqual([1, 2, 1, 0, 0, 0, 0]);
  });

  it("sem as diárias, a sequência para onde só havia diária", () => {
    expect(summarize(past, [], now, false)).toMatchObject({ total: 3, streak: 2, trackedSince: null });
  });

  it("a sequência continua valendo enquanto nada foi feito hoje", () => {
    expect(summarize(past, [], board(), true).streak).toBe(2);
    expect(summarize([past[2]], [], board(), true).streak).toBe(0);
  });
});
