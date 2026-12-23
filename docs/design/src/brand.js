// The brand of a company, and every colour that follows from it.
//
// Only the name is required. Everything else has a default:
//   color     the main colour: buttons, switches, links and the small device screens
//   frame     the title bar and the device list: "light" (a tint of the main colour), "grey",
//             "color" (the main colour itself), or any other colour
//   corner    how round things are, 0 to 16
//   font      the text font; without one, each system uses its own
//   headFont  the heading font; without one, the text font
//   mark      a one-colour symbol on a 32 by 32 grid, shown beside the name and in the tray
//   wide      a wide logo that replaces the symbol and the name
//   help      one line that tells people where to get help
//   privacy   the address of the privacy policy
//   can       what this app is for: "both", "connect" (only to others) or "help" (only get help)

const SYSTEM_FONT =
  "'Segoe UI Variable Text', 'Segoe UI', -apple-system, BlinkMacSystemFont, 'Adwaita Sans', " +
  "Cantarell, system-ui, sans-serif";
const font = (name, fallback = "sans-serif") => `'${name}', ${fallback}`;

// CrossDesk itself, and five invented companies that differ as much as possible.
const COMPANIES = {
  CrossDesk: {
    color: "#00616E",
    mark: "M3 6h17v4H12v10H3z M14 12h15v14H14z",
  },
  "Oakfen Health": {
    color: "#0B6FB8",
    corner: 12,
    font: font("Figtree"),
    help: "IT help desk, ext. 4410",
    privacy: "oakfen.example/privacy",
    mark: "M16 2a14 14 0 1 0 0 28a14 14 0 0 0 0-28z M13.500 8h5v5.500H24v5h-5.500V24h-5v-5.500H8v-5h5.500z",
  },
  "Fennick Logistics": {
    color: "#F06A1D",
    frame: "#1E2B33",
    corner: 2,
    font: font("Barlow"),
    headFont: font("Barlow Condensed"),
    help: "Depot IT, 0113 496 0021",
    mark: "M2 6h9l8 10l-8 10H2l8-10z M15 6h8l8 10l-8 10h-8l8-10z",
  },
  "Quillmoor College": {
    color: "#7A1D3C",
    frame: "color",
    corner: 4,
    font: font("Source Sans 3"),
    headFont: font("Source Serif 4", "serif"),
    help: "IT desk, Library ground floor",
    mark: "M4 3h24v14c0 7-5 10-12 13C9 27 4 24 4 17z M8 7v10c0 4 2.500 6 6.500 8V7z",
  },
  "Marrow & Tide Architects": {
    color: "#1C1C1C",
    frame: "grey",
    corner: 0,
    font: font("Archivo"),
    wide: LOGOS.marrow,
  },
  "Solenne Municipal Water and Energy Services": {
    color: "#B9D531",
    frame: "light",
    corner: 16,
    font: font("Lexend"),
    help: "Service line, 24 hours a day: 0800 496 0137",
    wide: LOGOS.solenne,
  },
};

// The brand for the given values. A single value, such as { color }, replaces the company's own.
const brandOf = (props) => {
  const company = COMPANIES[props.brand] || COMPANIES.CrossDesk;
  const pick = (key, fallback) => props[key] ?? company[key] ?? fallback;
  const corner = pick("corner", 6);
  const text = pick("font", SYSTEM_FONT);
  const wide = props.wide === undefined ? company.wide : props.wide;
  return {
    company: props.company ?? (COMPANIES[props.brand] ? props.brand : "CrossDesk"),
    color: pick("color", COMPANIES.CrossDesk.color),
    frame: pick("frame", "light"),
    corner: corner + "px", // buttons, fields and rows of a list
    outer: Math.round(corner * 1.5) + "px", // groups, menus and dialogs
    font: text,
    headFont: pick("headFont", text),
    mark: wide ? "" : pick("mark", ""),
    wide: wide || null,
    plain: !wide,
    help: pick("help", ""),
    privacy: pick("privacy", ""),
    can: pick("can", "both"),
  };
};

