import type { LogoPicture } from "../api/types";
import { useStart } from "../look";

function Logo({ logo, label }: { logo: LogoPicture; label?: string }) {
  return (
    <svg
      className={logo.isWide ? "company__logo" : "company__symbol"}
      viewBox={`0 0 ${logo.width} ${logo.height}`}
      preserveAspectRatio="xMinYMid meet"
      {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}
    >
      {logo.paths.map((path) => (
        <path key={path.data} d={path.data} fillRule={path.evenOdd ? "evenodd" : "nonzero"} />
      ))}
    </svg>
  );
}

/** The company in the frame: its symbol with its name, or a wide logo by itself. */
export function Company() {
  const { look } = useStart();
  if (look.logo?.isWide) return <Logo logo={look.logo} label={look.company} />;
  return (
    <>
      {look.logo && <Logo logo={look.logo} />}
      <p className="company__name">{look.company}</p>
    </>
  );
}
