"""The main window: the company and the devices in the frame, one page beside them, and the
dialogs on top. Its values come from desktop.js."""

from parts import (
    FIRST_START,
    FORGET,
    app,
    button,
    checkbox,
    company,
    device_picture,
    each,
    fill,
    group,
    icon,
    label,
    link_button,
    row,
    search_field,
    section,
    select,
    switch,
    text_field,
    value,
    when,
    window_buttons,
)

LIST_ROW = (
    "box-sizing: border-box; display: flex; align-items: center; gap: 12px; min-height: 46px; "
    "padding: 4px 12px; border: 0; border-radius: {{ b.corner }}; color: inherit; font: inherit; "
    "text-align: left; cursor: pointer"
)
FOOT_ROW = (
    "display: flex; align-items: center; gap: 12px; min-height: 36px; box-sizing: border-box; "
    "padding: 6px 17px; border: 0; border-radius: {{ b.corner }}; color: inherit; font: inherit; "
    "text-align: left"
)
CAPTION = "margin: 0; padding: 4px 12px; font-weight: 600; color: {{ c.f.muted }}"
NAME = """
  <span style="flex: 1 1 auto; min-width: 0">
    <span style="display: block; $one_line">{{ d.name }}</span>
    <span style="display: block; $small; color: {{ c.f.muted }}">{{ d.meta }}</span>
  </span>"""


def screen(name, content):
    """A page of the window, shown while its value is true."""
    return when(name, content, shown=name == "isSelf")


# ---------------------------------------------------------------- the frame


def title_bar():
    return fill(
        """
        <header style="flex: none; display: flex; align-items: center; min-height: 44px">
          <div style="flex: 1 1 auto; min-width: 0; display: flex; align-items: center;
            gap: 10px; padding: 0 16px 0 24px">$company</div>
          $buttons
        </header>""",
        company=company(),
        buttons=window_buttons(),
    )


def connected_now():
    end_all = when(
        "several",
        fill("""<button type="button" onClick="{{ endAll }}" style="$bare; $small;
          min-height: 24px; padding: 0 20px; color: {{ c.f.muted }}">End all</button>"""),
    )
    person = fill(
        """
        <li style="display: flex; align-items: center; border-radius: {{ b.corner }};
          background: {{ d.bg }}">
          <button type="button" onClick="{{ d.open }}" aria-current="{{ d.current }}"
            title="{{ d.name }}"
            style="flex: 1 1 auto; min-width: 0; background: none; $list_row">
            $picture"""
        + NAME
        + """
          </button>
          $end
        </li>""",
        list_row=LIST_ROW,
        picture=device_picture("d"),
        end=button(
            "End",
            "d.end",
            "frame",
            style="min-height: 28px; padding: 2px 12px; margin-right: 8px",
            label="{{ d.endLabel }}",
        ),
    )
    return when(
        "live",
        fill(
            """
            <div role="status">
              <div style="display: flex; align-items: center; justify-content: space-between">
                <h2 style="$caption; $small">Connected now</h2>
                $end_all
              </div>
              <ul style="list-style: none; margin: 0; padding: 0">$people</ul>
            </div>""",
            caption=CAPTION,
            end_all=end_all,
            people=each("guests", "d", person, count=1),
        ),
    )


def device_groups():
    device = fill(
        """
        <li><button type="button" onClick="{{ d.open }}" aria-current="{{ d.current }}"
            title="{{ d.name }}"
          style="width: 100%; background: {{ d.bg }}; $list_row">
          $picture"""
        + NAME
        + """
          <span style="flex: none; $small; color: {{ c.f.muted }}">{{ d.when }}</span>
        </button></li>""",
        list_row=LIST_ROW,
        picture=device_picture("d"),
    )
    title = fill('<h2 style="$caption; $small">{{ g.title }}</h2>', caption=CAPTION)
    return each(
        "groups",
        "g",
        fill(
            '<div>$title<ul style="list-style: none; margin: 0; padding: 0">$devices</ul></div>',
            title=when("g.title", title, shown=True),
            devices=each("g.rows", "d", device, count=4),
        ),
    )


