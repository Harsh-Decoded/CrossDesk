import { act, render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { vi } from "vitest";

import { BackendContext } from "../api";
import { createSampleCore, type SampleOptions } from "../api/sampleBackend";
import type { FileRow, Overview, SessionNews } from "../api/types";
import { StartContext } from "../look";

/** Shows a page on top of the samples. Every question to the core can be checked afterwards. */
export async function renderPage(page: ReactNode, options: SampleOptions = {}) {
  const core = createSampleCore(options);
  const { backend } = core;
  Object.keys(backend).forEach((name) => vi.spyOn(backend, name as keyof typeof backend));
  const start = await backend.getStart();
  const user = userEvent.setup();
  await act(async () => {
    render(
      <BackendContext.Provider value={backend}>
        <StartContext.Provider value={start}>{page}</StartContext.Provider>
      </BackendContext.Provider>,
    );
  });
  return {
    backend: vi.mocked(backend),
    user,
    change: (edit: (overview: Overview) => void) => act(async () => core.change(edit)),
    fileMoved: (file: FileRow) => act(async () => core.fileMoved(file)),
    tell: (news: SessionNews) => act(async () => core.tell(news)),
  };
}
