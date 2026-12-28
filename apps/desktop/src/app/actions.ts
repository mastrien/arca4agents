import { Status, TaskView } from "../api";

/** Executa uma ação, mostra o erro se houver e relê o quadro. Devolve o erro, ou `null` se deu certo. */
export type Run = (action: () => Promise<unknown>) => Promise<string | null>;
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
