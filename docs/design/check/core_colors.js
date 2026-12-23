// Keeps the colours of the apps and of this design the same.
//
//   node docs/design/check/core_colors.js          is the list below still right?
//   node docs/design/check/core_colors.js --write  write it again after a change in src/brand.js
//
// The list has one line for each brand of contrast.js, light and dark: main colour, frame, mode, and
// a checksum of all its colours. The test colors.rs in the core works out the same colours.

const fs = require("fs");
const path = require("path");
const { brands, brandOf, colorsOf } = require("./brands.js");

const LIST = path.join(__dirname, "../../../crates/cdrp-presentation/tests/colors.txt");
// The order of the checksum. The test uses the same.
const ROLES = [
  ...["sheet", "group", "page", "pageMuted", "card", "ink", "muted", "link", "fill", "onFill"],
  ...["button", "danger", "lit", "onLit", "unlit", "onUnlit", "live", "onLive", "rest", "track"],
  "knob",
];
const FRAME_ROLES = [
  ...["bg", "ink", "picked", "muted", "field", "fieldInk", "fieldMuted", "link", "main"],
  ...["onMain", "lit", "onLit", "unlit", "onUnlit", "live", "onLive", "close", "onClose"],
];

// FNV-1a, 32 bits
const checksum = (text) => {
  let hash = 0x811c9dc5;
  for (const letter of text) hash = Math.imul(hash ^ letter.charCodeAt(0), 0x01000193) >>> 0;
  return hash.toString(16).padStart(8, "0");
};

const lines = brands.flatMap((props) => {
  const brand = brandOf(props);
  return [false, true].map((dark) => {
    const colors = colorsOf(brand, dark);
    const all = [
      ...ROLES.map((role) => colors[role]),
      ...FRAME_ROLES.map((role) => colors.f[role]),
    ];
    const mode = dark ? "dark" : "light";
    return [brand.color, brand.frame, mode, checksum(all.join(" ").toLowerCase())].join(" ");
  });
});
const list = lines.join("\n") + "\n";

if (process.argv.includes("--write")) fs.writeFileSync(LIST, list);
const same = fs.existsSync(LIST) && fs.readFileSync(LIST, "utf8") === list;
console.log(
  same
    ? `core colours: ${lines.length} sets, no problems`
    : "core colours: src/brand.js has changed. Change roles.rs in the core too, then use --write",
);
process.exitCode = same ? 0 : 1;
