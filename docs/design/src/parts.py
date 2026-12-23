"""The building blocks of every screen.

A piece of HTML here is plain text with two kinds of gaps:

    $name         filled in by this program, for shared styles and parts
    {{ name }}    filled in on the canvas, with a value from the screen's .js file

A colour is always a role, never a fixed value: {{ c.… }} on the page and {{ c.f.… }} on the
frame. The roles are worked out from the company's brand in brand.js.
"""

import json
import re
from pathlib import Path
from string import Template

HERE = Path(__file__).parent

BRANDS = [
    "CrossDesk",
    "Oakfen Health",
    "Fennick Logistics",
    "Quillmoor College",
    "Marrow & Tide Architects",
    "Solenne Municipal Water and Energy Services",
]

FONTS = [
    "Archivo:wght@400..700",
    "Barlow:wght@400;600",
    "Barlow+Condensed:wght@600",
    "Figtree:wght@400..700",
    "Lexend:wght@400..700",
    "Roboto:wght@400..700",
    "Source+Code+Pro:wght@400",
    "Source+Sans+3:wght@400..700",
    "Source+Serif+4:wght@400..700",
]

# Sentences that the computer and the phone share.
FIRST_START = "Computers you connect to stay here. Others on your network show up by themselves."
FORGET = "It leaves your saved devices. To connect again you need its ID or address."

# The names of the messages before and after a session: the entries of NOTES in words.js.
_messages = (HERE / "words.js").read_text().split("const NOTES = {")[1].split("\n};")[0]
NOTES = re.findall(r"^  (\w+): {$", _messages, re.MULTILINE)

# Styles that many parts share. Every piece of HTML can use them by name, such as $small.
STYLES = {
    "muted": "color: {{ c.muted }}",
    "small": "font-size: 12px; line-height: 16px",
    "one_line": "overflow: hidden; text-overflow: ellipsis; white-space: nowrap",
    "bare": "border: 0; background: none; color: inherit; font: inherit; cursor: pointer",
    "heading": "margin: 0; font-family: {{ b.headFont }}; font-weight: 600",
    "code": "margin: 0; font-family: {{ b.headFont }}; font-size: 24px; line-height: 32px; "
    "font-weight: 600; letter-spacing: 0.02em; font-variant-numeric: tabular-nums",
    "group": "display: flex; flex-direction: column; gap: 2px; "
    "border-radius: {{ b.outer }}; overflow: hidden",
    "row": "display: flex; flex-wrap: wrap; align-items: center; gap: 6px 16px; "
    "box-sizing: border-box; padding: 8px 12px 8px 16px; background: {{ c.group }}",
}


def fill(html, /, **values):
    """Puts values into the $gaps: fill('<p style="$small">$text</p>', text="Hello")."""
    return Template(html).substitute({**STYLES, **values})


def when(name, html, shown=False):
    """The HTML, only while the value is true. `shown` is what appears while the canvas loads."""
    return fill(
        '<sc-if value="{{ $name }}" hint-placeholder-val="{{ $shown }}">$html</sc-if>',
        name=name,
        shown=str(shown).lower(),
        html=html,
    )


def each(items, item, html, count=3):
    """The HTML once for every item of a list. `count` is how many appear while loading."""
    return fill(
        '<sc-for list="{{ $items }}" as="$item" hint-placeholder-count="$count">$html</sc-for>',
        items=items,
        item=item,
        count=count,
        html=html,
    )


# ---------------------------------------------------------------- pictures

