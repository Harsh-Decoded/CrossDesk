//! A company's logo: a drawing in one colour, read from a simple SVG file.
//!
//! Only filled `<path>` shapes are supported, because every screen, and the tray icon, draws the
//! logo in a colour of its own. A path that the file itself does not draw is left out. Curves and
//! arcs become cubic curves, so each platform can draw them.

mod tags;

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::Write;
use std::iter::Peekable;
use std::str::Chars;

use serde::Serialize;
use thiserror::Error;

use tags::{Tag, Tags, has_a_style_sheet_that_matters};

const MAX_SVG_BYTES: usize = 1024 * 1024;
const MAX_STEPS: usize = 20_000;
/// A drawing that is wider than this replaces the name instead of standing beside it.
const WIDEST_SYMBOL: f64 = 1.5;
/// Everything else an SVG file could draw or change a drawing with.
const NOT_SUPPORTED: [&str; 17] = [
    "circle",
    "clipPath",
    "ellipse",
    "filter",
    "foreignObject",
    "image",
    "line",
    "linearGradient",
    "mask",
    "pattern",
    "polygon",
    "polyline",
    "radialGradient",
    "rect",
    "symbol",
    "text",
    "use",
];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LogoError {
    #[error("the file is larger than 1 MB")]
    TooLarge,
    #[error("it needs a viewBox such as \"0 0 32 32\"")]
    ViewBox,
    #[error("<{0}> is not supported, convert everything into one-colour paths")]
    NotSupported(String),
    #[error("\"transform\" is not supported, save the drawing without it")]
    Transform,
    #[error("a path is not written correctly")]
    Path,
    #[error("lines (\"stroke\") are not supported, convert everything into filled paths")]
    Lines,
    #[error("<style> is not supported, save the drawing with presentation attributes")]
    StyleSheet,
    #[error("it has no <path> that is filled")]
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// One step of a drawing. Every point is measured from the top left corner of the logo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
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

#[derive(Debug, Clone, PartialEq)]
pub struct LogoShape {
    /// Overlapping parts are holes. Otherwise the direction of the lines decides.
    pub even_odd: bool,
    pub steps: Vec<LogoStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Logo {
    pub width: f64,
    pub height: f64,
    pub shapes: Vec<LogoShape>,
}

impl Logo {
    pub fn from_svg(svg: &str) -> Result<Self, LogoError> {
        if svg.len() > MAX_SVG_BYTES {
            return Err(LogoError::TooLarge);
        }
        if has_a_style_sheet_that_matters(svg) {
            return Err(LogoError::StyleSheet);
        }
        let mut view_box = None;
        let mut shapes = Vec::new();
        for tag in Tags::new(svg) {
            if NOT_SUPPORTED.contains(&tag.name) {
                return Err(LogoError::NotSupported(tag.name.to_owned()));
            }
            if tag.setting("transform").is_some() {
                return Err(LogoError::Transform);
            }
            match tag.name {
                "svg" if view_box.is_none() => view_box = Some(read_view_box(&tag)?),
                "path" if tag.paint.has_lines() => return Err(LogoError::Lines),
                "path" if tag.paint.is_filled() => {
                    let corner = view_box.ok_or(LogoError::ViewBox)?.corner;
                    let data = tag.attribute("d").ok_or(LogoError::Path)?;
                    shapes.push(LogoShape {
                        even_odd: tag.paint.is_even_odd(),
                        steps: PathReader::new(data, corner).read()?,
                    });
                }
                _ => {}
            }
        }
        let view_box = view_box.ok_or(LogoError::ViewBox)?;
        if shapes.is_empty() {
            return Err(LogoError::Empty);
        }
        if shapes.iter().map(|shape| shape.steps.len()).sum::<usize>() > MAX_STEPS {
            return Err(LogoError::TooLarge);
        }
        Ok(Self {
            width: view_box.width,
            height: view_box.height,
            shapes,
        })
    }

    /// A wide logo replaces the name; a symbol stands beside it.
    pub fn is_wide(&self) -> bool {
        self.width / self.height > WIDEST_SYMBOL
    }
}

impl LogoShape {
    /// Reads the `d` of an SVG path.
    pub fn from_path_data(data: &str) -> Result<Self, LogoError> {
        let corner = Point { x: 0.0, y: 0.0 };
        Ok(Self {
            even_odd: false,
            steps: PathReader::new(data, corner).read()?,
        })
    }

    /// The shape as the `d` of an SVG path.
    pub fn path_data(&self) -> String {
        let mut data = String::new();
        for step in &self.steps {
            // Writing into a String cannot fail.
            let _ = match step {
                LogoStep::Move { to } => write!(data, "M{} {}", to.x, to.y),
                LogoStep::Line { to } => write!(data, "L{} {}", to.x, to.y),
                LogoStep::Curve { first, second, to } => write!(
                    data,
                    "C{} {} {} {} {} {}",
                    first.x, first.y, second.x, second.y, to.x, to.y
                ),
                LogoStep::Close => write!(data, "Z"),
            };
        }
        data
    }
}

#[derive(Clone, Copy)]
struct ViewBox {
    corner: Point,
    width: f64,
    height: f64,
}

fn read_view_box(tag: &Tag<'_>) -> Result<ViewBox, LogoError> {
    let text = tag.attribute("viewBox").ok_or(LogoError::ViewBox)?;
    let numbers: Vec<f64> = text
        .split([' ', ',', '\n', '\t'])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    match numbers.as_slice() {
        [x, y, width, height]
            if *width > 0.0 && *height > 0.0 && width.is_finite() && height.is_finite() =>
        {
            Ok(ViewBox {
                corner: Point { x: *x, y: *y },
                width: *width,
                height: *height,
            })
        }
        _ => Err(LogoError::ViewBox),
    }
}

// ---------------------------------------------------------------- the path of a shape

struct PathReader<'a> {
    text: Peekable<Chars<'a>>,
    steps: Vec<LogoStep>,
    /// The top left corner of the viewBox.
    corner: Point,
    /// Where the pen is, in the numbers of the file.
    pen: Point,
    start: Point,
    /// The last control point, for the short forms `S` and `T`.
    control: Option<Control>,
}

#[derive(Clone, Copy)]
enum Control {
    Cubic(Point),
    Quadratic(Point),
}

impl<'a> PathReader<'a> {
    fn new(data: &'a str, corner: Point) -> Self {
        let origin = Point { x: 0.0, y: 0.0 };
        Self {
            text: data.chars().peekable(),
            steps: Vec::new(),
            corner,
            pen: origin,
            start: origin,
            control: None,
        }
    }

    fn read(mut self) -> Result<Vec<LogoStep>, LogoError> {
        let mut command = None;
        while let Some(next) = self.next_sign() {
            if next.is_ascii_alphabetic() {
                self.text.next();
                command = Some(next);
                if self.steps.is_empty() && !matches!(next, 'M' | 'm') {
                    return Err(LogoError::Path);
                }
            }
            let current = command.ok_or(LogoError::Path)?;
            self.draw(current)?;
            command = match current {
                // Numbers after a move are lines, and nothing can follow a closed shape.
                'M' => Some('L'),
                'm' => Some('l'),
                'Z' | 'z' => None,
                other => Some(other),
            };
        }
        if self.steps.is_empty() {
            return Err(LogoError::Path);
        }
        Ok(self.steps)
    }

    fn draw(&mut self, command: char) -> Result<(), LogoError> {
        let from = if command.is_ascii_lowercase() {
            self.pen
        } else {
            Point { x: 0.0, y: 0.0 }
        };
        match command.to_ascii_uppercase() {
            'M' => {
                let to = self.point(from)?;
                self.start = to;
                self.push_move(to);
            }
            'L' => {
                let to = self.point(from)?;
                self.push_line(to);
            }
            'H' => {
                let x = from.x + self.number()?;
                self.push_line(Point { x, y: self.pen.y });
            }
            'V' => {
                let y = from.y + self.number()?;
                self.push_line(Point { x: self.pen.x, y });
            }
            'C' => {
                let (first, second) = (self.point(from)?, self.point(from)?);
                let to = self.point(from)?;
                self.push_curve(first, second, to);
            }
            'S' => {
                let first = match self.control {
                    Some(Control::Cubic(point)) => self.mirrored(point),
                    _ => self.pen,
                };
                let second = self.point(from)?;
                let to = self.point(from)?;
                self.push_curve(first, second, to);
            }
            'Q' => {
                let control = self.point(from)?;
                let to = self.point(from)?;
                self.push_quadratic(control, to);
            }
            'T' => {
                let control = match self.control {
                    Some(Control::Quadratic(point)) => self.mirrored(point),
                    _ => self.pen,
                };
                let to = self.point(from)?;
                self.push_quadratic(control, to);
            }
            'A' => {
                let arc = Arc {
                    radii: (self.number()?.abs(), self.number()?.abs()),
                    tilt: self.number()?.to_radians(),
                    large: self.flag()?,
                    sweep: self.flag()?,
                };
                let to = self.point(from)?;
                for (first, second, end) in arc.curves(self.pen, to) {
                    self.push_curve(first, second, end);
                }
                self.pen = to;
                self.control = None;
            }
            'Z' => {
                self.steps.push(LogoStep::Close);
                self.pen = self.start;
                self.control = None;
            }
            _ => return Err(LogoError::Path),
        }
        Ok(())
    }

    fn mirrored(&self, control: Point) -> Point {
        Point {
            x: 2.0 * self.pen.x - control.x,
            y: 2.0 * self.pen.y - control.y,
        }
    }

    fn placed(&self, point: Point) -> Point {
        Point {
            x: point.x - self.corner.x,
            y: point.y - self.corner.y,
        }
    }

    fn push_move(&mut self, to: Point) {
        self.steps.push(LogoStep::Move {
            to: self.placed(to),
        });
        self.pen = to;
        self.control = None;
    }

    fn push_line(&mut self, to: Point) {
        self.steps.push(LogoStep::Line {
            to: self.placed(to),
        });
        self.pen = to;
        self.control = None;
    }

    fn push_curve(&mut self, first: Point, second: Point, to: Point) {
        self.steps.push(LogoStep::Curve {
            first: self.placed(first),
            second: self.placed(second),
            to: self.placed(to),
        });
        self.pen = to;
        self.control = Some(Control::Cubic(second));
    }

    fn push_quadratic(&mut self, control: Point, to: Point) {
        let towards = |from: Point| Point {
            x: from.x + 2.0 / 3.0 * (control.x - from.x),
            y: from.y + 2.0 / 3.0 * (control.y - from.y),
        };
        self.push_curve(towards(self.pen), towards(to), to);
        self.control = Some(Control::Quadratic(control));
    }

    fn point(&mut self, from: Point) -> Result<Point, LogoError> {
        Ok(Point {
            x: from.x + self.number()?,
            y: from.y + self.number()?,
        })
    }

    /// Skips spaces and commas and looks at the next sign.
    fn next_sign(&mut self) -> Option<char> {
        while self
            .text
            .next_if(|c| c.is_whitespace() || *c == ',')
            .is_some()
        {}
        self.text.peek().copied()
    }

    /// Arc flags may be written without a space: "a1 1 0 01 5 5".
    fn flag(&mut self) -> Result<bool, LogoError> {
        self.next_sign();
        match self.text.next() {
            Some('0') => Ok(false),
            Some('1') => Ok(true),
            _ => Err(LogoError::Path),
        }
    }

    /// Numbers may follow each other without a space: "1.5.5-2" is 1.5, 0.5 and -2.
    fn number(&mut self) -> Result<f64, LogoError> {
        self.next_sign();
        let mut digits = String::new();
        digits.extend(self.text.next_if(|c| matches!(c, '-' | '+')));
        let mut seen_dot = false;
        let mut seen_exponent = false;
        while let Some(&sign) = self.text.peek() {
            match sign {
                '0'..='9' => {}
                '.' if !seen_dot && !seen_exponent => seen_dot = true,
                'e' | 'E' if !seen_exponent => seen_exponent = true,
                '-' | '+' if digits.ends_with(['e', 'E']) => {}
                _ => break,
            }
            digits.push(sign);
            self.text.next();
        }
        digits
            .parse()
            .ok()
            .filter(|number: &f64| number.is_finite())
            .ok_or(LogoError::Path)
    }
}

/// An arc of an ellipse, as SVG writes it.
struct Arc {
    radii: (f64, f64),
    tilt: f64,
    large: bool,
    sweep: bool,
}

impl Arc {
    /// The same arc as cubic curves, one for each quarter turn at most.
    /// The steps are those of the SVG specification, appendix B.2.4.
    fn curves(&self, from: Point, to: Point) -> Vec<(Point, Point, Point)> {
        let (mut rx, mut ry) = self.radii;
        if from == to {
            return Vec::new();
        }
        if rx == 0.0 || ry == 0.0 {
            return vec![(from, to, to)];
        }
        let (sin, cos) = self.tilt.sin_cos();
        let half = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
        let x = cos * half.0 + sin * half.1;
        let y = -sin * half.0 + cos * half.1;

        // Radii that are too small to reach the end grow until they fit.
        let reach = ((x / rx).powi(2) + (y / ry).powi(2)).sqrt();
        if reach > 1.0 {
            rx *= reach;
            ry *= reach;
        }
        let product = (rx * ry).powi(2);
        let part = (rx * y).powi(2) + (ry * x).powi(2);
        let direction = if self.large == self.sweep { -1.0 } else { 1.0 };
        let scale = direction * ((product - part).max(0.0) / part).sqrt();
        let (cx, cy) = (scale * rx * y / ry, -scale * ry * x / rx);

        let begin = ((y - cy) / ry).atan2((x - cx) / rx);
        let end = ((-y - cy) / ry).atan2((-x - cx) / rx);
        let mut turn = end - begin;
        if self.sweep && turn < 0.0 {
            turn += TAU;
        } else if !self.sweep && turn > 0.0 {
            turn -= TAU;
        }

        let center = (
            cos * cx - sin * cy + (from.x + to.x) / 2.0,
            sin * cx + cos * cy + (from.y + to.y) / 2.0,
        );
        // From the unit circle to the ellipse.
        let place = |x: f64, y: f64| Point {
            x: center.0 + cos * rx * x - sin * ry * y,
            y: center.1 + sin * rx * x + cos * ry * y,
        };
        let count = (turn.abs() / FRAC_PI_2 - 1e-9).ceil().clamp(1.0, 4.0) as u32;
        let slice = turn / f64::from(count);
        debug_assert!(slice.abs() <= PI);
        let handle = 4.0 / 3.0 * (slice / 4.0).tan();
        (0..count)
            .map(|index| {
                let (s1, c1) = (begin + slice * f64::from(index)).sin_cos();
                let (s2, c2) = (begin + slice * f64::from(index + 1)).sin_cos();
                let last = if index + 1 == count {
                    to
                } else {
                    place(c2, s2)
                };
                (
                    place(c1 - handle * s1, s1 + handle * c1),
                    place(c2 + handle * s2, s2 - handle * c2),
                    last,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn svg(path: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><path d="{path}"/></svg>"#
        )
    }

    fn data(path: &str) -> String {
        Logo::from_svg(&svg(path)).unwrap().shapes[0].path_data()
    }

    #[test]
    fn relative_steps_become_absolute() {
        assert_eq!(
            data("M3 6h17v4H12v10H3z"),
            "M3 6L20 6L20 10L12 10L12 20L3 20Z"
        );
        assert_eq!(data("m1 1 2 0 0 2z m5 5h1"), "M1 1L3 1L3 3ZM6 6L7 6");
    }

    #[test]
    fn numbers_may_touch_each_other() {
        assert_eq!(data("M1.5.5-2-3L1e1,2"), "M1.5 0.5L-2 -3L10 2");
    }

    #[test]
    fn short_curves_continue_the_last_one() {
        assert_eq!(
            data("M0 0C0 1 2 3 4 3S8 5 8 6"),
            "M0 0C0 1 2 3 4 3C6 3 8 5 8 6"
        );
        assert_eq!(data("M0 0Q3 0 3 3T6 6"), "M0 0C2 0 3 1 3 3C3 5 4 6 6 6");
    }

    #[test]
    fn a_circle_of_two_arcs_stays_round() {
        let logo = Logo::from_svg(&svg("M16 2a14 14 0 1 0 0 28a14 14 0 0 0 0-28z")).unwrap();
        let ends: Vec<Point> = logo.shapes[0]
            .steps
            .iter()
            .filter_map(|step| match step {
                LogoStep::Curve { to, .. } => Some(*to),
                _ => None,
            })
            .collect();
        assert_eq!(ends.len(), 4);
        for end in ends {
            let distance = (end.x - 16.0).hypot(end.y - 16.0);
            assert!((distance - 14.0).abs() < 1e-9, "{end:?}");
        }
    }

    #[test]
    fn the_view_box_moves_the_drawing_to_its_corner() {
        let logo = Logo::from_svg(
            "<?xml version='1.0'?><!-- <rect/> --><svg viewBox='10 20 60 30'>\
             <title>A > B</title><g><path fill-rule=\"evenodd\" d='M10 20h5'/></g></svg>",
        )
        .unwrap();
        assert!(logo.is_wide());
        assert!(logo.shapes[0].even_odd);
        assert_eq!(logo.shapes[0].path_data(), "M0 0L5 0");
    }

    /// The shapes of a file with this `<svg>` and this content.
    fn shapes(svg: &str, content: &str) -> Result<Vec<LogoShape>, LogoError> {
        let file = format!("<svg viewBox='0 0 24 24' {svg}>{content}</svg>");
        Logo::from_svg(&file).map(|logo| logo.shapes)
    }

    const HELPER: &str = "M0 0h24v24H0z";

    #[test]
    fn a_path_that_draws_nothing_is_left_out() {
        for (svg, helper) in [
            ("", format!("<path d='{HELPER}' fill='none'/>")),
            (
                "",
                format!("<path style='fill: none' fill='red' d='{HELPER}'></path>"),
            ),
            ("fill='none'", format!("<path d='{HELPER}'/>")),
            (
                "",
                format!("<g fill='none'><g><path d='{HELPER}'/></g></g>"),
            ),
            (
                "",
                format!("<g style='display:none'><path d='{HELPER}'/></g>"),
            ),
            ("", format!("<defs><path d='{HELPER}'/></defs>")),
            ("", format!("<path d='{HELPER}' fill-opacity='.01'/>")),
            ("", format!("<g opacity='0'><path d='{HELPER}'/></g>")),
            (
                "",
                format!("<path style='visibility:hidden' d='{HELPER}'/>"),
            ),
            (
                "",
                format!("<path style='fill:red;fill:none' d='{HELPER}'/>"),
            ),
        ] {
            let content = format!("{helper}<g/><path fill='#123' d='M1 1h5'/>");
            let shapes = shapes(svg, &content).unwrap();
            assert_eq!(shapes.len(), 1, "{svg} {helper}");
            assert_eq!(shapes[0].path_data(), "M1 1L6 1");
        }
        let nothing = format!("<path d='{HELPER}' fill='none'/>");
        assert_eq!(shapes("", &nothing), Err(LogoError::Empty));
    }

    #[test]
    fn a_path_can_be_seen_again_inside_a_hidden_group() {
        for (group, path) in [
            ("visibility='hidden'", "visibility='visible'"),
            ("fill-opacity='0'", "fill-opacity='1'"),
            ("fill='none'", "fill='#123'"),
        ] {
            let content = format!("<g {group}><path {path} d='M1 1h5'/></g>");
            assert_eq!(shapes("", &content).unwrap().len(), 1, "{content}");
        }
    }

    #[test]
    fn a_drawing_of_lines_is_refused() {
        let path = "<path d='M1 1h5'/>";
        for (svg, content) in [
            ("fill='none' stroke='currentColor'", path.to_owned()),
            ("", format!("<g stroke='#123' stroke-width='2'>{path}</g>")),
            (
                "",
                "<path style='fill:none;stroke:#123' d='M1 1h5'/>".to_owned(),
            ),
            ("stroke='#123' fill-opacity='0'", path.to_owned()),
        ] {
            assert_eq!(shapes(svg, &content), Err(LogoError::Lines), "{content}");
        }
        for no_lines in [
            "stroke='none'",
            "stroke='currentColor' stroke-width='0'",
            "stroke='red' style='stroke:none'",
        ] {
            assert_eq!(shapes(no_lines, path).unwrap().len(), 1, "{no_lines}");
        }
    }

    #[test]
    fn holes_can_be_said_around_a_path() {
        let path = "<path d='M1 1h5'/>";
        let around = format!("<g fill-rule='evenodd'>{path}</g>{path}");
        let holes = |svg| {
            let shapes = shapes(svg, &around).unwrap();
            [shapes[0].even_odd, shapes[1].even_odd]
        };
        assert_eq!(holes(""), [true, false]);
        assert_eq!(
            holes("style='fill-rule:evenodd;clip-rule:evenodd'"),
            [true, true]
        );
    }

    #[test]
    fn a_style_sheet_may_only_choose_colours() {
        let with = |sheet: &str| {
            let content = format!("<style>.a{{{sheet}}}</style><path class='a' d='M1 1h5'/>");
            shapes("", &content)
        };
        assert_eq!(with("fill:#e30613").unwrap().len(), 1);
        for sheet in [
            "fill:none",
            "fill:transparent",
            "fill-opacity:0",
            "opacity:0",
            "visibility:hidden",
            "stroke:#e30613",
            "fill-rule:evenodd",
        ] {
            assert_eq!(with(sheet), Err(LogoError::StyleSheet), "{sheet}");
        }
    }

    #[test]
    fn a_path_without_a_file_reads_the_same() {
        let shape = LogoShape::from_path_data("M12 5l-5 5l5 5").unwrap();
        assert_eq!(shape.path_data(), "M12 5L7 10L12 15");
        assert_eq!(LogoShape::from_path_data("5 5"), Err(LogoError::Path));
    }

    #[test]
    fn mistakes_are_named() {
        let error = |text: &str| Logo::from_svg(text).unwrap_err();
        assert_eq!(error("<svg><path d='M0 0h1'/></svg>"), LogoError::ViewBox);
        assert_eq!(error("<svg viewBox='0 0 0 5'></svg>"), LogoError::ViewBox);
        assert_eq!(error("<svg viewBox='0 0 5 5'></svg>"), LogoError::Empty);
        assert_eq!(
            error("<svg viewBox='0 0 5 5'><circle r='2'/></svg>"),
            LogoError::NotSupported("circle".to_owned())
        );
        assert_eq!(
            error("<svg viewBox='0 0 5 5'><g transform='scale(2)'></g></svg>"),
            LogoError::Transform
        );
        for path in ["", "L1 1", "M1", "M0 0 X5", "M0 0z5", "M0 0a1 1 0 2 0 1 1"] {
            assert_eq!(error(&svg(path)), LogoError::Path, "{path}");
        }
        assert_eq!(error("no drawing"), LogoError::ViewBox);
    }

    proptest! {
        #[test]
        fn no_file_can_break_the_reader(text in "[<>/='\"a-zA-Z0-9 .!?-]{0,200}") {
            let _ = Logo::from_svg(&text);
        }

        #[test]
        fn no_path_can_break_the_reader(path in "[MmLlHhVvCcSsQqTtAaZz0-9 .,eE+-]{0,120}") {
            let _ = Logo::from_svg(&svg(&path));
        }
    }
}
