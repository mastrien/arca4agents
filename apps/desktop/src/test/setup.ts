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
// No Chromium novo (WebView2, no Windows) devolve uma promessa: um efeito que a devolva derruba o app.
Element.prototype.scrollIntoView = (() => Promise.resolve()) as unknown as Element["scrollIntoView"];

afterEach(() => {
  cleanup();
  clearMocks();
  localStorage.clear();
  vi.useRealTimers();
});
