// The notice for the last person who came, by the number of people who are connected.
const NOTICES = {
  0: { title: "COMPANY is running", text: "It started when you signed in. Open it from the tray." },
  1: {
    title: "Ana’s laptop is connected",
    text: "It can use the mouse and keyboard, and hear this computer.",
  },
  2: { title: "Front desk PC is connected", text: "It can only watch." },
  3: { title: "Priya’s Pixel is connected", text: "It can watch and hear." },
  4: {
    title: "Home office is connected",
    text: "It can use the mouse and keyboard, and hear this computer.",
  },
};

class Component extends DCLogic {
  constructor(props) {
    super(props);
    this.state = { gone: [], rights: {} };
  }

  renderVals() {
    const { props, state } = this;
    const people = props.stopped ? 0 : (props.people ?? 1);
    const b = brandOf(props);
    const c = colorsOf(b, props.dark ?? false);
    const guests = connectedRows(
      GUESTS.slice(0, people),
      DEVICES,
      state,
      (change) => this.setState(change),
      c,
      {},
    );
    const notice = NOTICES[guests.length];
    return {
      b,
      c,
      guests,
      live: guests.length > 0,
      idle: guests.length === 0,
      noMark: !b.mark,
      several: guests.length > 1,
      crowd: { ...picture("", "live", c, 22), n: String(guests.length) },
      plain: { lamp: "#333333", glow: "none", px: "20px", n: "" },
      endAll: () => this.setState({ gone: GUESTS.map((guest) => guest.id) }),
      notice: { title: notice.title.replace("COMPANY", b.company), text: notice.text },
      lasting: this.lasting(guests, b.company),
    };
  }

  // A phone keeps one notice as long as others can reach it, and says so when that ends by itself.
  lasting(guests, company) {
    if (this.props.stopped)
      return {
        title: "Nobody can connect any more",
        text: `Android stopped sharing this screen. Open ${company} to turn it on again.`,
        action: "",
        act: () => {},
      };
    if (!guests.length)
      return {
        title: "Others can reach this phone",
        text: `Open ${company} to change who can connect.`,
        action: "Turn off",
        act: () => {},
      };
    if (guests.length === 1)
      return {
        title: guests[0].name + " is connected",
        text: guests[0].controls ? "It can tap, type and hear." : "It can only watch.",
        action: "End session",
        act: guests[0].end,
      };
    return {
      title: guests.length + " connected",
      text: crowdText(guests),
      action: "End all",
      act: () => this.setState({ gone: GUESTS.map((guest) => guest.id) }),
    };
  }
}
