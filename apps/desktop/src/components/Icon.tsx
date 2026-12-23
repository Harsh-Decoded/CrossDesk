/** Line drawings on a grid of 20 by 20, the same as in docs/design/src/parts.py. */
const ICONS = {
  back: "M13.5 4.5L7 10l6.5 5.5z",
  clipboard: "M7 4H4.5v13h11V4H13M7 2.8h6v2.7H7zM7.2 11l2 2l3.6-3.8",
  down: "M5 8l5 5l5-5",
  eye: "M2 10c2-3.7 4.7-5.5 8-5.5s6 1.8 8 5.5c-2 3.7-4.7 5.5-8 5.5S4 13.7 2 10zM10 7.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z",
  file: "M4.5 2.5h7l4 4v11h-11zM10 14.5V9.5M7.8 11.5L10 9.3l2.2 2.2",
  full: "M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4",
  help: "M10 2.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 0 0 0-15zM7.8 8a2.2 2.2 0 1 1 3.3 1.9c-.8.5-1.1.9-1.1 1.7M10 14h.01",
  home: "M10 4a6 6 0 1 0 0 12a6 6 0 0 0 0-12z",
  keys: "M2 5.5h16v9H2zM5.5 8.7h.01M8.5 8.7h.01M11.5 8.7h.01M14.5 8.7h.01M6.5 11.7h7",
  left: "M12 5l-5 5l5 5",
  phone: "M6 2.5h8v15H6zM9 15h2",
  pin: "M7 3h6l-1 5l2.5 3h-9L8 8zM10 11v6",
  recent: "M4.5 4.5h11v11h-11z",
  search: "M8.7 3.5a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 0 0 0-10.4zM12.6 12.6l4 4",
  sliders:
    "M3 6h7M15.5 6h1.5M3 14h1.5M10 14h7M13 3.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5zM7 11.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z",
  small: "M7 3v4H3M17 7h-4V3M13 17v-4h4M3 13h4v4",
  sound: "M3 7.7v4.6h3l4 3.5V4.2l-4 3.5zM12.8 7.6a3.4 3.4 0 0 1 0 4.8M15.2 5.2a6.8 6.8 0 0 1 0 9.6",
  "sound-off": "M3 7.7v4.6h3l4 3.5V4.2l-4 3.5zM13 8l4 4M17 8l-4 4",
  tick: "M4.5 10.5l3.5 3.5l7.5-8",
  update: "M10 3v9M6.5 8.8l3.5 3.5l3.5-3.5M4 16.5h12",
  view: "M2.5 4h15v10h-15zM7 17h6",
  warning: "M10 2.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 0 0 0-15zM10 6v5M10 13.8h.01",
};

export type IconName = keyof typeof ICONS;

interface IconProps {
  name: IconName;
  size?: number;
  stroke?: number;
  className?: string;
}

export function Icon({ name, size = 18, stroke = 1.5, className = "" }: IconProps) {
  return (
    <svg
      className={`icon ${className}`}
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth={stroke}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={ICONS[name]} />
    </svg>
  );
}
