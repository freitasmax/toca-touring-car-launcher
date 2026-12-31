//! The game's own title screen, read from the player's installed copy: an
//! uncompressed BMP of 256 colours.

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

pub fn read(file: &[u8]) -> Option<Picture> {
    let number = |at: usize| {
        let bytes = file.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let (pixels, header) = (number(10)?, number(14)?);
    let (width, height) = (number(18)?, number(22)?);
    let bits = u16::from_le_bytes(file.get(28..30)?.try_into().ok()?);
    let sane = (1..=4096).contains(&width) && (1..=4096).contains(&height);
    if !file.starts_with(b"BM") || !sane || bits != 8 || number(30)? != 0 {
        return None;
    }
    let palette = file.get(14 + header..pixels)?;
    let row = width.next_multiple_of(4);
    let mut rgb = Vec::with_capacity(width * height * 3);
    // The rows go from the bottom up.
    for y in (0..height).rev() {
        let start = pixels + y * row;
        for &index in file.get(start..start + width)? {
            let at = usize::from(index) * 4;
            let colour = palette.get(at..at + 3)?;
            rgb.extend([colour[2], colour[1], colour[0]]);
        }
    }
    Some(Picture { width, height, rgb })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bitmap_is_read_and_a_broken_one_refused() {
        let mut file = b"BM".to_vec();
        for n in [0u32, 0, 62, 40, 1, 2] {
            file.extend(n.to_le_bytes());
        }
        file.extend([1, 0, 8, 0]);
        file.resize(54, 0);
        file.extend([1, 2, 3, 0, 4, 5, 6, 0]);
        file.extend([0, 0, 0, 0, 1, 0, 0, 0]);
        let picture = read(&file).unwrap();
        assert_eq!((picture.width, picture.height), (1, 2));
        assert_eq!(picture.rgb, [6, 5, 4, 3, 2, 1]);
        for length in 0..file.len() - 3 {
            assert!(read(&file[..length]).is_none(), "{length}");
        }
    }
}
