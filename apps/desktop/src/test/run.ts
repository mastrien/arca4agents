import { Run } from "../app/actions";

/** O `run` do quadro sem a releitura: só executa a ação. */
export const runNow: Run = async (action) => {
  await action();
  return null;
};
