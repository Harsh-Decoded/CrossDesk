const fontName = (family) => (family === SYSTEM_FONT ? "system" : family.split("'")[1]);
const COMPANY_FONTS = Object.values(COMPANIES).flatMap((company) => [
  company.font,
  company.headFont,
]);
const BRAND_FONTS = [
  { id: SYSTEM_FONT, label: "Each system’s own" },
  ...[...new Set(COMPANY_FONTS)].filter(Boolean).map((id) => ({ id, label: fontName(id) })),
];
const FRAMES = [
  { id: "light", label: "Light tint" },
  { id: "grey", label: "Grey" },
  { id: "color", label: "Main colour" },
  { id: "own", label: "Another colour" },
];
const ROLES = [
  { id: "both", label: "Do everything" },
  { id: "connect", label: "Only connect to others" },
  { id: "help", label: "Only get help" },
];
const OWN_VALUES = [
  ...["company", "color", "frame", "corner", "font", "headFont", "mark", "wide"],
  ...["help", "privacy", "can"],
];
const LOGO_LIST = [
  ...Object.entries(COMPANIES)
    .filter(([, company]) => company.mark || company.wide)
    .map(([name, { mark = "", wide = null }]) => ({
      label: "Logo of " + name,
      file: name.toLowerCase().match(/[a-z0-9]+/)[0] + ".svg",
      mark,
      wide,
      none: false,
      d: wide ? wide.d : mark,
      box: wide ? wide.box : "0 0 32 32",
    })),
  { label: "No logo", mark: "", wide: null, none: true, d: "", box: "" },
];

class Component extends DCLogic {
  constructor(props) {
    super(props);
    this.state = this.example(props.brand ?? "Fennick Logistics");
  }

  // Starts again from one of the example companies: every own value goes.
  example(brand) {
    const cleared = Object.fromEntries(OWN_VALUES.map((key) => [key, undefined]));
    return { ...cleared, brand, copied: false };
  }

  renderVals() {
    const { state } = this;
    const set = (change) => this.setState({ copied: false, ...change });
    const typed = (key) => (event) => set({ [key]: event.target.value });

    const b = brandOf(state);
    const c = colorsOf(b, false);
    const k = colorsOf(brandOf({ color: "#6f7477", frame: "grey" }), false); // this page itself
    const corner = parseInt(b.corner, 10);
    const ownFrame = !["light", "grey", "color"].includes(b.frame);
    const logo = LOGO_LIST.find((l) => l.d === (b.wide ? b.wide.d : b.mark));
    const lowest = Math.min(
      ratio(c.onFill, c.fill),
      ratio(c.f.ink, c.f.bg),
      ratio(c.f.muted, c.f.picked),
      ratio(c.link, c.group),
      ratio(c.muted, c.group),
    );

    return {
      yes: true,
      one: 1,
      tall: 740,
      b,
      k: { ...k, card: k.sheet },
      brand: state.brand,
      cornerValue: corner,
      night: state.night ?? false,
      flipNight: () => this.setState({ night: !state.night }),
      checked: `Checked: every text on these colours can be read, lowest contrast ${lowest.toFixed(1)} to 1.`,

      examples: Object.keys(COMPANIES).map((name) => {
        const brand = brandOf({ brand: name });
        return {
          label: name,
          color: brand.color,
          frame: colorsOf(brand, false).f.bg,
          on: state.brand === name,
          bg: state.brand === name ? k.f.picked : "transparent",
          pick: () => this.setState(this.example(name)),
        };
      }),
      logos: LOGO_LIST.map((l) => ({
        ...l,
        on: l === logo,
        bg: l === logo ? k.button : "transparent",
        pick: () => set({ mark: l.mark, wide: l.wide }),
      })),

      setCompany: typed("company"),
      setColor: typed("color"),
      setCorner: (event) => set({ corner: Number(event.target.value) }),
      setHead: typed("headFont"),
      setFont: (event) => {
        const text = event.target.value;
        set({ font: text, headFont: b.headFont === b.font ? text : b.headFont });
      },
      setHelp: typed("help"),
      setPrivacy: typed("privacy"),
      setCan: typed("can"),
      fonts: BRAND_FONTS,
      roles: ROLES,
      frames: FRAMES,
      ownFrame,
      frameKind: ownFrame ? "own" : b.frame,
      frameColor: ownFrame ? b.frame : c.f.bg,
      setFrameColor: typed("frame"),
      setFrame: (event) => {
        const kind = event.target.value;
        set({ frame: kind === "own" ? c.f.bg : kind });
      },

      file: this.brandFile(b, corner, logo.file),
      copyLabel: state.copied ? "Copied" : "Copy",
      copy: () => this.setState({ copied: true }),
    };
  }

  // The brand file. A value that is the same as the default is left out.
  brandFile(b, corner, logo) {
    const color = (value) => (value.startsWith("#") ? value.toUpperCase() : value);
    const file = {
      name: b.company,
      logo,
      color: b.color !== COMPANIES.CrossDesk.color ? color(b.color) : undefined,
      frame: b.frame !== "light" ? color(b.frame) : undefined,
      corners: corner !== 6 ? corner : undefined,
      font: b.font !== SYSTEM_FONT ? fontName(b.font) : undefined,
      headingFont: b.headFont !== b.font ? fontName(b.headFont) : undefined,
      help: b.help || undefined,
      privacy: b.privacy || undefined,
      can: b.can !== "both" ? b.can : undefined,
    };
    return JSON.stringify(file, null, 2);
  }
}
