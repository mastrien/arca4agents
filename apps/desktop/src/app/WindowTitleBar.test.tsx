import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { fakeBackend } from "../test/backend";
import { WindowTitleBar } from "./WindowTitleBar";

it("os botões controlam a janela, e o do meio segue o estado dela", async () => {
  const backend = fakeBackend({ "plugin:window|is_maximized": () => true });
  const onOpenPalette = vi.fn();
  render(<WindowTitleBar onOpenPalette={onOpenPalette} />);
  await userEvent.click(screen.getByRole("button", { name: "Minimizar" }));
  await userEvent.click(await screen.findByRole("button", { name: "Restaurar" }));
  await userEvent.click(screen.getByRole("button", { name: "Fechar" }));
  await userEvent.click(screen.getByRole("button", { name: /Atalhos e busca rápida/ }));
  expect(backend.calls("plugin:window|minimize")).toHaveLength(1);
  expect(backend.calls("plugin:window|toggle_maximize")).toHaveLength(1);
  expect(backend.calls("plugin:window|close")).toHaveLength(1);
  expect(onOpenPalette).toHaveBeenCalled();
});
