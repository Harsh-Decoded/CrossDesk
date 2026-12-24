//! What every CrossDesk screen shows, except its layout (ADR-012, ADR-015).
//!
//! Pure: no files, no network and no clock of its own. The apps hand in what they know and draw
//! what they get back.

mod activity;
mod brand;
mod color;
mod devices;
mod logo;
mod look;
mod notes;
mod notices;
mod people;
mod phone_files;
mod presenter;
mod remote;
mod roles;
mod time;
mod transfers;
mod words;

pub use activity::{ActivityDay, ActivityKind, ActivityLog, ActivityRow};
pub use brand::{BRAND_FILE, Brand, BrandError, BrandFiles, FontFile, Frame, Purpose};
pub use color::{Color, InvalidColor};
pub use devices::{Device, DeviceBook, DeviceList, NearbyDevice, SavedDevice, Target};
pub use logo::{Logo, LogoError, LogoShape, LogoStep, Point};
pub use look::{Corners, LogoPath, LogoPicture, Look};
pub use notes::{Note, NoteKind};
pub use notices::{AndroidHints, EndEntry, Notice, TrayMenu};
pub use people::{People, Person};
pub use phone_files::{PhoneFiles, PhoneFilesState, WhyNotThere};
pub use presenter::{Ask, Presenter};
pub use remote::{RemoteScreen, Right, Rights, ScreenChoice};
pub use roles::{FrameRoles, Roles};
pub use time::{LocalClock, LocalTime, short_duration};
pub use transfers::{FileAction, FileRow, Side};
pub use words::{
    Access, AccessChoice, AccessSettings, Choice, KeyAction, Quality, Theme, Words, cannot_start,
    key_actions, password_problem, password_rights, system_name,
};
