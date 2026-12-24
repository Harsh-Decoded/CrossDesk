"""The phone app, for Android and iPhone: one page at a time, the session, and sheets that slide up
from below. An iPhone cannot be shared, so it has no ID and nobody connects to it. Its values come
from phone.js. A phone held sideways and a tablet show the same pages, at most 600 wide."""

from parts import (
    NOTES,
    FIRST_START,
    FORGET,
    app,
    checkbox,
    company,
    count_picture,
    device_picture,
    each,
    fill,
    icon,
    search_field,
    select,
    switch,
    when,
)

SMALL = "font-size: 14px; line-height: 20px"
HEADING = "margin: 0; font-family: {{ headFont }}; font-weight: 600"
FRAME = "flex: none; background: {{ c.f.bg }}; color: {{ c.f.ink }}"
CARD = "flex: none; border-radius: {{ round }}; overflow: hidden"
ROW = (
    "display: flex; align-items: center; gap: 14px; box-sizing: border-box; width: 100%; "
    "background: {{ c.card }}"
)
CODE = (
    HEADING + "; font-size: 28px; line-height: 36px; letter-spacing: 0.03em; "
    "font-variant-numeric: tabular-nums"
)
ROW_BUTTON = "border: 0; color: inherit; font: inherit; text-align: left; cursor: pointer"
# The space at both sides of a page: 12, or more when the screen is wider than the page may be.
SIDE = "max(12px, calc(50% - 300px))"
SQUARE = "flex: none; width: 48px; height: 48px; display: grid; place-items: center"

# ---------------------------------------------------------------- parts for a phone

BUTTONS = {
    "main": ("{{ c.fill }}", "c.onFill", 600),
    "plain": ("{{ c.button }}", "c.ink", 400),  # on a card
    "page": ("{{ c.card }}", "c.ink", 400),  # on the page itself
    "danger": ("{{ c.card }}", "c.danger", 400),  # on the page
    "remove": ("{{ c.button }}", "c.danger", 400),  # in a sheet
    "text": ("none", "c.link", 600),
}


def button(text, click="", kind="plain", height=48, padding="8px 18px", width=0, label=""):
    ground, ink, weight = BUTTONS[kind]
    return fill(
        '<button type="button"$click$label style="flex: none; box-sizing: border-box; '
        "min-width: ${width}px; min-height: ${height}px; padding: $padding; border: 0; "
        "border-radius: {{ round }}; background: $ground; color: {{ $ink }}; font: inherit; "
        'font-weight: $weight; text-align: center; cursor: pointer">$text</button>',
        click=' onClick="{{ %s }}"' % click if click else "",
        label=f' aria-label="{label}"' if label else "",
        width=width,
        height=height,
        padding=padding,
        ground=ground,
        ink=ink,
        weight=weight,
        text=text,
    )


def copy_button(what):
    return button("{{ copied.%s }}" % what.lower(), "copy" + what, "text", padding="8px 4px")


def drop_down(name, chosen, change, options):
    return select(name, chosen, change, options, height=44, corner="round")


def words(title, hint=""):
    """The text of a row: a title and, if it helps, a line below it."""
    second = '<span style="display: block; $size; $muted">$hint</span>'
    return fill(
        '<span style="flex: 1 1 auto; min-width: 0"><span style="display: block">$title</span>'
        "$hint</span>",
        title=title,
        hint=fill(second, size=SMALL, hint=hint) if hint else "",
    )


def value(text):
    return fill('<span style="flex: 0 1 auto; text-align: right; $muted">$text</span>', text=text)


def row(*content, height=56, padding="8px 16px"):
    return fill(
        '<div style="$line; min-height: ${height}px; padding: $padding">$content</div>',
        line=ROW,
        height=height,
        padding=padding,
        content="".join(content),
    )


def link_row(click, *content):
    """A row that opens a page."""
    return fill(
        '<button type="button" onClick="{{ $click }}" style="$line; $button; min-height: 56px; '
        'padding: 8px 16px">$content$arrow</button>',
        click=click,
        line=ROW,
        button=ROW_BUTTON,
        content="".join(content),
        arrow=icon("right", 18, "{{ c.muted }}", 1.6, "margin: 0 -4px 0 -6px"),
    )


def radio(title, hint, chosen, pick):
    return fill(
        '<label style="$line; min-height: 56px; padding: 8px 16px; cursor: pointer">$words'
        '<input type="radio" checked="{{ $chosen }}" onChange="{{ $pick }}" style="flex: none; '
        'width: 22px; height: 22px; margin: 0; accent-color: {{ c.fill }}"></label>',
        line=ROW,
        words=words(title, hint),
        chosen=chosen,
        pick=pick,
    )


def rows(*content):
    """Rows with a small gap between them, for settings and facts."""
    return fill(
        '<div style="$card; display: flex; flex-direction: column; gap: 2px">$content</div>',
        card=CARD,
        content="".join(content),
    )


