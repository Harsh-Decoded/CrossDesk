use cdrp_application::ports::RawFrame;

/// Copies a BGRA frame into a tightly packed buffer with even width and height,
/// which YUV 4:2:0 requires. Returns `None` if the frame is too small or malformed.
pub(crate) fn packed_even_bgra(frame: &RawFrame) -> Option<(Vec<u8>, usize, usize)> {
    let width = (frame.width as usize) & !1;
    let height = (frame.height as usize) & !1;
    let row_bytes = width * 4;
    if width < 2 || height < 2 || frame.stride < row_bytes {
        return None;
    }
    let mut packed = Vec::with_capacity(row_bytes * height);
    for row in 0..height {
        let start = row * frame.stride;
        packed.extend_from_slice(frame.bgra.get(start..start + row_bytes)?);
    }
    Some((packed, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_to_even_size_and_removes_padding() {
        let frame = RawFrame {
            width: 3,
            height: 3,
            stride: 16,
            bgra: (0..48).collect(),
        };
        let (packed, width, height) = packed_even_bgra(&frame).unwrap();
        assert_eq!((width, height), (2, 2));
        assert_eq!(
            packed,
            [(0..8).collect::<Vec<u8>>(), (16..24).collect()].concat()
        );
    }

    #[test]
    fn rejects_short_buffers() {
        let frame = RawFrame {
            width: 4,
            height: 4,
            stride: 16,
            bgra: vec![0; 10],
        };
        assert!(packed_even_bgra(&frame).is_none());
    }
}
