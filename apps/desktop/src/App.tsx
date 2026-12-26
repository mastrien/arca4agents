import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, Update } from "@tauri-apps/plugin-updater";
import {
  api,
  type SuggestionView,
  Authors,
  BlockerOption,
  Board,
  CartOverflow,
  ChangelogView,
  HistoryView,
  ReviewItem,
  Policy,
  projectColor,
  ProjectView,
  selectableProjects,
  SessionView,
  Status,
  SyncStatus,
  TaskView,
  ThemeMode,
} from "./api";
import Stats from "./Stats";
import Dates, { DatesFocusRequest, PARTY_HAT_PATHS } from "./Dates";
import Decisions from "./Decisions";
import Header, { View } from "./Header";
import Settings from "./Settings";
import { ChangelogModal } from "./Changelog";
import { CommandPalette, PaletteButton, PaletteCommand, SETTINGS_PATHS, useCommandPaletteShortcut } from "./CommandPalette";
import { clampRepeatDays, localToday, RecurrenceMode, RecurrencePicker, toIsoDate } from "./RecurrencePicker";
import { UpcomingItemView } from "./api";
import "./App.css";

// O board é relido periodicamente: hooks, MCP, CLI e a sincronização escrevem no mesmo banco.
const REFRESH_MS = 3000;
const AUTHORS_KEY = "arca.authors";
const THEME_KEY = "arca.theme";

function normalizeThemeMode(raw: string | null | undefined): ThemeMode {
  return raw === "light" || raw === "dark" || raw === "system" ? raw : "system";
}

function applyResolvedTheme(mode: ThemeMode) {
  const media = window.matchMedia?.("(prefers-color-scheme: dark)");
  const resolved = mode === "system" ? (media?.matches ? "dark" : "light") : mode;
  document.documentElement.dataset.theme = resolved;
}

type Modal =
  | { kind: "edit"; task: TaskView }
  | { kind: "projects" }
  | { kind: "sync" }
  | { kind: "history" }
  | { kind: "review" }
  | { kind: "changelog"; seenBeforeOpen: string | null }
  | null;

function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