def side_bar():
    connect = link_button(
        "Connect",
        "Session-Waiting",
        "main",
        style="min-height: 28px; padding: 2px 12px",
    )
    field = search_field(
        connect, 34, "{{ b.corner }}", indent=10, padding="0 3px 0 12px", icon_size=17, stroke=1.6
    )
    note = '<p style="margin: 0; padding: $padding; color: {{ c.f.muted }}">$text</p>'
    return fill(
        """
        <nav aria-label="Devices" style="flex: 1 1 clamp(240px, 26vw, 288px); min-width: 0;
          box-sizing: border-box; padding: 4px 12px 12px; display: flex; flex-direction: column;
          gap: 12px">
          $field
          <div style="flex: 1 1 auto; display: flex; flex-direction: column; gap: 10px">
            $connected $groups $nothing $first_start
          </div>
          <div style="flex: none">
            $update $help
            <button type="button" onClick="{{ goSettings }}" aria-current="{{ isSettings }}"
              style="width: 100%; background: {{ settingsBg }}; cursor: pointer; $foot_row">
              $sliders Settings</button>
          </div>
        </nav>""",
        field=when("canConnect", field, shown=True),
        connected=connected_now(),
        groups=device_groups(),
        nothing=when(
            "nothing",
            fill(
                note,
                padding="0 12px",
                text="No saved device matches. Press Connect to use this as an ID or address.",
            ),
        ),
        first_start=when(
            "fresh",
            fill(
                note,
                padding="6px 12px",
                text=FIRST_START,
            ),
        ),
        update=when(
            "update",
            fill(
                '<button type="button" onClick="{{ goSettings }}" style="width: 100%; '
                'background: none; cursor: pointer; $foot_row">$icon Update ready</button>',
                foot_row=FOOT_ROW,
                icon=icon("update"),
            ),
        ),
        help=when(
            "b.help",
            fill(
                '<p style="margin: 0; $foot_row">$icon'
                '<span style="min-width: 0">{{ b.help }}</span></p>',
                foot_row=FOOT_ROW,
                icon=icon("help"),
            ),
        ),
        foot_row=FOOT_ROW,
        sliders=icon("sliders"),
    )


# ---------------------------------------------------------------- the page: parts


def heading(title, about, actions="", picture=""):
    return fill(
        """
        <div style="display: flex; flex-wrap: wrap; align-items: center; gap: 12px 16px">
          $picture
          <div style="flex: 1 1 200px; min-width: 0">
            <h1 style="$heading; font-size: 20px; line-height: 26px">$title</h1>
            <p style="margin: 0; $muted">$about</p>
          </div>
          $actions
        </div>""",
        title=title,
        about=about,
        actions=actions,
        picture=picture,
    )


def back_button():
    return fill(
        '<button type="button" onClick="{{ goSelf }}" aria-label="Back to this computer" '
        'style="$bare; flex: none; width: 32px; height: 32px; margin: 0 -4px 0 -8px; '
        'border-radius: {{ b.corner }}; display: grid; place-items: center">$icon</button>',
        icon=icon("left", 20),
    )


def table(rows, columns, count):
    """A real table. `columns` is a list of (width, title, value, style)."""
    head = "".join(
        fill(
            '<th scope="col" style="width: $width; padding: 4px 12px 4px 0; $small; '
            'font-weight: 400; $muted">$title</th>',
            width=width,
            title=title,
        )
        for width, title, _, _ in columns
    )
    cells = "".join(
        fill(
            '<td style="padding: 5px 12px 5px 0; vertical-align: top; $style">$text</td>',
            style=style,
            text=text,
        )
        for _, _, text, style in columns
    )
    return fill(
        """
        <div style="padding: 6px 16px; background: {{ c.group }}; overflow-x: auto">
          <table style="width: 100%; border-collapse: separate; border-spacing: 0;
            overflow: clip; text-align: left; font-variant-numeric: tabular-nums">
            <thead><tr>$head</tr></thead>
            <tbody>$rows</tbody>
          </table>
        </div>""",
        head=head,
        rows=each(rows, "v", f"<tr>{cells}</tr>", count),
    )


