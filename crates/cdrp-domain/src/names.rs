//! Names that another device chose, for a person to read in the middle of a sentence.

use std::ops::RangeInclusive;

const HIDDEN: [RangeInclusive<char>; 17] = [
    // Hyphens, joiners and fillers that show nothing.
    '\u{ad}'..='\u{ad}',
    '\u{34f}'..='\u{34f}',
    '\u{115f}'..='\u{1160}',
    '\u{180e}'..='\u{180e}',
    '\u{200b}'..='\u{200b}',
    '\u{2060}'..='\u{2065}',
    '\u{2800}'..='\u{2800}',
    '\u{3164}'..='\u{3164}',
    '\u{feff}'..='\u{feff}',
    '\u{ffa0}'..='\u{ffa0}',
    '\u{fff9}'..='\u{fffb}',
    '\u{e0000}'..='\u{e007f}',
    // Line and paragraph separators.
    '\u{2028}'..='\u{2029}',
    // Marks that turn the direction of the text.
    '\u{61c}'..='\u{61c}',
    '\u{200e}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2066}'..='\u{206f}',
];

/// Takes out what nobody can see, and what shows the rest of a sentence backwards.
///
/// A name of which nothing is left counts as empty.
pub fn readable(name: &str) -> String {
    let mut shown = String::new();
    let mut rest = name.chars().filter(|c| !is_hidden(*c)).peekable();
    while let Some(c) = rest.next() {
        let before = shown.chars().next_back();
        let has_a_use = if is_joiner(c) {
            before.is_some_and(can_be_joined) && rest.peek().copied().is_some_and(can_be_joined)
        } else if is_variant_mark(c) {
            before.is_some_and(|before| !before.is_whitespace())
        } else {
            true
        };
        if has_a_use {
            shown.push(c);
        }
    }
    shown.trim().to_owned()
}

/// Characters without a picture of their own that no name needs.
fn is_hidden(c: char) -> bool {
    c.is_control() || HIDDEN.iter().any(|range| range.contains(&c))
}

/// Puts two emoji together to one, or shapes the letters beside it in Persian and Indian scripts.
fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}')
}

/// Chooses how the character before it is drawn, for example in colour.
fn is_variant_mark(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}')
}

fn can_be_joined(c: char) -> bool {
    !c.is_ascii() && !c.is_whitespace() && !is_joiner(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_names_stay_as_they_are() {
        for name in [
            "Ana's laptop",
            "Zoë 2",
            "محمد",
            "会议室",
            "Büro (links)",
            "👍🏽 Tab",
        ] {
            assert_eq!(readable(name), name);
        }
    }

    #[test]
    fn marks_that_turn_the_text_are_taken_out() {
        for mark in [
            '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
        ] {
            assert_eq!(readable(&format!("invoice{mark}fdp.exe")), "invoicefdp.exe");
        }
    }

    #[test]
    fn line_breaks_and_control_characters_are_taken_out() {
        assert_eq!(readable("a\u{2028}b\u{2029}c\nd\u{1b}[31m"), "abcd[31m");
    }

    #[test]
    fn a_name_that_nobody_can_see_is_empty() {
        for name in [
            "\u{3164}",
            "\u{200b}\u{200b}",
            "\u{115f}\u{1160}\u{ffa0}",
            " \u{ad} \u{feff}\u{2060}",
            "\u{200d}\u{200c}",
            "\u{3164}\u{200d}\u{3164}",
            "\u{fe0f}",
            "\u{2800}",
        ] {
            assert_eq!(readable(name), "", "{name:?}");
        }
    }

    #[test]
    fn joiners_stay_only_where_they_join_something() {
        for name in ["👩\u{200d}💻", "❤\u{fe0f}\u{200d}🔥", "می\u{200c}خواهم"] {
            assert_eq!(readable(name), name);
        }
        assert_eq!(readable("CO\u{200d}N"), "CON");
        assert_eq!(readable("👩\u{200d}"), "👩");
    }
}