export default function App() {
  const [board, setBoard] = useState<Board | null>(null);
  const [sync, setSync] = useState<SyncStatus | null>(null);
  const [project, setProject] = useState("");
  const [authors, setAuthors] = useState<Authors>(() => (localStorage.getItem(AUTHORS_KEY) as Authors) || "all");
  const [modal, setModal] = useState<Modal>(null);
  const [view, setView] = useState<View>("board");
  const [selectedDecisionId, setSelectedDecisionId] = useState<number | null>(null);
  const [datesInitialTab, setDatesInitialTab] = useState<"upcoming" | "birthdays">("upcoming");
  const [datesRequest, setDatesRequest] = useState<DatesFocusRequest>({ seq: 0, target: "upcoming" });
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [version, setVersion] = useState<string | null>(null);
  const [changelog, setChangelog] = useState<ChangelogView | null>(null);
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => normalizeThemeMode(localStorage.getItem(THEME_KEY)));
  const themeSeqRef = useRef(0);
  const [update, setUpdate] = useState<Update | null>(null);
  const [updateProgress, setUpdateProgress] = useState<string | null>(null);
  useEffect(() => {
    const mountThemeSeq = themeSeqRef.current;
    getVersion().then(setVersion).catch(() => {});
    api.changelog().then(setChangelog).catch(() => {});
    api
      .themeMode()
      .then((mode) => {
        if (themeSeqRef.current === mountThemeSeq) {
          setThemeMode(normalizeThemeMode(mode));
        }
      })
      .catch(() => {});
  }, []);
  useEffect(() => {
    localStorage.setItem(THEME_KEY, themeMode);
    const media = window.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => applyResolvedTheme(themeMode);
    apply();
    if (themeMode === "system" && media) {
      media.addEventListener("change", apply);
      return () => media.removeEventListener("change", apply);
    }
  }, [themeMode]);
  useEffect(() => {
    const look = () => check().then(setUpdate).catch(() => {}); // sem rede: tenta de novo depois
    look();
    const timer = setInterval(look, UPDATE_CHECK_MS);
    return () => clearInterval(timer);
  }, []);
  const [error, setError] = useState<string | null>(null);
  const [cartWarning, setCartWarning] = useState<CartOverflow | null>(null);

  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);

  useEffect(() => {
    if (view !== "dates" && (datesRequest.seq !== 0 || datesInitialTab !== "upcoming")) {
      setDatesRequest({ seq: 0, target: "upcoming" });
      setDatesInitialTab("upcoming");
    }
  }, [view, datesRequest.seq, datesInitialTab]);

  const refresh = useCallback(async () => {
    try {
      const [b, s] = await Promise.all([api.board({ project: project || undefined, authors }), api.syncStatus()]);
      setBoard(b);
      setSync(s);
    } catch (e) {
      setError(errorText(e));
    }
  }, [project, authors]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  useEffect(() => localStorage.setItem(AUTHORS_KEY, authors), [authors]);

  // Toda ação passa por aqui: mostra o erro e relê o board.
  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      try {
        await action();
        setError(null);
      } catch (e) {
        setError(errorText(e));
      }
      await refresh();
    },
    [refresh],
  );

  // Depois que uma tarefa entra no carrinho: mostra (ou tira) o aviso de limite.
  const checkCart = useCallback(async (id: number) => setCartWarning(await api.cartOverflow(id)), []);

  const moveTask = useCallback(
    (id: number, status: Status) =>
      run(async () => {
        await api.moveTask(id, status);
        if (status === "CART") await checkCart(id);
        else setCartWarning(null);
      }),
    [run, checkCart],
  );

  const focusElement = useCallback((id: string) => {
    requestAnimationFrame(() =>
      setTimeout(() => {
        const el = document.getElementById(id) as HTMLInputElement | null;
        el?.focus();
        el?.select?.();
      }, 0),
    );
  }, []);

  const openDatesWith = useCallback((target: DatesFocusRequest["target"]) => {
    setModal(null);
    setDatesInitialTab(target === "birthdays" || target === "add-birthday" ? "birthdays" : "upcoming");
    setView("dates");
    setDatesRequest((prev) => ({ seq: prev.seq + 1, target }));
  }, []);

  const installUpdate = useCallback(async () => {
    if (!update) return;
    let total = 0;
    let received = 0;
    setUpdateProgress("baixando…");
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          received += event.data.chunkLength;
          if (total) setUpdateProgress(`baixando ${Math.round((received / total) * 100)}%`);
        }
        if (event.event === "Finished") setUpdateProgress("instalando…");
      });
      await relaunch();
    } catch (e) {
      setUpdateProgress(`falhou: ${errorText(e)}`);
    }
  }, [update]);

  const changeThemeMode = useCallback(
    async (next: ThemeMode) => {
      const previous = themeMode;
      const seq = ++themeSeqRef.current;
      setThemeMode(next);
      try {
        const saved = normalizeThemeMode(await api.setThemeMode(next));
        if (themeSeqRef.current === seq) {
          setThemeMode(saved);
          applyResolvedTheme(saved);
          setError(null);
        }
      } catch (e) {
        if (themeSeqRef.current === seq) {
          setThemeMode(previous);
          setError(errorText(e));
        }
      }
    },
    [themeMode],
  );

  const openChangelog = useCallback(async () => {
    let data = changelog;
    if (!data) {
      try {
        data = await api.changelog();
        setChangelog(data);
      } catch (e) {
        setError(errorText(e));
        return;
      }
    }
    const seenBeforeOpen = data.seen_version;
    setModal({ kind: "changelog", seenBeforeOpen });
    if (data.has_unread) {
      try {
        const marked = await api.markChangelogSeen(data.current_version);
        setChangelog((prev) => (prev ? { ...prev, has_unread: false, seen_version: marked } : prev));
      } catch {
        // Ignora falha pontual ao gravar estado de leitura.
      }
    }
  }, [changelog]);

  const paletteCommands = useMemo<PaletteCommand[]>(() => {
    const activeTasks = new Map<number, TaskView>();
    for (const t of [...(board?.cart ?? []), ...(board?.shelf ?? [])]) {
      if (!activeTasks.has(t.id)) activeTasks.set(t.id, t);
    }

    return [
      {
        id: "focus:new-task",
        group: "Criar e focar",
        label: "Nova tarefa (focar no campo de tarefa)",
        hint: "Quadro",
        keywords: "adicionar criar tarefa carrinho estante input",
        icon: "plus",
        run: () => {
          setModal(null);
          setView("board");
          focusElement("nova");
        },
      },
      {
        id: "focus:new-event",
        group: "Criar e focar",
        label: "Novo evento ou data (focar no formulário)",
        hint: "Datas",
        keywords: "adicionar criar data evento prazo calendario input",
        icon: "calendar",
        run: () => openDatesWith("add-event"),
      },
      {
        id: "focus:new-birthday",
        group: "Criar e focar",
        label: "Novo aniversário (abrir formulário)",
        hint: "Aniversários",
        keywords: "adicionar criar aniversario festa pessoa natalicio input",
        icon: "party",
        run: () => openDatesWith("add-birthday"),
      },
      {
        id: "focus:new-project",
        group: "Criar e focar",
        label: "Novo projeto (focar no campo de projeto)",
        hint: "Projetos",
        keywords: "adicionar criar projeto pasta",
        icon: "folder",
        run: () => {
          setModal({ kind: "projects" });
          focusElement("novo-projeto-nome");
        },
      },
      {
        id: "nav:board",
        group: "Ir para",
        label: "Ir para o Quadro",
        hint: "Estante e carrinho",
        keywords: "inicio home tarefas quadro",
        icon: "board",
        run: () => {
          setModal(null);
          setView("board");
        },
      },
      {
        id: "nav:dates-upcoming",
        group: "Ir para",
        label: "Ir para Próximas datas",
        hint: "Eventos, tarefas com prazo e aniversários",
        keywords: "agenda calendario datas eventos",
        icon: "calendar",
        run: () => openDatesWith("upcoming"),
      },
      {
        id: "nav:dates-birthdays",
        group: "Ir para",
        label: "Ir para Aniversários",
        hint: "Lista de aniversários por mês e grupo",
        keywords: "aniversarios festas datas",
        icon: "party",
        run: () => openDatesWith("birthdays"),
      },
      {
        id: "nav:decisions",
        group: "Ir para",
        label: "Ir para Decisões",
        hint: board?.pending_decisions.length
          ? `${board.pending_decisions.length} pendente(s)`
          : "Pedidos de decisão dos agentes",
        keywords: "decisoes decisao aprovar rejeitar alternativas mermaid",
        icon: "decision",
        run: () => {
          setModal(null);
          setSelectedDecisionId(null);
          setView("decisions");
        },
      },
      {
        id: "nav:stats",
        group: "Ir para",
        label: "Ir para Gráficos e estatísticas",
        hint: "Ritmo, projetos e sessões",
        keywords: "estatisticas graficos relatorio metricas",
        icon: "chart",
        run: () => {
          setModal(null);
          setView("stats");
        },
      },
      {
        id: "nav:projects",
        group: "Ir para",
        label: "Abrir Projetos",
        hint: "Gerenciar projetos, políticas e pastas",
        keywords: "projetos pastas politicas",
        icon: "folder",
        run: () => setModal({ kind: "projects" }),
      },
      {
        id: "nav:history",
        group: "Ir para",
        label: "Abrir Histórico",
        hint: "Tarefas concluídas",
        keywords: "historico feitas concluidas arquivo",
        icon: "history",
        run: () => setModal({ kind: "history" }),
      },
      {
        id: "nav:review",
        group: "Ir para",
        label: "Rever a estante",
        hint: "Tarefas sem mudança há semanas, uma por vez",
        keywords: "revisao rever estante paradas antigas",
        icon: "history",
        run: () => setModal({ kind: "review" }),
      },
      {
        id: "nav:sync",
        group: "Ir para",
        label: "Abrir Sincronização",
        hint: "Parear celular e QR code",
        keywords: "sincronizacao sync celular mobile qr wifi",
        icon: "sync",
        run: () => setModal({ kind: "sync" }),
      },
      {
        id: "nav:settings",
        group: "Ir para",
        label: "Abrir Configurações",
        hint: "Tema, sincronização e privacidade",
        keywords: "configuracoes ajustes preferencias opcoes tema sincronizacao privado",
        icon: "settings",
        run: () => {
          setModal(null);
          setView("settings");
        },
      },
      {
        id: "nav:changelog",
        group: "Ir para",
        label: "Abrir Novidades (patch notes)",
        hint: changelog?.has_unread ? "Novas notas" : "Histórico de versões",
        keywords: "novidades patch notes changelog versoes release atualizacoes mudancas",
        icon: "notes",
        run: () => {
          void openChangelog();
        },
      },
      {
        id: "filter:author-user",
        group: "Filtrar quadro",
        label: "Ver tarefas: Você",
        hint: authors === "user" ? "Ativo" : "Apenas suas tarefas",
        keywords: "filtro autor voce minhas",
        icon: "filter",
        run: () => {
          setModal(null);
          setView("board");
          setAuthors("user");
        },
      },
      {
        id: "filter:author-all",
        group: "Filtrar quadro",
        label: "Ver tarefas: Tudo",
        hint: authors === "all" ? "Ativo" : "Suas tarefas e de agentes",
        keywords: "filtro autor tudo todos mais agentes",
        icon: "filter",
        run: () => {
          setModal(null);
          setView("board");
          setAuthors("all");
        },
      },
      {
        id: "filter:author-agents",
        group: "Filtrar quadro",
        label: "Ver tarefas: Agentes",
        hint: authors === "agents" ? "Ativo" : "Apenas tarefas de agentes",
        keywords: "filtro autor agentes ia so agentes",
        icon: "filter",
        run: () => {
          setModal(null);
          setView("board");
          setAuthors("agents");
        },
      },
      {
        id: "filter:project-all",
        group: "Filtrar quadro",
        label: "Filtrar projeto: Todos os projetos",
        hint: project === "" ? "Ativo" : "Limpar filtro de projeto",
        keywords: "filtro todos projetos limpar",
        icon: "filter",
        run: () => {
          setModal(null);
          setView("board");
          setProject("");
        },
      },
      {
        id: "theme:light",
        group: "Aparência",
        label: "Tema: Claro",
        hint: themeMode === "light" ? "Ativo" : "Usar modo claro",
        keywords: "tema aparencia modo claro light branco",
        icon: "sun",
        run: () => {
          void changeThemeMode("light");
        },
      },
      {
        id: "theme:dark",
        group: "Aparência",
        label: "Tema: Escuro",
        hint: themeMode === "dark" ? "Ativo" : "Usar modo escuro",
        keywords: "tema aparencia modo escuro dark noturno",
        icon: "moon",
        run: () => {
          void changeThemeMode("dark");
        },
      },
      {
        id: "theme:system",
        group: "Aparência",
        label: "Tema: Sistema",
        hint: themeMode === "system" ? "Ativo" : "Seguir o tema do sistema",
        keywords: "tema aparencia sistema automatico system",
        icon: "monitor",
        run: () => {
          void changeThemeMode("system");
        },
      },
      ...selectableProjects(board?.projects ?? []).map<PaletteCommand>((p) => ({
        id: `project:${p.id}`,
        group: "Projetos",
        label: `Filtrar projeto: ${p.name}`,
        hint: `estante ${p.shelf} · carrinho ${p.cart}`,
        keywords: `projeto ${p.name}`,
        icon: "folder",
        run: () => {
          setModal(null);
          setView("board");
          setProject(p.name);
        },
      })),
      ...Array.from(activeTasks.values()).map<PaletteCommand>((t) => ({
        id: `task:${t.id}`,
        group: "Tarefas ativas",
        label: `Editar #${t.id}: ${t.title}`,
        hint: `${t.project ?? "sem projeto"} · ${t.status === "CART" ? "carrinho" : "estante"}`,
        keywords: `tarefa ${t.id} ${t.title} ${t.project ?? ""}`,
        icon: "edit",
        run: () => setModal({ kind: "edit", task: t }),
      })),
    ];
  }, [authors, board, changeThemeMode, changelog, focusElement, openChangelog, openDatesWith, project, themeMode]);

  if (!board) {
    return (
      <div className="app">
        <WindowTitleBar onOpenPalette={togglePalette} />
        <div className="loading">{error ?? "Abrindo o Arca…"}</div>
      </div>
    );
  }

  const edit = (task: TaskView) => setModal({ kind: "edit", task });
  const shownVersion = version ?? changelog?.current_version;
  const toggleView = (next: View) => {
    if (next === "decisions") setSelectedDecisionId(null);
    setView(view === next ? "board" : next);
  };

  return (
    <div className={`app ${view === "board" ? "board-view" : ""}`}>
      <WindowTitleBar onOpenPalette={togglePalette} />
      <Header
        board={board}
        sync={sync}
        view={view}
        onView={toggleView}
        project={project}
        onProject={setProject}
        authors={authors}
        onAuthors={setAuthors}
        version={shownVersion}
        unreadChangelog={!!changelog?.has_unread}
        onOpenChangelog={() => void openChangelog()}
        onOpenProjects={() => setModal({ kind: "projects" })}
        onOpenHistory={() => setModal({ kind: "history" })}
        onOpenSync={() => setModal({ kind: "sync" })}
      />

      <UpdateBanner
        update={update}
        progress={updateProgress}
        onInstall={installUpdate}
        onOpenChangelog={() => void openChangelog()}
      />

      <main className="content">
        {error && (
          <button className="error" onClick={() => setError(null)} title="Fechar">
            {error}
          </button>
        )}
        {/* O aviso some se o carrinho voltar ao limite por outro caminho (edição, celular, CLI). */}
        {cartWarning && board.cart_limit !== null && board.cart_count > board.cart_limit && (
          <div className="cart-warning" role="status">
            <span>
              {cartWarning.message} A mais antiga é “{cartWarning.task_title}”.
            </span>
            <button type="button" onClick={() => moveTask(cartWarning.task_id, "SHELF")}>
              Devolver à estante
            </button>
            <button type="button" className="btn-ghost" onClick={() => setCartWarning(null)}>
              Fechar
            </button>
          </div>
        )}

        {view === "board" && board.review_count > 0 && (
          <div className="review-notice">
            <span>{board.review_count === 1 ? "1 tarefa parada na estante" : `${board.review_count} tarefas paradas na estante`}</span>
            <button type="button" className="btn-ghost" onClick={() => setModal({ kind: "review" })}>
              Rever
            </button>
          </div>
        )}

        {view === "stats" ? (
          <Stats onBack={() => setView("board")} />
        ) : view === "settings" ? (
          <Settings
            sync={sync}
            themeMode={themeMode}
            privateDefault={board.private_default}
            taskSort={board.task_sort}
            version={shownVersion}
            onBack={() => setView("board")}
            onSyncEnabled={(enabled) => run(() => api.setSyncEnabled(enabled))}
            onOpenSync={() => setModal({ kind: "sync" })}
            onThemeMode={(mode) => void changeThemeMode(mode)}
            onPrivateDefault={(enabled) => run(() => api.setPrivateDefault(enabled))}
            onTaskSort={(sort) => run(() => api.setTaskSort(sort))}
            cartLimit={board.cart_limit}
            reviewWeeks={board.review_weeks}
            onReviewWeeks={(weeks) => run(() => api.setReviewWeeks(weeks))}
            cartLifetime={board.cart_lifetime}
            onCartLifetime={(days) => run(() => api.setCartLifetime(days))}
            cartAutoReturn={board.cart_auto_return}
            onCartAutoReturn={async (enabled) => {
              let notice: string | null = null;
              await run(async () => {
                notice = await api.setCartAutoReturn(enabled);
              });
              return notice;
            }}
            onCartLimit={(limit) =>
              run(async () => {
                await api.setCartLimit(limit);
                setCartWarning(null);
              })
            }
            onOpenChangelog={() => void openChangelog()}
          />
        ) : view === "decisions" ? (
          <Decisions
            projects={board.projects}
            initialDecisionId={selectedDecisionId}
            onBack={() => setView("board")}
            onBoardChanged={() => run(async () => {})}
          />
        ) : view === "dates" ? (
          <Dates
            projects={board.projects}
            initialTab={datesInitialTab}
            focusRequest={datesRequest}
            onBack={() => setView("board")}
            onBoardChanged={() => run(async () => {})}
          />
        ) : (
          <>
            {board.upcoming_soon.length > 0 && (
              <UpcomingStrip items={board.upcoming_soon} onOpen={() => setView("dates")} />
            )}

            <AddBar
              projects={board.projects}
              defaultProject={project}
              onAdd={(input) =>
                run(async () => {
                  const id = await api.addTask(input);
                  if (input.status === "CART") await checkCart(id);
                })
              }
            />

            <div className="layout">
              <section className="columns" aria-label="Quadro">
                <Column kind="shelf" title="Estante" hint="fica pra depois" status="SHELF" tasks={board.shelf} run={run} moveTask={moveTask} onEdit={edit} showProject={!project} />
                <Column kind="cart" title="Carrinho" hint="o que fica por perto" status="CART" tasks={board.cart} usage={board} run={run} moveTask={moveTask} onEdit={edit} showProject={!project} />
                <Column kind="done" title="Feito hoje" hint="vai pro histórico amanhã" status="DONE" tasks={board.done} run={run} moveTask={moveTask} onEdit={edit} showProject={!project} />
              </section>
              <aside className="side">
                {board.pending_decisions.length > 0 && (
                  <button
                    type="button"
                    className="side-decisions-alert"
                    onClick={() => {
                      setSelectedDecisionId(board.pending_decisions[0]?.id ?? null);
                      setView("decisions");
                    }}
                  >
                    <span className="side-decisions-alert-title">
                      <Icon name="decision" size={16} />
                      <span>
                        {board.pending_decisions.length === 1
                          ? "1 decisão pendente"
                          : `${board.pending_decisions.length} decisões pendentes`}
                      </span>
                    </span>
                    <span className="side-decisions-alert-sub">
                      {board.pending_decisions[0]?.title}
                    </span>
                  </button>
                )}
                <Sessions key={project ?? ""} sessions={board.sessions} windowMinutes={board.window_minutes} />
                <Suggestions board={board} run={run} />
              </aside>
            </div>
          </>
        )}
      </main>

      {modal?.kind === "edit" && <EditTask task={modal.task} projects={board.projects} onClose={() => setModal(null)} run={run} />}
      {modal?.kind === "projects" && (
        <Projects projects={board.projects} privateDefault={board.private_default} onClose={() => setModal(null)} run={run} />
      )}
      {modal?.kind === "sync" && <Sync onClose={() => setModal(null)} />}
      {modal?.kind === "history" && <History onClose={() => setModal(null)} />}
      {modal?.kind === "review" && <Review onClose={() => setModal(null)} run={run} checkCart={checkCart} />}
      {modal?.kind === "changelog" && (
        <ChangelogModal
          data={changelog}
          seenBeforeOpen={modal.seenBeforeOpen}
          installedVersion={version}
          availableUpdate={update}
          updateProgress={updateProgress}
          onInstallUpdate={installUpdate}
          onClose={() => setModal(null)}
        />
      )}
      {paletteOpen && <CommandPalette commands={paletteCommands} onClose={() => setPaletteOpen(false)} />}
    </div>
  );
}

