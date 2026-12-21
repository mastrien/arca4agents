import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  DecisionAttachmentView,
  DecisionSummaryView,
  DecisionView,
  projectColor,
  ProjectView,
  selectableProjects,
} from "./api";

interface DecisionsProps {
  projects: ProjectView[];
  initialDecisionId?: number | null;
  onBack: () => void;
  onBoardChanged: () => void;
}

type StateFilter = "pending" | "resolved" | "all";

let mermaidSeq = 0;
let mermaidQueue: Promise<void> = Promise.resolve();

function renderMermaidSerialized(id: string, code: string, isDark: boolean): Promise<string> {
  const job = mermaidQueue.then(async () => {
    const mod = await import("mermaid");
    const mermaid = mod.default;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: isDark ? "dark" : "default",
    });
    const result = await mermaid.render(id, code);
    return result.svg;
  });
  mermaidQueue = job.then(
    () => undefined,
    () => undefined,
  );
  return job;
}

function useDocumentDarkTheme(): boolean {
  const [dark, setDark] = useState(() => document.documentElement.dataset.theme === "dark");
  useEffect(() => {
    const observer = new MutationObserver(() => {
      setDark(document.documentElement.dataset.theme === "dark");
    });
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => observer.disconnect();
  }, []);
  return dark;
}

function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

