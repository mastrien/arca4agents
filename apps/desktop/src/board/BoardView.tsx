import { api, Board, DecisionSummaryView, TaskView } from "../api";
import { MoveTask, Run } from "../app/actions";
import { Icon } from "../ui/icons";
import { AddBar } from "./AddBar";
import { Column } from "./Column";
import { Sessions } from "./Sessions";
import { Suggestions } from "./Suggestions";
import { UpcomingStrip } from "./UpcomingStrip";

interface BoardViewProps {
  board: Board;
  project: string;
  run: Run;
  moveTask: MoveTask;
  checkCart: (id: number) => Promise<void>;
  onEdit: (task: TaskView) => void;
  onOpenDates: () => void;
  onOpenDecision: (id: number | null) => void;
}

/** A tela principal: datas próximas, nova tarefa, as três colunas e o painel dos agentes. */
export function BoardView({ board, project, run, moveTask, checkCart, onEdit, onOpenDates, onOpenDecision }: BoardViewProps) {
  const columnProps = { run, moveTask, onEdit, showProject: !project };
  return (
    <>
      {board.upcoming_soon.length > 0 && <UpcomingStrip items={board.upcoming_soon} onOpen={onOpenDates} />}

      <AddBar
        projects={board.projects}
        defaultProject={project}
        onAdd={async (input) => {
          let added = false;
          await run(async () => {
            const id = await api.addTask(input);
            added = true;
            if (input.status === "CART") await checkCart(id);
          });
          return added;
        }}
      />

      <div className="layout">
        <section className="columns" aria-label="Quadro">
          <Column kind="shelf" title="Estante" hint="fica pra depois" status="SHELF" tasks={board.shelf} {...columnProps} />
          <Column kind="cart" title="Carrinho" hint="o que fica por perto" status="CART" tasks={board.cart} usage={board} {...columnProps} />
          <Column kind="done" title="Feito hoje" hint="vai pro histórico amanhã" status="DONE" tasks={board.done} {...columnProps} />
        </section>
        <aside className="side">
          <DecisionsAlert decisions={board.pending_decisions} onOpen={onOpenDecision} />
          <Sessions key={project ?? ""} sessions={board.sessions} windowMinutes={board.window_minutes} />
          <Suggestions board={board} run={run} checkCart={checkCart} />
        </aside>
      </div>
    </>
  );
}

function DecisionsAlert({ decisions, onOpen }: { decisions: DecisionSummaryView[]; onOpen: (id: number | null) => void }) {
  if (decisions.length === 0) return null;
  return (
    <button type="button" className="side-decisions-alert" onClick={() => onOpen(decisions[0]?.id ?? null)}>
      <span className="side-decisions-alert-title">
        <Icon name="decision" size={16} />
        <span>{decisions.length === 1 ? "1 decisão pendente" : `${decisions.length} decisões pendentes`}</span>
      </span>
      <span className="side-decisions-alert-sub">{decisions[0]?.title}</span>
    </button>
  );
}
