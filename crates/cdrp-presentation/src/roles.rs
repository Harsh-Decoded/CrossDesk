//! Every colour a screen uses, by what it is for. Screens never name a colour, only a role.

use serde::Serialize;

use crate::brand::{Brand, Frame};
use crate::color::Color;

/// The colours of a page, in one brand and either light or dark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Roles {
    pub dark: bool,
    /// The page of a computer, menus and dialogs.
    pub sheet: Color,
    /// Rows that belong together on `sheet`.
    pub group: Color,
    /// The page of a phone: like the frame, but light when the frame is dark.
    pub page: Color,
    /// Quieter text on `page`.
    pub page_muted: Color,
    /// Rows that belong together on `page`.
    pub card: Color,
    pub ink: Color,
    pub muted: Color,
    /// Text that opens something.
    pub link: Color,
    /// The one strong button.
    pub fill: Color,
    pub on_fill: Color,
    /// Quiet buttons.
    pub button: Color,
    /// Removing something, and problems.
    pub danger: Color,
    /// Devices on the network, switches that are on, bars of a chart.
    pub lit: Color,
    pub on_lit: Color,
    /// Devices that are not seen now.
    pub unlit: Color,
    pub on_unlit: Color,
    /// A person who is connected.
    pub live: Color,
    pub on_live: Color,
    /// Empty days and empty progress bars.
    pub rest: Color,
    /// A switch that is off.
    pub track: Color,
    pub knob: Color,
    pub frame: FrameRoles,
}

/// The colours of the frame: title bar and device list. The frame can have any colour, even a
/// dark one on a light page, so it has its own set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRoles {
    /// The frame is as light as the page, or the whole screen is dark.
    pub pale: bool,
    pub bg: Color,
    pub ink: Color,
    /// The selected row.
    pub picked: Color,
    pub muted: Color,
    /// The search field, and quiet buttons.
    pub field: Color,
    pub field_ink: Color,
    pub field_muted: Color,
    /// The logo.
    pub link: Color,
    /// The strong button.
    pub main: Color,
    pub on_main: Color,
    pub lit: Color,
    pub on_lit: Color,
    pub unlit: Color,
    pub on_unlit: Color,
    pub live: Color,
    pub on_live: Color,
    /// The button that closes the window, under the pointer.
    pub close: Color,
    pub on_close: Color,
}

const PALE_TEXT: Color = Color::rgb(0xe8, 0xe9, 0xea);
const TEXT_CONTRAST: f64 = 4.6;
const SHAPE_CONTRAST: f64 = 3.1;

impl Roles {
    /// Works out every colour from the brand, so that everything can be read.
    pub fn of(brand: &Brand, dark: bool) -> Self {
        let main = brand.color;
        let tint = main.mix(Color::rgb(0x80, 0x80, 0x80), 0.68);
        let pick = |when_dark: Color, when_light: Color| if dark { when_dark } else { when_light };

        let ground = pick(
            Color::rgb(0x17, 0x18, 0x1a).mix(tint, 0.07),
            Color::WHITE.mix(tint, 0.12),
        );
        let sheet = pick(Color::rgb(0x23, 0x25, 0x27).mix(tint, 0.07), Color::WHITE);
        let group = pick(sheet.mix(Color::WHITE, 0.05), Color::WHITE.mix(tint, 0.075));
        let ink = pick(PALE_TEXT, Color::INK);
        // The ground with the least contrast.
        let hardest = pick(group, group.mix(ink, 0.04));

        let fill = if dark {
            main.lifted_on(sheet, 4.5)
        } else {
            main
        };
        let screens = screen_color(main, fill, dark);
        let lit = screens.readable_on(hardest, SHAPE_CONTRAST);

        let frame = FrameRoles::of(frame_ground(brand, ground, dark), screens, fill, dark);
        let page = if frame.pale { frame.bg } else { ground };

        Self {
            dark,
            sheet,
            group,
            page,
            page_muted: ink.softened(page, &[], 0.32),
            card: pick(group, sheet),
            ink,
            muted: ink.softened(sheet, &[group, ground], 0.32),
            link: fill.readable_on(hardest, TEXT_CONTRAST),
            fill,
            on_fill: Color::text_on(fill),
            button: sheet.mix(ink, if dark { 0.15 } else { 0.1 }),
            danger: pick(Color::rgb(0xff, 0xb4, 0xab), Color::rgb(0xb3, 0x26, 0x1e)),
            lit,
            on_lit: Color::text_on(lit),
            unlit: ink.mix(sheet, 0.6),
            on_unlit: sheet,
            live: Color::LIVE,
            on_live: Color::INK,
            rest: sheet.mix(ink, 0.12),
            track: pick(Color::rgb(0x8f, 0x94, 0x97), Color::rgb(0x7f, 0x84, 0x87)),
            knob: sheet,
            frame,
        }
    }
}