MUTED = "color: {{ c.muted }}"
CHART_DESCRIPTION = (
    "Time connected each day over the last two weeks. "
    "The longest was 1 hour 5 minutes on 18 December."
)
CHART = """
<div style="padding: 12px 16px; background: {{ c.group }}">
  <p style="margin: 0; $small; $muted">{{ dayText }}</p>
  <div role="img" aria-label="$description" style="display: flex; align-items: flex-end; gap: 2px;
    height: 40px; margin: 8px 0 4px">
    <sc-for list="{{ days }}" as="day" hint-placeholder-count="14">
      <div onMouseEnter="{{ day.show }}" onMouseLeave="{{ day.hide }}" style="flex: 1 1 0;
        height: 40px; display: flex; align-items: flex-end">
        <div style="width: 100%; max-width: 24px; margin: 0 auto; height: {{ day.height }};
          border-radius: {{ day.corners }}; background: {{ day.color }}"></div>
      </div>
    </sc-for>
  </div>
  <div style="display: flex; justify-content: space-between; $small; $muted">
    <span>9 Dec</span><span>Today</span>
  </div>
</div>"""

# ---------------------------------------------------------------- the pages


def this_computer():
    warning = when(
        "warned",
        '<div role="alert">'
        + group(
            row(
                "Others cannot see this screen",
                "This session does not allow screen capture, so nobody can connect here. "
                "You can still connect to other computers.",
                picture=icon("warning", 22, "{{ c.danger }}", 1.6),
                height=60,
            )
        )
        + "</div>",
    )
    own_id = fill(
        '<p style="$code; white-space: nowrap; opacity: {{ idStrength }}">K7QM-2XAD-4FTR</p>'
    )
    identity = group(
        row(
            "Your ID",
            "Give it to the person who needs this screen",
            own_id,
            button("{{ copied.id }}", "copyId", "main", 88),
            height=64,
        ),
        row(
            "Address on your network",
            "",
            value("192.168.1.24:46464"),
            button("{{ copied.address }}", "copyAddress", width=88),
        ),
    )
    access = group(
        row(
            "{{ rule.short }}",
            "{{ rule.text }}",
            select("Who can connect", "access", "pickAccess", "choices"),
            height=56,
        ),
        when(
            "hasPassword",
            row(
                "Password",
                "With it they see, hear, control and share the clipboard",
                button("Change…", "askPassword", width=88),
            ),
        ),
        row(
            "Let in without asking",
            "",
            value("{{ trustedText }}"),
            button("Show", "goTrusted", width=88),
        ),
    )
    last_visits = table(
        "visits",
        [
            ("36%", "Who", "{{ v.who }}", ""),
            ("34%", "When", "{{ v.at }}", MUTED),
            ("30%", "How long", "{{ v.long }}", "color: {{ v.color }}"),
        ],
        count=3,
    )
    all_activity = when(
        "used",
        fill(
            """<button type="button" onClick="{{ goActivity }}" style="$bare; min-height: 24px; margin: -2px 0; padding: 0 12px;
          color: {{ c.link }}">All activity</button>"""
        ),
        shown=True,
    )
    visits = group(
        when("used", fill(CHART, description=CHART_DESCRIPTION), shown=True),
        when("used", last_visits, shown=True),
        when(
            "fresh",
            row(
                "Nobody has connected yet", "Every visit is listed here, with its time and length."
            ),
        ),
    )
    return (
        warning
        + f'<section aria-label="Your ID">{identity}</section>'
        + section("who", "Who can connect", access)
        + section("visits", "Visits", visits, all_activity)
    )


