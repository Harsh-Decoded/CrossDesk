"""The session window: connecting, the picture of the other device with its tools, and the end.
Its values come from session.js."""

from parts import (
    NOTES,
    app,
    button,
    device_picture,
    each,
    fill,
    icon,
    link_button,
    when,
    window_buttons,
)

MENU_ROW = (
    "width: 100%; box-sizing: border-box; display: flex; align-items: center; gap: 10px; "
    "min-height: 32px; padding: 4px 10px; border: 0; border-radius: {{ b.corner }}; "
    "color: inherit; font: inherit; text-align: left; cursor: pointer"
)

# ---------------------------------------------------------------- the tools


def tool(name, picture, click="", opens_menu="", pressed="", ground="", hint=""):
    """A button of the toolbar: always an icon with its name."""
    attributes = [
        ' onClick="{{ %s }}"' % click if click else "",
        ' aria-expanded="{{ %s }}"' % opens_menu if opens_menu else "",
        ' aria-pressed="{{ %s }}"' % pressed if pressed else "",
        f' title="{hint}"' if hint else "",
    ]
    return fill(
        '<button type="button"$attributes style="flex: none; display: flex; align-items: center; '
        "gap: 7px; min-height: 32px; padding: 4px 8px; border: 0; border-radius: {{ b.corner }}; "
        'background: $ground; color: inherit; font: inherit; white-space: nowrap; cursor: pointer">'
        "$icon$name$arrow</button>",
        attributes="".join(attributes),
        ground="{{ %s }}" % ground if ground else "none",
        icon=icon(picture),
        name=name,
        arrow=icon("down", 12, stroke=2) if opens_menu else "",
    )


def menu(name, title, content, width):
    return when(
        name,
        fill(
            '<div role="menu" aria-label="$title" style="position: absolute; z-index: 3; '
            "top: 38px; left: 0; width: ${width}px; box-sizing: border-box; padding: 6px; "
            "border-radius: {{ b.outer }}; background: {{ c.sheet }}; color: {{ c.ink }}; "
            'box-shadow: 0 10px 32px rgba(0, 0, 0, 0.26)">$content</div>',
            title=title,
            width=width,
            content=content,
        ),
    )


def with_menu(tool_html, menu_html):
    return f'<div style="position: relative">{tool_html}{menu_html}</div>'


def key_list(keys):
    key = fill(
        '<button type="button" role="menuitem" onClick="{{ closeMenu }}" '
        'style="justify-content: space-between; background: none; $menu_row">'
        '<span>{{ k.label }}</span><span style="$muted">{{ k.keys }}</span></button>',
        menu_row=MENU_ROW,
    )
    return each(keys, "k", key, count=6)


def view_list():
    choice = fill(
        '<button type="button" role="menuitemradio" aria-checked="{{ o.on }}" '
        'onClick="{{ o.pick }}" style="background: {{ o.bg }}; $menu_row">'
        '<span style="flex: none; width: 16px; opacity: {{ o.mark }}">$tick</span>'
        "{{ o.label }}</button>",
        menu_row=MENU_ROW,
        tick=icon("tick", 16, "{{ c.link }}", 2),
    )
    title = fill(
        '<p style="margin: 0; padding: 8px 10px 4px; $small; font-weight: 600; $muted">'
        "{{ g.title }}</p>"
    )
    return each("views", "g", title + each("g.items", "o", choice, count=2))


def toolbar():
    phone_menu = with_menu(
        tool("Phone", "phone", "openKeys", opens_menu="keys", ground="keysBg"),
        menu("keys", "Phone", key_list("phoneKeys"), 220),
    )
    keys_menu = with_menu(
        tool("Keys", "keys", "openKeys", opens_menu="keys", ground="keysBg"),
        menu("keys", "Keys", key_list("computerKeys"), 300),
    )
    view_menu = with_menu(
        tool("View", "view", "openView", opens_menu="view", ground="viewBg"),
        menu("view", "View", view_list(), 248),
    )
    view_only = (
        '<p style="margin: 0; display: flex; align-items: center; gap: 8px; padding: 4px 10px">'
        + icon("eye")
        + "Only watching</p>"
    )
    control = when(
        "isPhone",
        tool("Back", "back") + tool("Home", "home") + tool("Recent", "recent") + phone_menu,
    ) + when("isComputer", keys_menu, shown=True)
    no_sound = (
        '<p title="{{ host.name }} has no sound output" style="margin: 0; display: flex; '
        'align-items: center; gap: 7px; padding: 4px 8px">' + icon("sound-off") + "No sound</p>"
    )
    sound = when(
        "canHear",
        tool("Sound", "sound", "flipSound", pressed="sound", ground="soundBg"),
        shown=True,
    ) + when("silent", no_sound)
    share = tool(
        "Clipboard", "clipboard", "flipClipboard", pressed="clipboard", ground="clipboardBg"
    ) + tool("Send a file", "file")
    full = tool("Leave full screen", "small", "leaveFull") + tool(
        "Keep", "pin", "flipPin", pressed="pinned", ground="pinBg", hint="Keep the toolbar visible"
    )
    return (
        '<div role="toolbar" aria-label="Session tools" style="flex: 0 1 auto; display: flex; '
        'flex-wrap: wrap; align-items: center; gap: 2px">'
        + when("viewOnly", view_only)
        + when("mayControl", control, shown=True)
        + view_menu
        + sound
        + when("mayShare", share, shown=True)
        + when("windowed", tool("Full screen", "full", "goFull"), shown=True)
        + when("full", full)
        + button(
            "Disconnect",
            "end",
            "frame-main",
            style="min-height: 30px; padding: 3px 14px; margin: 0 8px",
        )
        + "</div>"
    )


