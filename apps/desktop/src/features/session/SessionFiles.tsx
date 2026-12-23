import { useBackend } from "../../api";
import type { FileRow } from "../../api/types";
import { Button } from "../../components/Button";
import { FileProgress } from "../../components/FileProgress";
import { Problem } from "../../components/Rows";
import { useAction } from "../../lib/useAction";
import { keepFocus } from "./keepFocus";

interface SessionFilesProps {
  files: FileRow[];
  /** Why a file could not be sent at all. */
  problem: string | null;
  onClose: (id: string) => void;
}

/** Files on their way in this session, above the picture of the other screen. */
export function SessionFiles({ files, problem, onClose }: SessionFilesProps) {
  if (files.length === 0 && !problem) return null;
  return (
    <section role="status" aria-label="Files" className="session-files">
      <Problem text={problem} />
      {files.map((file) => (
        <SessionFile key={file.id} file={file} onClose={onClose} />
      ))}
    </section>
  );
}

function SessionFile({ file, onClose }: { file: FileRow; onClose: (id: string) => void }) {
  const backend = useBackend();
  const { problem, run } = useAction();
  const actions = {
    cancel: () => backend.stopSessionFile(file.id),
    show: () => backend.showFile(file.id),
    close: async () => onClose(file.id),
  };
  return (
    <div className="session-file">
      <div className="session-file__line">
        <p className="session-file__name">
          <span className="one-line">{file.name}</span>
          <span className={file.problem ? "hint danger" : "hint"}>{file.note}</span>
        </p>
        <Button onMouseDown={keepFocus} onClick={() => void run(actions[file.action], file.action)}>
          {file.actionLabel}
        </Button>
      </div>
      <Problem text={problem} />
      {file.busy && <FileProgress percent={file.percent} name={file.name} />}
    </div>
  );
}