// ---------- Peças pequenas ----------

function WindowTitleBar({ onOpenPalette }: { onOpenPalette: () => void }) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    try {
      const appWindow = getCurrentWindow();
      appWindow
        .isMaximized()
        .then((value) => {
          if (active) setMaximized(value);
        })
        .catch(() => {});
      appWindow
        .onResized(() => {
          appWindow
            .isMaximized()
            .then((value) => {
              if (active) setMaximized(value);
            })
            .catch(() => {});
        })
        .then((fn) => {
          if (active) unlisten = fn;
          else fn();
        })
        .catch(() => {});
    } catch {
      // Ignora fora do runtime do Tauri (ex.: preview em navegador).
    }
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const runWindowAction = (action: (win: ReturnType<typeof getCurrentWindow>) => Promise<void>) => {
    try {
      action(getCurrentWindow()).catch(() => {});
    } catch {
      // Ignora fora do runtime do Tauri.
    }
  };

  return (
    <div className="window-titlebar" data-tauri-drag-region>
      <div className="window-titlebar__brand" data-tauri-drag-region>
        <ArcaMark size={16} />
        <span className="window-titlebar__title" data-tauri-drag-region>
          Arca4agents
        </span>
      </div>

      <div className="window-titlebar__spacer" data-tauri-drag-region />

      <PaletteButton onOpen={onOpenPalette} />

      <div className="window-controls">
        <button
          type="button"
          className="window-control"
          aria-label="Minimizar"
          title="Minimizar"
          onClick={() => runWindowAction((w) => w.minimize())}
        >
          <svg width={10} height={10} viewBox="0 0 10 10" aria-hidden="true">
            <line x1="0" y1="5" x2="10" y2="5" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button
          type="button"
          className="window-control"
          aria-label={maximized ? "Restaurar" : "Maximizar"}
          title={maximized ? "Restaurar" : "Maximizar"}
          onClick={() => runWindowAction((w) => w.toggleMaximize())}
        >
          {maximized ? (
            <svg width={10} height={10} viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
              <rect x="0.5" y="2.5" width="7" height="7" />
              <path d="M2.5 2.5V0.5H9.5V7.5H7.5" />
            </svg>
          ) : (
            <svg width={10} height={10} viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
              <rect x="0.5" y="0.5" width="9" height="9" />
            </svg>
          )}
        </button>
        <button
          type="button"
          className="window-control close"
          aria-label="Fechar"
          title="Fechar"
          onClick={() => runWindowAction((w) => w.close())}
        >
          <svg width={10} height={10} viewBox="0 0 10 10" stroke="currentColor" strokeWidth="1.1" aria-hidden="true">
            <line x1="1" y1="1" x2="9" y2="9" />
            <line x1="9" y1="1" x2="1" y2="9" />
          </svg>
        </button>
      </div>
    </div>
  );
}

export function ArcaMark({ size = 28 }: { size?: number }) {
  return (
    <svg className="mark" width={size} height={size} viewBox="0 0 12.7 12.7" aria-hidden="true">
      <circle
        cx="6.3499999"
        cy="6.3499999"
        r="4.9857421"
        fill="var(--ground)"
        stroke="var(--accent)"
        strokeWidth="0.352"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        fill="var(--accent)"
        d="M 8.3761448,5.9760613 A 1.7202544,1.7202544 0 0 0 7.1707552,6.4703316 1.7202544,1.7202544 0 0 0 8.3761448,6.9646019 1.7202544,1.7202544 0 0 0 9.4828015,6.5599786 L 11.274532,6.513338 9.5809287,6.4697259 A 1.7202544,1.7202544 0 0 0 8.3761448,5.9760613 Z"
      />
      <path
        fill="var(--accent)"
        d="M 4.3601986,5.9760613 A 1.7202544,1.7202544 0 0 0 3.1566261,6.4685144 L 1.4254685,6.513338 3.2535419,6.5605844 A 1.7202544,1.7202544 0 0 0 3.2541475,6.5611902 1.7202544,1.7202544 0 0 0 4.3601986,6.9646019 1.7202544,1.7202544 0 0 0 5.5655882,6.4703316 1.7202544,1.7202544 0 0 0 4.3601986,5.9760613 Z"
      />
      <path
        fill="var(--accent)"
        d="M 6.3681717,3.2569689 A 1.7202544,1.7202544 0 0 0 5.8739013,4.4623585 1.7202544,1.7202544 0 0 0 6.2894276,5.582341 L 6.3681712,8.6170156 6.4469148,5.582341 A 1.7202544,1.7202544 0 0 0 6.862442,4.4623585 1.7202544,1.7202544 0 0 0 6.3681717,3.2569689 Z"
      />
    </svg>
  );
}