# Line drawings on a 20 by 20 grid.
ICONS = {
    "back": "M13.500 4.500L7 10l6.500 5.500z",
    "clipboard": "M7 4H4.500v13h11V4H13M7 2.800h6v2.700H7zM7.200 11l2 2l3.600-3.800",
    "close": "M5 5l10 10M15 5L5 15",
    "down": "M5 8l5 5l5-5",
    "eye": "M2 10c2-3.700 4.700-5.500 8-5.500s6 1.800 8 5.500c-2 3.700-4.700 5.500-8 5.500"
    "S4 13.700 2 10zM10 7.500a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5z",
    "file": "M4.500 2.500h7l4 4v11h-11zM10 14.500V9.500M7.800 11.500L10 9.300l2.200 2.200",
    "full": "M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4",
    "help": "M10 2.500a7.500 7.500 0 1 0 0 15a7.500 7.500 0 0 0 0-15zM7.800 8"
    "a2.200 2.200 0 1 1 3.300 1.900c-.8.500-1.100.9-1.100 1.700M10 14h.01",
    "home": "M10 4a6 6 0 1 0 0 12a6 6 0 0 0 0-12z",
    "keys": "M2 5.500h16v9H2zM5.500 8.700h.01M8.500 8.700h.01M11.500 8.700h.01M14.500 8.700h.01"
    "M6.500 11.700h7",
    "left": "M12 5l-5 5l5 5",
    "more": "M4.500 10h.01M10 10h.01M15.500 10h.01",
    "mouse": "M5 3l10 6.500l-4.400 1l2.400 4.700l-2 1l-2.400-4.700L5 14.500z",
    "phone": "M6 2.500h8v15H6zM9 15h2",
    "pin": "M7 3h6l-1 5l2.500 3h-9L8 8zM10 11v6",
    "recent": "M4.500 4.500h11v11h-11z",
    "right": "M8 5l5 5l-5 5",
    "search": "M8.700 3.500a5.200 5.200 0 1 0 0 10.400a5.200 5.200 0 0 0 0-10.400zM12.600 12.600l4 4",
    "sliders": "M3 6h7M15.500 6h1.500M3 14h1.500M10 14h7"
    "M13 3.500a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5z"
    "M7 11.500a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5z",
    "small": "M7 3v4H3M17 7h-4V3M13 17v-4h4M3 13h4v4",
    "sound": "M3 7.700v4.600h3l4 3.500V4.200l-4 3.500zM12.800 7.600a3.400 3.400 0 0 1 0 4.800"
    "M15.200 5.200a6.800 6.800 0 0 1 0 9.600",
    "sound-off": "M3 7.700v4.600h3l4 3.500V4.200l-4 3.500zM13 8l4 4M17 8l-4 4",
    "special": "M7 7h6v6H7zM7 7V5a2 2 0 1 0-2 2zM13 7h2a2 2 0 1 0-2-2zM13 13v2a2 2 0 1 0 2-2z"
    "M7 13H5a2 2 0 1 0 2 2z",
    "tick": "M4.500 10.500l3.500 3.500l7.500-8",
    "up": "M5 12l5-5l5 5",
    "update": "M10 3v9M6.500 8.800l3.500 3.500l3.500-3.500M4 16.500h12",
    "view": "M2.500 4h15v10h-15zM7 17h6",
    "warning": "M10 2.500a7.500 7.500 0 1 0 0 15a7.500 7.500 0 0 0 0-15zM10 6v5M10 13.800h.01",
}


def icon(name, size=18, color="currentColor", stroke=1.5, style=""):
    return fill(
        '<svg width="$size" height="$size" viewBox="0 0 20 20" fill="none" stroke="$color" '
        'stroke-width="$stroke" stroke-linecap="round" stroke-linejoin="round" '
        'aria-hidden="true" style="flex: none; display: block; $style"><path d="$path"></path></svg>',
        size=size,
        color=color,
        stroke=stroke,
        style=style,
        path=ICONS[name],
    )


