//! The core and the design work out the same colours. `docs/design/check/core_colors.js` writes the
//! list from `docs/design/src/brand.js`.
#![allow(clippy::unwrap_used)]

use cdrp_presentation::{Brand, Color, Frame, FrameRoles, Roles};

const LIST: &str = include_str!("colors.txt");

/// In the order of `core_colors.js`.
fn all_colors(roles: &Roles) -> Vec<Color> {
    let page = [
        roles.sheet,
        roles.group,
        roles.page,
        roles.page_muted,
        roles.card,
        roles.ink,
        roles.muted,
        roles.link,
        roles.fill,
        roles.on_fill,
        roles.button,
        roles.danger,
        roles.lit,
        roles.on_lit,
        roles.unlit,
        roles.on_unlit,
        roles.live,
        roles.on_live,
        roles.rest,
        roles.track,
        roles.knob,
    ];
    page.into_iter().chain(frame_colors(&roles.frame)).collect()
}

fn frame_colors(frame: &FrameRoles) -> [Color; 18] {
    [
        frame.bg,
        frame.ink,
        frame.picked,
        frame.muted,
        frame.field,
        frame.field_ink,
        frame.field_muted,
        frame.link,
        frame.main,
        frame.on_main,
        frame.lit,
        frame.on_lit,
        frame.unlit,
        frame.on_unlit,
        frame.live,
        frame.on_live,
        frame.close,
        frame.on_close,
    ]
}

/// FNV-1a, 32 bits
fn checksum(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

#[test]
fn the_core_has_the_colours_of_the_design() {
    let mut compared = 0;
    for line in LIST.lines() {
        let mut parts = line.split(' ');
        let mut next = || parts.next().unwrap();
        let brand = Brand {
            color: next().parse().unwrap(),
            frame: match next() {
                "light" => Frame::Light,
                "grey" => Frame::Grey,
                "color" => Frame::Main,
                own => Frame::Own(own.parse().unwrap()),
            },
            ..Brand::default()
        };
        let roles = Roles::of(&brand, next() == "dark");
        let texts: Vec<String> = all_colors(&roles).iter().map(Color::to_string).collect();
        let text = texts.join(" ");
        assert_eq!(format!("{:08x}", checksum(&text)), next(), "{line}: {text}");
        compared += 1;
    }
    assert_eq!(compared, 2 * 1206);
}