const ICONS = {
  folder: <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />,
  history: (
    <>
      <path d="M3 12a9 9 0 1 0 3-6.7" />
      <path d="M3 4v4h4" />
      <path d="M12 8v4l3 2" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </>
  ),
  note: (
    <>
      <path d="M6 3h8l4 4v14H6z" />
      <path d="M9 12h6M9 16h6" />
    </>
  ),
  close: <path d="M6 6l12 12M18 6L6 18" />,
  check: <path d="M5 12l5 5L20 7" />,
  repeat: (
    <>
      <path d="M20 12a8 8 0 1 1-2.3-5.7" />
      <path d="M20 4v5h-5" />
    </>
  ),
  flame: (
    <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z" />
  ),
  bot: (
    <>
      <rect x="5" y="8" width="14" height="11" rx="3" />
      <path d="M12 4v4M9 13h.01M15 13h.01" />
    </>
  ),
  chart: (
    <>
      <path d="M4 20h16" />
      <path d="M7 16v-5M12 16V6M17 16v-8" />
    </>
  ),
  phone: (
    <>
      <rect x="7" y="2" width="10" height="20" rx="2" />
      <path d="M11 18h2" />
    </>
  ),
  calendar: (
    <>
      <rect x="3" y="4" width="18" height="17" rx="2" />
      <path d="M8 2v4M16 2v4M3 10h18" />
    </>
  ),
  party: PARTY_HAT_PATHS,
  sun: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
    </>
  ),
  moon: <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" />,
  monitor: (
    <>
      <rect x="2" y="3" width="20" height="14" rx="2" />
      <path d="M8 21h8M12 17v4" />
    </>
  ),
  decision: (
    <>
      <path d="M12 3v18" />
      <path d="M8 21h8" />
      <path d="M5 7h14" />
      <path d="M2 15l3-8 3 8a3.5 3.5 0 0 1-6 0Z" />
      <path d="M16 15l3-8 3 8a3.5 3.5 0 0 1-6 0Z" />
    </>
  ),
  menu: <path d="M4 7h16M4 12h16M4 17h16" />,
  chevron: <path d="M6 9l6 6 6-6" />,
  settings: SETTINGS_PATHS,
  lock: (
    <>
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 8 0v4" />
    </>
  ),
  unlock: (
    <>
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 7.6-1.7" />
    </>
  ),
} satisfies Record<string, React.ReactNode>;

export type IconName = keyof typeof ICONS;

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {ICONS[name]}
    </svg>
  );
}

function UpcomingChip({ item }: { item: UpcomingItemView }) {
  return (
    <span className={`upcoming-chip kind-${item.kind} due-${item.due_state}`}>
      {item.kind === "birthday" && (
        <span className="upcoming-chip-icon">
          <Icon name="party" size={14} />
        </span>
      )}
      <span className="upcoming-chip-title">{item.title}</span>
      <span className="upcoming-chip-due">{item.due_label}</span>
    </span>
  );
}

function UpcomingStrip({ items, onOpen }: { items: UpcomingItemView[]; onOpen: () => void }) {
  const candidates = useMemo(() => items.slice(0, 6), [items]);
  const containerRef = useRef<HTMLSpanElement | null>(null);
  const measureRef = useRef<HTMLSpanElement | null>(null);
  const moreMeasureRef = useRef<HTMLSpanElement | null>(null);
  const [fitCount, setFitCount] = useState<number>(() => Math.min(items.length, 4));

  useLayoutEffect(() => {
    const container = containerRef.current;
    const measure = measureRef.current;
    const moreEl = moreMeasureRef.current;
    if (!container || !measure || !moreEl) return;

    const recompute = () => {
      const available = container.clientWidth;
      const gap = 8;
      const children = Array.from(measure.children) as HTMLElement[];
      const moreWidth = moreEl.offsetWidth;
      let best = 0;
      for (let k = candidates.length; k >= 0; k--) {
        let chipsWidth = 0;
        for (let i = 0; i < k; i++) {
          chipsWidth += children[i]?.offsetWidth ?? 0;
        }
        if (k > 1) chipsWidth += (k - 1) * gap;
        const hasMore = k < items.length;
        const total = chipsWidth + (hasMore ? (k > 0 ? gap : 0) + moreWidth : 0);
        if (total <= available) {
          best = k;
          break;
        }
      }
      setFitCount((prev) => (prev === best ? prev : best));
    };

    recompute();
    const observer = new ResizeObserver(recompute);
    observer.observe(container);
    return () => observer.disconnect();
  }, [candidates, items.length]);

  const shown = candidates.slice(0, fitCount);
  const rest = items.length - shown.length;

  return (
    <button className="upcoming-strip" type="button" onClick={onOpen} title="Abrir Datas e Aniversários">
      <span className="upcoming-strip-label">
        <Icon name="calendar" size={16} />
        Próximas datas
      </span>
      <span className="upcoming-strip-items" ref={containerRef}>
        {shown.map((item) => (
          <UpcomingChip key={`${item.kind}-${item.id}`} item={item} />
        ))}
        {rest > 0 && <span className="upcoming-chip upcoming-chip-more">+{rest}</span>}
        <span className="upcoming-strip-measure" ref={measureRef} aria-hidden="true">
          {candidates.map((item) => (
            <UpcomingChip key={`m-${item.kind}-${item.id}`} item={item} />
          ))}
        </span>
        <span className="upcoming-strip-measure" aria-hidden="true">
          <span ref={moreMeasureRef} className="upcoming-chip upcoming-chip-more">
            +{items.length}
          </span>
        </span>
      </span>
      <span className="upcoming-strip-cta">Ver tudo →</span>
    </button>
  );
}

export function ProjectDot({ name }: { name: string }) {
  return <span className="project-dot" style={{ background: projectColor(name) }} />;
}

function ProjectTag({ name }: { name: string }) {
  return (
    <span className="meta-project">
      <ProjectDot name={name} />
      {name}
    </span>
  );
}

// Tag com o tom do projeto, usada no histórico.
function ProjectPill({ name }: { name: string }) {
  return (
    <span className="project-pill" style={{ "--project": projectColor(name) } as React.CSSProperties}>
      <ProjectDot name={name} />
      {name}
    </span>
  );
}

function AgentChip({ agent }: { agent: string }) {
  return (
    <span className="agent-chip" title={`Criada por ${agent}`}>
      <Icon name="bot" size={11} />
      {agent}
    </span>
  );
}

// ---------- Atualização automática ----------

// Procura uma versão nova no último release do GitHub ao abrir e a cada 6 h.
const UPDATE_CHECK_MS = 6 * 60 * 60 * 1000;

function UpdateBanner({
  update,
  progress,
  onInstall,
  onOpenChangelog,
}: {
  update: Update | null;
  progress: string | null;
  onInstall: () => void;
  onOpenChangelog: () => void;
}) {
  if (!update) return null;

  return (
    <div className="update">
      <span>
        Nova versão <strong>{update.version}</strong> disponível.
      </span>
      <button type="button" className="small" onClick={onOpenChangelog}>
        Ver novidades
      </button>
      {progress ? (
        <span className="muted">{progress}</span>
      ) : (
        <button type="button" className="primary small" onClick={onInstall}>
          Atualizar e reiniciar
        </button>
      )}
    </div>
  );
}

// ---------- Adicionar ----------

