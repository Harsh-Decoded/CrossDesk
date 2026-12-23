//! The brand of a company: one small file. Only the name is required.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::color::{Color, InvalidColor};
use crate::logo::{Logo, LogoError};

/// The brand file inside the brand folder.
pub const BRAND_FILE: &str = "brand.json";

const DEFAULT_COLOR: Color = Color::rgb(0x00, 0x61, 0x6e);
const DEFAULT_CORNERS: u8 = 6;
const MAX_CORNERS: u8 = 16;
const MAX_NAME_CHARS: usize = 64;
const MAX_LINE_CHARS: usize = 120;
const CROSSDESK_LOGO: &str =
    r#"<svg viewBox="0 0 32 32"><path d="M3 6h17v4H12v10H3z M14 12h15v14H14z"/></svg>"#;

/// The files of a brand folder. The adapter decides where the folder is.
pub trait BrandFiles: Send + Sync {
    /// The content of one file, or `None` if it is not there.
    fn read(&self, file_name: &str) -> Option<Vec<u8>>;
}

/// The colour of the title bar and the device list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// A tint of the main colour.
    Light,
    Grey,
    /// The main colour itself.
    Main,
    Own(Color),
}

/// What an app of this brand is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    #[default]
    Both,
    /// Only connect to others: nothing about visitors is shown, and nobody can connect.
    Connect,
    /// Only get help: there is no field and no list of devices.
    Help,
}

impl Purpose {
    pub const fn can_connect(self) -> bool {
        !matches!(self, Self::Help)
    }

    pub const fn can_be_seen(self) -> bool {
        !matches!(self, Self::Connect)
    }
}

/// A font that lies in the brand folder. Weight 0 is a variable font with every weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFile {
    pub family: String,
    pub weight: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Brand {
    pub name: String,
    pub logo: Option<Logo>,
    pub color: Color,
    pub frame: Frame,
    /// How round things are, from 0 to 16.
    pub corners: u8,
    /// Without one, each system uses its own font.
    pub font: Option<String>,
    pub heading_font: Option<String>,
    pub font_files: Vec<FontFile>,
    /// One line that tells people where to get help.
    pub help: Option<String>,
    /// The address of the privacy policy.
    pub privacy: Option<String>,
    pub purpose: Purpose,
}

#[derive(Debug, Error)]
pub enum BrandError {
    #[error("{BRAND_FILE} cannot be read: {0}")]
    File(#[from] serde_json::Error),
    #[error("\"name\" is empty or longer than {MAX_NAME_CHARS} characters")]
    Name,
    #[error("\"{field}\" is longer than {MAX_LINE_CHARS} characters or not one line")]
    Line { field: &'static str },
    #[error("\"corners\" is more than {MAX_CORNERS}")]
    Corners,
    #[error("\"{field}\": {source}")]
    Color {
        field: &'static str,
        source: InvalidColor,
    },
    #[error("\"{field}\" must be a plain name, without folders")]
    FileName { field: &'static str },
    #[error("the logo {0} is not in the brand folder")]
    LogoMissing(String),
    #[error("the logo {name}: {source}")]
    Logo { name: String, source: LogoError },
}

/// The file as a company writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WrittenBrand {
    name: String,
    logo: Option<String>,
    color: Option<String>,
    frame: Option<String>,
    corners: Option<u8>,
    font: Option<String>,
    heading_font: Option<String>,
    help: Option<String>,
    privacy: Option<String>,
    #[serde(default)]
    can: Purpose,
}

impl Default for Brand {
    /// CrossDesk's own brand.
    fn default() -> Self {
        Self {
            logo: Logo::from_svg(CROSSDESK_LOGO).ok(),
            ..Self::named("CrossDesk")
        }
    }
}

impl Brand {
    /// A brand with a name and every default.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            logo: None,
            color: DEFAULT_COLOR,
            frame: Frame::Light,
            corners: DEFAULT_CORNERS,
            font: None,
            heading_font: None,
            font_files: Vec::new(),
            help: None,
            privacy: None,
            purpose: Purpose::Both,
        }
    }

