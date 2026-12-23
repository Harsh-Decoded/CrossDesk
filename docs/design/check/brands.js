// The brands that the colour checks use: the example companies and hundreds of random main colours,
// each with every kind of frame. 1,206 in all.

const fs = require("fs");
const path = require("path");

const source = (name) => fs.readFileSync(path.join(__dirname, "../src", name), "utf8");
const { COMPANIES, brandOf, colorsOf, ratio } = new Function(
  source("logos.js") + source("brand.js") + "return { COMPANIES, brandOf, colorsOf, ratio };",
)();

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

module.exports = { brands, brandOf, colorsOf, ratio };
