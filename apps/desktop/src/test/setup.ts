import { cleanup } from "@testing-library/react";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, vi } from "vitest";

// O jsdom não faz layout: os elementos medem zero. Com uma janela larga, tudo cabe na linha.
Object.defineProperty(Element.prototype, "clientWidth", { configurable: true, get: () => 1200 });
class NoLayoutObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
vi.stubGlobal("ResizeObserver", NoLayoutObserver);
Element.prototype.scrollIntoView = () => {};

afterEach(() => {
  cleanup();
  clearMocks();
  localStorage.clear();
  vi.useRealTimers();
});
