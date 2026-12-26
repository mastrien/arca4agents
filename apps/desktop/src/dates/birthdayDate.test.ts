import { describe, expect, it } from "vitest";
import { parseBirthdayInput } from "./birthdayDate";

describe("parseBirthdayInput", () => {
  it("aceita dia e mês, com ou sem ano", () => {
    expect(parseBirthdayInput("15/03")).toEqual({ day: 15, month: 3, year: undefined });
    expect(parseBirthdayInput(" 5/3/1995 ")).toEqual({ day: 5, month: 3, year: 1995 });
  });

  it("aceita AAAA-MM-DD", () => {
    expect(parseBirthdayInput("1995-03-15")).toEqual({ day: 15, month: 3, year: 1995 });
  });

  it.each(["", "março", "15-03", "15/03/95", "15/03/1995 às 10h"])("recusa %j", (text) => {
    expect(parseBirthdayInput(text)).toBeNull();
  });
});