def other_computer():
    about = group(
        row("ID", "", value("{{ now.code }}"), button("{{ copied.id }}", "copyId", width=72)),
        row(
            "Address",
            "",
            value("{{ now.addr }}"),
            button("{{ copied.address }}", "copyAddress", width=72),
        ),
        row("You last connected", "", value("{{ now.last }}")),
        when("canHost", row("When it connects to you", "", value("{{ now.rule }}")), shown=True),
    )
    visit = row("{{ v.at }}", "{{ v.note }}", value("{{ v.long }}"))
    visits = section(
        "its-visits", "Visits to this computer", group(each("now.visits", "v", visit, 2))
    )
    return (
        f'<section aria-label="About this device">{about}</section>'
        + when("now.visited", visits, shown=True)
        + when("now.trusted", f'<div>{button("Make it ask", "now.askAgain")}</div>')
        + when(
            "now.saved",
            f'<div>{button("Forget this device…", "askForget", "danger")}</div>',
            shown=True,
        )
    )


def connected_person():
    rights = group(
        row("See this screen", "", value("Always, while connected")),
        each("guest.rights", "r", switch("r"), count=3),
    )
    progress = """
      <div style="flex: 1 1 100%; height: 4px; border-radius: 2px; background: {{ c.rest }}">
        <div style="width: {{ x.done }}; height: 4px; border-radius: 2px;
          background: {{ c.lit }}"></div>
      </div>"""
    file = fill(
        '<div style="$row; min-height: 48px">$name$action$progress</div>',
        name=label("{{ x.name }}", "{{ x.note }}"),
        action=button("{{ x.act }}"),
        progress=when("x.busy", progress),
    )
    about = group(
        row("ID", "", value("{{ guest.code }}")),
        row("Address", "", value("{{ guest.addr }}")),
        row("How it got in", "", value("{{ guest.how }}")),
    )
    return (
        section("rights", "What it can do now", rights)
        + when("hasFiles", section("files", "Files", group(each("files", "x", file, count=2))))
        + f'<section aria-label="About this device">{about}</section>'
    )


def let_in_without_asking():
    device = row(
        "{{ t.name }}",
        "{{ t.may }}. {{ t.seen }}",
        button("Make it ask", "t.ask"),
        picture=device_picture("t"),
        height=60,
    )
    return (
        group(each("trusted", "t", device, count=2))
        + when("noTrusted", group(row("Everyone is asked", "No device gets in by itself.")))
        + f'<p style="margin: 0; {MUTED}">To add one, tick “Let it in without asking” when it '
        "asks to connect.</p>"
    )


def activity():
    one_filter = """
      <button type="button" onClick="{{ k.pick }}" aria-pressed="{{ k.on }}" style="font: inherit;
        min-height: 32px; padding: 4px 12px; border: 0; border-radius: {{ b.corner }};
        background: {{ k.bg }}; color: {{ c.ink }}; cursor: pointer">{{ k.label }}</button>"""
    log = table(
        "log",
        [
            ("17%", "When", "{{ v.at }}", MUTED),
            ("17%", "What", "{{ v.what }}", "color: {{ v.color }}"),
            ("19%", "Who", "{{ v.who }}", ""),
            ("33%", "Details", "{{ v.note }}", MUTED),
            ("14%", "How long", "{{ v.long }}", ""),
        ],
        count=12,
    )
    return (
        '<div role="group" aria-label="Show" style="display: flex; flex-wrap: wrap; gap: 2px">'
        + each("filters", "k", one_filter, count=5)
        + "</div>"
        + group(log)
        + when("noLog", f'<p style="margin: 0; {MUTED}">Nothing of this kind yet.</p>')
    )


