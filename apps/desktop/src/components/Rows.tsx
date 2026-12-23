import { useId, type ReactNode } from "react";

/** Rows that belong together: one soft block, with a small gap instead of a line. */
export function Group({ children }: { children: ReactNode }) {
  return <div className="group">{children}</div>;
}

export function Value({ children }: { children: ReactNode }) {
  return <p className="value">{children}</p>;
}

interface RowProps {
  title: ReactNode;
  hint?: ReactNode;
  picture?: ReactNode;
  /** One line that says why something did not work. */
  problem?: string | null | undefined;
  /** The least height. The text can make it higher. */
  height?: number;
  /** Its value and its control, on the right. */
  children?: ReactNode;
}

/** One line of a group: what it is on the left, its value and control on the right. */
export function Row({ title, hint, picture, problem, height, children }: RowProps) {
  return (
    <div className="row" style={{ minHeight: height }}>
      {picture}
      <div className="row__label">
        <p>{title}</p>
        {hint && <p className="hint">{hint}</p>}
        <Problem text={problem} />
      </div>
      {children && <div className="row__side">{children}</div>}
    </div>
  );
}

export function Problem({ text }: { text: string | null | undefined }) {
  if (!text) return null;
  return (
    <p className="problem" role="alert">
      {text}
    </p>
  );
}

interface SectionProps {
  title: string;
  /** Something small beside the title. */
  link?: ReactNode;
  children: ReactNode;
}

export function Section({ title, link, children }: SectionProps) {
  const id = useId();
  return (
    <section aria-labelledby={id}>
      <div className="section__head">
        <h2 id={id}>{title}</h2>
        {link}
      </div>
      {children}
    </section>
  );
}