# The small screen that stands for a device, on a 32 by 32 grid. Its values come from
# picture() in data.js: px is the size, lamp the colour of the screen, glow the sign on it.
MONITOR = (
    '<rect x="1" y="4" width="30" height="20" rx="3" fill="{{ $device.lamp }}"></rect>'
    '<rect x="9" y="26" width="14" height="2.500" rx="1.250" fill="{{ $device.lamp }}"></rect>'
)
DEVICES = {
    "windows": MONITOR + '<path d="M11.500 9.500h4v4h-4zM16.500 9.500h4v4h-4zM11.500 14.500h4v4h-4z'
    'M16.500 14.500h4v4h-4z" fill="{{ $device.glow }}"></path>',
    "linux": MONITOR + '<path d="M10.500 10l4.500 4l-4.500 4M16.500 18h5" fill="none" '
    'stroke="{{ $device.glow }}" stroke-width="2"></path>',
    "android": '<rect x="7.500" y="1.500" width="17" height="29" rx="3.500" '
    'fill="{{ $device.lamp }}"></rect>'
    '<path d="M11 18.500a5 5 0 0 1 10 0z" fill="{{ $device.glow }}"></path>'
    '<path d="M12.200 12l1.500 2.200M19.800 12l-1.500 2.200" stroke="{{ $device.glow }}" '
    'stroke-width="1.200"></path>',
    "iphone": '<rect x="7.500" y="1.500" width="17" height="29" rx="4.500" '
    'fill="{{ $device.lamp }}"></rect>'
    '<rect x="12.500" y="4" width="7" height="2.200" rx="1.100" fill="{{ $device.glow }}"></rect>',
}
NUMBER = MONITOR + (
    '<text x="16" y="19" text-anchor="middle" font-size="14" font-weight="600" '
    'fill="{{ $device.glow }}">{{ $device.n }}</text>'
)


def _device_svg(drawing, device):
    return fill(
        '<svg width="28" height="28" viewBox="0 0 32 32" aria-hidden="true" style="flex: none; '
        'display: block; width: {{ $device.px }}; height: {{ $device.px }}">' + drawing + "</svg>",
        device=device,
    )


def device_picture(device):
    """The picture of one device. `device` is the name of the value that holds it."""
    return "".join(
        when(f"{device}.{system}", _device_svg(drawing, device), shown=system == "windows")
        for system, drawing in DEVICES.items()
    )


def count_picture(device):
    """The same screen with a number on it: how many people are connected."""
    return _device_svg(NUMBER, device)


# ---------------------------------------------------------------- text and controls
# Heights are minimums, so a company font that is larger can make everything grow.

BUTTONS = {
    "main": ("c.fill", "c.onFill", 600),
    "plain": ("c.button", "c.ink", 400),
    "danger": ("c.button", "c.danger", 400),
    "frame": ("c.f.field", "c.f.fieldInk", 400),
    "frame-main": ("c.f.main", "c.f.onMain", 600),
}
BUTTON = (
    "flex: none; box-sizing: border-box; min-width: ${width}px; min-height: 32px; "
    "padding: 4px 14px; border: 0; border-radius: {{ b.corner }}; background: {{ $ground }}; "
    "color: {{ $ink }}; font: inherit; font-weight: $weight; text-align: center; "
    "text-decoration: none; cursor: pointer; $style"
)


def _button_style(kind, width, style):
    ground, ink, weight = BUTTONS[kind]
    return fill(BUTTON, width=width, ground=ground, ink=ink, weight=weight, style=style)


def button(text, click="", kind="plain", width=0, style="", label="", submit=False):
    """A button. `label` is what a screen reader says, when the text alone is not enough."""
    return fill(
        '<button type="$type"$click$label style="$look">$text</button>',
        type="submit" if submit else "button",
        click=' onClick="{{ %s }}"' % click if click else "",
        label=f' aria-label="{label}"' if label else "",
        look=_button_style(kind, width, style),
        text=text,
    )


def link_button(text, screen, kind="plain", width=0, style=""):
    """A link to another screen of the prototype that looks like a button."""
    return fill(
        '<a href="$screen.dc.html" style="$look; display: inline-block">$text</a>',
        screen=screen,
        look="line-height: 24px; "
        + _button_style(kind, width, style).replace("font: inherit; ", ""),
        text=text,
    )


def label(title, hint=""):
    """What a row is about: a title and, if it helps, one short line below it."""
    return fill(
        '<div style="flex: 1 1 180px; min-width: 0"><p style="margin: 0">$title</p>$hint</div>',
        title=title,
        hint=fill('<p style="margin: 0; $small; $muted">$hint</p>', hint=hint) if hint else "",
    )


def value(text):
    return fill('<p style="margin: 0; padding-right: 4px; $muted">$text</p>', text=text)


