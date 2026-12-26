import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, DecisionResolutionInput, DecisionSummaryView, DecisionView } from "../api";
import { errorText } from "../lib/errorText";
import { StateFilter } from "./DecisionsHeader";

function matchesFilter(decision: DecisionSummaryView, filter: StateFilter): boolean {
  if (filter === "all") return true;
  return (decision.state === "PENDING") === (filter === "pending");
}

interface UseDecisionsOptions {
  filter: StateFilter;
  projectFilter: string;
  initialDecisionId?: number | null;
  onBoardChanged: () => void;
}

/** A lista, a decisão escolhida e as respostas. Sempre há uma escolhida enquanto a lista tiver itens. */
export function useDecisions({ filter, projectFilter, initialDecisionId, onBoardChanged }: UseDecisionsOptions) {
  const [summaries, setSummaries] = useState<DecisionSummaryView[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(initialDecisionId ?? null);
  const [detail, setDetail] = useState<DecisionView | null>(null);
  const [loadingList, setLoadingList] = useState(true);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Cada leitura ganha um número: uma resposta atrasada não cobre a mais nova.
  const initialAppliedRef = useRef(false);
  const listSeqRef = useRef(0);
  const detailSeqRef = useRef(0);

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

  const filtered = useMemo(() => summaries.filter((d) => matchesFilter(d, filter)), [summaries, filter]);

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
    try {
      const d = await api.decision(id);
      if (detailSeqRef.current !== seq) return;
      setDetail(d);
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

  const save = async (action: () => Promise<void>) => {
    setSaving(true);
    try {
      await action();
      onBoardChanged();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setSaving(false);
    }
  };

  const showUpdated = async (updated: DecisionView) => {
    setDetail(updated);
    setError(null);
    await loadList();
  };

  const resolve = (id: number, input: DecisionResolutionInput) => save(async () => showUpdated(await api.resolveDecision(id, input)));

  const reopen = (id: number) => save(async () => showUpdated(await api.reopenDecision(id)));

  const remove = (id: number) =>
    save(async () => {
      detailSeqRef.current++;
      setLoadingDetail(false);
      await api.deleteDecision(id);
      setDetail(null);
      const rows = await loadList();
      const next = rows.find((r) => r.id !== id && matchesFilter(r, filter));
      setSelectedId(next?.id ?? null);
    });

  const pendingCount = summaries.filter((d) => d.state === "PENDING").length;
  return { filtered, pendingCount, selectedId, setSelectedId, detail, loadingList, loadingDetail, error, setError, saving, resolve, reopen, remove };
}
