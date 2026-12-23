//! What every CrossDesk screen shows, except its layout (ADR-012, ADR-015).
//!
//! Pure: no files, no network and no clock of its own. The apps hand in what they know and draw
//! what they get back.

mod brand;
mod color;
mod logo;
mod roles;
mod time;
mod words;

pub use brand::{BRAND_FILE, Brand, BrandError, BrandFiles, FontFile, Frame, Purpose};
pub use color::{Color, InvalidColor};
pub use logo::{Logo, LogoError, LogoShape, LogoStep, Point};
pub use roles::{FrameRoles, Roles};
pub use time::{LocalClock, LocalTime, short_duration};
pub use words::{
    Access, AccessChoice, AccessSettings, Choice, KeyAction, Words, cannot_start, key_actions,
    password_problem, system_name,
};
