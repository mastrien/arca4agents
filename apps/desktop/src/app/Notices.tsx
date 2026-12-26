import { Board, CartOverflow } from "../api";

/** O aviso some se o carrinho voltar ao limite por outro caminho (edição, celular, CLI). */
export function CartWarning({ warning, board, onReturn, onClose }: { warning: CartOverflow | null; board: Board; onReturn: (id: number) => void; onClose: () => void }) {
  if (!warning || board.cart_limit === null || board.cart_count <= board.cart_limit) return null;
  return (
    <div className="cart-warning" role="status">
      <span>
        {warning.message} A mais antiga é “{warning.task_title}”.
      </span>
      <button type="button" onClick={() => onReturn(warning.task_id)}>
        Devolver à estante
      </button>
      <button type="button" className="btn-ghost" onClick={onClose}>
        Fechar
      </button>
    </div>
  );
}

export function ReviewNotice({ count, onReview }: { count: number; onReview: () => void }) {
  if (count <= 0) return null;
  return (
    <div className="review-notice">
      <span>{count === 1 ? "1 tarefa parada na estante" : `${count} tarefas paradas na estante`}</span>
      <button type="button" className="btn-ghost" onClick={onReview}>
        Rever
      </button>
    </div>
  );
}
