"""The page where a company sets its brand and sees the result at once. It keeps a plain grey look
of its own, so that only the preview changes. Its values come from brand_page.js."""

from parts import each, fill, page_file, when

ROW = (
    "display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; "
    "gap: 6px 16px; min-height: 48px; box-sizing: border-box; padding: 8px 12px 8px 16px; "
    "background: {{ k.card }}"
)
CONTROL = (
    "box-sizing: border-box; min-height: 32px; padding: 4px 10px; border: 0; border-radius: 6px; "
    "background: {{ k.button }}; color: {{ k.ink }}; font: inherit"
)
COLOR_BOX = "height: 32px; padding: 0; border: 0; background: none; cursor: pointer"


def row(title, control, hint="", tag="label"):
    note = fill(
        '<span style="display: block; $small; color: {{ k.muted }}">$hint</span>', hint=hint
    )
    return fill(
        '<$tag style="$row_style"><span>$title$note</span>$control</$tag>',
        tag=tag,
        row_style=ROW,
        title=title,
        note=note if hint else "",
        control=control,
    )


def text(value, change):
    return fill(
        '<input type="text" value="{{ $value }}" onChange="{{ $change }}" autocomplete="off" '
        'style="width: 200px; $control">',
        value=value,
        change=change,
        control=CONTROL,
    )


def choice(value, change, options, width=200):
    return fill(
        '<select value="{{ $value }}" onChange="{{ $change }}" style="width: ${width}px; '
        'max-width: 100%; $control">$options</select>',
        value=value,
        change=change,
        width=width,
        control=CONTROL,
        options=each(options, "o", '<option value="{{ o.id }}">{{ o.label }}</option>'),
    )


def examples():
    example = """
      <button type="button" onClick="{{ e.pick }}" aria-pressed="{{ e.on }}" style="display: flex;
        align-items: center; gap: 10px; min-height: 40px; padding: 4px 12px; border: 0;
        border-radius: 6px; background: {{ e.bg }}; color: {{ k.ink }}; font: inherit;
        text-align: left; cursor: pointer">
        <span aria-hidden="true" style="flex: none; width: 18px; height: 18px; border-radius: 4px;
          overflow: hidden; display: flex">
          <span style="flex: 1; background: {{ e.frame }}"></span>
          <span style="flex: 1; background: {{ e.color }}"></span>
        </span>
        <span style="min-width: 0; line-height: 18px">{{ e.label }}</span>
      </button>"""
    return (
        '<div role="group" aria-label="Example companies" style="display: grid; gap: 4px; '
        'grid-template-columns: repeat(auto-fit, minmax(min(168px, 100%), 1fr))">'
        + each("examples", "e", example, count=6)
        + "</div>"
    )


def form():
    logo = """
      <button type="button" onClick="{{ l.pick }}" aria-pressed="{{ l.on }}"
        aria-label="{{ l.label }}" style="min-width: 36px; height: 36px; padding: 0 8px; border: 0;
        border-radius: 6px; background: {{ l.bg }}; display: grid; place-items: center;
        font: inherit; color: {{ k.ink }}; cursor: pointer">$drawing $none</button>"""
    drawing = """
      <svg height="18" viewBox="{{ l.box }}" aria-hidden="true"
        style="height: 18px; max-width: 110px; display: block"><path d="{{ l.d }}"
        fill="{{ k.ink }}" fill-rule="evenodd"></path></svg>"""
    logo = fill(
        logo, drawing=when("l.d", drawing, shown=True), none=when("l.none", "None", shown=False)
    )
    logos = (
        '<div role="group" aria-label="Logo" style="display: flex; flex-wrap: wrap; gap: 2px">'
        + each("logos", "l", logo, count=6)
        + "</div>"
    )
    main_color = (
        '<input type="color" value="{{ b.color }}" onChange="{{ setColor }}" '
        f'style="width: 72px; {COLOR_BOX}">'
    )
    frame_color = when(
        "ownFrame",
        '<input type="color" aria-label="Frame colour" value="{{ frameColor }}" '
        'onChange="{{ setFrameColor }}" style="width: 40px; ' + COLOR_BOX + '">',
    )
    frame = (
        '<span style="display: flex; align-items: center; gap: 8px">'
        + frame_color
        + choice("frameKind", "setFrame", "frames", 152)
        + "</span>"
    )
    corners = (
        '<input type="range" min="0" max="16" value="{{ cornerValue }}" '
        'onChange="{{ setCorner }}" style="width: 200px; height: 32px; margin: 0; '
        'accent-color: {{ k.ink }}; cursor: pointer">'
    )
    return (
        '<div style="display: flex; flex-direction: column; gap: 2px; border-radius: 9px; '
        'overflow: hidden">'
        + row("Name", text("b.company", "setCompany"))
        + row("Logo", logos, "A symbol with the name, or a wide logo alone", tag="div")
        + row("Main colour", main_color, "Buttons, switches and lit screens")
        + row("Frame", frame, "Title bar and device list")
        + row("Corners", corners)
        + row("Text font", choice("b.font", "setFont", "fonts"))
        + row("Heading font", choice("b.headFont", "setHead", "fonts"))
        + row("Help line", text("b.help", "setHelp"))
        + row("Privacy page", text("b.privacy", "setPrivacy"))
        + row("This app can", choice("b.can", "setCan", "roles"))
        + "</div>"
    )


