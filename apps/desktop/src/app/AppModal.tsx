import { Board, ChangelogView } from "../api";
import { ChangelogModal } from "../Changelog";
import { EditTask } from "../dialogs/EditTask";
import { History } from "../dialogs/History";
import { Projects } from "../dialogs/Projects";
import { Review } from "../dialogs/Review";
import { Sync } from "../dialogs/Sync";
import { Modal, Run } from "./actions";
import { useAppUpdate } from "./useAppUpdate";

interface AppModalProps {
  modal: Modal;
  board: Board;
  run: Run;
  checkCart: (id: number) => Promise<void>;
  changelog: ChangelogView | null;
  installedVersion: string | null;
  updateState: ReturnType<typeof useAppUpdate>;
  onClose: () => void;
}

/** A janela aberta, se houver uma. */
export function AppModal({ modal, board, run, checkCart, changelog, installedVersion, updateState, onClose }: AppModalProps) {
  switch (modal?.kind) {
    case "edit":
      return <EditTask task={modal.task} projects={board.projects} onClose={onClose} run={run} />;
    case "projects":
      return <Projects projects={board.projects} privateDefault={board.private_default} onClose={onClose} run={run} />;
    case "sync":
      return <Sync onClose={onClose} />;
    case "history":
      return <History onClose={onClose} />;
    case "review":
      return <Review onClose={onClose} run={run} checkCart={checkCart} />;
    case "changelog":
      return (
        <ChangelogModal
          data={changelog}
          seenBeforeOpen={modal.seenBeforeOpen}
          installedVersion={installedVersion}
          availableUpdate={updateState.update}
          updateProgress={updateState.updateProgress}
          onInstallUpdate={updateState.installUpdate}
          onClose={onClose}
        />
      );
    default:
      return null;
  }
}
