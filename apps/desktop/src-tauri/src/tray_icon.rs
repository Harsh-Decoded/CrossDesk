//! Draws the tray icon: an amber screen with the number of connected people, or the symbol of the
//! company while nobody is connected.

use cdrp_platform::Taskbar;
use cdrp_presentation::{Color, Logo, LogoShape, LogoStep, Point};
use tauri::image::Image;

/// Pixels in each direction, the same as the grid that the shapes below are drawn on.
const SIZE: usize = 32;
/// Each pixel is looked at in this many places, in each direction, for smooth edges.
const SAMPLES: usize = 4;
const LINES_PER_CURVE: u32 = 12;

const SCREEN: &str = r#"<svg viewBox="0 0 32 32"><path d="M4 4h24a3 3 0 0 1 3 3v14a3 3 0 0 1-3 3H4
a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zM10.25 26h11.5a1.25 1.25 0 0 1 0 2.5h-11.5a1.25 1.25 0 0 1 0-2.5z"/>
</svg>"#;
/// The numbers 1 to 4: no more people can be connected at the same time.
const NUMBERS: [&str; 4] = [
    r#"<svg viewBox="0 0 32 32"><path d="M15.3 8.6h2.4v10.8h-2.4v-7.9l-2.5 1.5v-2.4z"/></svg>"#,
    r#"<svg viewBox="0 0 32 32"><path d="M12.4 19.4v-1.7l3.8-3.7c1-1 1.5-1.6 1.5-2.4
c0-.8-.6-1.3-1.6-1.3c-1 0-1.700.6-1.700 1.600h-2.300c0-2.200 1.600-3.600 4.100-3.600
c2.400 0 3.900 1.300 3.900 3.200c0 1.300-.6 2.300-2 3.700l-2.200 2.200h4.300v2z"/></svg>"#,
    r#"<svg viewBox="0 0 32 32"><path d="M14.700 14.900v-1.900h1.200c1.100 0 1.800-.5 1.800-1.400
c0-.8-.6-1.300-1.600-1.300c-1 0-1.700.5-1.800 1.400h-2.200c.1-2 1.700-3.300 4.100-3.300c2.300 0 3.800 1.200 3.800 3
c0 1.200-.7 2.100-1.900 2.500c1.400.3 2.300 1.300 2.300 2.700c0 1.900-1.700 3.100-4.200 3.100c-2.600 0-4.200-1.300-4.300-3.400
h2.300c.1 1 .8 1.500 2 1.500c1.100 0 1.800-.5 1.800-1.400c0-.9-.7-1.500-1.900-1.500z"/></svg>"#,
    r#"<svg viewBox="0 0 32 32"><path fill-rule="evenodd" d="M16.300 8.600h2.900v6.800h1.500v1.900h-1.500
v2.100h-2.300v-2.100h-5.100v-2zM16.900 15.400v-4.300l-2.800 4.300z"/></svg>"#,
];

/// The symbol of the company, or an amber screen with a number while people are connected.
pub fn draw(people: usize, logo: Option<&Logo>, taskbar: Taskbar) -> Image<'static> {
    let mut picture = Picture::default();
    if people > 0 {
        picture.paint_svg(SCREEN, Color::LIVE);
        if let Some(number) = NUMBERS.get(people - 1) {
            picture.paint_svg(number, Color::INK);
        }
    } else {
        let color = symbol_color(taskbar);
        match logo.filter(|logo| !logo.is_wide()) {
            Some(symbol) => picture.paint(symbol, color),
            None => picture.paint_svg(SCREEN, color),
        }
    }
    let size = u32::try_from(SIZE).unwrap_or_default();
    Image::new_owned(picture.rgba, size, size)
}

fn symbol_color(taskbar: Taskbar) -> Color {
    match taskbar {
        Taskbar::Light => Color::rgb(0x33, 0x33, 0x33),
        Taskbar::Dark => Color::WHITE,
        // Can be seen on both.
        Taskbar::Unknown => Color::rgb(0x80, 0x80, 0x80),
    }
}

struct Picture {
    rgba: Vec<u8>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            rgba: vec![0; SIZE * SIZE * 4],
        }
    }
}

impl Picture {
    fn paint_svg(&mut self, svg: &str, color: Color) {
        match Logo::from_svg(svg) {
            Ok(drawing) => self.paint(&drawing, color),
            Err(error) => tracing::warn!(%error, "a part of the tray icon is missing"),
        }
    }

    /// Paints a drawing over the picture, as large as possible and in the middle.
    fn paint(&mut self, drawing: &Logo, color: Color) {
        for shape in &drawing.shapes {
            self.fill(&Edges::new(shape, drawing), shape.even_odd, color);
        }
    }