def people_card(content):
    """Rows without a gap, for lists of devices."""
    return fill(
        '<div style="$card; padding: 4px 0; background: {{ c.card }}">$content</div>',
        card=CARD,
        content=content,
    )


def section(title, content, tag="section"):
    return fill(
        """
        <$tag aria-label="$title" style="flex: none">
          <h2 style="$heading; padding: 0 16px 8px; $small; color: {{ c.pageMuted }}">$title</h2>
          $content
        </$tag>""",
        tag=tag,
        title=title,
        heading=HEADING,
        small=SMALL,
        content=content,
    )


def scroll(content):
    return fill(
        '<div style="flex: 1 1 0; min-height: 0; overflow-y: auto; scrollbar-width: none; '
        "box-sizing: border-box; padding: 12px $side 24px; display: flex; flex-direction: column; "
        'gap: 18px">$content</div>',
        side=SIDE,
        content=content,
    )


def page(name, title, content):
    """A page with its title and a button back."""
    return when(
        name,
        fill(
            """
            <header style="$frame; display: flex; align-items: center; gap: 4px;
              padding: 32px $side 4px">
              <button type="button" onClick="{{ goBack }}" aria-label="Back"
                style="$bare; $square; margin-left: -4px">$back</button>
              <h1 style="$heading; flex: 1 1 auto; min-width: 0; $one_line; font-size: 20px;
                line-height: 26px">$title</h1>
            </header>
            $content""",
            frame=FRAME,
            side=SIDE,
            square=SQUARE,
            back=icon("left", 24, stroke=1.6),
            heading=HEADING,
            title=title,
            content=scroll(content),
        ),
    )


def sheet(name, title, content):
    """A panel that slides up from below."""
    return when(
        name,
        fill(
            """
            <div style="position: absolute; inset: 0; display: flex; flex-direction: column;
              justify-content: flex-end; background: rgba(20, 22, 23, 0.5)">
              <section role="dialog" aria-modal="true" aria-label="$title" style="width: 100%;
                max-width: 390px; max-height: 92%; align-self: flex-end; overflow-y: auto; scrollbar-width: none; box-sizing: border-box;
                padding: 24px 20px 28px; border-radius: {{ sheetRound }} {{ sheetRound }} 0 0;
                background: {{ c.sheet }}; color: {{ c.ink }}; display: flex;
                flex-direction: column; gap: 16px">$content</section>
            </div>""",
            title=title,
            content=content,
        ),
    )


# ---------------------------------------------------------------- the first page


def this_phone():
    identity = fill(
        """
        <div style="$line; min-height: 68px; padding: 10px 16px">
          $picture
          <p style="flex: 1 1 auto; min-width: 0; margin: 0">
            <span style="display: block; $size; $muted">This phone’s ID</span>
            <span style="display: block; font-family: {{ headFont }}; font-size: 20px;
              line-height: 26px; font-weight: 600; letter-spacing: 0.02em; white-space: nowrap;
              opacity: {{ idStrength }}">R7WD-3KUE-5BNA</span>
          </p>
          $copy
        </div>""",
        line=ROW,
        picture=device_picture("self"),
        size=SMALL,
        copy=copy_button("Own"),
    )
    access = link_row("goAccess", words("Who can connect"), value("{{ accessText }}"))
    return f'<section aria-label="This phone" style="flex: none">{rows(identity, access)}</section>'


def devices():
    device = fill(
        """
        <button type="button" onClick="{{ d.open }}" style="$line; $button; min-height: 60px;
          padding: 8px 16px">
          $picture $words
          <span style="flex: none; $size; $muted">{{ d.when }}</span>
        </button>""",
        line=ROW,
        button=ROW_BUTTON,
        picture=device_picture("d"),
        words=words("{{ d.name }}", "{{ d.meta }}"),
        size=SMALL,
    )
    group = section("{{ g.title }}", people_card(each("g.rows", "d", device)), tag="nav")
    return each("groups", "g", group, count=2)


