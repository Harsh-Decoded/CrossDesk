//! The brand as a phone draws it: colours, corners, logo and fonts.

// Not "Color": the Swift code becomes part of the app, where that name would hide SwiftUI's.
use cdrp_presentation::Color as ArgbColor;
use cdrp_presentation::{
    Corners, FontFile, FrameRoles, LogoPath, LogoPicture, LogoShape, LogoStep, Look, Point, Roles,
};

uniffi::custom_type!(
    /// An opaque colour as 0xAARRGGBB.
    ArgbColor,
    u32,
    {
        remote,
        lower: |color| color.argb(),
        try_lift: |value| Ok(ArgbColor::from_argb(value)),
    }
);

/// Everything about a brand that a screen needs to draw itself.
#[uniffi::remote(Record)]
pub struct Look {
    /// The name of the app.
    pub company: String,
    pub logo: Option<LogoPicture>,
    pub corners: Corners,
    pub font: Option<String>,
    pub heading_font: Option<String>,
    pub help: Option<String>,
    /// The full web address of the privacy policy.
    pub privacy: Option<String>,
    /// This app may connect to other devices.
    pub can_connect: bool,
    /// Others may connect to this device.
    pub can_be_seen: bool,
    pub light: Roles,
    pub dark: Roles,
}

/// How round things are, in pixels.
#[uniffi::remote(Record)]
pub struct Corners {
    /// Buttons, fields and rows on a computer.
    pub small: u8,
    /// Groups, menus and dialogs.
    pub large: u8,
    /// Buttons and fields on a phone.
    pub phone: u8,
    /// Sheets on a phone.
    pub sheet: u8,
}

/// The size of the logo, and its parts as SVG paths. `Appearance` has them as steps to draw.
#[uniffi::remote(Record)]
pub struct LogoPicture {
    pub width: f64,
    pub height: f64,
    /// It replaces the name instead of standing beside it.
    pub is_wide: bool,
    pub paths: Vec<LogoPath>,
}

#[uniffi::remote(Record)]
pub struct LogoPath {
    pub data: String,
    /// Where parts overlap, there is a hole.
    pub even_odd: bool,
}

/// One part of the logo, drawn step by step.
#[uniffi::remote(Record)]
pub struct LogoShape {
    /// Overlapping parts are holes. Otherwise the direction of the lines decides.
    pub even_odd: bool,
    pub steps: Vec<LogoStep>,
}

/// Every point is measured from the top left corner of the logo.
#[uniffi::remote(Enum)]
pub enum LogoStep {
    Move {
        to: Point,
    },
    Line {
        to: Point,
    },
    Curve {
        first: Point,
        second: Point,
        to: Point,
    },
    Close,
}

#[uniffi::remote(Record)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A font of the brand folder. Weight 0 is a variable font with every weight.
#[uniffi::remote(Record)]
pub struct FontFile {
    pub family: String,
    pub weight: u16,
    pub data: Vec<u8>,
}

/// The colours of a page, by what they are for.
#[uniffi::remote(Record)]
pub struct Roles {
    pub dark: bool,
    /// The page of a computer, menus and dialogs.
    pub sheet: ArgbColor,
    /// Rows that belong together on `sheet`.
    pub group: ArgbColor,
    /// The page of a phone: like the frame, but light when the frame is dark.
    pub page: ArgbColor,
    /// Quieter text on `page`.
    pub page_muted: ArgbColor,
    /// Rows that belong together on `page`.
    pub card: ArgbColor,
    pub ink: ArgbColor,
    pub muted: ArgbColor,
    /// Text that opens something.
    pub link: ArgbColor,
    /// The one strong button.
    pub fill: ArgbColor,
    pub on_fill: ArgbColor,
    /// Quiet buttons.
    pub button: ArgbColor,
    /// Removing something, and problems.
    pub danger: ArgbColor,
    /// Devices on the network, switches that are on, bars of a chart.
    pub lit: ArgbColor,
    pub on_lit: ArgbColor,
    /// Devices that are not seen now.
    pub unlit: ArgbColor,
    pub on_unlit: ArgbColor,
    /// A person who is connected.
    pub live: ArgbColor,
    pub on_live: ArgbColor,
    /// Empty days and empty progress bars.
    pub rest: ArgbColor,
    /// A switch that is off.
    pub track: ArgbColor,
    pub knob: ArgbColor,
    pub frame: FrameRoles,
}

/// The colours of the frame: title bar and device list.
#[uniffi::remote(Record)]
pub struct FrameRoles {
    /// The frame is as light as the page, or the whole screen is dark.
    pub pale: bool,
    pub bg: ArgbColor,
    pub ink: ArgbColor,
    /// The selected row.
    pub picked: ArgbColor,
    pub muted: ArgbColor,
    /// The search field, and quiet buttons.
    pub field: ArgbColor,
    pub field_ink: ArgbColor,
    pub field_muted: ArgbColor,
    /// The logo.
    pub link: ArgbColor,
    /// The strong button.
    pub main: ArgbColor,
    pub on_main: ArgbColor,
    pub lit: ArgbColor,
    pub on_lit: ArgbColor,
    pub unlit: ArgbColor,
    pub on_unlit: ArgbColor,
    pub live: ArgbColor,
    pub on_live: ArgbColor,
    /// The button that closes the window, under the pointer. Only a computer has it.
    pub close: ArgbColor,
    pub on_close: ArgbColor,
}