def other_name():
    return fill(
        """$picture
        <h1 title="{{ host.name }}" style="$heading; min-width: 0; $one_line; font-size: 14px;
          line-height: 20px">
          {{ host.name }}</h1>
        <sc-if value="{{ isLive }}" hint-placeholder-val="{{ true }}">
          <p style="margin: 0; flex: none; color: {{ c.f.muted }}">Code 418 902</p>
        </sc-if>""",
        picture=device_picture("there"),
    )


def title_bar():
    """The tools stay beside the name. When there is no room they go on a second line."""
    return when(
        "framed",
        fill(
            """
            <header style="flex: none; position: relative; display: flex; align-items: flex-start;
              min-height: 44px">
              <div style="flex: 1 1 auto; min-width: 0; min-height: 44px; box-sizing: border-box;
                padding: 4px 0; display: flex; flex-wrap: wrap; align-items: center; row-gap: 4px">
                <div style="flex: 1 1 120px; min-width: min(250px, 100%); box-sizing: border-box;
                  display: flex; align-items: center; gap: 10px; padding: 0 12px 0 24px">
                  $name</div>
                $tools
              </div>
              $buttons
            </header>""",
            name=other_name(),
            tools=when("isLive", toolbar(), shown=True),
            buttons=window_buttons(),
        ),
        shown=True,
    )


def floating_bar():
    """In full screen the same tools slide in from the top edge."""
    return when(
        "full",
        fill(
            """
            <div style="position: absolute; z-index: 2; top: 0; left: 50%;
              transform: translateX(-50%); width: max-content; max-width: 100%; display: flex;
              flex-wrap: wrap; align-items: center; justify-content: center; gap: 4px 12px;
              box-sizing: border-box; padding: 6px 4px 6px 16px;
              border-radius: 0 0 {{ b.outer }} {{ b.outer }}; background: {{ c.f.bg }};
              color: {{ c.f.ink }}; box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35)">
              $name $tools
            </div>""",
            name=other_name(),
            tools=toolbar(),
        ),
    )


# ---------------------------------------------------------------- sample pictures
# What the other device shows is another program, so it keeps its own look in every brand.

VISITORS = [
    ("08:55", "Martin Oduya", "Halden Print", "Ana", "14"),
    ("09:10", "Parcel delivery", "", "Front desk", ""),
    ("09:30", "Leila Haddad", "Norrvik Foods", "Karim", "07"),
    ("09:45", "Tom Whitby", "Whitby &amp; Sons", "Karim", "09"),
    ("10:15", "Ines Marques", "Lift inspection", "Priya", "11"),
    ("10:30", "Joost de Wit", "Interview", "Ana", "03"),
    ("11:00", "Farah Aziz", "Norrvik Foods", "Karim", ""),
    ("11:30", "Paul Kerr", "Fire alarm test", "Priya", ""),
]
STOCK = [
    ("Paper cups, 250 ml", "14 boxes"),
    ("Lids, 80 mm", "9 boxes"),
    ("Sugar sachets", "31 boxes"),
    ("Napkins, white", "6 boxes"),
    ("Oat milk, 1 litre", "22"),
    ("Coffee beans, house", "18 bags"),
    ("Tea, mint", "7 boxes"),
    ("Straws, paper", "12 boxes"),
    ("Cleaning tablets", "3 tubs"),
]
POINTER = (
    '<path d="M1.500 1.500v19l4.600-4.300l3.200 7.600l3.600-1.500l-3.200-7.500h6.400z" '
    'fill="#ffffff" stroke="#111111" stroke-width="1.400" stroke-linejoin="round"></path>'
)