def home():
    field = search_field(
        button("Connect", "call", "main", height=44, padding="6px 16px"),
        52,
        "{{ round }}",
        indent=12,
        padding="0 4px 0 16px",
        icon_size=21,
        stroke=1.5,
    )
    note = '<p style="margin: 0; padding: 0 16px; color: {{ c.pageMuted }}">$text</p>'
    nothing = fill(
        note, text="No saved device matches. Tap Connect to use this as an ID or address."
    )
    help_line = fill(
        '<p style="margin: 0; display: flex; align-items: flex-start; gap: 12px; padding: 0 16px; '
        'color: {{ c.ink }}">$icon<span style="min-width: 0">{{ b.help }}</span></p>',
        icon=icon("help", 22),
    )
    return when(
        "isHome",
        fill(
            """
            <header style="$frame; padding: 32px $side 12px">
              <div style="display: flex; align-items: center; gap: 12px; padding: 0 0 8px 16px">
                <div style="flex: 1 1 auto; min-width: 0; display: flex; align-items: center;
                  gap: 12px">$company</div>
                <button type="button" onClick="{{ goSettings }}" aria-label="Settings"
                  style="$bare; $square">$sliders</button>
              </div>
              $field
            </header>
            $content""",
            frame=FRAME,
            side=SIDE,
            square=SQUARE,
            company=company(26, 20, "h1", 26, 230, "headFont"),
            sliders=icon("sliders", 24),
            field=when("finds", field, shown=True),
            content=scroll(
                when("hosts", this_phone(), shown=True)
                + devices()
                + when("nothing", nothing)
                + when("fresh", fill(note, text=FIRST_START))
                + when("b.help", help_line)
            ),
        ),
        shown=True,
    )


WHO = (
    "flex: 1 1 auto; min-width: 0; min-height: 48px; display: flex; align-items: center; "
    "gap: 14px; padding: 0; text-align: left"
)


def connected_people(opens_page, side="16px 6px 28px"):
    """Everyone who is connected, each with the button that ends the session."""
    who = '<button type="button" onClick="{{ g.show }}" style="$bare; $look">$content</button>'
    person = fill(
        '<li style="$line; min-height: 56px; padding: 6px $side">$who $end</li>',
        line=ROW,
        side=side,
        who=fill(
            who if opens_page else '<div style="$look">$content</div>',
            look=WHO,
            content=device_picture("g") + words("{{ g.name }}", "{{ g.meta }}"),
        ),
        end=button(
            "End", "g.end", height=44, padding="6px 16px", width=64, label="{{ g.endLabel }}"
        ),
    )
    return (
        '<ul style="list-style: none; margin: 0; padding: 0">'
        + each("guests", "g", person, count=1)
        + "</ul>"
    )


def connected_now():
    """A slim line at the bottom. With several people it opens to a list."""
    summary = fill(
        """
        <div style="$line; min-height: 56px; padding: 6px 16px 6px 28px">
          <button type="button" onClick="{{ toggle }}" aria-expanded="{{ opened }}"
            style="$bare; $who">$picture $words
            <span style="flex: none; transform: {{ chevron }}">$arrow</span></button>
          $end_all
        </div>""",
        line=ROW,
        who=WHO,
        picture=count_picture("crowd"),
        words=words("{{ crowd.title }}", "{{ crowd.meta }}"),
        arrow=icon("up", 24, "{{ c.muted }}", 1.6),
        end_all=button("End all", "endAll", height=44, padding="6px 16px"),
    )
    return when(
        "live",
        fill(
            """
            <section role="status" aria-label="Connected now" style="flex: none; max-height: 70%;
              overflow-y: auto; scrollbar-width: none; box-sizing: border-box;
              padding: 6px max(0px, calc(50% - 312px)) 14px; background: {{ c.card }}">
              $summary $people
            </section>""",
            summary=when("several", summary),
            people=when("listed", connected_people(opens_page=True), shown=True),
        ),
    )


# ---------------------------------------------------------------- the other pages


def about_device(picture, text):
    return fill(
        '<div style="flex: none; display: flex; align-items: center; gap: 16px; '
        'padding: 4px 16px">$picture<p style="margin: 0; color: {{ c.pageMuted }}">$text</p></div>',
        picture=device_picture(picture),
        text=text,
    )


def computer():
    return page(
        "isComputer",
        "{{ now.name }}",
        about_device("now", "{{ now.about }}")
        + button("Connect", "call", "main")
        + rows(
            row(words("ID", "{{ now.code }}"), copy_button("Id")),
            row(words("Address", "{{ now.addr }}"), copy_button("Address")),
            row(words("You last connected"), value("{{ now.last }}")),
        )
        + when("saved", button("Forget this device…", "askForget", "danger"), shown=True),
    )


def visitor():
    rights = rows(
        row(words("See this screen"), value("Always")),
        each("visitor.rights", "r", switch("r", big=True), count=3),
    )
    return page(
        "isVisitor",
        "{{ visitor.name }}",
        about_device("visitor", "Connected since {{ visitor.since }}")
        + section("What it can do now", rights)
        + button("End session", "visitor.end", "main"),
    )


