import { useCallback, useEffect, useMemo, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { api, Authors } from "./api";
import { Modal } from "./app/actions";
import { AppModal } from "./app/AppModal";
import { CartWarning, ReviewNotice } from "./app/Notices";
import { buildPaletteCommands } from "./app/paletteCommands";
import { UpdateBanner } from "./app/UpdateBanner";
import { useAppUpdate } from "./app/useAppUpdate";
import { useBoard } from "./app/useBoard";
import { useChangelog } from "./app/useChangelog";
import { useThemeMode } from "./app/useThemeMode";
import { WindowTitleBar } from "./app/WindowTitleBar";
import { BoardView } from "./board/BoardView";
import { CommandPalette, useCommandPaletteShortcut } from "./CommandPalette";
import Dates, { DatesFocusRequest } from "./dates/Dates";
import Decisions from "./decisions/Decisions";
import Header, { View } from "./header/Header";
import Settings from "./Settings";
import Stats from "./stats/Stats";
import "./styles/index.css";

const AUTHORS_KEY = "arca.authors";

export default function App() {
  const [project, setProject] = useState("");
  const [authors, setAuthors] = useState<Authors>(() => (localStorage.getItem(AUTHORS_KEY) as Authors) || "all");
  const [modal, setModal] = useState<Modal>(null);
  const [view, setView] = useState<View>("board");
  const [selectedDecisionId, setSelectedDecisionId] = useState<number | null>(null);
  const [datesInitialTab, setDatesInitialTab] = useState<"upcoming" | "birthdays">("upcoming");
  const [datesRequest, setDatesRequest] = useState<DatesFocusRequest>({ seq: 0, target: "upcoming" });
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [version, setVersion] = useState<string | null>(null);

  const { board, sync, error, setError, run, moveTask, checkCart, cartWarning, setCartWarning } = useBoard(project, authors);
  const { themeMode, changeThemeMode } = useThemeMode(setError);
  const updateState = useAppUpdate();
  const showChangelog = useCallback((seenBeforeOpen: string | null) => setModal({ kind: "changelog", seenBeforeOpen }), []);
  const { changelog, openChangelog } = useChangelog(showChangelog, setError);

  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);
  useEffect(() => localStorage.setItem(AUTHORS_KEY, authors), [authors]);

  const togglePalette = useCallback(() => setPaletteOpen((open) => !open), []);
  useCommandPaletteShortcut(togglePalette);

  // Sair das Datas descarta o pedido de foco, para ele não se repetir na volta.
  useEffect(() => {
    if (view !== "dates" && (datesRequest.seq !== 0 || datesInitialTab !== "upcoming")) {
      setDatesRequest({ seq: 0, target: "upcoming" });
      setDatesInitialTab("upcoming");
    }
  }, [view, datesRequest.seq, datesInitialTab]);

  const goTo = useCallback((next: View) => {
    setModal(null);
    setView(next);
  }, []);

  const openDates = useCallback(
    (target: DatesFocusRequest["target"]) => {
      setDatesInitialTab(target === "birthdays" || target === "add-birthday" ? "birthdays" : "upcoming");
      goTo("dates");
      setDatesRequest((prev) => ({ seq: prev.seq + 1, target }));
    },
    [goTo],
  );

  const paletteCommands = useMemo(
    () =>
      buildPaletteCommands({
        board,
        project,
        authors,
        themeMode,
        pendingDecisions: board?.pending_decisions.length ?? 0,
        unreadChangelog: !!changelog?.has_unread,
        goTo,
        openModal: setModal,
        openDates,
        openDecisions: () => {
          setSelectedDecisionId(null);
          goTo("decisions");
        },
        openChangelog,
        showAuthors: (next) => {
          setAuthors(next);
          goTo("board");
        },
        showProject: (name) => {
          setProject(name);
          goTo("board");
        },
        changeThemeMode,
      }),
    [authors, board, changeThemeMode, changelog, goTo, openChangelog, openDates, project, themeMode],
  );

  if (!board) {
    return (
      <div className="app">
        <WindowTitleBar onOpenPalette={togglePalette} />
        <div className="loading">{error ?? "Abrindo o Arca…"}</div>
      </div>
    );
  }

  const shownVersion = version ?? changelog?.current_version;
  const goBack = () => setView("board");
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
        update={updateState.update}
        progress={updateState.updateProgress}
        onInstall={updateState.installUpdate}
        onOpenChangelog={() => void openChangelog()}
      />

      <main className="content">
        {error && (
          <button className="error" onClick={() => setError(null)} title="Fechar">
            {error}
          </button>
        )}
        <CartWarning warning={cartWarning} board={board} onReturn={(id) => moveTask(id, "SHELF")} onClose={() => setCartWarning(null)} />
        {view === "board" && <ReviewNotice count={board.review_count} onReview={() => setModal({ kind: "review" })} />}

        {view === "stats" ? (
          <Stats onBack={goBack} />
        ) : view === "settings" ? (
          <Settings
            sync={sync}
            board={board}
            themeMode={themeMode}
            version={shownVersion}
            run={run}
            onBack={goBack}
            onOpenSync={() => setModal({ kind: "sync" })}
            onThemeMode={(mode) => void changeThemeMode(mode)}
            onCartLimit={(limit) =>
              run(async () => {
                await api.setCartLimit(limit);
                setCartWarning(null);
              })
            }
            onOpenChangelog={() => void openChangelog()}
          />
        ) : view === "decisions" ? (
          <Decisions projects={board.projects} initialDecisionId={selectedDecisionId} onBack={goBack} onBoardChanged={() => run(async () => {})} />
        ) : view === "dates" ? (
          <Dates
            projects={board.projects}
            initialTab={datesInitialTab}
            focusRequest={datesRequest}
            onBack={goBack}
            onBoardChanged={() => run(async () => {})}
          />
        ) : (
          <BoardView
            board={board}
            project={project}
            run={run}
            moveTask={moveTask}
            checkCart={checkCart}
            onEdit={(task) => setModal({ kind: "edit", task })}
            onOpenDates={() => setView("dates")}
            onOpenDecision={(id) => {
              setSelectedDecisionId(id);
              setView("decisions");
            }}
          />
        )}
      </main>

      <AppModal
        modal={modal}
        board={board}
        run={run}
        checkCart={checkCart}
        changelog={changelog}
        installedVersion={version}
        updateState={updateState}
        onClose={() => setModal(null)}
      />
      {paletteOpen && <CommandPalette commands={paletteCommands} onClose={() => setPaletteOpen(false)} />}
    </div>
  );
}
