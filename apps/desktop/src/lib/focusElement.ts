/** Foca um campo que pode acabar de ser desenhado: espera o próximo quadro. */
export function focusElement(id: string) {
  requestAnimationFrame(() =>
    setTimeout(() => {
      const el = document.getElementById(id) as HTMLInputElement | null;
      el?.focus();
      el?.select?.();
    }, 0),
  );
}