def settings():
    computer = group(
        row("Name shown to others", "", text_field("Name shown to others", "Studio workstation")),
        when(
            "canHost",
            switch(
                "on.start",
                "Start when I sign in",
                "It waits in the tray, so others can reach this computer",
            ),
            shown=True,
        ),
    )
    sharing = group(
        when(
            "canHost",
            switch(
                "on.sound",
                "Share the sound",
                "Others hear what this computer plays, also when it is muted. Never the microphone.",
            ),
            shown=True,
        ),
        switch(
            "on.clipboard",
            "Share the clipboard",
            "Text copied on one device can be pasted on the other",
        ),
        switch("on.files", "Send and receive files"),
        row("Save received files in", "", value("Downloads"), button("Choose…", width=88)),
    )
    updates = group(
        when(
            "update",
            row(
                "Version 1.4.0 is ready",
                "Its signature is checked before it is installed",
                button("Install and restart", kind="main", width=88),
            ),
        ),
        when(
            "upToDate",
            row(
                "{{ b.company }} 1.3.2 is up to date",
                "Only updates with a valid signature are installed",
                button("Check now"),
            ),
            shown=True,
        ),
    )
    about = group(
        row(
            "{{ b.company }} 1.3.2",
            "OpenH264 Video Codec provided by Cisco Systems, Inc.",
        ),
        when("b.privacy", row("Privacy policy", "{{ b.privacy }}", button("Open", width=88))),
    )
    port = row(
        "Port",
        "UDP port for incoming connections, normally 46464",
        text_field("Port", "46464", width=96),
    )
    return (
        section("s1", "This computer", computer)
        + section("s2", "Sharing", sharing)
        + section(
            "s3",
            "Appearance",
            group(row("Theme", "", select("Theme", "theme", "pickTheme", "themes"))),
        )
        + when("canHost", section("s4", "Network", group(port)), shown=True)
        + section("s5", "Updates", updates)
        + section("s6", "About", about)
    )


def page():
    guest_actions = (
        '<div style="display: flex; flex-wrap: wrap; gap: 8px">'
        + button("Send a file…")
        + button("End session", "guest.end", "main", 88)
        + "</div>"
    )
    connect = link_button("Connect", "Session-Waiting", "main", 88)
    now = device_picture("now")
    headings = (
        screen(
            "isSelf", heading("Studio workstation", "{{ here.about }}", "", device_picture("here"))
        )
        + screen("isDevice", heading("{{ now.name }}", "{{ now.about }}", connect, now))
        + screen("isGuest", heading("{{ now.name }}", "{{ now.about }}", guest_actions, now))
        + screen(
            "isTrusted",
            heading(
                "Let in without asking",
                "These devices connect also when nobody is here",
                picture=back_button(),
            ),
        )
        + screen(
            "isActivity",
            heading(
                "Activity",
                "9 visits in two weeks, 3 h 24 min together. Passwords, clipboard and file "
                "contents are never kept.",
                picture=back_button(),
            ),
        )
        + screen("isSettings", heading("Settings", "Every change works at once"))
    )
    return fill(
        """
        <main style="flex: 999 1 480px; min-width: 0; box-sizing: border-box;
          padding: 28px clamp(16px, 3.4vw, 40px); border-top-left-radius: {{ b.outer }};
          background: {{ c.sheet }}; color: {{ c.ink }}">
          <div style="max-width: 760px; margin: 0 auto; display: flex; flex-direction: column;
            gap: 24px">
            $content
          </div>
        </main>""",
        content=headings
        + screen("isSelf", this_computer())
        + screen("isDevice", other_computer())
        + screen("isGuest", connected_person())
        + screen("isTrusted", let_in_without_asking())
        + screen("isActivity", activity())
        + screen("isSettings", settings()),
    )


# ---------------------------------------------------------------- dialogs


def dialog(name, title_id, content, buttons, width=440):
    return when(
        name,
        fill(
            """
            <div style="position: fixed; z-index: 5; inset: 0; box-sizing: border-box;
              padding: 24px; overflow-y: auto; display: grid; place-items: center;
              background: rgba(20, 22, 23, 0.5)">
              <section role="dialog" aria-modal="true" aria-labelledby="$title_id"
                style="width: 100%; max-width: ${width}px; box-sizing: border-box; padding: 24px;
                border-radius: {{ b.outer }}; background: {{ c.sheet }}; color: {{ c.ink }};
                box-shadow: 0 12px 40px rgba(0, 0, 0, 0.28); display: flex;
                flex-direction: column; gap: 18px">
                $content
                <div style="display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px">
                  $buttons
                </div>
              </section>
            </div>""",
            title_id=title_id,
            width=width,
            content=content,
            buttons=buttons,
        ),
    )


DIALOG_TITLE = """
<div style="min-width: 0">
  <h2 id="$name" style="$heading; font-size: 20px; line-height: 26px">$title</h2>
  <p style="margin: ${gap}px 0 0; $muted">$text</p>
</div>"""