def access():
    choices = each("choices", "a", radio("{{ a.label }}", "{{ a.text }}", "a.on", "a.pick"))
    refused = when(
        "refused",
        '<div role="alert">'
        + rows(
            row(
                icon("warning", 24, "{{ c.danger }}", 1.6),
                words(
                    "Android did not allow it",
                    "Others can connect once you choose again and confirm Android’s question.",
                ),
            )
        )
        + "</div>",
    )
    password = when(
        "hasPassword",
        rows(
            link_row(
                "askPassword",
                words(
                    "Change the password",
                    "After a restart, open {{ b.company }} once. Android asks you again.",
                ),
            )
        ),
    )
    only_watch = when(
        "onlyWatch",
        rows(
            row(
                words(
                    "Others can only watch",
                    "To let them tap and type, turn on {{ b.company }} in Android’s "
                    "Accessibility settings.",
                )
            ),
            link_row("allowTouch", words("Open Accessibility settings")),
        ),
        shown=True,
    )
    let_in = when(
        "letIn.some",
        row(
            device_picture("letIn"),
            words("Home office", "See and control"),
            button("Make it ask", "makeItAsk", "text", padding="8px 4px"),
        ),
        shown=True,
    ) + when("letIn.none", row(words("Everyone is asked", "No device gets in by itself.")))
    return page(
        "isAccess",
        "Who can connect",
        refused
        + rows(choices)
        + password
        + only_watch
        + section("Let in without asking", rows(let_in)),
    )


def activity():
    entry = row(
        words("{{ l.who }}", "{{ l.what }}"),
        fill(
            '<span style="flex: none; text-align: right; $size; $muted">'
            '<span style="display: block">{{ l.at }}</span>'
            '<span style="display: block">{{ l.long }}</span></span>',
            size=SMALL,
        ),
    )
    day = section("{{ y.day }}", people_card(each("y.rows", "l", entry, count=2)))
    return page("isActivity", "Activity", each("days", "y", day, count=4))


def settings():
    this_phone_settings = section(
        "This phone",
        rows(
            row(words("Name", "From Android’s settings"), value("Priya’s Pixel")),
            row(words("Address on your network", "192.168.1.52:46464"), copy_button("Address")),
            link_row("goActivity", words("Activity")),
        ),
    )
    no_sound = when(
        "soundRefused",
        '<div role="alert">'
        + row(
            icon("warning", 24, "{{ c.danger }}", 1.6),
            words(
                "Android did not allow it",
                "Allow “Microphone” in Android’s settings. There is no permission for the sound "
                "alone. The microphone stays off.",
            ),
        )
        + "</div>"
        + link_row("allowSound", words("Open Android’s settings")),
    )
    sharing = section(
        "Sharing",
        rows(
            switch(
                "on.sound",
                "Share the sound",
                "Others hear what this phone plays, also when it is muted. Never the microphone. "
                "Android still asks to record audio.",
                big=True,
            ),
            no_sound,
            switch("on.clipboard", "Share the clipboard", big=True),
            switch("on.files", "Send and receive files", big=True),
        ),
    )
    control = rows(
        radio("Mouse", "Drag to move the pointer, tap to click", "mode.mouse", "mode.pickMouse"),
        radio("Touch", "Tap exactly where you want to click", "mode.touch", "mode.pickTouch"),
    )
    theme = row(words("Theme"), drop_down("Theme", "theme", "pickTheme", "themes"))
    about = rows(
        row(words("{{ b.company }}", "{{ about }}")),
        when("b.privacy", link_row("goBack", words("Privacy policy"))),
    )
    return page(
        "isSettings",
        "Settings",
        when("hosts", this_phone_settings + sharing, shown=True)
        + section("Controlling a computer", control)
        + section("Appearance", rows(theme))
        + section("About", about),
    )


def note():
    """Before and after a session: what happens, and what to do next."""
    code = fill(
        """
        <div style="width: 100%; box-sizing: border-box; padding: 16px;
          border-radius: {{ round }}; background: {{ c.card }}; color: {{ c.ink }}">
          <p style="$code">418 902</p>
          <p style="margin: 2px 0 0; $size; $muted">They must see this same code</p>
        </div>""",
        code=CODE,
        size=SMALL,
    )
    password = fill(
        """
        <label style="width: 100%; display: flex; flex-direction: column; gap: 6px;
          text-align: left"><span style="color: {{ c.pageMuted }}">{{ note.password }}</span>
          <span style="display: flex; gap: 8px">
            <input type="password" style="flex: 1 1 auto; min-width: 0; min-height: 48px;
              box-sizing: border-box; padding: 6px 16px; border: 0;
              border-radius: {{ round }}; background: {{ c.card }}; color: {{ c.ink }};
              font: inherit">
            $connect
          </span>
        </label>""",
        connect=when("note.first", button("Connect", "answer", "main"), shown=True)
        + when("note.again", button("Connect", "answer", "page")),
    )
    busy = (
        '<progress aria-label="Connecting" style="width: 200px; '
        'accent-color: {{ c.lit }}"></progress>'
    )
    return when(
        "isNote",
        fill(
            """
            <div style="$frame; flex: none; height: 32px"></div>
            <main style="flex: 1 1 0; min-height: 0; overflow-y: auto; scrollbar-width: none;
              box-sizing: border-box; padding: 24px 28px; display: flex; flex-direction: column;
              text-align: center">
              <div style="width: 100%; max-width: 420px; margin: auto; display: flex;
                flex-direction: column; align-items: center; gap: 22px">
                $picture
                <div>
                  <h1 style="$heading; font-size: 20px; line-height: 26px">{{ note.title }}</h1>
                  <p style="margin: 8px 0 0; color: {{ c.pageMuted }}">{{ note.text }}</p>
                </div>
                $busy $code $password
                <div style="width: 100%; display: flex; flex-direction: column; gap: 10px">
                  $again $forget $close
                </div>
              </div>
            </main>""",
            frame=FRAME,
            picture=device_picture("now"),
            heading=HEADING,
            busy=when("note.busy", busy),
            code=when("note.code", code),
            password=when("note.password", password),
            again=when("note.again", button("{{ note.again }}", "call", "main")),
            forget=when("note.forget", button("Forget this device…", "askForget", "danger")),
            close=button("{{ note.close }}", "goHome", "page"),
        ),
    )