/// The colour of device pictures. A company colour close to amber gets another shade, so that
/// "connected" still stands apart.
fn screen_color(main: Color, fill: Color, dark: bool) -> Color {
    match (main.looks_like_live(), dark) {
        (false, _) => fill,
        (true, true) => Color::rgb(0xd3, 0xd7, 0xd9),
        (true, false) => fill.mix(Color::BLACK, 0.3),
    }
}

fn frame_ground(brand: &Brand, ground: Color, dark: bool) -> Color {
    let mut color = match brand.frame {
        Frame::Light => ground,
        Frame::Grey if dark => Color::rgb(0x1a, 0x1b, 0x1c),
        Frame::Grey => Color::rgb(0xec, 0xec, 0xed),
        Frame::Main => brand.color,
        Frame::Own(color) => color,
    };
    while dark && color.brightness() > 0.018 {
        color = color.mix(Color::BLACK, 0.12);
    }
    color
}

impl FrameRoles {
    fn of(bg: Color, screens: Color, main: Color, dark: bool) -> Self {
        let very_light = Color::INK.contrast(bg) >= 9.0;
        let pale = dark || very_light;
        let ink = if dark { PALE_TEXT } else { Color::text_on(bg) };

        let lighter = bg.mix(ink, if very_light { 0.08 } else { 0.15 });
        let away_from_ink = if ink == Color::WHITE {
            Color::BLACK
        } else {
            Color::WHITE
        };
        let picked = if dark || ink.contrast(lighter) >= 6.0 {
            lighter
        } else {
            bg.mix(away_from_ink, 0.22)
        };

        let field = if dark {
            bg.mix(ink, 0.09)
        } else {
            Color::WHITE
        };
        let field_ink = if dark { ink } else { Color::INK };
        let lit = if pale {
            screens.readable_on(picked, SHAPE_CONTRAST)
        } else {
            ink
        };
        let on_main = if pale {
            Color::text_on(main)
        } else if ink == Color::WHITE {
            Color::INK
        } else {
            Color::WHITE
        };
        // On a yellow or orange frame the picture is turned round: a dark screen, amber sign.
        let amber_shows = Color::LIVE.contrast(bg) >= 1.45;
        let (live, on_live) = if amber_shows {
            (Color::LIVE, Color::INK)
        } else {
            (Color::INK, Color::LIVE)
        };

        Self {
            pale,
            bg,
            ink,
            picked,
            muted: ink.softened(bg, &[picked], if very_light { 0.3 } else { 0.4 }),
            field,
            field_ink,
            field_muted: field_ink.softened(field, &[], 0.32),
            link: if pale {
                main.readable_on(picked, TEXT_CONTRAST)
            } else {
                ink
            },
            main: if pale { main } else { ink },
            on_main,
            lit,
            on_lit: if pale { Color::text_on(lit) } else { bg },
            unlit: ink.mix(bg, if pale { 0.6 } else { 0.5 }),
            on_unlit: bg,
            live,
            on_live,
            close: Color::CLOSE,
            on_close: Color::WHITE,
        }
    }
}