def permissions(legend, extra=""):
    return fill(
        '<fieldset style="min-width: 0; margin: 0; padding: 0; border: 0">'
        '<legend style="padding: 0 0 4px; font-weight: 600">$legend</legend>$boxes</fieldset>',
        legend=legend,
        boxes=checkbox("See this screen", "yes")
        + each("offers", "o", checkbox("{{ o.label }}", "o.on", "o.flip"))
        + extra,
    )


def someone_asks():
    """Enter must never allow by accident, so the first focus goes to the title."""
    who = fill(
        '<div style="display: flex; align-items: center; gap: 14px">$picture$title</div>',
        picture=device_picture("caller"),
        title=fill(
            DIALOG_TITLE,
            name="ask",
            title="Karim’s PC wants to connect",
            text="Windows, XV4B-7MEJ-QR3S, 203.0.113.131",
            gap=0,
        ),
    )
    code = fill("""
        <div style="display: flex; flex-wrap: wrap; align-items: center; gap: 4px 18px;
          padding: 12px 16px; border-radius: {{ b.corner }}; background: {{ c.group }}">
          <span style="flex: none; $code">418 902</span>
          <span style="flex: 1 1 200px; $small; $muted">Karim must see this same code. If not,
            decline.</span>
        </div>""")
    return dialog(
        "asking",
        "ask",
        who
        + code
        + permissions("It may")
        + checkbox("Let it in without asking from now on", "remember", "flipRemember"),
        button("Decline", "close", width=96) + button("Allow", "close", "main", 96),
    )


def set_password():
    field = """
      <label style="display: flex; flex-direction: column; gap: 4px"><span>$title</span>
        <input type="password" value="{{ $text }}" onChange="{{ $change }}"
          autocomplete="new-password" style="min-height: 34px; box-sizing: border-box;
          padding: 4px 12px; border: 0; border-radius: {{ b.corner }};
          background: {{ c.group }}; color: {{ c.ink }}; font: inherit">
      </label>"""
    before_sign_in = when(
        "onWindows", checkbox("Connect before anyone signs in to Windows", "early", "flipEarly")
    )
    return dialog(
        "settingPassword",
        "password-title",
        fill(
            DIALOG_TITLE,
            name="password-title",
            title="Password for this computer",
            text="Anyone who has it can connect while nobody is here. At least 8 characters.",
            gap=4,
        )
        + fill(field, title="New password", text="password", change="typePassword")
        + fill(field, title="The same again", text="repeat", change="typeRepeat")
        + when(
            "problem",
            '<p role="alert" style="margin: -8px 0 0; color: {{ c.danger }}">{{ problem }}</p>',
        )
        + permissions("With the password they may", before_sign_in),
        button("Cancel", "cancelPassword", width=96)
        + button("Save password", "savePassword", "main", 96),
    )


def forget_device():
    return dialog(
        "forgetting",
        "forget-title",
        fill(
            DIALOG_TITLE,
            name="forget-title",
            title="Forget {{ now.name }}?",
            text=FORGET,
            gap=4,
        ),
        button("Cancel", "close", width=96) + button("Forget", "forget", "danger", 96),
        width=380,
    )


def build():
    body = fill(
        """
        <div style="position: relative; min-height: {{ height }}; display: flex;
          flex-direction: column; color-scheme: {{ c.scheme }}; font-family: {{ b.font }};
          font-size: 14px; line-height: 20px; overflow-wrap: anywhere;
          background: {{ c.f.bg }}; color: {{ c.f.ink }}">
          $title_bar
          <div style="flex: 1 1 auto; display: flex; flex-wrap: wrap">$side_bar $page</div>
          $dialogs
        </div>""",
        title_bar=title_bar(),
        side_bar=side_bar(),
        page=page(),
        dialogs=someone_asks() + set_password() + forget_device(),
    )
    people = {"editor": "enum", "options": [0, 1, 2, 3, 4], "default": 0, "section": "State"}
    return {"Main": app("Main window", body, "desktop.js", 1120, 740, people=people)}