function MermaidDiagram({
  code,
  label,
  onExpand,
}: {
  code: string;
  label: string | null;
  onExpand?: (svg: string, code: string) => void;
}) {
  const isDark = useDocumentDarkTheme();
  const [svg, setSvg] = useState<string | null>(null);
  const [renderError, setRenderError] = useState<string | null>(null);
  const [showCode, setShowCode] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setRenderError(null);
    const id = `arca-mermaid-${++mermaidSeq}`;
    renderMermaidSerialized(id, code, isDark)
      .then((rendered) => {
        if (!cancelled) setSvg(rendered);
      })
      .catch((err) => {
        if (!cancelled) {
          setSvg(null);
          setRenderError(errorText(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [code, isDark]);

  return (
    <div className="decision-attachment">
      <div className="decision-attachment-head">
        <span className="decision-attachment-title">
          <span className="decision-kind-pill mermaid">Mermaid</span>
          {label ?? "Diagrama"}
        </span>
        <div className="decision-attachment-actions">
          <button type="button" className="small" onClick={() => setShowCode((v) => !v)}>
            {showCode ? "Ver diagrama" : "Ver código"}
          </button>
          {svg && !showCode && onExpand && (
            <button type="button" className="small" onClick={() => onExpand(svg, code)}>
              Ampliar
            </button>
          )}
        </div>
      </div>

      {showCode || renderError ? (
        <div className="decision-code-wrap">
          {renderError && (
            <div className="decision-render-error">Não foi possível renderizar o diagrama: {renderError}</div>
          )}
          <pre className="mono decision-code">{code}</pre>
        </div>
      ) : svg ? (
        <div
          className="decision-mermaid-box"
          onClick={() => onExpand?.(svg, code)}
          role={onExpand ? "button" : undefined}
          tabIndex={onExpand ? 0 : undefined}
          onKeyDown={(e) => {
            if (onExpand && (e.key === "Enter" || e.key === " ")) {
              e.preventDefault();
              onExpand(svg, code);
            }
          }}
          dangerouslySetInnerHTML={{ __html: svg }}
        />
      ) : (
        <div className="muted small decision-loading-box">Renderizando diagrama…</div>
      )}
    </div>
  );
}

function ImageAttachment({
  attachment,
  onExpand,
}: {
  attachment: DecisionAttachmentView;
  onExpand: (src: string, title: string) => void;
}) {
  if (!attachment.data_base64 || !attachment.mime_type) return null;
  const src = `data:${attachment.mime_type};base64,${attachment.data_base64}`;
  const title = attachment.label ?? "Imagem anexada";
  return (
    <div className="decision-attachment">
      <div className="decision-attachment-head">
        <span className="decision-attachment-title">
          <span className="decision-kind-pill image">Imagem</span>
          {title}
        </span>
        <button type="button" className="small" onClick={() => onExpand(src, title)}>
          Ampliar
        </button>
      </div>
      <div className="decision-image-box">
        <img src={src} alt={title} onClick={() => onExpand(src, title)} />
      </div>
    </div>
  );
}

export default function Decisions({ projects, initialDecisionId, onBack, onBoardChanged }: DecisionsProps) {
  const [filter, setFilter] = useState<StateFilter>("pending");
  const [projectFilter, setProjectFilter] = useState<string>("");
  const [summaries, setSummaries] = useState<DecisionSummaryView[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(initialDecisionId ?? null);
  const [detail, setDetail] = useState<DecisionView | null>(null);
  const [loadingList, setLoadingList] = useState(true);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [editing, setEditing] = useState(false);
  const [selectedOpts, setSelectedOpts] = useState<string[]>([]);
  const [notes, setNotes] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [lightbox, setLightbox] = useState<{ kind: "svg"; svg: string; title: string } | { kind: "img"; src: string; title: string } | null>(null);

  const initialAppliedRef = useRef(false);
  const listSeqRef = useRef(0);
  const detailSeqRef = useRef(0);

  useEffect(() => {
    if (!lightbox) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLightbox(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightbox]);

  const loadList = useCallback(async () => {
    const seq = ++listSeqRef.current;
    try {
      const includeAll = filter !== "pending";
      const rows = await api.decisions(projectFilter || undefined, includeAll);
      if (listSeqRef.current !== seq) return rows;
      setSummaries(rows);
      setError(null);
      return rows;
    } catch (e) {
      if (listSeqRef.current === seq) setError(errorText(e));
      return [];
    } finally {
      if (listSeqRef.current === seq) setLoadingList(false);
    }
  }, [filter, projectFilter]);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  useEffect(() => {
    if (initialDecisionId != null && !initialAppliedRef.current) {
      initialAppliedRef.current = true;
      setSelectedId(initialDecisionId);
    }
  }, [initialDecisionId]);

  const filtered = useMemo(() => {
    if (filter === "pending") return summaries.filter((d) => d.state === "PENDING");
    if (filter === "resolved") return summaries.filter((d) => d.state !== "PENDING");
    return summaries;
  }, [summaries, filter]);

  useEffect(() => {
    if (loadingList) return;
    if (filtered.length === 0) {
      if (selectedId != null) setSelectedId(null);
      return;
    }
    if (selectedId == null || !filtered.some((d) => d.id === selectedId)) {
      setSelectedId(filtered[0].id);
    }
  }, [filtered, loadingList, selectedId]);

  const loadDetail = useCallback(async (id: number) => {
    const seq = ++detailSeqRef.current;
    setLoadingDetail(true);
    setConfirmDelete(false);
    try {
      const d = await api.decision(id);
      if (detailSeqRef.current !== seq) return;
      setDetail(d);
      setSelectedOpts(d.selected_options ?? []);
      setNotes(d.notes ?? "");
      setEditing(false);
      setError(null);
    } catch (e) {
      if (detailSeqRef.current !== seq) return;
      setDetail(null);
      setError(errorText(e));
    } finally {
      if (detailSeqRef.current === seq) setLoadingDetail(false);
    }
  }, []);

  useEffect(() => {
    if (selectedId != null) {
      void loadDetail(selectedId);
    } else {
      detailSeqRef.current++;
      setLoadingDetail(false);
      setDetail(null);
    }
  }, [selectedId, loadDetail]);

  const toggleOption = (optId: string) => {
    if (!detail) return;
    if (detail.allow_multiple) {
      setSelectedOpts((prev) => (prev.includes(optId) ? prev.filter((x) => x !== optId) : [...prev, optId]));
    } else {
      // Clicar novamente na alternativa selecionada permite desmarcar para responder apenas em texto livre.
      setSelectedOpts((prev) => (prev.includes(optId) ? [] : [optId]));
    }
  };

  const handleResolve = async (approved?: boolean) => {
    if (!detail) return;
    setSaving(true);
    try {
      const updated = await api.resolveDecision(detail.id, {
        selected_options: detail.kind === "ALTERNATIVES" ? selectedOpts : [],
        approved: detail.kind === "APPROVAL" ? approved : null,
        notes: notes.trim() || null,
      });
      setDetail(updated);
      setSelectedOpts(updated.selected_options);
      setNotes(updated.notes ?? "");
      setEditing(false);
      setError(null);
      await loadList();
      onBoardChanged();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const handleReopen = async () => {
    if (!detail) return;
    setSaving(true);
    try {
      const updated = await api.reopenDecision(detail.id);
      setDetail(updated);
      setSelectedOpts([]);
      setNotes("");
      setEditing(false);
      setError(null);
      await loadList();
      onBoardChanged();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!detail) return;
    setSaving(true);
    try {
      const deletedId = detail.id;
      detailSeqRef.current++;
      setLoadingDetail(false);
      await api.deleteDecision(deletedId);
      setConfirmDelete(false);
      setDetail(null);
      const rows = await loadList();
      const visibleAfter =
        filter === "pending"
          ? rows.filter((r) => r.state === "PENDING")
          : filter === "resolved"
            ? rows.filter((r) => r.state !== "PENDING")
            : rows;
      const next = visibleAfter.find((r) => r.id !== deletedId);
      setSelectedId(next?.id ?? null);
      onBoardChanged();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const pendingCount = summaries.filter((d) => d.state === "PENDING").length;
  const canSubmitAlternatives = selectedOpts.length > 0 || notes.trim().length > 0;
  const showForm = detail && (detail.state === "PENDING" || (detail.state === "DECIDED" && editing));

  return (
    <div className="decisions-view">
      <div className="decisions-header">
        <div className="decisions-header-left">
          <button type="button" className="btn-ghost" onClick={onBack}>
            ← Quadro
          </button>
          <div>
            <h1>Decisões</h1>
            <p className="muted small">
              {pendingCount === 0
                ? "Nenhuma decisão pendente."
                : pendingCount === 1
                  ? "1 decisão aguardando sua resposta."
                  : `${pendingCount} decisões aguardando sua resposta.`}
            </p>
          </div>
        </div>

        <div className="decisions-filters">
          <div className="segmented" role="group" aria-label="Filtrar estado">
            {(
              [
                ["pending", "Pendentes"],
                ["resolved", "Resolvidas"],
                ["all", "Todas"],
              ] as [StateFilter, string][]
            ).map(([value, label]) => (
              <button
                key={value}
                type="button"
                className={filter === value ? "active" : ""}
                onClick={() => setFilter(value)}
              >
                {label}
              </button>
            ))}
          </div>

          <select
            className="decisions-project-select"
            aria-label="Filtrar por projeto"
            value={projectFilter}
            onChange={(e) => setProjectFilter(e.target.value)}
          >
            <option value="">Todos os projetos</option>
            {selectableProjects(projects, projectFilter).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </div>
      </div>

      {error && (
        <button type="button" className="error" onClick={() => setError(null)} title="Fechar">
          {error}
        </button>
      )}

      <div className="decisions-split">
        <aside className="decisions-list" aria-label="Lista de decisões">
          {loadingList ? (
            <p className="muted small decisions-empty">Carregando decisões…</p>
          ) : filtered.length === 0 ? (
            <p className="muted small decisions-empty">
              {filter === "pending"
                ? "Tudo em dia! Nenhum agente está esperando uma decisão agora."
                : "Nenhuma decisão encontrada para este filtro."}
            </p>
          ) : (
            filtered.map((item) => (
              <button
                key={item.id}
                type="button"
                className={`decision-list-item ${selectedId === item.id ? "active" : ""} state-${item.state.toLowerCase()}`}
                onClick={() => setSelectedId(item.id)}
              >
                <div className="decision-list-top">
                  <span className={`decision-state-pill ${item.state.toLowerCase()}`}>
                    {item.state === "PENDING" ? "Pendente" : item.state === "DECIDED" ? "Decidida" : "Cancelada"}
                  </span>
                  <span className="muted small">{item.created_label}</span>
                </div>
                <div className="decision-list-title">{item.title}</div>
                <div className="decision-list-meta">
                  <span className="decision-kind-pill subtle">
                    {item.kind === "APPROVAL" ? "Aprovação" : item.allow_multiple ? "Múltipla" : "Alternativas"}
                  </span>
                  {item.project && (
                    <span className="decision-meta-project">
                      <span className="dot" style={{ background: projectColor(item.project) }} />
                      {item.project}
                    </span>
                  )}
                  {item.has_mermaid && <span className="decision-kind-pill mermaid">Mermaid</span>}
                  {item.has_image && <span className="decision-kind-pill image">Imagem</span>}
                </div>
              </button>
            ))
          )}
        </aside>

        <section className="decisions-detail" aria-label="Detalhes da decisão">
          {loadingDetail ? (
            <p className="muted">Carregando detalhes…</p>
          ) : !detail ? (
            <p className="muted">Selecione uma decisão na lista ao lado para ver detalhes e responder.</p>
          ) : (
            <>
              <header className="decision-detail-header">
                <div>
                  <div className="decision-detail-badges">
                    <span className={`decision-state-pill ${detail.state.toLowerCase()}`}>
                      {detail.state === "PENDING" ? "Pendente" : detail.state === "DECIDED" ? "Decidida" : "Cancelada"}
                    </span>
                    <span className="decision-kind-pill subtle">
                      {detail.kind === "APPROVAL"
                        ? "Aprovar ou rejeitar"
                        : detail.allow_multiple
                          ? "Múltipla escolha"
                          : "Escolha única"}
                    </span>
                    {detail.project && (
                      <span className="decision-meta-project">
                        <span className="dot" style={{ background: projectColor(detail.project) }} />
                        {detail.project}
                      </span>
                    )}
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

                <div className="decision-detail-actions">
                  {confirmDelete ? (
                    <>
                      <button type="button" className="danger small" disabled={saving} onClick={() => void handleDelete()}>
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
              </header>

              {detail.context && (
                <div className="decision-context">
                  <div className="decision-section-label">Contexto</div>
                  <p>{detail.context}</p>
                </div>
              )}

              {detail.attachments.length > 0 && (
                <div className="decision-attachments">
                  <div className="decision-section-label">Anexos ({detail.attachments.length})</div>
                  {detail.attachments.map((att) =>
                    att.kind === "MERMAID" && att.content_text ? (
                      <MermaidDiagram
                        key={att.id}
                        code={att.content_text}
                        label={att.label}
                        onExpand={(svg) => setLightbox({ kind: "svg", svg, title: att.label ?? "Diagrama Mermaid" })}
                      />
                    ) : (
                      <ImageAttachment
                        key={att.id}
                        attachment={att}
                        onExpand={(src, title) => setLightbox({ kind: "img", src, title })}
                      />
                    ),
                  )}
                </div>
              )}

              {detail.state === "DECIDED" && !editing && (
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
                      onClick={() => {
                        setSelectedOpts(detail.selected_options);
                        setNotes(detail.notes ?? "");
                        setEditing(true);
                      }}
                    >
                      Editar decisão
                    </button>
                    <button type="button" className="small" disabled={saving} onClick={() => void handleReopen()}>
                      Reabrir
                    </button>
                  </div>
                </div>
              )}

              {detail.state === "CANCELLED" && (
                <div className="decision-cancelled-box">Esta decisão foi cancelada pelo agente que a abriu.</div>
              )}

              {showForm && (
                <div className="decision-form">
                  {detail.kind === "ALTERNATIVES" && (
                    <div className="decision-options">
                      <div className="decision-section-label">
                        Alternativas{" "}
                        <span className="muted small">
                          ({detail.allow_multiple ? "selecione uma ou mais" : "selecione uma — ou responda só nas anotações"})
                        </span>
                      </div>
                      {detail.options.map((opt) => {
                        const checked = selectedOpts.includes(opt.id);
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            className={`decision-option-card ${checked ? "selected" : ""}`}
                            onClick={() => toggleOption(opt.id)}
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
                  )}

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
                          onClick={() => void handleResolve(true)}
                        >
                          Aprovar
                        </button>
                        <button
                          type="button"
                          className="danger"
                          disabled={saving}
                          onClick={() => void handleResolve(false)}
                        >
                          Rejeitar
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        className="primary"
                        disabled={saving || !canSubmitAlternatives}
                        onClick={() => void handleResolve()}
                      >
                        Registrar decisão
                      </button>
                    )}
                    {editing && (
                      <button type="button" className="small" disabled={saving} onClick={() => setEditing(false)}>
                        Cancelar edição
                      </button>
                    )}
                  </div>
                </div>
              )}
            </>
          )}
        </section>
      </div>

      {lightbox && (
        <div
          className="decision-lightbox-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={lightbox.title}
          onClick={() => setLightbox(null)}
        >
          <div className="decision-lightbox-card" onClick={(e) => e.stopPropagation()}>
            <div className="decision-lightbox-head">
              <strong>{lightbox.title}</strong>
              <button type="button" className="small" onClick={() => setLightbox(null)}>
                Fechar
              </button>
            </div>
            <div className="decision-lightbox-body">
              {lightbox.kind === "svg" ? (
                <div className="decision-mermaid-box" dangerouslySetInnerHTML={{ __html: lightbox.svg }} />
              ) : (
                <img src={lightbox.src} alt={lightbox.title} />
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
