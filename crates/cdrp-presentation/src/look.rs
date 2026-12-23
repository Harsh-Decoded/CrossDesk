//! Everything about a brand that a screen needs to draw itself.

use serde::Serialize;

use crate::brand::Brand;
use crate::logo::Logo;
use crate::roles::Roles;

/// How round things are, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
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

impl Corners {
    const MOST_ON_A_PHONE: u8 = 24;
    const MOST_ON_A_SHEET: u8 = 28;

    pub(crate) fn of(brand: &Brand) -> Self {
        let half_steps = |half_steps: u8| (brand.corners * half_steps).div_ceil(2);
        Self {
            small: brand.corners,
            large: half_steps(3),
            phone: half_steps(4).min(Self::MOST_ON_A_PHONE),
            sheet: half_steps(5).min(Self::MOST_ON_A_SHEET),
        }
    }
}

/// One part of a logo as an SVG path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoPath {
    pub data: String,
    /// Where parts overlap, there is a hole.
    pub even_odd: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoPicture {
    pub width: f64,
    pub height: f64,
    /// It replaces the name instead of standing beside it.
    pub is_wide: bool,
    pub paths: Vec<LogoPath>,
}

impl From<&Logo> for LogoPicture {
    fn from(logo: &Logo) -> Self {
        Self {
            width: logo.width,
            height: logo.height,
            is_wide: logo.is_wide(),
            paths: logo
                .shapes
                .iter()
                .map(|shape| LogoPath {
                    data: shape.path_data(),
                    even_odd: shape.even_odd,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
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

impl From<&Brand> for Look {
    fn from(brand: &Brand) -> Self {
        Self {
            company: brand.name.clone(),
            logo: brand.logo.as_ref().map(LogoPicture::from),
            corners: Corners::of(brand),
            font: brand.font.clone(),
            heading_font: brand.heading_font.clone(),
            help: brand.help.clone(),
            privacy: brand.privacy.clone(),
            can_connect: brand.purpose.can_connect(),
            can_be_seen: brand.purpose.can_be_seen(),
            light: Roles::of(brand, false),
            dark: Roles::of(brand, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corners(corners: u8) -> [u8; 4] {
        let brand = Brand {
            corners,
            ..Brand::default()
        };
        let corners = Corners::of(&brand);
        [corners.small, corners.large, corners.phone, corners.sheet]
    }

    #[test]
    fn bigger_things_are_rounder() {
        assert_eq!(corners(0), [0, 0, 0, 0]);
        assert_eq!(corners(6), [6, 9, 12, 15]);
        assert_eq!(corners(3), [3, 5, 6, 8]);
        assert_eq!(corners(16), [16, 24, 24, 28]);
    }

    #[test]
    fn the_look_has_the_logo_as_paths() {
        let logo = Look::from(&Brand::default()).logo.unwrap();
        assert!(!logo.is_wide);
        assert_eq!(logo.paths.len(), 1);
        assert!(logo.paths[0].data.starts_with('M'));
    }
}