    /// Reads the brand folder. Without a brand file it is CrossDesk's own brand.
    pub fn load(files: &dyn BrandFiles) -> Result<Self, BrandError> {
        let Some(written) = files.read(BRAND_FILE) else {
            return Ok(Self::default());
        };
        let written: WrittenBrand = serde_json::from_slice(&written)?;
        let name = written.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || !is_one_line(name) {
            return Err(BrandError::Name);
        }
        let corners = written.corners.unwrap_or(DEFAULT_CORNERS);
        if corners > MAX_CORNERS {
            return Err(BrandError::Corners);
        }
        let color = match written.color {
            Some(text) => read_color("color", &text)?,
            None => DEFAULT_COLOR,
        };
        let logo = match written.logo {
            Some(name) => Some(read_logo(files, name)?),
            None => None,
        };
        let font = read_font_name("font", written.font)?;
        let heading_font =
            read_font_name("headingFont", written.heading_font)?.or_else(|| font.clone());
        let font_files = read_fonts(files, &font, &heading_font);

        Ok(Self {
            name: name.to_owned(),
            logo,
            color,
            frame: read_frame(written.frame.as_deref())?,
            corners,
            font,
            heading_font,
            font_files,
            help: read_line("help", written.help)?,
            privacy: read_line("privacy", written.privacy)?,
            purpose: written.can,
        })
    }
}