def preview(app_name, width, height, scale, extra=""):
    """A real app of this design, made smaller, with the brand that is being set."""
    return fill(
        """
        <div style="flex: none; width: ${small_width}px; height: ${small_height}px;
          max-width: 100%; overflow: hidden; border-radius: 6px;
          box-shadow: 0 2px 14px rgba(0, 0, 0, 0.18)">
          <div style="width: ${width}px; height: ${height}px; transform: scale($scale);
            transform-origin: 0 0">
            <dc-import name="$app" brand="{{ brand }}" company="{{ b.company }}"
              color="{{ b.color }}" frame="{{ b.frame }}" corner="{{ cornerValue }}"
              font="{{ b.font }}" head-font="{{ b.headFont }}" mark="{{ b.mark }}"
              wide="{{ b.wide }}" help="{{ b.help }}" privacy="{{ b.privacy }}"
              can="{{ b.can }}" dark="{{ night }}" people="{{ one }}"$extra
              hint-size="${width}px,${height}px"></dc-import>
          </div>
        </div>""",
        app=app_name,
        width=width,
        height=height,
        scale=scale,
        small_width=round(width * scale),
        small_height=round(height * scale),
        extra=extra,
    )


def build():
    body = fill(
        """
        <div style="min-height: 100vh; display: flex; flex-wrap: wrap; font-size: 14px;
          line-height: 20px; background: {{ k.page }}; color: {{ k.ink }};
          font-family: 'Segoe UI Variable Text', 'Segoe UI', -apple-system, BlinkMacSystemFont,
          'Adwaita Sans', Cantarell, system-ui, sans-serif">

          <section aria-labelledby="title" style="flex: 1 1 400px; min-width: 0;
            box-sizing: border-box; padding: 28px 20px; display: flex; flex-direction: column;
            gap: 18px">
            <div>
              <h1 id="title" style="margin: 0; font-size: 20px; line-height: 26px;
                font-weight: 600">Company brand</h1>
              <p style="margin: 2px 0 0; color: {{ k.muted }}">Set it once. Every screen on every
                device follows.</p>
            </div>
            $examples $form
          </section>

          <main style="flex: 999 1 560px; min-width: 0; box-sizing: border-box; padding: 28px;
            background: {{ k.sheet }}; display: flex; flex-direction: column; gap: 22px">
            <div style="display: flex; flex-wrap: wrap; align-items: center;
              justify-content: space-between; gap: 8px 16px">
              <p role="status" style="margin: 0; color: {{ k.muted }}">{{ checked }}</p>
              <label style="display: flex; align-items: center; gap: 8px; min-height: 32px;
                cursor: pointer"><input type="checkbox" checked="{{ night }}"
                onChange="{{ flipNight }}" style="width: 18px; height: 18px; margin: 0;
                accent-color: {{ k.ink }}">Show dark mode</label>
            </div>
            <div aria-hidden="true" inert="{{ yes }}" style="display: flex; flex-wrap: wrap;
              gap: 18px">$window $phone</div>
            <section aria-labelledby="file">
              <div style="display: flex; align-items: center; justify-content: space-between;
                gap: 16px; margin-bottom: 8px">
                <h2 id="file" style="margin: 0; font-size: 14px; line-height: 20px;
                  font-weight: 600">The whole brand is this one file</h2>
                <button type="button" onClick="{{ copy }}" style="flex: none; min-width: 88px;
                  min-height: 32px; padding: 4px 14px; border: 0; border-radius: 6px;
                  background: {{ k.button }}; color: {{ k.ink }}; font: inherit;
                  cursor: pointer">{{ copyLabel }}</button>
              </div>
              <pre style="margin: 0; padding: 14px 16px; border-radius: 9px;
                background: {{ k.group }}; overflow-x: auto; font-size: 12px; line-height: 20px;
                font-family: 'Source Code Pro', Consolas, Menlo, monospace">{{ file }}</pre>
              <p style="margin: 8px 0 0; $small; color: {{ k.muted }}">Only the name is required.
                The amber screen for connected people, the words when someone asks to connect and
                the licence notices stay the same for everyone.</p>
            </section>
          </main>
        </div>""",
        examples=examples(),
        form=form(),
        window=preview("Main", 1120, 740, 0.527, ' frame-height="{{ tall }}"'),
        phone=preview("Phone", 390, 844, 0.462),
    )
    return {"Brand": page_file("Company brand screen", body, "brand_page.js", 1280, 920)}