// ---------------------------------------------------------------- colour arithmetic

const LIVE = "#FFB21A"; // amber: someone is connected. The same in every brand.
const CLOSE = "#C42B1C"; // the red that Windows has for closing a window. The same in every brand.
const INK = "#1f1f1f";
const WHITE = "#ffffff";
const BLACK = "#000000";

const channels = (hex) => [1, 3, 5].map((start) => parseInt(hex.slice(start, start + 2), 16));
const toHex = (values) =>
  "#" + values.map((value) => Math.round(value).toString(16).padStart(2, "0")).join("");

// How bright a colour is, and how well two colours can be told apart (WCAG contrast ratio).
const brightness = (hex) => {
  const [r, g, b] = channels(hex)
    .map((value) => value / 255)
    .map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (one, two) => {
  const [low, high] = [brightness(one), brightness(two)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
};

// A mixture of two colours: 0 is all of the first, 1 is all of the second.
const mix = (one, two, amount) => {
  const second = channels(two);
  return toHex(channels(one).map((value, i) => value * (1 - amount) + second[i] * amount));
};

// The colour, moved towards black or white until it can be read on its ground.
const readable = (color, ground, need = 4.6) => {
  const end = brightness(ground) > 0.3 ? BLACK : WHITE;
  let result = color;
  for (let amount = 0.05; ratio(result, ground) < need && amount <= 1; amount += 0.05) {
    result = mix(color, end, amount);
  }
  return result;
};

// White text where it can be read, else near-black, else pure black: one of them always works.
const inkOn = (ground) =>
  ratio(WHITE, ground) >= 4.5 ? WHITE : ratio(INK, ground) >= 4.5 ? INK : BLACK;

// Quieter text: as soft as it may be while it can still be read on every ground given.
const soften = (ink, grounds, most, need = 4.6) => {
  let amount = most;
  while (
    amount > 0 &&
    grounds.some((ground) => ratio(mix(ink, grounds[0], amount), ground) < need)
  ) {
    amount -= 0.03;
  }
  return mix(ink, grounds[0], Math.max(amount, 0));
};

// Hue (0 to 360), saturation and lightness (0 to 1).
const toHsl = (hex) => {
  const [r, g, b] = channels(hex).map((value) => value / 255);
  const high = Math.max(r, g, b);
  const low = Math.min(r, g, b);
  const range = high - low;
  const lightness = (high + low) / 2;
  if (!range) return { hue: 0, saturation: 0, lightness };
  const sector =
    high === r ? ((g - b) / range + 6) % 6 : high === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { hue: sector * 60, saturation: range / (1 - Math.abs(2 * lightness - 1)), lightness };
};
const fromHsl = ({ hue, saturation, lightness }) => {
  const reach = saturation * Math.min(lightness, 1 - lightness);
  const channel = (offset) => {
    const place = (offset + hue / 30) % 12;
    return (lightness - reach * Math.max(-1, Math.min(place - 3, 9 - place, 1))) * 255;
  };
  return toHex([0, 8, 4].map(channel));
};

// For dark mode: the same hue, a little calmer and light enough to be read on the dark ground.
const lift = (color, ground, need) => {
  if (ratio(color, ground) >= need) return color;
  const hsl = toHsl(color);
  hsl.saturation *= 0.6;
  while (ratio(fromHsl(hsl), ground) < need && hsl.lightness < 0.98) hsl.lightness += 0.02;
  return fromHsl(hsl);
};

// Orange, gold and yellow could be mistaken for "someone is connected".
const looksLikeLive = (color) => {
  const values = channels(color);
  const colourful = Math.max(...values) - Math.min(...values) >= 24;
  return colourful && Math.abs(toHsl(color).hue - toHsl(LIVE).hue) < 28;
};

// ---------------------------------------------------------------- colours by role

// The frame: title bar and device list. It can be any colour, so its text and icons adapt.
const frameColors = (bg, screens, main, dark) => {
  const pale = dark || ratio(INK, bg) >= 9;
  const ink = dark ? "#e8e9ea" : inkOn(bg);
  const lighter = mix(bg, ink, !dark && !pale ? 0.15 : ratio(INK, bg) >= 9 ? 0.08 : 0.15);
  const darker = mix(bg, ink === WHITE ? BLACK : WHITE, 0.22);
  const picked = dark || ratio(ink, lighter) >= 6 ? lighter : darker;
  const field = dark ? mix(bg, ink, 0.09) : WHITE;
  const fieldInk = dark ? ink : INK;
  const lit = pale ? readable(screens, picked, 3.1) : ink;
  const amberShows = ratio(LIVE, bg) >= 1.45;
  return {
    pale,
    bg,
    ink,
    picked, // the selected row
    muted: soften(ink, [bg, picked], ratio(INK, bg) >= 9 ? 0.3 : 0.4),
    field, // the search field, and quiet buttons
    fieldInk,
    fieldMuted: soften(fieldInk, [field], 0.32),
    link: pale ? readable(main, picked) : ink, // the logo
    main: pale ? main : ink, // the strong button
    onMain: pale ? inkOn(main) : ink === WHITE ? INK : WHITE,
    lit, // a device that is on the network
    onLit: pale ? inkOn(lit) : bg,
    unlit: mix(ink, bg, pale ? 0.6 : 0.5), // a device that is not seen now
    onUnlit: bg,
    live: amberShows ? LIVE : INK, // a person who is connected
    onLive: amberShows ? INK : LIVE,
    close: CLOSE, // the button that closes the window, under the pointer
    onClose: WHITE,
  };
};

// Every colour the screens use, worked out from the brand and checked for contrast.
const colorsOf = (brand, dark) => {
  const tint = mix(brand.color, "#808080", 0.68);
  const ground = dark ? mix("#17181a", tint, 0.07) : mix(WHITE, tint, 0.12);
  const sheet = dark ? mix("#232527", tint, 0.07) : WHITE;
  const group = dark ? mix(sheet, WHITE, 0.05) : mix(WHITE, tint, 0.075);
  const ink = dark ? "#e8e9ea" : INK;
  const hardest = dark ? group : mix(group, ink, 0.04); // the ground with the least contrast

  const fill = dark ? lift(brand.color, sheet, 4.5) : brand.color;
  // A company colour close to amber gets another shade for its device screens, so that
  // "connected" still stands apart.
  const screens = !looksLikeLive(brand.color) ? fill : dark ? "#d3d7d9" : mix(fill, BLACK, 0.3);
  const lit = readable(screens, hardest, 3.1);

  let frame = { light: ground, grey: dark ? "#1a1b1c" : "#ececed", color: brand.color }[
    brand.frame
  ];
  frame ??= brand.frame;
  while (dark && brightness(frame) > 0.018) frame = mix(frame, BLACK, 0.12);
  const f = frameColors(frame, screens, fill, dark);
  const page = f.pale ? f.bg : ground;

  return {
    dark,
    scheme: dark ? "dark" : "light",
    sheet, // the page of a computer, menus and dialogs
    group, // rows that belong together
    page, // the page of a phone: like the frame, but light when the frame is dark
    pageMuted: soften(ink, [page], 0.32), // quieter text on it
    card: dark ? group : sheet, // rows that belong together on it
    ink,
    muted: soften(ink, [sheet, group, ground], 0.32),
    link: readable(fill, hardest),
    fill, // the strong button
    onFill: inkOn(fill),
    button: mix(sheet, ink, dark ? 0.15 : 0.1), // quiet buttons
    danger: dark ? "#ffb4ab" : "#b3261e", // removing something, and problems
    lit,
    onLit: inkOn(lit),
    unlit: mix(ink, sheet, 0.6),
    onUnlit: sheet,
    live: LIVE,
    onLive: INK,
    rest: mix(sheet, ink, 0.12), // empty days and empty progress bars
    track: dark ? "#8f9497" : "#7f8487", // a switch that is off
    knob: sheet,
    f,
  };
};
