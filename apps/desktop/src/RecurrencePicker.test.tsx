import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  addDays,
  clampRepeatDays,
  diffDays,
  localToday,
  nextPeriodicOnOrAfter,
  parseIsoDate,
  RecurrencePicker,
  toIsoDate,
} from "./RecurrencePicker";

const day = (iso: string) => parseIsoDate(iso)!;

describe("datas da repetição", () => {
  it("recusa datas que não existem", () => {
    expect(parseIsoDate("2026-02-30")).toBeNull();
    expect(parseIsoDate("16/12/2026")).toBeNull();
    expect(parseIsoDate(null)).toBeNull();
    expect(toIsoDate(day("2028-02-29"))).toBe("2028-02-29");
  });

  it("soma e subtrai dias atravessando o ano", () => {
    expect(toIsoDate(addDays(day("2026-12-31"), 1))).toBe("2027-01-01");
    expect(diffDays(day("2027-01-01"), day("2026-12-30"))).toBe(2);
  });

  it.each([
    ["2026-12-20", "2026-12-20"], // ainda não começou
    ["2026-12-16", "2026-12-16"], // começa hoje
    ["2026-12-01", "2026-12-16"], // cai exatamente hoje
    ["2026-12-02", "2026-12-17"],
    ["2026-12-15", "2026-12-20"],
  ])("a partir de %s, a cada 5 dias, a próxima é %s", (anchor, next) => {
    expect(toIsoDate(nextPeriodicOnOrAfter(day(anchor), 5, day("2026-12-16")))).toBe(next);
  });

  it("prende o intervalo entre 2 e 3650 dias", () => {
    expect([1, 2.9, 9999, NaN].map(clampRepeatDays)).toEqual([2, 2, 3650, 15]);
  });
});

function renderPicker(props: Partial<Parameters<typeof RecurrencePicker>[0]> = {}) {
  const on = { onModeChange: vi.fn(), onIntervalChange: vi.fn(), onAnchorChange: vi.fn() };
  render(<RecurrencePicker mode="periodic" intervalDays={7} anchorIso={toIsoDate(localToday())} {...on} {...props} />);
  return on;
}

describe("RecurrencePicker", () => {
  it("oferece um dia de início por dia do intervalo", async () => {
    const on = renderPicker();
    const days = screen.getByRole("group", { name: "Escolha o dia de início" }).querySelectorAll("button");
    expect(days).toHaveLength(7);
    await userEvent.click(days[1]);
    expect(on.onAnchorChange).toHaveBeenCalledWith(toIsoDate(addDays(localToday(), 1)));
  });

  it("um atalho menor que o início escolhido volta o início para hoje", async () => {
    const on = renderPicker({ intervalDays: 14, anchorIso: toIsoDate(addDays(localToday(), 10)) });
    await userEvent.click(screen.getByRole("button", { name: "3d" }));
    expect(on.onIntervalChange).toHaveBeenCalledWith(3);
    expect(on.onAnchorChange).toHaveBeenCalledWith(toIsoDate(localToday()));
  });

  it("ao sair do campo, corrige um intervalo fora da faixa", async () => {
    const on = renderPicker();
    const input = screen.getByRole("spinbutton", { name: "Intervalo em dias" });
    await userEvent.clear(input);
    await userEvent.type(input, "1");
    await userEvent.tab();
    expect(on.onIntervalChange).toHaveBeenLastCalledWith(2);
  });

  it("intervalos longos ganham um campo de data", () => {
    renderPicker({ intervalDays: 90 });
    expect(screen.getByLabelText("Escolher data inicial")).toBeTruthy();
  });

  it("sem repetição, só mostra os modos", async () => {
    const on = renderPicker({ mode: "none", anchorIso: "" });
    expect(screen.queryByLabelText("Intervalo em dias")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Periódica" }));
    expect(on.onModeChange).toHaveBeenCalledWith("periodic");
    expect(on.onAnchorChange).toHaveBeenCalledWith(toIsoDate(localToday()));
  });
});
