"""What the system shows while the app is closed: on a computer the tray icon with its menu and a
notice, on a phone the notices. The system draws them, so only the words, their order and the icon
are ours. That is why this file has colours and fonts of its own."""

from parts import app, count_picture, each, fill, when

WIDTH, HEIGHT = 760, 480
ITEM = (
    "$bare; width: 100%; min-height: 30px; padding: 4px 12px; border-radius: 4px; text-align: left; "
    "$one_line"
)


def item(text, click=""):
    return fill(
        '<button type="button" role="menuitem"$click style="' + ITEM + '">$text</button>',
        click=' onClick="{{ %s }}"' % click if click else "",
        text=text,
    )


PEOPLE = {"editor": "enum", "options": [0, 1, 2, 3, 4], "default": 1, "section": "State"}


# The company's symbol, or a plain small screen without one.
OWN_ICON = when(
    "b.mark",
    '<svg width="20" height="20" viewBox="0 0 32 32" aria-hidden="true">'
    '<path d="{{ b.mark }}" fill="#333333" fill-rule="evenodd"></path></svg>',
) + when("noMark", count_picture("plain"))
# While people are connected: the amber screen with their number.
ICON = when("live", count_picture("crowd"), shown=True) + when("idle", OWN_ICON)


def computer():
    people = each("guests", "g", item("End session with {{ g.name }}", "g.end"), count=1)
    body = fill(
        """
        <div style="position: relative; width: ${width}px; height: ${height}px; overflow: hidden;
          background: #55707f; color: #1b1b1b; font-size: 14px; line-height: 20px;
          font-family: 'Segoe UI Variable Text', 'Segoe UI', -apple-system, BlinkMacSystemFont,
          'Adwaita Sans', Cantarell, system-ui, sans-serif">

          <section aria-label="Notice" role="status" style="position: absolute; top: 20px;
            right: 20px; width: 320px; box-sizing: border-box; padding: 14px 16px;
            border-radius: 8px; background: #ffffff; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25)">
            <p style="margin: 0; font-weight: 600">{{ notice.title }}</p>
            <p style="margin: 0; color: #575757">{{ notice.text }}</p>
          </section>

          <div role="menu" aria-label="{{ b.company }}" style="position: absolute; right: 108px;
            bottom: 52px; width: max-content; min-width: 300px;
            max-width: 620px; box-sizing: border-box; padding: 6px; border-radius: 8px;
            background: #ffffff; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.25); display: flex;
            flex-direction: column; gap: 10px">
            <div style="display: grid">$copy</div>
            <sc-if value="{{ live }}" hint-placeholder-val="{{ true }}">
              <div style="display: grid">$people $end_all</div>
            </sc-if>
            <div style="display: grid">$open $quit</div>
          </div>

          <div style="position: absolute; left: 0; right: 0; bottom: 0; height: 44px;
            box-sizing: border-box; padding: 0 16px; display: flex; align-items: center;
            justify-content: flex-end; gap: 14px; background: #eceff1">
            <span style="display: grid; place-items: center; width: 32px; height: 32px;
              border-radius: 4px; background: #d5dadd">$icon</span>
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="#333333"
              stroke-width="1.500" stroke-linecap="round" aria-hidden="true">
              <path d="M2.500 8a10.500 10.500 0 0 1 15 0M5.500 11.200a6.300 6.300 0 0 1 9 0M10 15h.01">
              </path></svg>
            <span>10:42</span>
          </div>
        </div>""",
        width=WIDTH,
        height=HEIGHT,
        copy=item("Copy ID K7QM-2XAD-4FTR"),
        people=people,
        end_all=when("several", item("End all sessions", "endAll")),
        open=item("Open {{ b.company }}"),
        quit=item("Quit, so nobody can connect"),
        icon=ICON,
    )
    return app("Window closed: tray menu and notice", body, "tray.js", WIDTH, HEIGHT, people=PEOPLE)


def phone():
    def notice(picture, title, text, *actions):
        return fill(
            """
            <section role="status" style="padding: 14px 16px; border-radius: 24px;
              background: #f4f5f6; display: flex; gap: 14px">
              <span style="flex: none; width: 32px; height: 32px; display: grid;
                place-items: center">$picture</span>
              <div style="flex: 1 1 auto; min-width: 0">
                <p style="margin: 0; font-size: 12px; line-height: 16px; color: #575757">
                  {{ b.company }}</p>
                <p style="margin: 2px 0 0; font-weight: 600">$title</p>
                <p style="margin: 0; font-size: 14px; line-height: 20px; color: #575757">$text</p>
                $actions
              </div>
            </section>""",
            picture=picture,
            title=title,
            text=text,
            actions="".join(actions),
        )

    action = fill("""
        <button type="button" onClick="{{ lasting.act }}" style="$bare; min-height: 44px;
          padding: 8px 0 0; color: #333333; font-size: 14px; font-weight: 600">{{ lasting.action }}
        </button>""")
    asks = notice(
        OWN_ICON,
        "Karim’s PC wants to connect",
        "Open {{ b.company }} to allow or decline.",
    )
    lasting = notice(
        ICON,
        "{{ lasting.title }}",
        "{{ lasting.text }}",
        when("lasting.action", action, shown=True),
    )
    body = fill(
        """
        <div style="width: 390px; height: 844px; box-sizing: border-box; overflow: hidden;
          padding: 48px 12px 12px; background: #2e3a41; color: #1b1b1b;
          font-family: Roboto, system-ui, sans-serif; font-size: 16px; line-height: 22px;
          overflow-wrap: anywhere; display: flex; flex-direction: column; gap: 8px">
          <p style="margin: 0 0 16px; padding: 0 16px; font-size: 32px; line-height: 40px;
            color: #ffffff">10:42</p>
          $asks $lasting
        </div>""",
        asks=asks,
        lasting=lasting,
    )
    stopped = {"editor": "boolean", "default": False, "section": "State"}
    return app("App closed: the notices", body, "tray.js", 390, 844, people=PEOPLE, stopped=stopped)


def build():
    return {"Tray": computer(), "Phone-Notices": phone()}
