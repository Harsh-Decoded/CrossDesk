//! The mouse pointer of a shared Wayland screen. The desktop sends it apart from the picture,
//! and CrossDesk draws it for the viewers that want to see it.

use cdrp_application::ports::RawFrame;

/// Drawn until the desktop has sent a shape: `#` is black, `.` is white.
const ARROW: [&str; 17] = [
    "#",
    "##",
    "#.#",
    "#..#",
    "#...#",
    "#....#",
    "#.....#",
    "#......#",
    "#.......#",
    "#........#",
    "#.....#####",
    "#..#..#",
    "#.# #..#",
    "##  #..#",
    "#    #..#",
    "     #..#",
    "      ##",
];
const ARROW_WIDTH: usize = 11;

/// What the pointer looks like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PointerShape {
    pub width: usize,
    pub height: usize,
    /// The pixel of the shape that points at something.
    pub hotspot: (i32, i32),
    /// BGRA without gaps between the rows; the colours are already multiplied by the alpha.
    pub bgra: Vec<u8>,
}

impl Default for PointerShape {
    /// The arrow.
    fn default() -> Self {
        let pixel = |row: &str, x| match row.as_bytes().get(x) {
            Some(b'#') => [0, 0, 0, 255],
            Some(b'.') => [255, 255, 255, 255],
            _ => [0, 0, 0, 0],
        };
        Self {
            width: ARROW_WIDTH,
            height: ARROW.len(),
            hotspot: (0, 0),
            bgra: ARROW
                .iter()
                .flat_map(|row| (0..ARROW_WIDTH).flat_map(move |x| pixel(row, x)))
                .collect(),
        }
    }
}

impl PointerShape {
    /// An app that hides the pointer, such as a video player, makes the shape empty.
    pub fn is_empty(&self) -> bool {
        self.bgra.is_empty()
    }

    /// Draws the shape so that it points at `at`. What is outside of the picture is left out.
    pub fn draw(&self, frame: &mut RawFrame, at: (i32, i32)) {
        let left = i64::from(at.0) - i64::from(self.hotspot.0);
        let top = i64::from(at.1) - i64::from(self.hotspot.1);
        for (index, source) in self.bgra.as_chunks::<4>().0.iter().enumerate() {
            let x = usize::try_from(left + (index % self.width) as i64);
            let y = usize::try_from(top + (index / self.width) as i64);
            let (Ok(x), Ok(y)) = (x, y) else { continue };
            if x >= frame.width as usize || y >= frame.height as usize {
                continue;
            }
            let start = y * frame.stride + x * 4;
            if let Some(target) = frame.bgra.get_mut(start..start + 4) {
                blend(target, *source);
            }
        }
    }
}

fn blend(target: &mut [u8], source: [u8; 4]) {
    let see_through = 255 - u16::from(source[3]);
    for (target, source) in target.iter_mut().zip(source) {
        let behind = (u16::from(*target) * see_through + 127) / 255;
        *target = u8::try_from(u16::from(source) + behind).unwrap_or(u8::MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: [u8; 4] = [100, 100, 100, 255];

    fn grey_frame(width: u32, height: u32) -> RawFrame {
        RawFrame {
            width,
            height,
            stride: width as usize * 4,
            bgra: GREY.repeat((width * height) as usize),
        }
    }

    fn pixel(frame: &RawFrame, x: usize, y: usize) -> &[u8] {
        &frame.bgra[y * frame.stride + x * 4..][..4]
    }

    fn square(hotspot: (i32, i32), colour: [u8; 4]) -> PointerShape {
        PointerShape {
            width: 2,
            height: 2,
            hotspot,
            bgra: colour.repeat(4),
        }
    }

    #[test]
    fn the_hotspot_is_where_the_pointer_points() {
        let blue = [255, 0, 0, 255];
        let mut frame = grey_frame(5, 5);
        square((1, 1), blue).draw(&mut frame, (3, 2));
        for (x, y) in [(2, 1), (3, 1), (2, 2), (3, 2)] {
            assert_eq!(pixel(&frame, x, y), blue);
        }
        for (x, y) in [(1, 1), (4, 2), (2, 3), (3, 0)] {
            assert_eq!(pixel(&frame, x, y), GREY);
        }
    }

    #[test]
    fn see_through_pixels_mix_with_the_picture() {
        let mut frame = grey_frame(2, 2);
        square((0, 0), [0, 0, 0, 0]).draw(&mut frame, (0, 0));
        assert_eq!(pixel(&frame, 0, 0), GREY);
        // Half see-through white: half of it, and half of the grey.
        square((0, 0), [128, 128, 128, 128]).draw(&mut frame, (0, 0));
        assert_eq!(pixel(&frame, 0, 0), [178, 178, 178, 255]);
    }

    #[test]
    fn a_pointer_at_the_edge_is_cut_off() {
        let red = [0, 0, 255, 255];
        let mut frame = grey_frame(3, 3);
        square((1, 1), red).draw(&mut frame, (0, 0));
        square((0, 0), red).draw(&mut frame, (2, 2));
        assert_eq!(pixel(&frame, 0, 0), red);
        assert_eq!(pixel(&frame, 2, 2), red);
        assert_eq!(pixel(&frame, 1, 1), GREY);
        for outside in [(-9, 1), (1, 9), (i32::MAX, i32::MIN)] {
            square((1, 1), red).draw(&mut frame, outside);
        }
        assert_eq!(frame.bgra.len(), 3 * 3 * 4);
    }

    #[test]
    fn the_arrow_points_with_its_corner() {
        let mut frame = grey_frame(20, 20);
        PointerShape::default().draw(&mut frame, (4, 1));
        assert_eq!(pixel(&frame, 4, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&frame, 5, 3), [255, 255, 255, 255]);
        assert_eq!(pixel(&frame, 3, 1), GREY);
    }
}