def visitor_book():
    columns = {
        "Time": "12%",
        "Name": "28%",
        "Company or reason": "28%",
        "Here to see": "20%",
        "Badge": "12%",
    }
    head = "".join(
        f'<th scope="col" style="width: {width}; padding: 9px 14px; font-weight: 400; '
        f'color: #555555">{name}</th>'
        for name, width in columns.items()
    )
    rows = "".join(
        "<tr>"
        + "".join(
            f'<td style="padding: 9px 14px{"; background: #dbe9f5" if chosen else ""}">'
            f'{cell or "<br>"}</td>'
            for cell in visitor
        )
        + "</tr>"
        for visitor in VISITORS
        for chosen in [visitor[0] == "10:15"]
    )
    return head, rows


def computer_screen():
    head, rows = visitor_book()
    return fill(
        """
        <section aria-label="The screen of Front desk PC" style="position: relative; width: 100%;
          max-width: {{ fitWidth }}; aspect-ratio: 16 / 9; overflow: hidden; background: #41677e;
          color: #1b1b1b; font-family: 'Segoe UI', system-ui, sans-serif; font-size: 13px;
          line-height: 18px">
          <div style="position: absolute; left: 9%; top: 8%; width: 72%; background: #ffffff;
            box-shadow: 0 8px 26px rgba(0, 0, 0, 0.3)">
            <div style="display: flex; align-items: center; justify-content: space-between;
              height: 32px; padding: 0 14px; background: #f1f1f1">
              <span>Visitor book, Tuesday 22 December</span>
              <svg width="86" height="12" viewBox="0 0 86 12" fill="none" stroke="#333333"
                stroke-width="1.100" aria-hidden="true"><path d="M1 6.500h10M38.500 1.500h9v9h-9z
                M75 1l10 10M85 1L75 11"></path></svg>
            </div>
            <div style="display: flex; flex-wrap: wrap; align-items: center; gap: 8px;
              padding: 12px 14px 8px">
              <span style="padding: 5px 14px; background: #1f6fae; color: #ffffff">
                Sign in a visitor</span>
              <span style="padding: 5px 14px; background: #e6e6e6">Sign out</span>
              <span style="padding: 5px 14px; background: #e6e6e6">Print badge</span>
            </div>
            <table style="width: 100%; border-collapse: separate; border-spacing: 0;
              overflow: clip; text-align: left; font-variant-numeric: tabular-nums">
              <thead><tr>$head</tr></thead>
              <tbody>$rows</tbody>
            </table>
            <div style="padding: 8px 14px; color: #555555">8 visitors, 5 still in the building</div>
          </div>
          <sc-if value="{{ pointer }}" hint-placeholder-val="{{ true }}">
            <svg width="18" height="26" viewBox="0 0 18 26" aria-hidden="true"
              style="position: absolute; left: 47%; top: 53%">$pointer</svg>
          </sc-if>
          <div style="position: absolute; left: 0; right: 0; bottom: 0; height: 40px;
            display: flex; align-items: center; justify-content: space-between; padding: 0 16px;
            background: #e9eef1">
            <svg width="118" height="22" viewBox="0 0 118 22" aria-hidden="true">
              <path d="M1 1h9v9H1zM12 1h9v9h-9zM1 12h9v9H1zM12 12h9v9h-9z" fill="#1f6fae"></path>
              <path d="M44 3h22v16H44z" fill="#d79b2c"></path>
              <path d="M90 2h18v18H90z" fill="#1f6fae"></path>
              <path d="M93 7h12M93 11h12M93 15h7" stroke="#ffffff" stroke-width="1.600"></path>
            </svg>
            <span>10:42</span>
          </div>
        </section>""",
        head=head,
        rows=rows,
        pointer=POINTER,
    )


def phone_screen():
    items = "".join(
        '<div style="display: flex; justify-content: space-between; gap: 10px; '
        f'padding: 11px 18px{"; background: #e4ebdc" if name == "Napkins, white" else ""}">'
        f'<span>{name}</span><span style="color: #5b6156">{amount}</span></div>'
        for name, amount in STOCK
    )
    return fill(
        """
        <section aria-label="The screen of Priya’s Pixel" style="height: calc(100vh - 72px);
          aspect-ratio: 9 / 19.5; max-width: 90%; overflow: hidden; border-radius: 22px;
          background: #fbfaf7; color: #22261f; font-family: Roboto, system-ui, sans-serif;
          font-size: 13px; line-height: 18px; display: flex; flex-direction: column">
          <p style="margin: 0; padding: 40px 18px 12px; font-size: 20px; line-height: 26px;
            font-weight: 500">Stock count</p>
          <div style="flex: 1 1 auto; overflow: hidden">$items</div>
          <p style="margin: 14px 18px 22px; padding: 12px; border-radius: 22px;
            background: #4d6b37; color: #ffffff; text-align: center; font-weight: 500">
            Add an item</p>
        </section>""",
        items=items,
    )


# ---------------------------------------------------------------- the content