# ---------------------------------------------------------------- during a session

VISITORS = [
    ("08:55", "Martin Oduya", "Halden Print", "Ana"),
    ("09:10", "Parcel delivery", "", "Front desk"),
    ("09:30", "Leila Haddad", "Norrvik Foods", "Karim"),
    ("09:45", "Tom Whitby", "Whitby &amp; Sons", "Karim"),
    ("10:15", "Ines Marques", "Lift inspection", "Priya"),
    ("10:30", "Joost de Wit", "Interview", "Ana"),
    ("11:00", "Farah Aziz", "Norrvik Foods", "Karim"),
    ("11:30", "Paul Kerr", "Fire alarm test", "Priya"),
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
]


def computer_picture():
    """The other computer's screen: another program, so it keeps its own look in every brand."""
    lines = "".join(
        '<p style="margin: 0; padding: 0.65em 1em; display: grid; grid-template-columns: '
        f'14% 34% 34% 18%{"; background: #dbe9f5" if visitor[0] == "10:15" else ""}">'
        + "".join(f"<span>{text}</span>" for text in visitor)
        + "</p>"
        for visitor in VISITORS
    )
    return fill(
        """
        <div aria-label="The screen of Front desk PC" style="position: absolute;
          left: {{ zoom.x }}; top: {{ zoom.y }}; width: {{ zoom.width }};
          height: {{ zoom.height }}; background: #41677e; color: #1b1b1b;
          font-family: 'Segoe UI', system-ui, sans-serif; font-size: {{ zoom.text }};
          line-height: 1.4">
          <div style="position: absolute; left: 6%; top: 8%; width: 84%; background: #ffffff">
            <p style="margin: 0; padding: 0.6em 1em; background: #f1f1f1">Visitor book,
              Tuesday 22 December</p>
            <p style="margin: 0; padding: 0.9em 1em 0.5em; display: flex; gap: 0.6em">
              <span style="padding: 0.4em 1em; background: #1f6fae; color: #ffffff">Sign in a
                visitor</span>
              <span style="padding: 0.4em 1em; background: #e6e6e6">Sign out</span>
            </p>
            $lines
          </div>
          <div style="position: absolute; left: 0; right: 0; bottom: 0; height: 6%;
            background: #e9eef1"></div>
        </div>
        <sc-if value="{{ pointer }}" hint-placeholder-val="{{ true }}">
          <svg width="22" height="32" viewBox="0 0 18 26" aria-hidden="true"
            style="position: absolute; left: 44%; top: 50%">
            <path d="M1.500 1.500v19l4.600-4.300l3.200 7.600l3.600-1.500l-3.200-7.500h6.400z"
              fill="#ffffff" stroke="#111111" stroke-width="1.400" stroke-linejoin="round"></path>
          </svg>
        </sc-if>""",
        lines=lines,
    )


def phone_picture():
    lines = "".join(
        '<p style="margin: 0; display: flex; justify-content: space-between; gap: 8px; '
        f'padding: 9px 14px{"; background: #e4ebdc" if name == "Napkins, white" else ""}">'
        f'<span>{name}</span><span style="color: #5b6156">{amount}</span></p>'
        for name, amount in STOCK
    )
    return fill(
        """
        <div aria-label="The screen of Priya’s Pixel" style="position: absolute;
          inset: 12px auto 12px 50%; transform: translateX(-50%); aspect-ratio: 9 / 19.5;
          overflow: hidden; border-radius: 16px; background: #fbfaf7; color: #22261f;
          font-size: 12px; line-height: 16px">
          <p style="margin: 0; padding: 26px 14px 8px; font-size: 17px; line-height: 22px;
            font-weight: 600">Stock count</p>
          $lines
        </div>""",
        lines=lines,
    )