function AddBar({ projects, defaultProject, onAdd }: { projects: ProjectView[]; defaultProject: string; onAdd: (input: Parameters<typeof api.addTask>[0]) => Promise<void> }) {
  const [title, setTitle] = useState("");
  const [due, setDue] = useState("");
  const [project, setProject] = useState(defaultProject);
  const [recurrence, setRecurrence] = useState<RecurrenceMode>("none");
  const [repeatDays, setRepeatDays] = useState(15);
  const [repeatAnchor, setRepeatAnchor] = useState(() => toIsoDate(localToday()));

  useEffect(() => setProject(defaultProject), [defaultProject]);

  async function add(status: Status) {
    if (!title.trim()) return;
    if (recurrence === "periodic") {
      await onAdd({
        title,
        project: project || undefined,
        daily: false,
        repeat_every_days: clampRepeatDays(repeatDays),
        repeat_anchor: repeatAnchor,
        status,
      });
    } else {
      await onAdd({ title, due: due || undefined, project: project || undefined, daily: recurrence === "daily", status });
    }
    setTitle("");
    setDue("");
    setRecurrence("none");
    setRepeatDays(15);
    setRepeatAnchor(toIsoDate(localToday()));
  }

  return (
    <form
      className="addbar"
      onSubmit={(e) => {
        e.preventDefault();
        add("CART");
      }}
    >
      <label htmlFor="nova" className="addbar-label">
        Nova tarefa
      </label>
      <input
        id="nova"
        className="addbar-title"
        placeholder="O que vai para o carrinho?"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && e.shiftKey) {
            e.preventDefault();
            add("SHELF");
          }
        }}
        title="Enter: carrinho · Shift+Enter: estante"
        autoFocus
      />
      <div className="addbar-options">
        {recurrence !== "periodic" && (
          <label className="field">
            Prazo
            <input className="mono" placeholder="+3d" value={due} onChange={(e) => setDue(e.target.value)} title="AAAA-MM-DD, hoje, amanhã, +3d, +2w" />
          </label>
        )}
        <label className="field select">
          {project && <ProjectDot name={project} />}
          <select value={project} onChange={(e) => setProject(e.target.value)} aria-label="Projeto">
            <option value="">sem projeto</option>
            {selectableProjects(projects, project).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <div className="segmented addbar-recurrence" role="group" aria-label="Repetição da nova tarefa">
          {(
            [
              ["none", "Única"],
              ["daily", "Diária"],
              ["periodic", "Periódica"],
            ] as [RecurrenceMode, string][]
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              className={recurrence === value ? "active" : ""}
              onClick={() => setRecurrence(value)}
            >
              {label}
            </button>
          ))}
        </div>
        <button type="button" onClick={() => add("SHELF")}>
          Na estante
        </button>
        <button type="submit" className="primary">
          Adicionar ao carrinho
        </button>
      </div>
      {recurrence === "periodic" && (
        <div className="addbar-periodic">
          <RecurrencePicker
            mode={recurrence}
            intervalDays={repeatDays}
            anchorIso={repeatAnchor}
            onModeChange={setRecurrence}
            onIntervalChange={setRepeatDays}
            onAnchorChange={setRepeatAnchor}
            compact
          />
        </div>
      )}
    </form>
  );
}

// ---------- Colunas e cartões ----------

type Run = (action: () => Promise<unknown>) => Promise<void>;
type MoveTask = (id: number, status: Status) => Promise<void>;

function Column({ kind, title, hint, status, tasks, usage, run, moveTask, onEdit, showProject }: { kind: string; title: string; hint: string; status: Status; tasks: TaskView[]; usage?: Pick<Board, "cart_count" | "cart_limit">; run: Run; moveTask: MoveTask; onEdit: (task: TaskView) => void; showProject: boolean }) {
  const [over, setOver] = useState(false);
  const limit = usage?.cart_limit ?? null;
  const count = usage?.cart_count ?? 0;
  return (
    <div
      className={`column ${kind} ${over ? "over" : ""}`}
      onDragOver={(e) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        const id = Number(e.dataTransfer.getData("text/arca-task"));
        const from = e.dataTransfer.getData("text/arca-status");
        if (id && from !== status) void moveTask(id, status);
      }}
    >
      <div className="column-head">
        <h2>{title}</h2>
        {limit === null ? (
          <span className="count">{tasks.length}</span>
        ) : (
          <span className={`count ${count > limit ? "over-limit" : ""}`} title={`${count} tarefas suas no carrinho inteiro, limite de ${limit}. Diárias e periódicas não contam.`}>
            {count}/{limit}
          </span>
        )}
        <span className="hint">{hint}</span>
      </div>
      {/* A lista cresce até o espaço disponível e depois rola; o cabeçalho fica fixo. */}
      <div className="column-body">
        {tasks.length === 0 && <div className="empty">vazio</div>}
        {tasks.map((task) =>
          status === "DONE" ? (
            <DoneRow key={task.id} task={task} moveTask={moveTask} showProject={showProject} />
          ) : (
            <Card key={task.id} task={task} run={run} moveTask={moveTask} onEdit={onEdit} showProject={showProject} />
          ),
        )}
      </div>
    </div>
  );
}

function dragProps(task: TaskView) {
  return {
    draggable: true,
    onDragStart: (e: React.DragEvent) => {
      e.dataTransfer.setData("text/arca-task", String(task.id));
      e.dataTransfer.setData("text/arca-status", task.status);
    },
  };
}

function StreakBadge({ streak }: { streak: number }) {
  const active = streak > 0;
  const label = active
    ? `Sequência de ${streak} ${streak === 1 ? "dia" : "dias"}`
    : "Sem sequência ativa";
  return (
    <span className={`meta-streak ${active ? "is-active" : ""}`} title={label} aria-label={label}>
      <Icon name="flame" size={12} />
      <span>{streak}</span>
    </span>
  );
}

function Card({ task, run, moveTask, onEdit, showProject }: { task: TaskView; run: Run; moveTask: MoveTask; onEdit: (task: TaskView) => void; showProject: boolean }) {
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [expiredOpen, setExpiredOpen] = useState(false);
  const working = task.working_agents.length > 0;

  return (
    <article className={`card ${working ? "working" : ""}`} {...dragProps(task)} onDoubleClick={() => onEdit(task)}>
      <div className="card-title">
        {task.position !== null && <span className="position">{task.position}</span>}
        <span>{task.title}</span>
      </div>
      {/* Fora dos metadados: as ações do cartão os cobrem quando o mouse está em cima. */}
      {task.expired_label && (
        <div className="expired">
          <button type="button" className="expired-mark" aria-expanded={expiredOpen} onClick={() => setExpiredOpen((open) => !open)}>
            <Icon name="clock" size={12} />
            {task.expired_label}
          </button>
          {expiredOpen && (
            <>
              <button type="button" onClick={() => moveTask(task.id, "DONE")}>
                Concluir
              </button>
              <button type="button" onClick={() => moveTask(task.id, "SHELF")}>
                Devolver à estante
              </button>
              <button
                type="button"
                title="Recomeça a contagem"
                onClick={() => {
                  setExpiredOpen(false);
                  void run(() => api.keepTask(task.id));
                }}
              >
                Mais dias
              </button>
            </>
          )}
        </div>
      )}
      <div className="meta">
        {showProject && task.project && <ProjectTag name={task.project} />}
        {task.daily && (
          <>
            <span className="meta-daily">
              <Icon name="repeat" size={12} />
              diária
            </span>
            <StreakBadge streak={task.streak} />
          </>
        )}
        {!task.daily && task.repeat_label && (
          <span className="meta-daily">
            <Icon name="repeat" size={12} />
            {task.repeat_label}
          </span>
        )}
        {task.blocked_label && (
          <span className="meta-age" title={task.blockers.filter((b) => !b.done).map((b) => `#${b.id} ${b.title}`).join("\n")}>
            <Icon name="lock" size={12} />
            {task.blocked_label}
          </span>
        )}
        {task.due_label && <span className={`due ${task.due_state ?? ""}`}>{task.due_label}</span>}
        {task.age_label && (
          <span className="meta-age" title={`Criada em ${task.created_label}`}>
            <Icon name="clock" size={12} />
            {task.age_label}
          </span>
        )}
        {task.notes && (
          <span className="meta-age" role="img" aria-label="Tem notas" title="Tem notas">
            <Icon name="note" size={12} />
          </span>
        )}
        {task.agent && <AgentChip agent={task.agent} />}
        <span className="mono id">#{task.id}</span>
      </div>
      {working && (
        <div className="working-strip">
          <span className="dot" />
          <span>
            <strong>{task.working_agents.join(", ")}</strong> trabalhando nisto
          </span>
        </div>
      )}
      <div className="actions">
        {task.status === "SHELF" && <button onClick={() => moveTask(task.id, "CART")}>→ carrinho</button>}
        {task.status === "CART" && <button onClick={() => moveTask(task.id, "SHELF")}>← estante</button>}
        <button className="primary" onClick={() => moveTask(task.id, "DONE")}>
          Concluir
        </button>
        <button onClick={() => onEdit(task)}>Editar</button>
        {confirmDelete ? (
          <button className="danger" onClick={() => run(() => api.deleteTask(task.id))} onMouseLeave={() => setConfirmDelete(false)}>
            Apagar?
          </button>
        ) : (
          <button onClick={() => setConfirmDelete(true)}>Apagar</button>
        )}
      </div>
    </article>
  );
}

function DoneRow({ task, moveTask, showProject }: { task: TaskView; moveTask: MoveTask; showProject: boolean }) {
  const details = [
    showProject ? task.project : null,
    task.daily
      ? "diária · volta amanhã"
      : task.repeat_label
        ? `${task.repeat_label}${task.next_repeat_date ? ` · próxima em ${task.next_repeat_date}` : ""}`
        : null,
    task.agent ? `por ${task.agent}` : null,
    task.done_time,
  ].filter(Boolean);
  return (
    <article className="done-row" {...dragProps(task)}>
      <span className="check">
        <Icon name="check" size={16} />
      </span>
      <div className="done-text">
        <span>{task.title}</span>
        {(details.length > 0 || task.daily) && (
          <span className="muted small done-meta">
            {details.length > 0 && <span>{details.join(" · ")}</span>}
            {task.daily && <StreakBadge streak={task.streak} />}
          </span>
        )}
      </div>
      <button className="reopen" onClick={() => moveTask(task.id, "CART")} title="Voltar ao carrinho">
        reabrir
      </button>
    </article>
  );
}

