// A small stand-in for the program that shows the canvas: just enough to draw our screens in a
// plain browser. It is not the real thing, so look at the canvas itself before you call work done.
//
// The page must set window.__FILES = { "Main.dc.html": "…" } and call window.__start(file, values).

(() => {
  const SVG = "http://www.w3.org/2000/svg";
  const UNCLOSED = /<(input|img|br|hr|link|meta)\b((?:"[^"]*"|'[^']*'|[^>"'])*?)\/?>/g;
  const ON_OFF = ["disabled", "selected", "readonly", "open", "hidden"];
  const problems = (window.__problems = []);

  class DCLogic {
    constructor(props) {
      this.props = props || {};
      this.state = {};
    }
    setState(change) {
      this.state = { ...this.state, ...change };
      this.draw();
    }
  }

  // ---- reading a file: its fonts, its HTML and its script
  const loaded = {};
  const load = (file) => {
    if (loaded[file]) return loaded[file];
    const text = window.__FILES[file];
    if (!text) throw new Error("missing file " + file);
    const [, content] = text.match(/<x-dc>([\s\S]*)<\/x-dc>/);
    const [, head = ""] = content.match(/<helmet>([\s\S]*?)<\/helmet>/) || [];
    const html = content
      .replace(/<helmet>[\s\S]*?<\/helmet>/, "")
      .replace(UNCLOSED, "<$1$2/>")
      .replaceAll("&nbsp;", " ");
    const xml = new DOMParser().parseFromString(`<root>${html}</root>`, "application/xml");
    const mistake = xml.querySelector("parsererror");
    if (mistake) throw new Error(`${file}: ${mistake.textContent.slice(0, 300)}`);
    const [, script] = text.match(/<script type="text\/x-dc"[^>]*>([\s\S]*?)<\/script>/);
    const Component = new Function("DCLogic", script + "\nreturn Component;")(DCLogic);
    return (loaded[file] = { head, root: xml.documentElement, Component });
  };

  // ---- filling the {{ gaps }}
  const lookUp = (path, values) => {
    if (path === "true") return true;
    if (path === "false") return false;
    const found = path.split(".").reduce((part, key) => part?.[key], values);
    if (found === undefined) problems.push(path);
    return found;
  };
  const valueOf = (text, values) => {
    const alone = text.match(/^\s*\{\{([^}]+)\}\}\s*$/);
    if (alone) return lookUp(alone[1].trim(), values);
    return text.replace(/\{\{([^}]+)\}\}/g, (_, path) => lookUp(path.trim(), values) ?? "");
  };

  // ---- drawing
  const draw = (node, values, parent, owner, place) => {
    const children = (inside, more = values, where = place) =>
      [...node.childNodes].forEach((child, i) => draw(child, more, inside, owner, `${where}/${i}`));

    if (node.nodeType === Node.TEXT_NODE) {
      parent.append(String(valueOf(node.nodeValue, values) ?? ""));
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const attribute = (name) => valueOf(node.getAttribute(name) ?? "", values);

    if (node.tagName === "sc-if") {
      if (attribute("value")) children(parent);
      return;
    }
    if (node.tagName === "sc-for") {
      (attribute("list") || []).forEach((item, i) =>
        children(parent, { ...values, [node.getAttribute("as")]: item }, `${place}/${i}`),
      );
      return;
    }
    if (node.tagName === "dc-import") {
      const props = {};
      for (const { name, value } of node.attributes) {
        if (["name", "hint-size"].includes(name)) continue;
        const key = name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
        props[key] = valueOf(value, values);
      }
      const holder = document.createElement("div");
      holder.style.display = "contents";
      parent.append(holder);
      show(node.getAttribute("name") + ".dc.html", props, holder, owner, place);
      return;
    }

    const isSvg = node.tagName === "svg" || parent.namespaceURI === SVG;
    const element = isSvg
      ? document.createElementNS(SVG, node.tagName)
      : document.createElement(node.tagName);
    for (const { name, value: text } of node.attributes) {
      const value = valueOf(text, values);
      if (/^on[A-Z]/.test(name)) {
        const typing = element.tagName === "INPUT" && element.type !== "checkbox";
        const event = name === "onChange" && typing ? "input" : name.slice(2).toLowerCase();
        if (value) element.addEventListener(event, value);
      } else if (name === "checked") {
        element.checked = !!value;
      } else if (ON_OFF.includes(name)) {
        if (value) element.setAttribute(name, "");
      } else if (value != null) {
        element.setAttribute(name, value);
      }
    }
    parent.append(element);
    children(element);
    if (element.tagName === "SELECT") element.value = attribute("value");
  };

  const show = (file, props, holder, owner, place) => {
    const { root, Component } = load(file);
    owner.parts ??= {};
    const part = (owner.parts[place] ??= new Component(props));
    part.props = props;
    part.draw = () => {
      // Every drawing makes new elements, so the focus goes back to where it was.
      const targets = () => [...holder.querySelectorAll("button, a, select, input")];
      const focused = targets().indexOf(document.activeElement);
      const caret = document.activeElement?.selectionStart;
      holder.replaceChildren();
      const values = part.renderVals();
      [...root.childNodes].forEach((node, i) => draw(node, values, holder, part, String(i)));
      const again = targets()[focused];
      again?.focus();
      if (caret != null) again?.setSelectionRange?.(caret, caret);
    };
    part.draw();
  };

  window.__start = (file, props) => {
    const fonts = document.createElement("template");
    fonts.innerHTML = load(file).head;
    document.head.append(fonts.content);
    show(file, props, document.getElementById("app"), {}, "start");
  };
})();
