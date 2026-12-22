// Checks that everything can be read, whatever colours a company picks.
//
//   node docs/design/check/contrast.js
//
// It tries the example companies and hundreds of random main colours, each with every kind of frame,
// in light and in dark mode. Text needs a contrast of 4.5 to 1, icons and switches 3 to 1 (WCAG AA).

const fs = require("fs");
const path = require("path");

const source = (name) => fs.readFileSync(path.join(__dirname, "../src", name), "utf8");
const { COMPANIES, brandOf, colorsOf, ratio } = new Function(
  source("logos.js") + source("brand.js") + "return { COMPANIES, brandOf, colorsOf, ratio };",
)();

// Each role with the grounds it is used on. Names that start with "f." belong to the frame.
const TEXT = {
  ink: ["sheet", "group", "button", "page", "card"],
  muted: ["sheet", "group", "card"],
  pageMuted: ["page"],
  link: ["sheet", "group", "card"],
  danger: ["sheet", "group", "button", "card"],
  onFill: ["fill"],
  onLive: ["live"],
  "f.ink": ["f.bg", "f.picked"],
  "f.muted": ["f.bg", "f.picked"],
  "f.link": ["f.bg", "f.picked"],
  "f.fieldInk": ["f.field"],
  "f.fieldMuted": ["f.field"],
  "f.onMain": ["f.main"],
  "f.onLive": ["f.live"],
};
const SHAPES = {
  lit: ["sheet", "group", "card"],
  onLit: ["lit"],
  track: ["group"],
  "f.lit": ["f.bg", "f.picked"],
  "f.onLit": ["f.lit"],
};

// The same "random" colours in every run, so that a problem can be repeated.
let seed = 11;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const randomColor = () =>
  "#" +
  [0, 0, 0]
    .map(() =>
      Math.floor(random() * 256)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("");

const brands = Object.keys(COMPANIES).map((brand) => ({ brand }));
for (let i = 0; i < 300; i++) {
  const color = randomColor();
  for (const frame of ["light", "grey", "color", randomColor()]) brands.push({ color, frame });
}

const colorOf = (colors, role) => role.split(".").reduce((part, key) => part[key], colors);
let problems = 0;
let lowest = Infinity;
for (const dark of [false, true]) {
  for (const brand of brands) {
    const colors = colorsOf(brandOf(brand), dark);
    for (const [roles, need] of [
      [TEXT, 4.5],
      [SHAPES, 3],
    ]) {
      for (const [role, grounds] of Object.entries(roles)) {
        for (const ground of grounds) {
          const contrast = ratio(colorOf(colors, role), colorOf(colors, ground));
          if (need === 4.5) lowest = Math.min(lowest, contrast);
          if (contrast >= need) continue;
          problems += 1;
          if (problems <= 20) {
            const mode = dark ? "dark" : "light";
            console.log(
              `${role} on ${ground}: ${contrast.toFixed(2)}, needs ${need}`,
              mode,
              JSON.stringify(brand),
            );
          }
        }
      }
    }
  }
}
console.log(
  `contrast: ${brands.length} brands, light and dark, lowest text contrast ${lowest.toFixed(2)}, ` +
    (problems ? `${problems} problems` : "no problems"),
);
process.exitCode = problems ? 1 : 0;