// ---------- Painel lateral ----------

function groupSessions(sessions: SessionView[]): [string, SessionView[]][] {
  const map = new Map<string, SessionView[]>();
  for (const s of sessions) {
    const key = s.project ?? "";
    map.set(key, [...(map.get(key) ?? []), s]);
  }
  return [...map.entries()];
}

function SessionGroups({ groups }: { groups: [string, SessionView[]][] }) {
  return (
    <>
      {groups.map(([name, list]) => (
        <div key={name} className="session-group">
          <div className="session-project">
            {name ? (
              <>
                <ProjectDot name={name} />
                {name}
              </>
            ) : (
              "sem projeto"
            )}
          </div>
          {list.map((s) => (
            <div key={s.session_id} className={`session ${s.activity}`}>
              <span className="dot" />
              <div className="session-text">
                <div>
                  <strong>{s.agent}</strong> <span className="state">{s.activity_label}</span>
                </div>
                <div className="muted small">
                  {s.task_id && s.task_title ? `em #${s.task_id} ${s.task_title} · ` : ""}
                  {s.activity === "possibly_stopped" ? `último sinal ${s.last_seen_label}` : s.last_seen_label}
                </div>
                {s.origin && (
                  <div className="muted small session-origin" title={s.cwd}>
                    origem: {s.origin}
                  </div>
                )}
                {s.activity !== "ended" && <RemoteLink session={s} />}
              </div>
            </div>
          ))}
        </div>
      ))}
    </>
  );
}

function Sessions({ sessions, windowMinutes }: { sessions: SessionView[]; windowMinutes: number }) {
  const [showOlder, setShowOlder] = useState(false);
  const recent = useMemo(() => sessions.filter((s) => s.is_recent), [sessions]);
  const older = useMemo(() => sessions.filter((s) => !s.is_recent), [sessions]);
  useEffect(() => {
    if (older.length === 0) setShowOlder(false);
  }, [older.length]);
  const visible = showOlder ? sessions : recent;
  const waiting = visible.filter((s) => s.activity === "waiting");
  const recentGroups = useMemo(() => groupSessions(recent), [recent]);
  const olderGroups = useMemo(() => groupSessions(older), [older]);

  return (
    <section className={`panel ${visible.length === 0 ? "is-empty" : ""}`}>
      <div className="panel-head">
        <h2>Agentes</h2>
        <span className="hint">janela de {windowMinutes} min</span>
      </div>

      {/* Como nas colunas: a lista rola dentro do card, com o cabeçalho fixo. */}
      <div className="panel-body">
        {waiting.map((s) => (
          <div key={s.session_id} className="attention">
            <span className="dot" />
            <div>
              <div>
                <strong>{s.agent}</strong> está esperando você
              </div>
              <div className="small" title={s.cwd}>
                {s.project ?? s.origin ?? "sem projeto"} · {s.last_seen_label}
              </div>
              <RemoteLink session={s} />
            </div>
          </div>
        ))}

        {recentGroups.length === 0 && (
          <p className="muted">
            {older.length > 0 ? "Nenhuma sessão nos últimos 7 dias." : "Nenhuma sessão recente."}
          </p>
        )}
        <SessionGroups groups={recentGroups} />

        {showOlder && olderGroups.length > 0 && (
          <>
            <div className="sessions-older-divider">Há 7 dias ou mais</div>
            <SessionGroups groups={olderGroups} />
          </>
        )}

        {older.length > 0 && (
          <button
            type="button"
            className="sessions-toggle"
            aria-expanded={showOlder}
            onClick={() => setShowOlder((v) => !v)}
          >
            {showOlder ? "Ver menos" : `Ver mais (${older.length})`}
          </button>
        )}
      </div>
    </section>
  );
}

// Abre a sessão no controle remoto nativo do agente (hoje, o Remote Control do Claude Code).
function RemoteLink({ session }: { session: SessionView }) {
  if (!session.remote_url) return null;
  const url = session.remote_url;
  return (
    <button className="link-button small" title={url} onClick={() => openUrl(url).catch(() => {})}>
      Abrir no Claude ↗
    </button>
  );
}

function Suggestions({ board, run }: { board: Board; run: Run }) {
  return (
    <section className={`panel ${board.suggestions.length === 0 ? "is-empty" : ""}`}>
      <div className="panel-head">
        <h2>Sugestões</h2>
        <span className="count">{board.suggestions.length}</span>
      </div>
      <div className="panel-body">
        {board.suggestions.length === 0 && <p className="muted">Nada esperando você.</p>}
        {board.suggestions.map((s) => (
          <SuggestionCard key={s.id} s={s} run={run} />
        ))}
      </div>
    </section>
  );
}

/** Tamanho máximo do motivo da rejeição (`MAX_REJECTION_REASON` no núcleo). */
const MAX_REJECTION_REASON = 500;

function SuggestionCard({ s, run }: { s: SuggestionView; run: Run }) {
  // "Rejeitar" abre o campo do motivo; o motivo é opcional e o agente o lê em `list_suggestions`.
  const [rejecting, setRejecting] = useState(false);
  const [reason, setReason] = useState("");
  const reject = () => run(() => api.reject(s.id, reason));
  return (
    <div className="suggestion">
      <div>
        <strong>{s.agent}</strong> propõe <strong>{s.summary}</strong> #{s.task_id} {s.task_title}
      </div>
      {s.reason && <div className="reason">“{s.reason}”</div>}
      {s.notes && (
        <div>
          <span className="muted small">Notas propostas</span>
          <div className="task-notes">{s.notes}</div>
        </div>
      )}
      {rejecting ? (
        <form
          className="reject-form"
          onSubmit={(e) => {
            e.preventDefault();
            void reject();
          }}
        >
          <label className="muted small" htmlFor={`reject-${s.id}`}>
            Motivo da rejeição (opcional, o agente vê)
          </label>
          <textarea
            id={`reject-${s.id}`}
            autoFocus
            rows={2}
            maxLength={MAX_REJECTION_REASON}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                e.preventDefault();
                void reject();
              } else if (e.key === "Escape") {
                e.stopPropagation();
                setRejecting(false);
              }
            }}
          />
          <div className="actions always">
            <button type="submit" className="danger">
              Rejeitar
            </button>
            <button type="button" onClick={() => setRejecting(false)}>
              Cancelar
            </button>
          </div>
        </form>
      ) : (
        <div className="actions always">
          <button className="primary" onClick={() => run(() => api.approve(s.id))}>
            Aprovar
          </button>
          <button onClick={() => setRejecting(true)}>Rejeitar</button>
          <span className="muted small">{s.created_label}</span>
        </div>
      )}
    </div>
  );
}

// ---------- Janelas ----------

export function Dialog({ title, subtitle, onClose, children, wide }: { title: string; subtitle?: string; onClose: () => void; children: React.ReactNode; wide?: boolean }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="backdrop" onMouseDown={onClose}>
      <section role="dialog" aria-label={title} className={`dialog ${wide ? "wide" : ""}`} onMouseDown={(e) => e.stopPropagation()}>
        <div className="dialog-head">
          <h2>{title}</h2>
          {subtitle && <span className="muted">{subtitle}</span>}
          <button className="icon" onClick={onClose} aria-label="Fechar">
            <Icon name="close" />
          </button>
        </div>
        <div className="dialog-body">{children}</div>
      </section>
    </div>
  );
}

