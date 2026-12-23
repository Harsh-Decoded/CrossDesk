//! The tags of an SVG file, and how the shape in each of them is drawn.

pub(super) struct Tag<'a> {
    pub name: &'a str,
    pub paint: Paint<'a>,
    attributes: Attributes<'a>,
}

impl<'a> Tag<'a> {
    pub fn attribute(&self, name: &str) -> Option<&'a str> {
        self.attributes.get(name)
    }

    pub fn setting(&self, name: &str) -> Option<&'a str> {
        self.attributes.setting(name)
    }
}

struct Attributes<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Attributes<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        let mut found = self.0.iter().filter(|(key, _)| *key == name);
        found.next().map(|(_, value)| *value)
    }

    /// `fill="none"`, or the same as `style="fill:none"`, which counts more. The last one counts.
    fn setting(&self, name: &str) -> Option<&'a str> {
        let style = self.get("style").unwrap_or_default();
        let mut styled = style.split(';').filter_map(|part| part.split_once(':'));
        styled
            .rfind(|(key, _)| key.trim() == name)
            .map(|(_, value)| value)
            .or_else(|| self.get(name))
            .map(str::trim)
    }
}

/// How a shape is drawn. What its tag does not say, the tags around it decide.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Paint<'a> {
    fill: Option<&'a str>,
    fill_opacity: Option<&'a str>,
    fill_rule: Option<&'a str>,
    stroke: Option<&'a str>,
    stroke_width: Option<&'a str>,
    visibility: Option<&'a str>,
    /// Nothing inside can be seen, whatever it says itself.
    is_hidden: bool,
}

impl<'a> Paint<'a> {
    fn new(tag: &str, attributes: &Attributes<'a>, around: Self) -> Self {
        let setting = |name| attributes.setting(name);
        Self {
            fill: setting("fill").or(around.fill),
            fill_opacity: setting("fill-opacity").or(around.fill_opacity),
            fill_rule: setting("fill-rule").or(around.fill_rule),
            stroke: setting("stroke").or(around.stroke),
            stroke_width: setting("stroke-width").or(around.stroke_width),
            visibility: setting("visibility").or(around.visibility),
            is_hidden: around.is_hidden
                || tag == "defs"
                || setting("display") == Some("none")
                || setting("opacity").is_some_and(is_invisible),
        }
    }

    fn is_visible(self) -> bool {
        !self.is_hidden && !matches!(self.visibility, Some("hidden" | "collapse"))
    }

    /// Without a word about it, a shape is filled.
    pub fn is_filled(self) -> bool {
        self.is_visible()
            && !self.fill.is_some_and(is_no_color)
            && !self.fill_opacity.is_some_and(is_invisible)
    }

    pub fn has_lines(self) -> bool {
        let is_zero = |width: &str| width.trim_end_matches("px").parse() == Ok(0.0);
        self.is_visible()
            && self.stroke.is_some_and(|color| !is_no_color(color))
            && !self.stroke_width.is_some_and(is_zero)
    }

    /// Overlapping parts are holes.
    pub fn is_even_odd(self) -> bool {
        self.fill_rule == Some("evenodd")
    }
}

fn is_no_color(color: &str) -> bool {
    matches!(color, "none" | "transparent")
}

/// Some programs add a square of the full size that is nearly transparent.
fn is_invisible(opacity: &str) -> bool {
    opacity.parse().is_ok_and(|part: f64| part < 0.05)
}

/// The opening tags of a file, one after the other. Text and comments are skipped.
pub(super) struct Tags<'a> {
    rest: &'a str,
    /// The tags around the next one, the outermost first.
    open: Vec<Paint<'a>>,
}

impl<'a> Tags<'a> {
    pub fn new(svg: &'a str) -> Self {
        Self {
            rest: svg,
            open: Vec::new(),
        }
    }
}

impl<'a> Iterator for Tags<'a> {
    type Item = Tag<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (_, after) = self.rest.split_once('<')?;
            if let Some(comment) = after.strip_prefix("!--") {
                self.rest = comment.split_once("-->")?.1;
                continue;
            }
            if after.starts_with('/') {
                self.open.pop();
            }
            // A closing tag, "<?xml" or "<!DOCTYPE".
            if !after.starts_with(char::is_alphabetic) {
                self.rest = after.split_once('>')?.1;
                continue;
            }
            let name_end = after.find(|c: char| c.is_whitespace() || c == '>' || c == '/');
            let (name, after) = after.split_at(name_end?);
            let (attributes, end) = read_attributes(after)?;
            let around = self.open.last().copied().unwrap_or_default();
            let paint = Paint::new(name, &attributes, around);
            self.rest = match end.strip_prefix("/>") {
                Some(rest) => rest,
                None => {
                    self.open.push(paint);
                    end.strip_prefix('>')?
                }
            };
            return Some(Tag {
                name,
                paint,
                attributes,
            });
        }
    }
}

/// `name="value"` pairs up to the end of a tag, and the text from that end on: "/>" or ">".
fn read_attributes(mut text: &str) -> Option<(Attributes<'_>, &str)> {
    let mut attributes = Vec::new();
    loop {
        text = text.trim_start();
        if text.starts_with("/>") || text.starts_with('>') {
            return Some((Attributes(attributes), text));
        }
        let (name, after) = text.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, rest) = after.get(1..)?.split_once(quote)?;
        attributes.push((name.trim(), value));
        text = rest;
    }
}

/// Whether a style sheet of the file changes more than colours, which a logo does not use.
pub(super) fn has_a_style_sheet_that_matters(svg: &str) -> bool {
    let sheets = svg.split("<style").skip(1);
    let mut texts = sheets.filter_map(|text| text.split("</style").next());
    texts.any(|text| {
        let more_than_colors = [
            "none",
            "transparent",
            "opacity",
            "visibility",
            "stroke",
            "evenodd",
            "transform",
        ];
        more_than_colors.iter().any(|word| text.contains(word))
    })
}
