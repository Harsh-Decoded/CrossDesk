"""Every screen on the canvas: its file name, its title and the state it starts in.

A board shows one of the apps (Main, Session, Phone) with some values set. The apps themselves and
the pages Tray, Phone-Notices and Brand are boards too. To add a screen: add the state to its app, then one line to
BOARDS and its name to PAGES.
"""

from parts import BRANDS, board

CROSSDESK, OAKFEN, FENNICK, QUILLMOOR, MARROW, SOLENNE, *_ = BRANDS


def desktop(title, height=740, **values):
    return board(title, "Main", 1120, height, **values)


def session(title, **values):
    return board(title, "Session", 1280, 800, **values)


def phone(title, **values):
    return board(title, "Phone", 390, 844, **values)


def iphone(title, **values):
    return board(title, "Phone", 390, 844, system="iphone", **values)


BOARDS = {
    # The main window
    "Computer": desktop("Another computer", open="front"),
    "First-Start": desktop("First start, nothing saved yet", fresh=True),
    "Finding": desktop("Finding a computer", query="ho"),
    "Warning": desktop("This screen cannot be shared", 830, warned=True),
    "Asks": desktop("Someone asks to connect", dialog="ask"),
    "Connected-One": desktop("One person connected", people=1, open="ana"),
    "Connected-Files": desktop("Files during a visit", people=1, open="ana", files=True),
    "Connected-Three": desktop("Three people connected", people=3),
    "Without-Asking": desktop("Who is let in without asking", open="trusted"),
    "Password": desktop(
        "Setting a password, on Windows",
        790,
        dialog="password",
        access="password",
        system="windows",
    ),
    "Forget": desktop("Forgetting a device", open="front", dialog="forget"),
    "Activity": desktop("Activity", open="activity"),
    "Settings": desktop("Settings", 1030, open="settings", update=True),
    "Dark": desktop("Main window, dark", dark=True, people=1),
    # The session window
    "Session-Connecting": session("Connecting", state="connecting"),
    "Session-Waiting": session("Waiting for an answer", state="waiting"),
    "Session-No-Answer": session("Nobody answered", state="noanswer"),
    "Session-Different": session("Another device answers", state="different"),
    "Session-View": session("Choosing size, quality and screen", menu="view"),
    "Session-Keys": session("Sending keys", menu="keys"),
    "Session-Files": session("Sending a file", sending=True),
    "Session-No-Sound": session("The other computer cannot play sound", silent=True),
    "Session-View-Only": session("Only watching", watch=True),
    "Session-Phone": session("Controlling a phone", host="phone"),
    "Session-Full": session("Full screen", full=True),
    "Session-Ended": session("Session ended", state="ended"),
    # Android
    "Phone-First-Start": phone("First start, nothing saved yet", fresh=True),
    "Phone-Finding": phone("Finding a computer", query="ho"),
    "Phone-Computer": phone("Another computer", screen="computer"),
    "Phone-Forget": phone("Forgetting a device", screen="computer", sheet="forget"),
    "Phone-Asks": phone("Someone asks to connect", sheet="ask", sound=True),
    "Phone-One": phone("One person connected", people=1),
    "Phone-Three": phone("Three people connected", people=3, panel=True),
    "Phone-Visitor": phone(
        "What a visitor can do", people=1, screen="visitor", open="studio", sound=True
    ),
    "Phone-Access": phone("Who can connect", screen="access"),
    "Phone-Refused": phone(
        "Android did not allow it", screen="access", access="none", refused=True
    ),
    "Phone-Password": phone(
        "Setting a password", screen="access", access="password", sheet="password", sound=True
    ),
    "Phone-Activity": phone("Activity", screen="activity"),
    "Phone-Settings": phone("Settings", screen="settings"),
    "Phone-Sound-Refused": phone(
        "Android did not allow the sound", screen="settings", soundRefused=True
    ),
    "Phone-Dark": phone("Main screen, dark", dark=True, people=3),
    "Phone-Waiting": phone("Waiting for an answer", screen="waiting"),
    "Phone-No-Answer": phone("Nobody answered", screen="noanswer"),
    "Phone-Different": phone("Another device answers", screen="different"),
    "Phone-Session": phone("During a session", screen="session", keys=True),
    "Phone-Sideways": board("Held sideways", "Phone", 844, 390, sideways=True, screen="session"),
    "Phone-Watching": phone("Only watching", screen="session", watch=True),
    "Phone-More": phone("More tools", screen="session", sheet="more"),
    "Phone-Files-Ready": phone("Files to paste there", screen="session", line="ready"),
    "Phone-Files-Sending": phone("Files on their way", screen="session", line="sending"),
    "Phone-Files-Sideways": board(
        "Files on their way, held sideways",
        "Phone",
        844,
        390,
        sideways=True,
        screen="session",
        line="sending",
    ),
    "Phone-Files-Copied": phone("Files copied there", screen="session", line="copied", dark=True),
    "Phone-Files-Stopped": phone("Files that stopped", screen="session", line="stopped"),
    "Phone-No-Sound": phone(
        "The other computer cannot play sound", screen="session", sheet="more", silent=True
    ),
    "Phone-Phone": phone("Controlling a phone", screen="session", open="pixel"),
    "Phone-Both": phone(
        "People connected during a session", people=3, screen="session", sheet="people"
    ),
    "Phone-Ended": phone("Session ended", screen="ended"),
    # iPhone: the same app, but nobody can connect to it
    "iPhone": iphone("iPhone"),
    "iPhone-Session": iphone("During a session, iPhone", screen="session", fitted=True),
    "iPhone-Settings": iphone("Settings, iPhone", screen="settings"),
    # Proof that nothing depends on one brand: five very different companies
    "Oakfen": desktop(OAKFEN, brand=OAKFEN, people=1),
    "Fennick": desktop(FENNICK, brand=FENNICK, people=3),
    "Quillmoor": desktop(QUILLMOOR, brand=QUILLMOOR, open="activity"),
    "Marrow": desktop(MARROW, brand=MARROW, open="front"),
    "Solenne": desktop(SOLENNE, brand=SOLENNE),
    "Fennick-Session": session(FENNICK + ", during a session", brand=FENNICK, menu="view"),
    "Quillmoor-Dark": desktop(QUILLMOOR + ", dark", brand=QUILLMOOR, dark=True),
    "Oakfen-Phone": phone(OAKFEN + ", phone", brand=OAKFEN, people=1),
    "Fennick-Phone": phone(FENNICK + ", phone", brand=FENNICK, screen="session", keys=True),
    "Quillmoor-Phone": phone(QUILLMOOR + ", phone", brand=QUILLMOOR),
    "Marrow-Phone": phone(MARROW + ", phone", brand=MARROW, screen="waiting"),
    "Solenne-Phone": phone(SOLENNE + ", phone", brand=SOLENNE, people=3),
}