def row(title, hint="", *controls, picture="", height=48):
    """One line of a group: what it is on the left, its value and control on the right."""
    side = fill(
        '<div style="flex: 0 1 auto; min-width: 0; display: flex; flex-wrap: wrap; '
        'align-items: center; gap: 6px 16px">$controls</div>',
        controls="".join(controls),
    )
    return fill(
        '<div style="$row; min-height: ${height}px">$picture$label$side</div>',
        height=height,
        picture=picture,
        label=label(title, hint),
        side=side if controls else "",
    )


def group(*rows):
    """Rows that belong together: one soft block, with a small gap instead of a line."""
    return fill('<div style="$group">$rows</div>', rows="".join(rows))


def section(name, title, content, link=""):
    return fill(
        """
        <section aria-labelledby="$name">
          <div style="display: flex; flex-wrap: wrap; align-items: baseline;
            justify-content: space-between; gap: 2px 16px; margin-bottom: 8px">
            <h2 id="$name" style="$heading; font-size: 15px; line-height: 20px">$title</h2>
            $link
          </div>
          $content
        </section>""",
        name=name,
        title=title,
        link=link,
        content=content,
    )


def switch(item, title="", hint="", big=False):
    """A row with an on/off switch. `item` is the name of a value made with toggle() in data.js."""
    width, height = (46, 26) if big else (38, 22)
    return fill(
        """
        <label style="$row; min-height: ${row_height}px; background: {{ $ground }};
          flex-wrap: nowrap; justify-content: space-between; cursor: pointer">
          $label
          <span style="position: relative; flex: none; width: ${width}px; height: ${height}px">
            <span aria-hidden="true" style="display: block; width: ${width}px;
              height: ${height}px; border-radius: ${half}px; background: {{ $item.track }}"></span>
            <span aria-hidden="true" style="position: absolute; top: 2px; left: {{ $item.x }};
              width: ${knob}px; height: ${knob}px; border-radius: 50%;
              background: {{ $item.knob }}"></span>
            <input type="checkbox" role="switch" checked="{{ $item.on }}"
              onChange="{{ $item.flip }}" style="position: absolute; inset: -11px 0;
              width: ${width}px; height: ${touch}px; margin: 0; opacity: 0; cursor: pointer">
          </span>
        </label>""",
        item=item,
        label=label(title or "{{ %s.label }}" % item, hint),
        row_height=60 if big else 48,
        ground="c.card" if big else "c.group",
        width=width,
        height=height,
        half=height // 2,
        knob=height - 4,
        touch=height + 22,
    )


def checkbox(text, checked, change="", size=18):
    """A tick box with its text. Without `change` it is locked. On a phone the size is 22."""
    return fill(
        '<label style="display: flex; align-items: center; gap: 12px; min-height: ${height}px; '
        'cursor: pointer"><input type="checkbox" checked="{{ $checked }}"$change '
        'style="flex: none; width: ${size}px; height: ${size}px; margin: 0; '
        'accent-color: {{ c.fill }}"><span>$text</span></label>',
        text=text,
        checked=checked,
        change=' onChange="{{ %s }}"' % change if change else ' disabled="{{ true }}"',
        size=size,
        height=44 if size > 18 else 32,
    )


def text_field(name, text, width=240):
    return fill(
        '<input type="text" aria-label="$name" value="$text" autocomplete="off" '
        'style="flex: 0 1 auto; width: ${width}px; min-width: 0; min-height: 32px; '
        "box-sizing: border-box; padding: 4px 12px; border: 0; border-radius: {{ b.corner }}; "
        'background: {{ c.sheet }}; color: {{ c.ink }}; font: inherit">',
        name=name,
        text=text,
        width=width,
    )


def select(name, chosen, change, options, height=32, corner="b.corner"):
    """A drop-down list. `options` is the name of a list of {id, label}."""
    return fill(
        """
        <span style="position: relative; flex: 0 1 auto; min-width: 0; max-width: 100%">
          <select aria-label="$name" value="{{ $chosen }}" onChange="{{ $change }}"
            style="appearance: none; -webkit-appearance: none; box-sizing: border-box;
            max-width: 100%; min-height: ${height}px; padding: 4px 34px 4px 14px; border: 0;
            border-radius: {{ $corner }}; background: {{ c.button }}; color: {{ c.ink }};
            font: inherit; text-overflow: ellipsis; cursor: pointer">$options</select>
          $arrow
        </span>""",
        name=name,
        chosen=chosen,
        change=change,
        height=height,
        corner=corner,
        options=each(options, "o", '<option value="{{ o.id }}">{{ o.label }}</option>'),
        arrow=icon(
            "down",
            14,
            style="position: absolute; right: 10px; top: 50%; margin-top: -7px; pointer-events: none",
        ),
    )


