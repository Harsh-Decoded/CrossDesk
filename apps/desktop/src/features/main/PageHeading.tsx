import type { ReactNode } from "react";

import { Icon } from "../../components/Icon";

interface PageHeadingProps {
  title: string;
  about: string;
  picture?: ReactNode;
  /** Buttons on the right. */
  children?: ReactNode;
}

/** The title takes the keyboard only from code, see `useTitleFocus`. */
export function PageHeading({ title, about, picture, children }: PageHeadingProps) {
  return (
    <div className="page-heading">
      {picture}
      <div className="page-heading__text">
        <h1 className="title" tabIndex={-1}>
          {title}
        </h1>
        <p className="muted">{about}</p>
      </div>
      {children}
    </div>
  );
}

export function BackButton({ onClick }: { onClick: () => void }) {
  return (
    <button
      type="button"
      className="back-button"
      aria-label="Back to this computer"
      onClick={onClick}
    >
      <Icon name="left" size={20} />
    </button>
  );
}