def tool(name, picture, click="", pressed="", ground="none", ink="inherit", slim=False):
    """A button of the toolbar: always an icon with its name below it."""
    return fill(
        '<button type="button"$click$pressed style="$bare; flex: 1 1 0; min-width: 0; '
        "min-height: $height; padding: $padding; border-radius: {{ round }}; background: $ground; "
        "color: $ink; font-size: 12px; line-height: 16px; display: flex; flex-direction: column; "
        'align-items: center; justify-content: center; gap: $gap">$icon'
        '<span style="max-width: 100%; $one_line">$name</span></button>',
        click=' onClick="{{ %s }}"' % click if click else "",
        pressed=' aria-pressed="{{ %s }}"' % pressed if pressed else "",
        height="44px" if slim else "56px",
        padding="2px" if slim else "6px 2px",
        gap="2px" if slim else "4px",
        ground=ground,
        ink=ink,
        icon=icon(picture, 20 if slim else 22, stroke=2.8 if picture == "more" else 1.5),
        name=name,
    )


def extra_keys():
    key = fill("""
        <button type="button" onClick="{{ k.press }}" aria-pressed="{{ k.held }}" style="flex: none;
          min-width: 48px; min-height: 44px; padding: 4px 12px; border: 0;
          border-radius: {{ round }}; background: {{ k.bg }}; color: {{ k.ink }}; font: inherit;
          cursor: pointer">{{ k.label }}</button>""")
    return (
        '<div role="group" aria-label="Extra keys" style="flex: none; display: flex; gap: 6px; '
        'overflow-x: auto; scrollbar-width: none; padding: 8px 12px 2px">'
        + each("extraKeys", "k", key, count=10)
        + "</div>"
    )


def file_line():
    """Files between this phone and a computer. It lies over the picture, so nothing moves."""
    small = {"height": 44, "padding": "6px 16px"}
    close = fill(
        '<button type="button" aria-label="Close" onClick="{{ closeLine }}" style="$bare; '
        'flex: none; width: 44px; height: 44px; display: grid; place-items: center">$cross</button>',
        cross=icon("close", 20, stroke=1.6),
    )
    progress = fill(
        """
        <div role="progressbar" aria-label="{{ line.title }}" style="height: 4px;
          margin: 10px 16px 0 0; border-radius: 2px; background: {{ c.rest }}; overflow: hidden">
          <div style="width: 64%; height: 4px; background: {{ c.lit }}"></div></div>
        <p style="margin: 8px 16px 0 0; $size; $muted">Keep {{ b.company }} open until this is
          done.</p>""",
        size=SMALL,
    )
    return when(
        "hasLine",
        fill(
            """
            <section role="status" aria-label="Files" style="position: absolute; right: 12px;
              bottom: 12px; width: min(390px, calc(100% - 24px)); box-sizing: border-box;
              padding: 12px 0 12px 16px; border-radius: {{ round }}; background: {{ c.sheet }};
              color: {{ c.ink }}; box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35)">
              <div style="display: flex; align-items: center; gap: 4px;
                padding-right: {{ line.side }}">
                <p style="flex: 1 1 0; min-width: 0; margin: 0 8px 0 0">
                  <span style="display: block">{{ line.title }}</span>
                  <span style="display: block; $size; color: {{ line.ink }}">{{ line.text }}</span>
                </p>
                $button $cancel $close
              </div>
              $progress
            </section>""",
            size=SMALL,
            button=when("line.next", button("{{ line.next }}", "closeLine", "main", **small)),
            cancel=when("line.moves", button("Cancel", "closeLine", **small)),
            close=when("line.waits", close),
            progress=when("line.moves", progress),
        ),
    )


def picture():
    """The other device's screen."""
    return fill(
        '<main style="flex: 1 1 0; min-height: 0; position: relative; overflow: hidden; '
        'background: #26292b">$picture</main>',
        picture=when("isPc", computer_picture(), shown=True)
        + when("isPhone", phone_picture())
        + file_line(),
    )


def phone_buttons(slim=False):
    """The buttons that a phone has below its screen."""
    return (
        tool("Back", "back", slim=slim)
        + tool("Home", "home", slim=slim)
        + tool("Recent", "recent", slim=slim)
    )


def tools(slim=False):
    return (
        when("controlsPc", tool("{{ mode.name }}", "mouse", "mode.swap", slim=slim), shown=True)
        + when("mayControl", tool("Keyboard", "keys", slim=slim), shown=True)
        + when(
            "controlsPc",
            tool("Keys", "special", "flipKeys", "keysOpen", "{{ keysBg }}", slim=slim),
            shown=True,
        )
        + when("zoomed", tool("Fit", "small", "flipZoom", slim=slim), shown=True)
        + when("fitted", tool("Zoom in", "full", "flipZoom", slim=slim))
        + tool("More", "more", "openMore", slim=slim)
    )


