import { useState } from "react";
import { DecisionResolutionInput, DecisionView } from "../api";

interface DecisionFormProps {
  /** A resposta atual, quando a decisão está sendo editada, já vem preenchida. */
  detail: DecisionView;
  editing: boolean;
  saving: boolean;
  onResolve: (input: DecisionResolutionInput) => void;
  onCancel: () => void;
}

export function DecisionForm({ detail, editing, saving, onResolve, onCancel }: DecisionFormProps) {
  const [selectedOpts, setSelectedOpts] = useState<string[]>(detail.selected_options ?? []);
  const [notes, setNotes] = useState(detail.notes ?? "");
  const canSubmitAlternatives = selectedOpts.length > 0 || notes.trim().length > 0;

  const toggleOption = (optId: string) => {
    if (detail.allow_multiple) {
      setSelectedOpts((prev) => (prev.includes(optId) ? prev.filter((x) => x !== optId) : [...prev, optId]));
    } else {
      // Clicar novamente na alternativa selecionada permite desmarcar para responder apenas em texto livre.
      setSelectedOpts((prev) => (prev.includes(optId) ? [] : [optId]));
    }
  };

  const resolve = (approved?: boolean) =>
    onResolve({
      selected_options: detail.kind === "ALTERNATIVES" ? selectedOpts : [],
      approved: detail.kind === "APPROVAL" ? approved : null,
      notes: notes.trim() || null,
    });

  return (
    <div className="decision-form">
      {detail.kind === "ALTERNATIVES" && <OptionCards detail={detail} selected={selectedOpts} onToggle={toggleOption} />}

      <label className="decision-notes-field">
        <span className="decision-section-label">Anotações</span>
        <textarea
          rows={3}
          value={notes}
          onChange={(e) => setNotes(e.target.value)}
          placeholder={
            detail.kind === "ALTERNATIVES"
              ? "Justificativa, detalhes ou uma resposta alternativa em texto livre…"
              : "Observações opcionais para o agente…"
          }
        />
      </label>

      <div className="decision-form-actions">
        {detail.kind === "APPROVAL" ? (
          <>
            <button
              type="button"
              className="primary"
              disabled={saving}
              onClick={() => resolve(true)}
            >
              Aprovar
            </button>
            <button
              type="button"
              className="danger"
              disabled={saving}
              onClick={() => resolve(false)}
            >
              Rejeitar
            </button>
          </>
        ) : (
          <button
            type="button"
            className="primary"
            disabled={saving || !canSubmitAlternatives}
            onClick={() => resolve()}
          >
            Registrar decisão
          </button>
        )}
        {editing && (
          <button type="button" className="small" disabled={saving} onClick={onCancel}>
            Cancelar edição
          </button>
        )}
      </div>
    </div>
  );
}

function OptionCards({ detail, selected, onToggle }: { detail: DecisionView; selected: string[]; onToggle: (id: string) => void }) {
  return (
    <div className="decision-options">
      <div className="decision-section-label">
        Alternativas{" "}
        <span className="muted small">
          ({detail.allow_multiple ? "selecione uma ou mais" : "selecione uma — ou responda só nas anotações"})
        </span>
      </div>
      {detail.options.map((opt) => {
        const checked = selected.includes(opt.id);
        return (
          <button
            key={opt.id}
            type="button"
            className={`decision-option-card ${checked ? "selected" : ""}`}
            onClick={() => onToggle(opt.id)}
          >
            <span className={`decision-option-indicator ${detail.allow_multiple ? "check" : "radio"}`}>
              {checked ? "✓" : ""}
            </span>
            <span className="decision-option-body">
              <span className="decision-option-label">
                {opt.label}
                {opt.recommended && <span className="decision-rec-badge">Recomendada</span>}
              </span>
              {opt.description && <span className="muted small">{opt.description}</span>}
            </span>
          </button>
        );
      })}
    </div>
  );
}
