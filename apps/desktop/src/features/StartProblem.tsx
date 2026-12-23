import { Company } from "../components/Company";
import { WindowButtons } from "../components/WindowButtons";

/** The app could not start. This says why, and nothing else works. */
export function StartProblem({ text }: { text: string }) {
  return (
    <div className="window">
      <header className="title-bar" data-tauri-drag-region>
        <div className="title-bar__company" data-tauri-drag-region>
          <Company />
        </div>
        <WindowButtons />
      </header>
      <main className="start-problem">
        <p role="alert">{text}</p>
      </main>
    </div>
  );
}