function EditTask({ task, projects, onClose, run }: { task: TaskView; projects: ProjectView[]; onClose: () => void; run: Run }) {
  const [title, setTitle] = useState(task.title);
  const [due, setDue] = useState(task.due_date ?? "");
  const [project, setProject] = useState(task.project ?? "");
  const [notes, setNotes] = useState(task.notes ?? "");
  const [recurrence, setRecurrence] = useState<RecurrenceMode>(
    task.daily ? "daily" : task.repeat_every_days ? "periodic" : "none",
  );
  const [repeatDays, setRepeatDays] = useState(task.repeat_every_days ?? 15);
  const [repeatAnchor, setRepeatAnchor] = useState(task.repeat_anchor ?? task.due_date ?? toIsoDate(localToday()));
  const [blockers, setBlockers] = useState<{ id: number; title: string; done?: boolean }[]>(task.blockers);
  const [options, setOptions] = useState<BlockerOption[]>([]);

  useEffect(() => {
    api.blockerOptions(task.id).then(setOptions, () => {});
  }, [task.id]);

  // As que acabaram de sair da lista podem voltar.
  const available = [...task.blockers.map((b) => ({ ...b, project: null })), ...options].filter(
    (o) => !blockers.some((b) => b.id === o.id),
  );

  async function save(e: React.FormEvent) {
    e.preventDefault();
    // Só vão se mudaram, para não desfazer uma edição feita em outro aparelho.
    const changedNotes = notes === (task.notes ?? "") ? undefined : notes;
    const links = {
      add_blockers: blockers.filter((b) => !task.blockers.some((t) => t.id === b.id)).map((b) => b.id),
      remove_blockers: task.blockers.filter((t) => !blockers.some((b) => b.id === t.id)).map((b) => b.id),
    };
    if (recurrence === "periodic") {
      await run(() =>
        api.editTask(task.id, {
          title,
          project,
          daily: false,
          repeat_every_days: clampRepeatDays(repeatDays),
          repeat_anchor: repeatAnchor,
          notes: changedNotes,
          ...links,
        }),
      );
    } else {
      await run(() =>
        api.editTask(task.id, {
          title,
          due,
          project,
          daily: recurrence === "daily",
          repeat_every_days: 0,
          notes: changedNotes,
          ...links,
        }),
      );
    }
    onClose();
  }

  return (
    <Dialog title={`Tarefa #${task.id}`} subtitle={task.agent ? `criada por ${task.agent}` : undefined} onClose={onClose}>
      <form className="form" onSubmit={save}>
        <label>
          Título
          <input value={title} onChange={(e) => setTitle(e.target.value)} autoFocus />
        </label>
        <label>
          Notas
          <textarea value={notes} onChange={(e) => setNotes(e.target.value)} rows={5} maxLength={4000} />
        </label>
        {recurrence !== "periodic" ? (
          <label>
            Prazo <span className="muted">· só referência; vazio para remover</span>
            <input className="mono" value={due} onChange={(e) => setDue(e.target.value)} placeholder="2026-11-05, +3d, amanhã" />
          </label>
        ) : (
          <div className="muted small">Prazo definido automaticamente pela repetição periódica.</div>
        )}
        <label>
          Projeto
          <select value={project} onChange={(e) => setProject(e.target.value)}>
            <option value="">sem projeto</option>
            {selectableProjects(projects, project).map((p) => (
              <option key={p.id} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <RecurrencePicker
          mode={recurrence}
          intervalDays={repeatDays}
          anchorIso={repeatAnchor}
          onModeChange={setRecurrence}
          onIntervalChange={setRepeatDays}
          onAnchorChange={setRepeatAnchor}
        />
        {(blockers.length > 0 || available.length > 0) && (
          <div className="blockers">
            <label>
              Bloqueada por <span className="muted">· tarefas que precisam ser concluídas antes</span>
              {available.length > 0 && (
                <select
                  value=""
                  onChange={(e) => {
                    const chosen = available.find((o) => o.id === Number(e.target.value));
                    if (chosen) setBlockers([...blockers, chosen]);
                  }}
                >
                  <option value="">Escolher uma tarefa…</option>
                  {available.map((o) => (
                    <option key={o.id} value={o.id}>
                      #{o.id} {o.title}
                      {o.project ? ` · ${o.project}` : ""}
                    </option>
                  ))}
                </select>
              )}
            </label>
            {blockers.map((b) => (
              <div key={b.id} className="blocker">
                <span className="mono muted">#{b.id}</span>
                <span className="blocker-title">{b.title}</span>
                {b.done && <span className="muted">concluída</span>}
                <button type="button" onClick={() => setBlockers(blockers.filter((x) => x.id !== b.id))} aria-label={`Remover #${b.id}`}>
                  Remover
                </button>
              </div>
            ))}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" onClick={onClose}>
            Cancelar
          </button>
          <button type="submit" className="primary">
            Salvar
          </button>
        </div>
      </form>
    </Dialog>
  );
}

const POLICY_LABEL: Record<Policy, string> = {
  NONE: "NONE: agentes só leem",
  OWN: "OWN: agentes só mexem no que criaram",
  ALL: "ALL: agentes gerenciam tudo",
};

function Projects({
  projects,
  privateDefault,
  onClose,
  run,
}: {
  projects: ProjectView[];
  privateDefault: boolean;
  onClose: () => void;
  run: Run;
}) {
  const [name, setName] = useState("");
  const [policy, setPolicy] = useState<Policy>("OWN");
  const [isPrivate, setIsPrivate] = useState(privateDefault);

  useEffect(() => {
    setIsPrivate(privateDefault);
  }, [privateDefault]);

  async function chooseFolder(project: ProjectView) {
    const folder = await openDialog({ directory: true, title: `Vincular pasta a ${project.name}` });
    if (typeof folder === "string") await run(() => api.linkFolder(project.id, folder));
  }

  return (
    <Dialog title="Projetos" onClose={onClose} wide>
      <label className="toggle-row">
        <span className="toggle-text">
          <strong>Privado por padrão</strong>
          <span className="muted">Oculta tarefas e decisões sem projeto do MCP e cria novos projetos como privados.</span>
        </span>
        <input
          type="checkbox"
          className="switch"
          checked={privateDefault}
          onChange={(e) => run(() => api.setPrivateDefault(e.target.checked))}
        />
      </label>

      <form
        className="row"
        onSubmit={async (e) => {
          e.preventDefault();
          if (!name.trim()) return;
          await run(() => api.addProject(name, policy, isPrivate));
          setName("");
          setIsPrivate(privateDefault);
        }}
      >
        <input id="novo-projeto-nome" className="grow" placeholder="Novo projeto" value={name} onChange={(e) => setName(e.target.value)} aria-label="Nome do novo projeto" />
        <select value={policy} onChange={(e) => setPolicy(e.target.value as Policy)} aria-label="Política de agentes">
          {(Object.keys(POLICY_LABEL) as Policy[]).map((p) => (
            <option key={p} value={p}>
              {POLICY_LABEL[p]}
            </option>
          ))}
        </select>
        <label className="project-private-check" title="Invisível e inacessível via MCP">
          <input type="checkbox" checked={isPrivate} onChange={(e) => setIsPrivate(e.target.checked)} />
          Privado
        </label>
        <button type="submit" className="primary">
          Criar
        </button>
      </form>

      {projects.length === 0 && <p className="muted">Nenhum projeto ainda.</p>}
      {projects.filter((p) => !p.muted).map((p) => (
        <ProjectRow key={p.id} project={p} run={run} onChooseFolder={() => chooseFolder(p)} />
      ))}
      {projects.some((p) => p.muted) && (
        <>
          <h3 className="projects-muted-title">
            Silenciados <span className="muted small">· fora dos seletores, mas no histórico e nas estatísticas</span>
          </h3>
          {projects.filter((p) => p.muted).map((p) => (
            <ProjectRow key={p.id} project={p} run={run} onChooseFolder={() => chooseFolder(p)} />
          ))}
        </>
      )}
    </Dialog>
  );
}

function ProjectRow({ project, run, onChooseFolder }: { project: ProjectView; run: Run; onChooseFolder: () => void }) {
  const [name, setName] = useState(project.name);
  const [windowMinutes, setWindowMinutes] = useState(project.active_window ? String(project.active_window) : "");
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <div className={project.muted ? "project is-muted" : "project"}>
      <div className="row">
        <ProjectDot name={project.name} />
        <input className="grow" value={name} onChange={(e) => setName(e.target.value)} onBlur={() => name !== project.name && run(() => api.editProject(project.id, { name }))} aria-label="Nome do projeto" />
        <select value={project.policy} onChange={(e) => run(() => api.editProject(project.id, { policy: e.target.value as Policy }))} aria-label="Política de agentes">
          {(Object.keys(POLICY_LABEL) as Policy[]).map((p) => (
            <option key={p} value={p}>
              {POLICY_LABEL[p]}
            </option>
          ))}
        </select>
        <input
          className="minutes mono"
          placeholder="global"
          title='Minutos de "trabalhando" (vazio = janela global)'
          aria-label="Janela de atividade em minutos"
          value={windowMinutes}
          onChange={(e) => setWindowMinutes(e.target.value.replace(/\D/g, ""))}
          onBlur={() => run(() => api.editProject(project.id, { active_window: Number(windowMinutes || 0) }))}
        />
        <button
          className={project.private ? "btn-private is-private" : "btn-private"}
          aria-pressed={project.private}
          onClick={() => run(() => api.editProject(project.id, { private: !project.private }))}
          title={project.private ? "Projeto privado (invisível via MCP). Clique para tornar público." : "Visível via MCP. Clique para tornar privado."}
        >
          <Icon name={project.private ? "lock" : "unlock"} size={14} />
          {project.private ? "Privado" : "Público"}
        </button>
        <button
          onClick={() => run(() => api.editProject(project.id, { muted: !project.muted }))}
          title={project.muted ? "Volta a aparecer para escolher nas tarefas" : "Some dos seletores e filtros; continua no histórico e nas estatísticas"}
        >
          {project.muted ? "Reativar" : "Silenciar"}
        </button>
        {confirmDelete ? (
          <button className="danger" onClick={() => run(() => api.deleteProject(project.id))} onMouseLeave={() => setConfirmDelete(false)}>
            Apagar? (as tarefas ficam)
          </button>
        ) : (
          <button onClick={() => setConfirmDelete(true)}>Apagar</button>
        )}
      </div>
      <div className="muted small project-meta">
        <span>estante {project.shelf} · carrinho {project.cart} · feitas {project.done}</span>
        {project.private && <span className="project-private-badge">privado · invisível no MCP</span>}
      </div>
      <div className="folders">
        {project.folders.map((f) => (
          <span key={f} className="folder mono">
            {f}
            <button className="icon tiny" onClick={() => run(() => api.unlinkFolder(f))} aria-label={`Desvincular ${f}`}>
              <Icon name="close" size={12} />
            </button>
          </span>
        ))}
        <button className="small" onClick={onChooseFolder}>
          + pasta
        </button>
      </div>
    </div>
  );
}

function Sync({ onClose }: { onClose: () => void }) {
  const [status, setStatus] = useState<SyncStatus | null>(null);
  const [pairing, setPairing] = useState<{ svg: string; code: string } | null>(null);
  const [confirmRotate, setConfirmRotate] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const s = await api.syncStatus();
      setStatus(s);
      setPairing(s.running ? await api.pairing() : null);
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  useEffect(() => {
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => clearInterval(timer);
  }, [load]);

  if (!status) return null;

  return (
    <Dialog title="Sincronização" subtitle="só na rede de casa" onClose={onClose} wide>
      {error && <div className="error">{error}</div>}
      {status.error && <div className="error">O servidor parou: {status.error}</div>}

      <label className="toggle-row">
        <span className="toggle-text">
          <strong>Este PC recebe sincronizações</strong>
          <span className="muted">
            Escutando na porta <span className="mono">{status.port}</span> · o celular sincroniza ao abrir e a cada minuto
          </span>
        </span>
        <input
          type="checkbox"
          className="switch"
          checked={status.running}
          onChange={async (e) => {
            await api.setSyncEnabled(e.target.checked);
            load();
          }}
        />
      </label>

      {pairing && (
        <div className="pairing">
          <div className="qr" role="img" aria-label="QR code de pareamento" dangerouslySetInnerHTML={{ __html: pairing.svg }} />
          <div className="pairing-text">
            <h3>Parear o celular</h3>
            <ol>
              <li>
                No celular, abra o Arca › Mais › <strong>Ler QR code do PC</strong>.
              </li>
              <li>Os dois aparelhos precisam estar no mesmo Wi-Fi.</li>
              <li>Depois disso, sincroniza sozinho.</li>
            </ol>
            <div className="addresses">
              <span className="label">Endereços deste PC</span>
              <div>
                {status.urls.length === 0 && <span className="muted">nenhum encontrado</span>}
                {status.urls.map((u) => (
                  <span key={u} className="address mono">
                    {u.replace(/^https?:\/\//, "")}
                  </span>
                ))}
              </div>
            </div>
            <details>
              <summary>
                Código em texto, para <span className="mono">arca sync pair</span> em outro PC
              </summary>
              <textarea className="mono" readOnly value={pairing.code} rows={4} onFocus={(e) => e.target.select()} />
            </details>
          </div>
        </div>
      )}

      <h3>Aparelhos que sincronizaram</h3>
      {status.clients.length === 0 && <p className="muted">Nenhum desde que o app abriu.</p>}
      {status.clients.map((c) => (
        <div key={c.name} className="client">
          <Icon name="phone" size={20} />
          <div className="client-text">
            <span>{c.name}</span>
            <span className="muted small">última sincronização {c.last_seen_label}</span>
          </div>
        </div>
      ))}

      <details className="log-details">
        <summary>Atividade</summary>
        <div className="log mono">{status.log.length === 0 ? <span className="muted">Nada ainda.</span> : [...status.log].reverse().map((l, i) => <div key={i}>{l}</div>)}</div>
      </details>

      <div className="danger-zone">
        <span className="muted">Perdeu o celular? Um novo token desfaz todos os pareamentos.</span>
        {confirmRotate ? (
          <button
            className="danger"
            onClick={async () => {
              await api.rotateToken();
              setConfirmRotate(false);
              load();
            }}
            onMouseLeave={() => setConfirmRotate(false)}
          >
            Confirmar novo token
          </button>
        ) : (
          <button className="warn" onClick={() => setConfirmRotate(true)}>
            Gerar novo token
          </button>
        )}
      </div>
    </Dialog>
  );
}

const HISTORY_PAGE = 20;

/** Uma tarefa parada por vez. A lista é a do começo da revisão; o que já foi decidido fica, mesmo parando no meio. */
function Review({ onClose, run, checkCart }: { onClose: () => void; run: Run; checkCart: (id: number) => Promise<void> }) {
  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [index, setIndex] = useState(0);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void run(async () => setItems(await api.startReview()));
  }, [run]);

  const item = items?.[index];

  function next() {
    setConfirmDelete(false);
    setIndex((i) => i + 1);
  }

  // Só avança se deu certo; o erro aparece no quadro e a tarefa continua aqui.
  async function decide(action: () => Promise<unknown>) {
    setBusy(true);
    let ok = false;
    await run(async () => {
      await action();
      ok = true;
    });
    setBusy(false);
    if (ok) next();
  }

  return (
    <Dialog title="Rever a estante" subtitle={item && items ? `${index + 1} de ${items.length}` : undefined} onClose={onClose}>
      {items && !item && <p className="muted">{items.length === 0 ? "Nada para rever na estante." : "Revisão concluída."}</p>}
      {item && (
        <div className="review">
          <strong className="review-title">{item.task.title}</strong>
          <div className="meta">
            <span>{item.idle_label}</span>
            {item.task.project && <ProjectPill name={item.task.project} />}
            {item.task.due_label && <span className={`due ${item.task.due_state ?? ""}`}>{item.task.due_label}</span>}
            {item.task.agent && <AgentChip agent={item.task.agent} />}
            <span className="mono id">#{item.task.id}</span>
          </div>
          {item.task.notes && <div className="task-notes">{item.task.notes}</div>}
          <div className="dialog-actions">
            {confirmDelete ? (
              <button className="danger" disabled={busy} onClick={() => decide(() => api.deleteTask(item.task.id))}>
                Apagar de vez?
              </button>
            ) : (
              <button disabled={busy} onClick={() => setConfirmDelete(true)}>
                Apagar
              </button>
            )}
            <button disabled={busy} onClick={next}>
              Pular
            </button>
            <button
              disabled={busy}
              onClick={() =>
                decide(async () => {
                  await api.moveTask(item.task.id, "CART");
                  await checkCart(item.task.id);
                })
              }
            >
              Levar ao carrinho
            </button>
            <button className="primary" disabled={busy} onClick={() => decide(() => api.keepOnShelf(item.task.id))}>
              Manter
            </button>
          </div>
        </div>
      )}
    </Dialog>
  );
}

function History({ onClose }: { onClose: () => void }) {
  const [entries, setEntries] = useState<HistoryView[] | null>(null);
  const [page, setPage] = useState(0);
  useEffect(() => {
    api.history().then(setEntries);
  }, []);

  const pages = entries ? Math.max(1, Math.ceil(entries.length / HISTORY_PAGE)) : 1;
  const shown = entries?.slice(page * HISTORY_PAGE, (page + 1) * HISTORY_PAGE);

  return (
    <Dialog title="Histórico" subtitle={entries?.length ? `${entries.length} concluídas` : undefined} onClose={onClose} wide>
      {!entries && <p className="muted">Carregando…</p>}
      {entries?.length === 0 && <p className="muted">Nada concluído ainda.</p>}
      <div className="history">
        {shown?.map((h) => (
          <div key={h.id} className="history-row">
            <span className="mono muted small" title={h.date}>
              {h.date.slice(0, 10).split("-").reverse().join("/")}
            </span>
            <span className="history-title">
              {h.title}
              {h.project && <ProjectPill name={h.project} />}
              {h.notes && (
                <details className="history-notes">
                  <summary className="muted small">Notas</summary>
                  <div className="task-notes">{h.notes}</div>
                </details>
              )}
            </span>
            <span className="meta">
              {h.daily && <span className="meta-daily">diária</span>}
              {!h.daily && h.repeat_every_days && <span className="meta-daily">a cada {h.repeat_every_days} dias</span>}
              {h.agent && <AgentChip agent={h.agent} />}
            </span>
          </div>
        ))}
      </div>
      {entries && pages > 1 && (
        <nav className="pager" aria-label="Páginas do histórico">
          <button className="small" disabled={page === 0} onClick={() => setPage(0)} aria-label="Primeira página">
            «
          </button>
          <button className="small" disabled={page === 0} onClick={() => setPage(page - 1)}>
            ‹ Anterior
          </button>
          <span className="muted small mono">
            {page * HISTORY_PAGE + 1}–{Math.min((page + 1) * HISTORY_PAGE, entries.length)} de {entries.length}
          </span>
          <button className="small" disabled={page >= pages - 1} onClick={() => setPage(page + 1)}>
            Próxima ›
          </button>
          <button className="small" disabled={page >= pages - 1} onClick={() => setPage(pages - 1)} aria-label="Última página">
            »
          </button>
        </nav>
      )}
    </Dialog>
  );
}