fn is_one_line(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

fn read_color(field: &'static str, text: &str) -> Result<Color, BrandError> {
    text.parse()
        .map_err(|source| BrandError::Color { field, source })
}

fn read_frame(text: Option<&str>) -> Result<Frame, BrandError> {
    match text {
        None | Some("light") => Ok(Frame::Light),
        Some("grey") => Ok(Frame::Grey),
        Some("color") => Ok(Frame::Main),
        Some(other) => read_color("frame", other).map(Frame::Own),
    }
}

/// An empty text counts as not given.
fn read_line(field: &'static str, text: Option<String>) -> Result<Option<String>, BrandError> {
    let Some(text) = text.map(|text| text.trim().to_owned()) else {
        return Ok(None);
    };
    if text.chars().count() > MAX_LINE_CHARS || !is_one_line(&text) {
        return Err(BrandError::Line { field });
    }
    Ok(Some(text).filter(|text| !text.is_empty()))
}

/// Font names also become file names and CSS, so only simple ones are allowed.
fn read_font_name(field: &'static str, name: Option<String>) -> Result<Option<String>, BrandError> {
    let name = read_line(field, name)?;
    let simple = |name: &String| {
        name.chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
    };
    match name {
        Some(name) if !simple(&name) => Err(BrandError::FileName { field }),
        name => Ok(name),
    }
}

fn read_logo(files: &dyn BrandFiles, name: String) -> Result<Logo, BrandError> {
    if name.contains(['/', '\\', ':']) || name.starts_with('.') {
        return Err(BrandError::FileName { field: "logo" });
    }
    let Some(data) = files.read(&name) else {
        return Err(BrandError::LogoMissing(name));
    };
    Logo::from_svg(&String::from_utf8_lossy(&data))
        .map_err(|source| BrandError::Logo { name, source })
}

/// `Barlow.ttf` for a variable font, or `Barlow-400.ttf` and `Barlow-600.ttf`. A font without
/// files must be installed on the system.
fn read_fonts(
    files: &dyn BrandFiles,
    font: &Option<String>,
    heading_font: &Option<String>,
) -> Vec<FontFile> {
    let mut families: Vec<&String> = font.iter().chain(heading_font).collect();
    families.dedup();
    let mut found = Vec::new();
    for family in families {
        for (weight, suffix) in [(0, ""), (400, "-400"), (600, "-600")] {
            let data = ["ttf", "otf"]
                .iter()
                .find_map(|kind| files.read(&format!("{family}{suffix}.{kind}")));
            if let Some(data) = data {
                found.push(FontFile {
                    family: family.clone(),
                    weight,
                    data,
                });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Folder(HashMap<String, Vec<u8>>);

    impl Folder {
        fn with(mut self, name: &str, content: &str) -> Self {
            self.0.insert(name.to_owned(), content.as_bytes().to_vec());
            self
        }
    }

    impl BrandFiles for Folder {
        fn read(&self, file_name: &str) -> Option<Vec<u8>> {
            self.0.get(file_name).cloned()
        }
    }

    fn load(brand: &str) -> Result<Brand, BrandError> {
        Brand::load(&Folder::default().with(BRAND_FILE, brand))
    }

    #[test]
    fn without_a_file_it_is_crossdesk() {
        let brand = Brand::load(&Folder::default()).unwrap();
        assert_eq!(brand.name, "CrossDesk");
        assert!(brand.logo.is_some());
        assert!(brand.purpose.can_connect() && brand.purpose.can_be_seen());
    }

    #[test]
    fn only_the_name_is_required() {
        let brand = load(r#"{"name": "Marrow & Tide"}"#).unwrap();
        assert_eq!(brand, Brand::named("Marrow & Tide"));
    }

    #[test]
    fn every_value_is_used() {
        let folder = Folder::default()
            .with(
                BRAND_FILE,
                r##"{"name": "Fennick Logistics", "logo": "fennick.svg", "color": "#F06A1D",
                    "frame": "#1E2B33", "corners": 2, "font": "Barlow",
                    "headingFont": "Barlow Condensed", "help": "Depot IT, 0113 496 0021",
                    "privacy": "fennick.example/privacy", "can": "help"}"##,
            )
            .with("fennick.svg", CROSSDESK_LOGO)
            .with("Barlow-400.ttf", "regular")
            .with("Barlow-600.otf", "bold")
            .with("Barlow Condensed.ttf", "variable");
        let brand = Brand::load(&folder).unwrap();
        assert_eq!(brand.color, "#F06A1D".parse().unwrap());
        assert_eq!(brand.frame, Frame::Own("#1E2B33".parse().unwrap()));
        assert_eq!(brand.corners, 2);
        assert_eq!(brand.heading_font.as_deref(), Some("Barlow Condensed"));
        assert_eq!(brand.help.as_deref(), Some("Depot IT, 0113 496 0021"));
        assert!(!brand.purpose.can_connect());
        let fonts: Vec<_> = brand
            .font_files
            .iter()
            .map(|font| (font.family.as_str(), font.weight))
            .collect();
        assert_eq!(
            fonts,
            [("Barlow", 400), ("Barlow", 600), ("Barlow Condensed", 0)]
        );
    }

    #[test]
    fn headings_use_the_text_font_unless_they_have_their_own() {
        let brand = load(r#"{"name": "Lexend Ltd", "font": "Lexend"}"#).unwrap();
        assert_eq!(brand.heading_font.as_deref(), Some("Lexend"));
    }

    #[test]
    fn mistakes_are_named() {
        let message = |text: &str| load(text).unwrap_err().to_string();
        assert!(message("{").contains("brand.json"));
        assert!(message(r#"{"name": " "}"#).contains("name"));
        assert!(message(r#"{"name": "A", "colour": "x"}"#).contains("colour"));
        assert!(message(r#"{"name": "A", "color": "teal"}"#).contains("teal"));
        assert!(message(r#"{"name": "A", "frame": "dark"}"#).contains("frame"));
        assert!(message(r#"{"name": "A", "corners": 17}"#).contains("corners"));
        assert!(message(r#"{"name": "A", "logo": "a.svg"}"#).contains("a.svg"));
        assert!(message(r#"{"name": "A", "logo": "../a.svg"}"#).contains("folders"));
        assert!(message(r#"{"name": "A", "font": "A'; }"}"#).contains("font"));
        assert!(message(r#"{"name": "A", "help": "one\ntwo"}"#).contains("help"));
    }
}