# The pages of the canvas: id, name, and rows of boards with a title above each row.
PAGES = [
    (
        "directions",
        "Desktop",
        {
            "Main window": "Main Computer Finding First-Start Warning",
            "Someone connects, and dark mode": "Asks Connected-One Connected-Files "
            "Connected-Three Dark",
            "Access, activity and settings": "Password Without-Asking Forget Activity Settings",
            "When the window is closed": "Tray",
        },
    ),
    (
        "session",
        "During a session",
        {
            "Connecting": "Session-Connecting Session-Waiting Session-No-Answer Session-Different",
            "Connected": "Session Session-View Session-Keys Session-Files Session-No-Sound",
            "Watching, a phone, full screen and the end": "Session-View-Only Session-Phone "
            "Session-Full Session-Ended",
        },
    ),
    (
        "phone",
        "Phone",
        {
            "Android": "Phone Phone-First-Start Phone-Finding Phone-Computer Phone-Forget "
            "Phone-Access Phone-Refused Phone-Password Phone-Activity Phone-Settings Phone-Sound-Refused Phone-Dark",
            "Android, someone connects": "Phone-Asks Phone-One Phone-Three Phone-Visitor "
            "Phone-Both Phone-Notices",
            "Android, during a session": "Phone-Waiting Phone-No-Answer Phone-Different "
            "Phone-Session Phone-Sideways Phone-More Phone-No-Sound Phone-Watching Phone-Phone Phone-Ended",
            "Files between a phone and a computer": "Phone-Files-Ready Phone-Files-Sending "
            "Phone-Files-Copied Phone-Files-Stopped Phone-Files-Sideways",
            "iPhone": "iPhone iPhone-Session iPhone-Settings",
        },
    ),
    (
        "branding",
        "Your company brand",
        {
            "": "Brand",
            "The same app in five example companies": "Oakfen Fennick Quillmoor Marrow Solenne",
            "Their phones, a session and dark mode": "Oakfen-Phone Fennick-Phone Quillmoor-Phone "
            "Marrow-Phone Solenne-Phone Fennick-Session Quillmoor-Dark",
        },
    ),
]