def sending_file():
    return when(
        "sending",
        fill(
            """
            <section role="status" aria-label="Files" style="position: absolute; z-index: 2;
              right: 16px; bottom: 16px; width: 300px; max-width: calc(100% - 32px);
              box-sizing: border-box; padding: 14px 16px; border-radius: {{ b.outer }};
              background: {{ c.sheet }}; color: {{ c.ink }};
              box-shadow: 0 10px 32px rgba(0, 0, 0, 0.3); display: flex; flex-direction: column;
              gap: 10px">
              <div style="display: flex; align-items: center; justify-content: space-between;
                gap: 12px">
                <p style="margin: 0; min-width: 0">
                  <span style="display: block; $one_line">floor-plan.pdf</span>
                  <span style="display: block; $small; $muted">Sending, 6 of 12 MB</span>
                </p>
                $cancel
              </div>
              <div style="height: 4px; border-radius: 2px; background: {{ c.rest }}">
                <div style="width: 50%; height: 4px; border-radius: 2px;
                  background: {{ c.lit }}"></div>
              </div>
            </section>""",
            cancel=button("Cancel", "stopSending"),
        ),
    )


def picture_area():
    return when(
        "isLive",
        '<main style="flex: 1 1 auto; position: relative; display: grid; place-items: center; '
        'overflow: hidden; background: #26292b">'
        + floating_bar()
        + when("isComputer", computer_screen(), shown=True)
        + when("isPhone", phone_screen())
        + sending_file()
        + "</main>",
        shown=True,
    )


def note():
    """One calm message in the middle: what happens, and what to do next."""
    code = fill("""
        <div style="width: 100%; box-sizing: border-box; padding: 14px 16px;
          border-radius: {{ b.outer }}; background: {{ c.group }}">
          <p style="$code">418 902</p>
          <p style="margin: 2px 0 0; $small; $muted">They must see this same code on their
            screen</p>
        </div>""")
    password = fill(
        """
        <form onSubmit="{{ enter }}" style="width: 100%; display: flex; flex-wrap: wrap;
          align-items: flex-end; justify-content: center; gap: 8px; text-align: left">
          <label style="flex: 1 1 200px; min-width: 0; display: flex; flex-direction: column;
            gap: 4px"><span style="$muted">{{ note.password }}</span>
            <input type="password" aria-label="Password of {{ host.name }}" style="width: 100%;
              min-width: 0; min-height: 32px; box-sizing: border-box; padding: 4px 12px;
              border: 0; border-radius: {{ b.corner }}; background: {{ c.group }};
              color: {{ c.ink }}; font: inherit">
          </label>
          $first $second
        </form>""",
        first=when("note.first", button("Connect", kind="main", width=88, submit=True), shown=True),
        second=when("note.again", button("Connect", width=88, submit=True)),
    )
    return when(
        "isNote",
        fill(
            """
            <main style="flex: 1 1 auto; box-sizing: border-box; padding: 24px; display: grid;
              place-items: center; background: {{ c.sheet }}; color: {{ c.ink }}">
              <section aria-live="polite" style="width: 100%; max-width: 420px; display: flex;
                flex-direction: column; align-items: center; gap: 20px; text-align: center">
                $picture
                <div>
                  <h2 style="$heading; font-size: 20px; line-height: 26px">{{ note.title }}</h2>
                  <p style="margin: 6px 0 0; $muted">{{ note.text }}</p>
                </div>
                $busy $code $password
                <div style="display: flex; flex-wrap: wrap; justify-content: center; gap: 8px">
                  $again $forget $close
                </div>
              </section>
            </main>""",
            picture=device_picture("big"),
            busy=when(
                "note.busy",
                '<progress aria-label="Connecting" style="width: 200px; '
                'accent-color: {{ c.lit }}"></progress>',
            ),
            code=when("note.code", code),
            password=when("note.password", password),
            again=when("note.again", button("{{ note.again }}", "again", "main", 112)),
            forget=when("note.forget", link_button("Forget this device…", "Forget", "danger", 112)),
            close=link_button("{{ note.close }}", "Main", width=96),
        ),
    )


def build():
    body = fill(
        """
        <div style="position: relative; min-height: 100vh; display: flex; flex-direction: column;
          color-scheme: {{ c.scheme }}; font-family: {{ b.font }}; font-size: 14px;
          line-height: 20px; overflow-wrap: anywhere; background: {{ c.f.bg }};
          color: {{ c.f.ink }}">$parts</div>""",
        parts=title_bar() + picture_area() + note(),
    )
    choices = {
        "state": {
            "editor": "enum",
            "options": ["live", *NOTES],
            "default": "live",
            "section": "State",
        },
        "host": {
            "editor": "enum",
            "options": ["computer", "phone"],
            "default": "computer",
            "section": "State",
        },
        "watch": {"editor": "boolean", "default": False, "section": "State"},
    }
    return {"Session": app("Session window", body, "session.js", 1280, 800, **choices)}
