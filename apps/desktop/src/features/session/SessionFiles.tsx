import type { ReactNode } from "react";

import { useBackend } from "../../api";
import type { FileRow } from "../../api/types";
import { Button } from "../../components/Button";
import { FileProgress } from "../../components/FileProgress";
import { Problem } from "../../components/Rows";
import { useAction } from "../../lib/useAction";

interface SessionFilesProps {
  files: FileRow[];
  onClose: (id: string) => void;
  /** Why a file could not be sent at all. */
  problem: string | null;
  onCloseProblem: () => void;
}

/**
 * Files on their way in this session, above the picture of the other screen. Every line can be
 * closed, or it would cover a corner of that screen until the session ends.
 */
export function SessionFiles({ files, onClose, problem, onCloseProblem }: SessionFilesProps) {
  if (files.length === 0 && !problem) return null;
  return (
    <section role="status" aria-label="Files" className="session-files">
      {problem && (
        <Line text={<Problem text={problem} />}>
          <Button onClick={onCloseProblem}>Close</Button>
        </Line>
      )}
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
  const text = (
    <>
      <span className="one-line">{file.name}</span>
      <span className={file.problem ? "hint danger" : "hint"}>{file.note}</span>
    </>
  );
  return (
    <div className="session-file">
      <Line text={text}>
        <Button onClick={() => void run(actions[file.action], file.action)}>
          {file.actionLabel}
        </Button>
        {file.action === "show" && <Button onClick={() => onClose(file.id)}>Close</Button>}
      </Line>
      <Problem text={problem} />
      {file.busy && <FileProgress percent={file.percent} name={file.name} />}
    </div>
  );
}

/** What it is about, and its buttons. */
function Line({ text, children }: { text: ReactNode; children: ReactNode }) {
  return (
    <div className="session-file__line">
      <div className="session-file__text">{text}</div>
      <div className="session-file__buttons">{children}</div>
    </div>
  );
}
