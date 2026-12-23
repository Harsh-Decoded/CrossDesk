import { useCallback, useEffect, useRef, useState } from "react";

import { errorText, useBackend } from "../../api";
import type {
  FileRow,
  Note,
  Rights,
  SessionNews,
  SessionTarget,
  StartedSession,
} from "../../api/types";
import { withFile } from "../../lib/files";
import { canDecodeH264 } from "../../lib/renderer";

type PictureSink = (picture: ArrayBuffer) => void;

/** The window shows one message, or the screen of the other device. */
export type SessionView = { kind: "note"; note: Note } | LiveView;

interface LiveView {
  kind: "live";
  session: StartedSession;
  rights: Rights;
  /** Why nothing of the other device is heard. */
  noSound: string | null;
  /** A password was being typed when the session started: the rest of it must not go there. */
  startsWithoutKeys: boolean;
}

function isBeingTyped(field: HTMLInputElement | null): boolean {
  return field !== null && (field.value !== "" || field === document.activeElement);
}

/** Shown when the window cannot even ask the core. */
function brokenNote(error: unknown): Note {
  return {
    kind: "failed",
    title: "The connection failed",
    text: errorText(error),
    code: null,
    codeHint: "",
    busy: false,
    password: null,
    again: null,
    close: "Close",
    canForget: false,
    isThere: false,
  };
}

/** The one session of a session window: connecting, its news, its pictures and its files. */
export function useSession() {
  const backend = useBackend();
  const [target, setTarget] = useState<SessionTarget | null>(null);
  const [view, setView] = useState<SessionView | null>(null);
  const [files, setFiles] = useState<FileRow[]>([]);
  const pictureSink = useRef<PictureSink | null>(null);
  /** The field for a password, while a message has one. */
  const passwordField = useRef<HTMLInputElement>(null);
  /** News and answers of an earlier attempt do not count any more. */
  const attempt = useRef(0);
  const hasStarted = useRef(false);

  /** `before` is what the window goes back to when it does not connect after all. */
  const connect = useCallback(
    async (to: SessionTarget, password: string | null, before: SessionView | null) => {
      attempt.current += 1;
      const mine = attempt.current;
      const isCurrent = () => attempt.current === mine;
      // News can arrive before the answer that the session has started.
      let rights: Rights | null = null;
      let noSound: string | null = null;
      let hasEnded = false;

      const onNews = (news: SessionNews) => {
        if (!isCurrent()) return;
        switch (news.kind) {
          case "waiting":
            setView({ kind: "note", note: news.value });
            break;
          case "rights":
            rights = news.value;
            setView((now) => (now?.kind === "live" ? { ...now, rights: news.value } : now));
            break;
          case "ended":
            hasEnded = true;
            setView({ kind: "note", note: news.value });
            break;
          case "noSound":
            noSound = news.value;
            setView((now) => (now?.kind === "live" ? { ...now, noSound: news.value } : now));
            break;
          case "clipboardReceived":
            break;
        }
      };

      setView({ kind: "note", note: to.note });
      setFiles([]);
      try {
        const answer = await backend.connect(
          password,
          !(await canDecodeH264()),
          onNews,
          (picture) => {
            if (isCurrent()) pictureSink.current?.(picture);
          },
        );
        if (!isCurrent() || hasEnded) return;
        if (answer.kind === "started") {
          const session = answer.value;
          setView({
            kind: "live",
            session,
            rights: rights ?? session.rights,
            noSound,
            startsWithoutKeys: isBeingTyped(passwordField.current),
          });
        }
        if (answer.kind === "refused") setView({ kind: "note", note: answer.value });
        if (answer.kind === "cancelled" && before) setView(before);
      } catch (error) {
        if (isCurrent()) setView({ kind: "note", note: brokenNote(error) });
      }
    },
    [backend],
  );

  useEffect(() => {
    // React runs an effect twice while developing, but a window connects once.
    if (hasStarted.current) return;
    hasStarted.current = true;
    backend
      .sessionTarget()
      .then((found) => {
        setTarget(found);
        return connect(found, null, null);
      })
      .catch((error: unknown) => setView({ kind: "note", note: brokenNote(error) }));
  }, [backend, connect]);

  const sessionId = view?.kind === "live" ? view.session.sessionId : null;
  useEffect(() => {
    if (!sessionId) return;
    const listening = backend.onFileChanged((file) => {
      if (file.sessionId !== sessionId) return;
      setFiles((now) => withFile(now, file));
    });
    return () => void listening.then((stop) => stop());
  }, [backend, sessionId]);

  const closeFile = (id: string) => {
    setFiles((now) => now.filter((file) => file.id !== id));
    void backend.closeFile(id).catch(() => undefined);
  };
  const showPictures = useCallback((sink: PictureSink | null) => {
    pictureSink.current = sink;
  }, []);

  return {
    target,
    view,
    passwordField,
    files,
    closeFile,
    showPictures,
    connect: (password: string | null) => {
      if (target) void connect(target, password, view);
    },
  };
}
