//! Colour arithmetic. The same rules as `docs/design/src/brand.js`, checked by a test.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An opaque colour, written as `#RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("\"{0}\" is not a colour like #00616E")]
pub struct InvalidColor(String);

/// Hue from 0 to 360, saturation and lightness from 0 to 1.
#[derive(Clone, Copy)]
struct Hsl {
    hue: f64,
    saturation: f64,
    lightness: f64,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0x00, 0x00, 0x00);
    pub const WHITE: Self = Self::rgb(0xff, 0xff, 0xff);
    /// Near-black, for text.
    pub const INK: Self = Self::rgb(0x1f, 0x1f, 0x1f);
    /// Amber: a person is connected. The same in every brand.
    pub const LIVE: Self = Self::rgb(0xff, 0xb2, 0x1a);
    /// The red that Windows has for closing a window. The same in every brand.
    pub const CLOSE: Self = Self::rgb(0xc4, 0x2b, 0x1c);

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// `0xAARRGGBB`, always opaque: the form phones use.
    pub const fn argb(self) -> u32 {
        u32::from_be_bytes([0xff, self.red, self.green, self.blue])
    }

    pub const fn from_argb(value: u32) -> Self {
        let [_, red, green, blue] = value.to_be_bytes();
        Self::rgb(red, green, blue)
    }

    fn channels(self) -> [f64; 3] {
        [self.red, self.green, self.blue].map(f64::from)
    }

    /// Channels from 0 to 255; anything outside is cut off.
    fn from_channels(channels: [f64; 3]) -> Self {
        let [red, green, blue] = channels.map(|value| value.round().clamp(0.0, 255.0) as u8);
        Self::rgb(red, green, blue)
    }

    /// Relative luminance as WCAG defines it.
    pub fn brightness(self) -> f64 {
        let [red, green, blue] = self.channels().map(|value| {
            let value = value / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    /// How well two colours can be told apart: the WCAG contrast ratio, from 1 to 21.
    pub fn contrast(self, other: Self) -> f64 {
        let (one, two) = (self.brightness(), other.brightness());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }

    /// A mixture: 0 is all of this colour, 1 is all of the other one.
    pub fn mix(self, other: Self, amount: f64) -> Self {
        let [r1, g1, b1] = self.channels();
        let [r2, g2, b2] = other.channels();
        let blend = |one: f64, two: f64| one * (1.0 - amount) + two * amount;
        Self::from_channels([blend(r1, r2), blend(g1, g2), blend(b1, b2)])
    }

    /// This colour, moved towards black or white until it can be read on `ground`.
    pub fn readable_on(self, ground: Self, need: f64) -> Self {
        let end = if ground.brightness() > 0.3 {
            Self::BLACK
        } else {
            Self::WHITE
        };
        let mut result = self;
        let mut amount = 0.05;
        while result.contrast(ground) < need && amount <= 1.0 {
            result = self.mix(end, amount);
            amount += 0.05;
        }
        result
    }

    /// White text where it can be read, else near-black, else pure black.
    pub fn text_on(ground: Self) -> Self {
        [Self::WHITE, Self::INK]
            .into_iter()
            .find(|ink| ink.contrast(ground) >= 4.5)
            .unwrap_or(Self::BLACK)
    }

    /// Quieter text: this colour, as soft as `most` allows while it can be read on `first` and
    /// on every other ground.
    pub fn softened(self, first: Self, others: &[Self], most: f64) -> Self {
        let mut amount = most;
        let hard_to_read = |amount: f64| {
            let soft = self.mix(first, amount);
            soft.contrast(first) < 4.6 || others.iter().any(|ground| soft.contrast(*ground) < 4.6)
        };
        while amount > 0.0 && hard_to_read(amount) {
            amount -= 0.03;
        }
        self.mix(first, amount.max(0.0))
    }

    /// For dark mode: the same hue, a little calmer and light enough to be read on `ground`.
    pub fn lifted_on(self, ground: Self, need: f64) -> Self {
        if self.contrast(ground) >= need {
            return self;
        }
        let mut hsl = self.to_hsl();
        hsl.saturation *= 0.6;
        while Self::from_hsl(hsl).contrast(ground) < need && hsl.lightness < 0.98 {
            hsl.lightness += 0.02;
        }
        Self::from_hsl(hsl)
    }

    /// Orange, gold and yellow could be mistaken for "someone is connected".
    pub fn looks_like_live(self) -> bool {
        let [red, green, blue] = self.channels();
        let range = red.max(green).max(blue) - red.min(green).min(blue);
        range >= 24.0 && (self.to_hsl().hue - Self::LIVE.to_hsl().hue).abs() < 28.0
    }

    fn to_hsl(self) -> Hsl {
        let [red, green, blue] = self.channels().map(|value| value / 255.0);
        let high = red.max(green).max(blue);
        let low = red.min(green).min(blue);
        let range = high - low;
        let lightness = (high + low) / 2.0;
        if range == 0.0 {
            return Hsl {
                hue: 0.0,
                saturation: 0.0,
                lightness,
            };
        }
        let sector = if high == red {
            ((green - blue) / range + 6.0) % 6.0
        } else if high == green {
            (blue - red) / range + 2.0
        } else {
            (red - green) / range + 4.0
        };
        Hsl {
            hue: sector * 60.0,
            saturation: range / (1.0 - (2.0 * lightness - 1.0).abs()),
            lightness,
        }
    }

    fn from_hsl(hsl: Hsl) -> Self {
        let reach = hsl.saturation * hsl.lightness.min(1.0 - hsl.lightness);
        let channel = |offset: f64| {
            let place = (offset + hsl.hue / 30.0) % 12.0;
            let slope = (place - 3.0).min(9.0 - place).min(1.0);
            (hsl.lightness - reach * slope.max(-1.0)) * 255.0
        };
        Self::from_channels([channel(0.0), channel(8.0), channel(4.0)])
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

impl FromStr for Color {
    type Err = InvalidColor;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(Self::from_argb)
            .ok_or_else(|| InvalidColor(text.to_owned()))
    }
}

impl TryFrom<String> for Color {
    type Error = InvalidColor;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn colours_are_read_and_written() {
        let color: Color = "#00616E".parse().unwrap();
        assert_eq!(color, Color::rgb(0x00, 0x61, 0x6e));
        assert_eq!(color.to_string(), "#00616e");
        assert_eq!(color.argb(), 0xff00_616e);
        assert_eq!(Color::from_argb(color.argb()), color);
    }

    #[test]
    fn anything_else_is_not_a_colour() {
        for text in [
            "",
            "#fff",
            "00616E",
            "#00616E80",
            "#00616G",
            "red",
            "#é0616",
        ] {
            assert!(text.parse::<Color>().is_err(), "{text}");
        }
    }

    #[test]
    fn black_and_white_are_as_far_apart_as_possible() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 1e-9);
        assert!((Color::INK.contrast(Color::INK) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn only_warm_colours_look_like_amber() {
        let looks_live = |text: &str| text.parse::<Color>().unwrap().looks_like_live();
        assert!(looks_live("#ffb21a"));
        assert!(looks_live("#f06a1d"));
        assert!(!looks_live("#00616e"));
        assert!(!looks_live("#807a70"), "grey is not colourful");
    }

    proptest! {
        #[test]
        fn text_can_be_read_on_every_colour(value in 0u32..=0x00ff_ffff) {
            let ground = Color::from_argb(value);
            prop_assert!(Color::text_on(ground).contrast(ground) >= 4.5);
        }
    }
}