def search_field(connect, height, radius, indent, padding, icon_size, stroke, margin="0"):
    """The one field to reach a device: by name, ID or address."""
    return fill(
        """
        <form onSubmit="{{ submit }}" style="flex: none; display: flex; align-items: center;
          min-height: ${height}px; margin: $margin; padding: $padding; border-radius: $radius;
          background: {{ c.f.field }}; color: {{ c.f.fieldInk }}">
          $icon
          <div style="position: relative; flex: 1 1 auto; min-width: 0">
            <sc-if value="{{ blank }}" hint-placeholder-val="{{ true }}">
              <span aria-hidden="true" style="position: absolute; left: ${indent}px; right: 4px;
                top: 0; bottom: 0; line-height: ${height}px; $one_line;
                color: {{ c.f.fieldMuted }}">Connect to name, ID or address</span>
            </sc-if>
            <input type="text" value="{{ query }}" onChange="{{ type }}" autocomplete="off"
              aria-label="Connect to name, ID or address" spellcheck="false"
              style="position: relative; display: block; width: 100%; box-sizing: border-box;
              min-height: ${height}px; margin: 0; padding: 0 8px 0 ${indent}px; border: 0;
              background: transparent; color: inherit; font: inherit">
          </div>
          $connect
        </form>""",
        connect=when("typed", connect),
        height=height,
        radius=radius,
        indent=indent,
        padding=padding,
        margin=margin,
        icon=icon("search", icon_size, "{{ c.f.fieldMuted }}", stroke),
    )


# ---------------------------------------------------------------- the window


def company(symbol=18, text=14, tag="p", logo_height=20, logo_width=180, head_font="b.headFont"):
    """The company in the frame: its symbol with its name, or a wide logo by itself.

    On a phone the name is a heading (h1) and may take two lines.
    """
    two_lines = tag == "h1"
    mark = fill(
        '<svg width="$symbol" height="$symbol" viewBox="0 0 32 32" aria-hidden="true" '
        'style="flex: none; display: block"><path d="{{ b.mark }}" fill="{{ c.f.link }}" '
        'fill-rule="evenodd"></path></svg>',
        symbol=symbol,
    )
    name = fill(
        '$mark<$tag style="margin: 0; min-width: 0; $lines; '
        "font-family: {{ $head_font }}; font-size: ${text}px; line-height: ${line}px; "
        'font-weight: 600">{{ b.company }}</$tag>',
        mark=when("b.mark", mark, shown=True),
        tag=tag,
        head_font=head_font,
        text=text,
        line=round(text * (1.2 if two_lines else 1.4)),
        lines=(
            "overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; "
            "-webkit-line-clamp: 2"
            if two_lines
            else STYLES["one_line"]
        ),
    )
    logo = fill(
        '<$tag style="margin: 0; font-size: 0"><svg role="img" aria-label="{{ b.company }}" '
        'height="$height" viewBox="{{ b.wide.box }}" preserveAspectRatio="xMinYMid meet" '
        'style="display: block; max-width: ${width}px; height: ${height}px">'
        '<path d="{{ b.wide.d }}" fill="{{ c.f.link }}" fill-rule="evenodd"></path></svg></$tag>',
        tag=tag,
        height=logo_height,
        width=logo_width,
    )
    return when("b.plain", name, shown=True) + when("b.wide", logo)


