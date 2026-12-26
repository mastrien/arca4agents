/** `DD/MM`, `DD/MM/AAAA` ou `AAAA-MM-DD`; `null` se não for nenhum deles. */
export function parseBirthdayInput(raw: string): { day: number; month: number; year?: number } | null {
  const s = raw.trim();
  const dmy = /^(\d{1,2})\/(\d{1,2})(?:\/(\d{4}))?$/.exec(s);
  if (dmy) {
    return {
      day: Number(dmy[1]),
      month: Number(dmy[2]),
      year: dmy[3] ? Number(dmy[3]) : undefined,
    };
  }
  const ymd = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(s);
  if (ymd) {
    return {
      year: Number(ymd[1]),
      month: Number(ymd[2]),
      day: Number(ymd[3]),
    };
  }
  return null;
}