def watched():
    """The small amber screen that stays in sight while people are connected to this phone."""
    return when(
        "watched",
        fill(
            '<button type="button" onClick="{{ showPeople }}" aria-label="{{ crowd.label }}" '
            'style="$bare; $square">$picture</button>',
            square=SQUARE,
            picture=count_picture("crowdInFrame"),
        ),
    )


def session():
    return when(
        "isSession",
        fill(
            """
            <header style="$frame; display: flex; align-items: center; gap: 10px;
              padding: 32px 12px 8px 16px">
              <p style="flex: 1 1 auto; min-width: 0; margin: 0">
                <span style="display: block; $one_line; font-family: {{ headFont }};
                  font-weight: 600">{{ now.name }}</span>
                <span style="display: block; $size; color: {{ c.f.muted }}">{{ codeText }}</span>
              </p>
              $watched
              <button type="button" onClick="{{ leave }}" style="flex: none; min-height: 44px;
                padding: 6px 16px; border: 0; border-radius: {{ round }};
                background: {{ c.f.main }}; color: {{ c.f.onMain }}; font: inherit;
                font-weight: 600; cursor: pointer">Disconnect</button>
            </header>
            $picture
            <footer style="$frame; padding-bottom: 18px">
              $extra_keys $phone_buttons
              <div role="toolbar" aria-label="Session tools" style="display: flex; gap: 4px;
                padding: 6px 12px 0">$tools</div>
            </footer>""",
            frame=FRAME,
            size=SMALL,
            watched=watched(),
            picture=picture(),
            extra_keys=when("keysOpen", extra_keys()),
            phone_buttons=when(
                "controlsPhone",
                '<div style="display: flex; gap: 4px; padding: 6px 12px 0">'
                + phone_buttons()
                + "</div>",
            ),
            tools=tools(),
        ),
    )


def session_sideways():
    """The tools go to the side, so that a wide screen gets the full height."""
    return when(
        "isSideways",
        fill(
            """
            <div style="flex: 1 1 0; min-width: 0; display: flex; flex-direction: column">
              $picture $extra_keys
            </div>
            <div role="toolbar" aria-label="Session tools" style="$frame; width: 88px;
              box-sizing: border-box; padding: 6px; overflow-y: auto; scrollbar-width: none;
              display: flex; flex-direction: column; align-items: stretch; gap: 2px">
              $disconnect <div style="display: grid; place-items: center">$watched</div>
              $phone_buttons $tools
            </div>""",
            frame=FRAME,
            picture=picture(),
            extra_keys=when("keysOpen", f'<div style="{FRAME}">{extra_keys()}</div>'),
            disconnect=tool(
                "Disconnect",
                "close",
                "leave",
                ground="{{ c.f.main }}",
                ink="{{ c.f.onMain }}",
                slim=True,
            ),
            watched=watched(),
            phone_buttons=when("controlsPhone", phone_buttons(slim=True)),
            tools=tools(slim=True),
        ),
    )


# ---------------------------------------------------------------- sheets


def sheet_title(title, text=""):
    return fill(
        """
        <div>
          <h1 style="$heading; font-size: 20px; line-height: 26px">$title</h1>
          $text
        </div>""",
        heading=HEADING,
        title=title,
        text=(
            fill('<p style="margin: 4px 0 0; $size; $muted">$text</p>', size=SMALL, text=text)
            if text
            else ""
        ),
    )


def two_buttons(first, second):
    return (
        '<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px">'
        f"{first}{second}</div>"
    )


def someone_asks():
    box = {"size": 22}
    who = fill(
        """
        <div style="display: flex; align-items: center; gap: 14px">
          $picture
          <div style="min-width: 0">
            <h1 style="$heading; font-size: 20px; line-height: 26px">Karim’s PC wants to connect</h1>
            <p style="margin: 0; $size; $muted">Windows, XV4B-7MEJ-QR3S, 203.0.113.131</p>
          </div>
        </div>
        <div style="padding: 12px 16px; border-radius: {{ round }}; background: {{ c.group }}">
          <p style="$code">418 902</p>
          <p style="margin: 0; $size; $muted">Karim must see this same code. If not, decline.</p>
        </div>""",
        picture=device_picture("caller"),
        code=CODE,
        heading=HEADING,
        size=SMALL,
    )
    permissions = (
        '<fieldset style="min-width: 0; margin: 0; padding: 0; border: 0">'
        '<legend style="padding: 0; font-weight: 600">It may</legend>'
        + checkbox("See this screen", "yes", **box)
        + when(
            "sharesSound", checkbox("Hear what this phone plays", "maySound", "flipSound", **box)
        )
        + checkbox("Tap and type on this phone", "mayTap", "flipTap", **box)
        + checkbox("Share the clipboard", "mayClipboard", "flipClipboard", **box)
        + "</fieldset>"
    )
    return sheet(
        "asking",
        "Karim’s PC wants to connect",
        who
        + permissions
        + checkbox("Let it in without asking from now on", "always", "flipAlways", **box)
        + two_buttons(button("Decline", "close"), button("Allow", "close", "main")),
    )