    fn fill(&mut self, edges: &Edges, even_odd: bool, color: Color) {
        let hits = count_hits(edges, even_odd);
        let all = (SAMPLES * SAMPLES) as f64;
        let [_, red, green, blue] = color.argb().to_be_bytes();
        let (pixels, _) = self.rgba.as_chunks_mut::<4>();
        for ([old_red, old_green, old_blue, old_alpha], hits) in pixels.iter_mut().zip(hits) {
            let cover = f64::from(hits) / all;
            let below = f64::from(*old_alpha) / 255.0 * (1.0 - cover);
            let alpha = cover + below;
            if alpha == 0.0 {
                continue;
            }
            for (old, new) in [(old_red, red), (old_green, green), (old_blue, blue)] {
                *old = byte((f64::from(new) * cover + f64::from(*old) * below) / alpha);
            }
            *old_alpha = byte(alpha * 255.0);
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Counts for each pixel how many of its samples lie inside the shape.
fn count_hits(edges: &Edges, even_odd: bool) -> Vec<u32> {
    let mut hits = vec![0; SIZE * SIZE];
    let position = |sample: usize| (sample as f64 + 0.5) / SAMPLES as f64;
    let (rows, _) = hits.as_chunks_mut::<SIZE>();
    for (row, line) in rows.iter_mut().enumerate() {
        for sample_row in 0..SAMPLES {
            let crossings = edges.crossings(position(row * SAMPLES + sample_row));
            for (column, hits) in line.iter_mut().enumerate() {
                for sample_column in 0..SAMPLES {
                    let x = position(column * SAMPLES + sample_column);
                    let turns: i32 = crossings
                        .iter()
                        .filter(|(at, _)| *at < x)
                        .map(|(_, direction)| direction)
                        .sum();
                    let is_inside = if even_odd { turns % 2 != 0 } else { turns != 0 };
                    *hits += u32::from(is_inside);
                }
            }
        }
    }
    hits
}

/// The outline of a shape as straight lines, in pixels.
struct Edges(Vec<(Point, Point)>);

impl Edges {
    fn new(shape: &LogoShape, drawing: &Logo) -> Self {
        let size = SIZE as f64;
        let scale = size / drawing.width.max(drawing.height);
        let left = (size - drawing.width * scale) / 2.0;
        let top = (size - drawing.height * scale) / 2.0;
        let place = |point: Point| Point {
            x: left + point.x * scale,
            y: top + point.y * scale,
        };

        let mut lines = Vec::new();
        let mut start = Point { x: 0.0, y: 0.0 };
        let mut here = start;
        for step in &shape.steps {
            match *step {
                LogoStep::Move { to } => {
                    lines.push((here, start));
                    start = to;
                    here = to;
                }
                LogoStep::Line { to } => {
                    lines.push((here, to));
                    here = to;
                }
                LogoStep::Curve { first, second, to } => {
                    let from = here;
                    for part in 1..=LINES_PER_CURVE {
                        let at = f64::from(part) / f64::from(LINES_PER_CURVE);
                        let next = on_curve([from, first, second, to], at);
                        lines.push((here, next));
                        here = next;
                    }
                }
                LogoStep::Close => {
                    lines.push((here, start));
                    here = start;
                }
            }
        }
        lines.push((here, start));
        Self(
            lines
                .into_iter()
                .map(|(from, to)| (place(from), place(to)))
                .collect(),
        )
    }

    /// Where the outline crosses the height `y`, and if it goes down (1) or up (-1) there.
    fn crossings(&self, y: f64) -> Vec<(f64, i32)> {
        self.0
            .iter()
            .filter(|(from, to)| (from.y <= y) != (to.y <= y))
            .map(|(from, to)| {
                let x = from.x + (y - from.y) / (to.y - from.y) * (to.x - from.x);
                (x, if to.y > from.y { 1 } else { -1 })
            })
            .collect()
    }
}

/// A point of a cubic Bézier curve, `at` between 0 (its start) and 1 (its end).
fn on_curve([start, first, second, end]: [Point; 4], at: f64) -> Point {
    let rest = 1.0 - at;
    let mix = |a: f64, b: f64, c: f64, d: f64| {
        rest.powi(3) * a
            + 3.0 * rest.powi(2) * at * b
            + 3.0 * rest * at.powi(2) * c
            + at.powi(3) * d
    };
    Point {
        x: mix(start.x, first.x, second.x, end.x),
        y: mix(start.y, first.y, second.y, end.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &Image<'_>, x: usize, y: usize) -> [u8; 4] {
        let start = (y * SIZE + x) * 4;
        image.rgba()[start..start + 4].try_into().unwrap()
    }

    fn rgba(color: Color) -> [u8; 4] {
        let [alpha, red, green, blue] = color.argb().to_be_bytes();
        [red, green, blue, alpha]
    }

    #[test]
    fn the_icon_is_amber_with_a_number_while_someone_is_connected() {
        for people in 1..=4 {
            let icon = draw(people, None, Taskbar::Light);
            assert_eq!(pixel(&icon, 4, 14), rgba(Color::LIVE), "{people}");
            assert_eq!(pixel(&icon, 0, 31), [0; 4], "outside is empty");
            let dark = icon
                .rgba()
                .chunks(4)
                .filter(|pixel| **pixel == rgba(Color::INK))
                .count();
            assert!(dark > 10, "{people} has a number");
        }
    }

    #[test]
    fn the_symbol_stands_out_from_the_taskbar() {
        let logo = Logo::from_svg(
            r#"<svg viewBox="0 0 8 8"><path fill-rule="evenodd" d="M0 0h8v8H0zM2 2h4v4H2z"/></svg>"#,
        )
        .unwrap();
        let light = draw(0, Some(&logo), Taskbar::Light);
        assert_eq!(pixel(&light, 2, 16), [0x33, 0x33, 0x33, 0xff]);
        assert_eq!(pixel(&light, 16, 16), [0; 4], "the hole stays empty");
        let dark = draw(0, Some(&logo), Taskbar::Dark);
        assert_eq!(pixel(&dark, 2, 16), [0xff; 4]);
    }

    #[test]
    fn a_wide_logo_is_too_small_for_the_tray() {
        let wide = Logo::from_svg(r#"<svg viewBox="0 0 80 8"><path d="M0 0h80v8H0z"/></svg>"#);
        let icon = draw(0, wide.as_ref().ok(), Taskbar::Light);
        assert_eq!(icon.rgba(), draw(0, None, Taskbar::Light).rgba());
    }
}
