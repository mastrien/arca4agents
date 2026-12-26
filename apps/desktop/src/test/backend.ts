// O backend de mentira: responde pelo nome do comando, no mesmo canal que o Tauri usa.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { board, syncStatus } from "./fixtures";

type Args = Record<string, unknown>;
type Answer = (args: Args) => unknown;

export interface FakeBackend {
  /** Troca a resposta de um comando durante o teste. */
  answer: (command: string, answer: Answer) => void;
  /** Os argumentos de cada chamada ao comando, na ordem. */
  calls: (command: string) => Args[];
}

/** O que o app inteiro pede ao abrir. Um comando sem resposta combinada devolve `null`. */
const DEFAULTS: Record<string, Answer> = {
  board: () => board(),
  sync_status: () => syncStatus(),
  theme_mode: () => "light",
  set_theme_mode: ({ mode }) => mode,
  blocker_options: () => [],
  "plugin:app|version": () => "1.2.3",
  "plugin:window|is_maximized": () => false,
};

export function fakeBackend(answers: Record<string, Answer> = {}): FakeBackend {
  const current: Record<string, Answer> = { ...DEFAULTS, ...answers };
  const log: { command: string; args: Args }[] = [];
  mockWindows("main");
  mockIPC(
    (command, args) => {
      log.push({ command, args: (args ?? {}) as Args });
      return current[command]?.((args ?? {}) as Args) ?? null;
    },
    { shouldMockEvents: true },
  );
  return {
    answer: (command, answer) => {
      current[command] = answer;
    },
    calls: (command) => log.filter((c) => c.command === command).map((c) => c.args),
  };
}

/** Uma resposta de erro, no formato que os comandos do Tauri usam (texto). */
export function fails(message: string): Answer {
  return () => {
    throw message;
  };
}