def window_buttons():
    """Minimise, maximise and close. A Mac shows its own three buttons on the left instead.

    Under the pointer the last one is red. A window that fills the screen can be restored: two
    windows, one behind the other."""

    def button(name, path, style="", events=""):
        return fill(
            '<button type="button" aria-label="$name" $events style="$bare; flex: none; '
            'width: 46px; height: 44px; display: grid; place-items: center; $style">'
            '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" '
            'stroke-width="1.100" aria-hidden="true"><path d="$path"></path></svg></button>',
            name=name,
            events=events,
            style=style,
            path=path,
        )

    flip = 'onClick="{{ titleBar.flipMaximised }}"'
    return (
        button("Minimise", "M1 6.500h10")
        + when(
            "titleBar.isNormal", button("Maximise", "M1.500 1.500h9v9h-9z", events=flip), shown=True
        )
        + when(
            "titleBar.isMaximised",
            button("Restore", "M3.500 3.500V1.500h7v7h-2M1.500 3.500h7v7h-7z", events=flip),
        )
        + button(
            "Close",
            "M1 1l10 10M11 1L1 11",
            style="background: {{ titleBar.closeBg }}; color: {{ titleBar.closeInk }}",
            events='onMouseEnter="{{ titleBar.enterClose }}" onMouseLeave="{{ titleBar.leaveClose }}"',
        )
    )


# ---------------------------------------------------------------- whole files


def source(name):
    """The text of a file next to this one."""
    return (HERE / name).read_text().strip()


def _file(title, body, options, script):
    gap = re.search(r"\$[a-z_]+", body)
    assert not gap, f"{title}: nothing was filled in for {gap[0]}"
    fonts = "&amp;".join("family=" + font for font in FONTS)
    return fill(
        """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>$title</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?$fonts&amp;display=swap">
<style>body{margin:0}</style>
</helmet>
$body
</x-dc>
<script type="text/x-dc" data-dc-script data-props='$options'>
$script
</script>
</body>
</html>
""",
        title=title.replace("&", "&amp;"),
        fonts=fonts,
        body=body,
        options=json.dumps(options),
        script=script,
    )


def _company_choice(brand="CrossDesk"):
    return {"editor": "enum", "options": BRANDS, "default": brand, "section": "Company"}


def _dark_choice(dark=False):
    return {"editor": "boolean", "default": dark, "section": "State"}


WIDEST_PICTURE = 900  # up to this width a screen keeps its size, a wider one fills the window


def page_file(title, body, script, width, height, **options):
    """A file with its own script, and the brand rules that every script can use."""
    options["$preview"] = {"width": width, "height": height}
    parts = ("logos.js", "brand.js", "words.js", "data.js", script)
    return _file(title, body, options, "\n".join(source(part) for part in parts))


def app(title, body, script, width, height, **choices):
    """An app of the design, such as the main window. In the canvas's Tweaks panel it can be
    switched to another company, to dark mode, and to the extra `choices`."""
    choices = {"brand": _company_choice(), "dark": _dark_choice(), **choices}
    return page_file(title, body, script, width, height, **choices)


def board(title, app_name, width, height, dark=False, brand="CrossDesk", **values):
    """A screen that shows an app in one state, for example board(…, "Phone", …, people=1)."""
    holes = {True: "yes", 1: "one", 3: "three"}

    def attribute(name, value):
        text = (
            value
            if isinstance(value, str)
            else "{{ %s }}" % ("yes" if value is True else holes[value])
        )
        return f' {name.replace("_", "-")}="{text}"'

    body = fill(
        '<div style="min-height: $page"><dc-import name="$app"$values brand="{{ brand }}" '
        'dark="{{ dark }}" hint-size="100%,${height}px"></dc-import></div>',
        page="100vh" if width > WIDEST_PICTURE else f"{height}px",
        app=app_name,
        values="".join(attribute(name, value) for name, value in values.items()),
        height=height,
    )
    options = {
        "brand": _company_choice(brand),
        "dark": _dark_choice(dark),
        "$preview": {"width": width, "height": height},
    }
    script = fill(
        """class Component extends DCLogic {
  renderVals() {
    const { brand = $brand, dark = $dark } = this.props;
    return { yes: true, one: 1, three: 3, brand, dark };
  }
}""",
        brand=json.dumps(brand),
        dark=json.dumps(dark),
    )
    return _file(title, body, options, script)
