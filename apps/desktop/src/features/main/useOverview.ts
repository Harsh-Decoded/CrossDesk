import { useCallback, useEffect, useRef, useState } from "react";

import { useBackend } from "../../api";
import type { FileRow, Overview } from "../../api/types";

/** Everything the main window shows. It is renewed whenever the core says that it changed. */
export function useOverview(): { overview: Overview | null; renew: () => Promise<void> } {
  const backend = useBackend();
  const [overview, setOverview] = useState<Overview | null>(null);
  const lastAsked = useRef(0);

  const renew = useCallback(async () => {
    // Answers can overtake each other: only the one of the last question counts.
    lastAsked.current += 1;
    const asked = lastAsked.current;
    const answer = await backend.getOverview();
    if (asked === lastAsked.current) setOverview(answer);
  }, [backend]);

  useEffect(() => {
    const show = () => void renew().catch(() => undefined);
    // A file moves many times a second, so it does not renew everything else.
    const showFile = (file: FileRow) =>
      setOverview((now) => now && { ...now, files: withFile(now.files, file) });
    const listening = [backend.onOverviewChanged(show), backend.onFileChanged(showFile)];
    show();
    return () => {
      listening.forEach((stop) => void stop.then((unsubscribe) => unsubscribe()));
    };
  }, [backend, renew]);

  return { overview, renew };
}

/** The list with this file in its new state. */
export function withFile(files: FileRow[], file: FileRow): FileRow[] {
  return files.some((known) => known.id === file.id)
    ? files.map((known) => (known.id === file.id ? file : known))
    : [...files, file];
}
