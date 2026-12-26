import { Status, TaskView } from "../api";

/** Executa uma ação, mostra o erro se houver e relê o quadro. */
export type Run = (action: () => Promise<unknown>) => Promise<void>;
export type MoveTask = (id: number, status: Status) => Promise<void>;

/** A janela aberta por cima da tela atual. */
export type Modal =
  | { kind: "edit"; task: TaskView }
  | { kind: "projects" }
  | { kind: "sync" }
  | { kind: "history" }
  | { kind: "review" }
  | { kind: "changelog"; seenBeforeOpen: string | null }
  | null;
