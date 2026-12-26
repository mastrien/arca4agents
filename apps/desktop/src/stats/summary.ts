import { Board, HistoryView, StatusSnapshot } from "../api";
import { addDays, dayKey, parseDay, startOfWeek, WEEKDAYS } from "./periods";
import { groupCount } from "./RankedBars";
import { DoneEntry } from "./series";

/** Os números da página que não dependem do agrupamento escolhido nos gráficos. */
export function summarize(history: HistoryView[], snapshots: StatusSnapshot[], board: Board, includeDaily: boolean) {
  const today = parseDay(board.today);
  // O histórico só recebe as concluídas na virada do dia; as de hoje vêm do board.
  const all: DoneEntry[] = [
    ...history.map((h) => ({ day: h.date.slice(0, 10), project: h.project, agent: h.agent, daily: h.daily })),
    ...board.done.map((t) => ({ day: board.today, project: t.project, agent: t.agent, daily: t.daily })),
  ];
  const done = includeDaily ? all : all.filter((e) => !e.daily);

  const thisWeek = dayKey(startOfWeek(today));
  const lastWeek = dayKey(addDays(startOfWeek(today), -7));
  const weekKey = (e: DoneEntry) => dayKey(startOfWeek(parseDay(e.day)));
  const eightWeeksAgo = dayKey(addDays(startOfWeek(today), -56));

  const byWeekday = WEEKDAYS.map((label) => ({ label, tip: label, count: 0 }));
  for (const e of done) byWeekday[(parseDay(e.day).getDay() + 6) % 7].count++;

  return {
    today,
    done,
    total: done.length,
    thisWeek: done.filter((e) => weekKey(e) === thisWeek).length,
    lastWeek: done.filter((e) => weekKey(e) === lastWeek).length,
    weeklyAverage: done.filter((e) => e.day >= eightWeeksAgo && weekKey(e) !== thisWeek).length / 8,
    streak: currentStreak(done, today),
    byAgent: done.filter((e) => e.agent).length,
    trackedSince: snapshots[0]?.date ?? null,
    byWeekday,
    doneByProject: groupCount(done.map((e) => e.project)),
    doneByAuthor: groupCount(done.map((e) => e.agent ?? "você")),
    cartByProject: groupCount(board.cart.map((t) => t.project)),
    shelfByProject: groupCount(board.shelf.map((t) => t.project)),
    cartTotal: board.cart.length,
    shelfTotal: board.shelf.length,
  };
}

/** Dias seguidos com alguma concluída, terminando hoje ou ontem (hoje ainda pode entrar). */
function currentStreak(done: DoneEntry[], today: Date): number {
  const days = new Set(done.map((e) => e.day));
  let streak = 0;
  let cursor = days.has(dayKey(today)) ? today : addDays(today, -1);
  while (days.has(dayKey(cursor))) {
    streak++;
    cursor = addDays(cursor, -1);
  }
  return streak;
}
