import { useEffect, useState } from "react";
import { DecisionResolutionInput, DecisionView } from "../api";
import { Attachments } from "./Attachments";
import { DecisionForm } from "./DecisionForm";
import { ProjectMeta, StatePill } from "./labels";
import { LightboxContent } from "./Lightbox";

interface DecisionDetailProps {
  detail: DecisionView;
  saving: boolean;
  onResolve: (input: DecisionResolutionInput) => void;
  onReopen: () => void;
  onDelete: () => void;
  onExpand: (content: LightboxContent) => void;
}

/** O pedido inteiro e, conforme o estado, o formulário ou a resposta registrada. */
export function DecisionDetail({ detail, saving, onResolve, onReopen, onDelete, onExpand }: DecisionDetailProps) {
  const [editing, setEditing] = useState(false);
  // Gravar ou reabrir troca o `detail`: a edição acabou.
  useEffect(() => setEditing(false), [detail]);
  const showForm = detail.state === "PENDING" || (detail.state === "DECIDED" && editing);

  return (
    <>
      <header className="decision-detail-header">
        <div>
          <div className="decision-detail-badges">
            <StatePill state={detail.state} />
            <span className="decision-kind-pill subtle">
              {detail.kind === "APPROVAL"
                ? "Aprovar ou rejeitar"
                : detail.allow_multiple
                  ? "Múltipla escolha"
                  : "Escolha única"}
            </span>
            {detail.project && <ProjectMeta name={detail.project} />}
            {detail.task_id != null && (
              <span className="muted small">
                Tarefa #{detail.task_id}
                {detail.task_title ? ` — ${detail.task_title}` : ""}
              </span>
            )}
          </div>
          <h2>{detail.title}</h2>
          <p className="muted small">
            Aberta por <strong>{detail.agent ?? detail.created_by}</strong> · {detail.created_label}
            {detail.decided_label ? ` · respondida ${detail.decided_label}` : ""}
          </p>
        </div>

        <DeleteButton saving={saving} onDelete={onDelete} />
      </header>

      {detail.context && (
        <div className="decision-context">
          <div className="decision-section-label">Contexto</div>
          <p>{detail.context}</p>
        </div>
      )}

      <Attachments attachments={detail.attachments} onExpand={onExpand} />

      {detail.state === "DECIDED" && !editing && (
        <RecordedDecision detail={detail} saving={saving} onEdit={() => setEditing(true)} onReopen={onReopen} />
      )}

      {detail.state === "CANCELLED" && (
        <div className="decision-cancelled-box">Esta decisão foi cancelada pelo agente que a abriu.</div>
      )}

      {showForm && <DecisionForm detail={detail} editing={editing} saving={saving} onResolve={onResolve} onCancel={() => setEditing(false)} />}
    </>
  );
}

function DeleteButton({ saving, onDelete }: { saving: boolean; onDelete: () => void }) {
  const [confirmDelete, setConfirmDelete] = useState(false);
  return (
    <div className="decision-detail-actions">
      {confirmDelete ? (
        <>
          <button type="button" className="danger small" disabled={saving} onClick={onDelete}>
            Confirmar exclusão
          </button>
          <button type="button" className="small" disabled={saving} onClick={() => setConfirmDelete(false)}>
            Cancelar
          </button>
        </>
      ) : (
        <button type="button" className="small" disabled={saving} onClick={() => setConfirmDelete(true)}>
          Excluir
        </button>
      )}
    </div>
  );
}

function RecordedDecision({ detail, saving, onEdit, onReopen }: { detail: DecisionView; saving: boolean; onEdit: () => void; onReopen: () => void }) {
  return (
    <div className="decision-adr-card">
      <div className="decision-section-label">Decisão registrada</div>
      {detail.kind === "APPROVAL" ? (
        <div className={`decision-verdict ${detail.approved ? "approved" : "rejected"}`}>
          {detail.approved ? "Aprovada" : "Rejeitada"}
        </div>
      ) : detail.selected_options.length > 0 ? (
        <ul className="decision-chosen-list">
          {detail.selected_options.map((optId) => {
            const opt = detail.options.find((o) => o.id === optId);
            return (
              <li key={optId}>
                <strong>{opt?.label ?? optId}</strong>
                {opt?.description && <span className="muted small"> — {opt.description}</span>}
              </li>
            );
          })}
        </ul>
      ) : (
        <div className="decision-verdict free">Resposta livre via anotações</div>
      )}
      {detail.notes && <p className="decision-adr-notes">{detail.notes}</p>}
      <div className="decision-form-actions">
        <button
          type="button"
          className="small"
          disabled={saving}
          onClick={onEdit}
        >
          Editar decisão
        </button>
        <button type="button" className="small" disabled={saving} onClick={onReopen}>
          Reabrir
        </button>
      </div>
    </div>
  );
}