def set_password():
    field = """
      <label style="display: flex; flex-direction: column; gap: 6px"><span>$title</span>
        <input type="password" value="{{ $text }}" onChange="{{ $change }}"
          autocomplete="new-password" style="min-height: 48px; box-sizing: border-box;
          padding: 6px 16px; border: 0; border-radius: {{ round }}; background: {{ c.group }};
          color: {{ c.ink }}; font: inherit">
      </label>"""
    problem = when(
        "problem", '<p role="alert" style="margin: 0; color: {{ c.danger }}">{{ problem }}</p>'
    )
    return sheet(
        "settingPassword",
        "Password for this phone",
        sheet_title(
            "Password for this phone",
            "Anyone who has it can connect without being allowed. At least 8 characters.",
        )
        + fill(field, title="New password", text="password", change="typePassword")
        + fill(field, title="The same again", text="repeat", change="typeRepeat")
        + when(
            "sharesSound",
            checkbox("Hear what this phone plays", "maySound", "flipSound", size=22),
        )
        + problem
        + two_buttons(button("Cancel", "cancelPassword"), button("Save", "savePassword", "main")),
    )


def forget_device():
    return sheet(
        "forgetting",
        "Forget this device",
        sheet_title("Forget {{ now.name }}?", FORGET)
        + two_buttons(button("Cancel", "close"), button("Forget", "forget", "remove")),
    )


def people_during_a_session():
    """Opened with the small amber screen at the top."""
    return sheet(
        "showingPeople",
        "Connected to this phone",
        sheet_title("Connected to this phone")
        + connected_people(opens_page=False, side="0").replace("{{ c.card }}", "{{ c.sheet }}")
        + two_buttons(button("Close", "close"), button("End all", "endAll")),
    )


def more_tools():
    key = fill(
        """
        <button type="button" onClick="{{ close }}" style="$bare; width: 100%; min-height: 44px;
          display: flex; align-items: center; justify-content: space-between; gap: 12px;
          padding: 6px 4px; text-align: left"><span>{{ k.label }}</span>
          <span style="$size; $muted">{{ k.keys }}</span></button>""",
        size=SMALL,
    )
    options = rows(
        when("canHear", switch("on.hears", "Sound", big=True), shown=True),
        when("silent", row(words("Sound", "{{ now.name }} has no sound output"), value("None"))),
        when("mayControl", switch("on.clipboard", "Share the clipboard", big=True), shown=True),
        row(words("Quality"), drop_down("Quality", "quality", "pickQuality", "qualities")),
        when(
            "isPc",
            row(words("Screen"), drop_down("Screen", "monitor", "pickMonitor", "monitors")),
            shown=True,
        ),
        when(
            "mayHidePointer",
            switch("on.theirPointer", "Show the other mouse pointer", big=True),
            shown=True,
        ),
    ).replace("{{ c.card }}", "{{ c.group }}")
    return sheet(
        "moreOpen",
        "More",
        when("sideways", sheet_title("{{ now.name }}", "{{ codeText }}"))
        + when("mayControl", f'<div>{each("keyList", "k", key, count=6)}</div>', shown=True)
        + options
        + button("Done", "close"),
    )


def build():
    body = fill(
        """
        <div style="position: relative; width: {{ width }}; height: {{ height }};
          box-sizing: border-box; overflow: hidden; display: flex;
          flex-direction: {{ direction }}; color-scheme: {{ c.scheme }};
          font-family: {{ font }}; font-size: 16px; line-height: 22px; overflow-wrap: anywhere;
          background: {{ c.page }};
          color: {{ c.ink }}">$parts</div>""",
        parts=home()
        + computer()
        + visitor()
        + access()
        + activity()
        + settings()
        + note()
        + session()
        + session_sideways()
        + connected_now()
        + someone_asks()
        + set_password()
        + forget_device()
        + people_during_a_session()
        + more_tools(),
    )
    people = {"editor": "enum", "options": [0, 1, 2, 3, 4], "default": 0, "section": "State"}
    system = {
        "editor": "enum",
        "options": ["android", "iphone"],
        "default": "android",
        "section": "State",
    }
    screen = {
        "editor": "enum",
        "options": ["home", "access", "activity", "settings", "session", *NOTES],
        "default": "home",
        "section": "State",
    }
    choices = {"people": people, "system": system, "screen": screen}
    return {"Phone": app("Main screen", body, "phone.js", 390, 844, **choices)}
