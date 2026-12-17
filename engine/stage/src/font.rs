//! A 5x7 dot-matrix font: each glyph is seven rows of five dots, packed
//! row-major (top row first, left dot = lowest bit) into 35 bits.

/// A solid 5x7 block (all 35 bits lit), used for spectrum analyser bars.
const SOLID: u64 = 0x7_ffff_ffff;

/// The packed bits of `c` (lower case drawn as upper case); unknown
/// characters and space are blank, and `'@'` is a solid 5x7 block.
pub fn glyph(c: char) -> u64 {
    if c == '@' {
        return SOLID;
    }
    let c = c.to_ascii_uppercase();
    let rows = window::font::glyph(c);
    if c != '?' && rows == window::font::glyph('?') {
        return 0;
    }
    rows.iter().take(7).enumerate().fold(0u64, |acc, (r, row)| {
        row.bytes().enumerate().fold(acc, |acc, (col, b)| {
            if b == b'#' {
                acc | (1u64 << (r * 5 + col))
            } else {
                acc
            }
        })
    })
}

/// Glyphs used for the "decoding" scramble effect.
pub const SCRAMBLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#%*+=<>/";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_packing_and_specials() {
        assert_eq!(glyph('a'), glyph('A'));
        assert_ne!(glyph('A'), 0);
        assert_eq!(glyph('A') >> 35, 0);
        assert_eq!(glyph(' '), 0);
        assert_eq!(glyph('\0'), 0);
        assert_eq!(glyph('€'), 0);
        assert_ne!(glyph('?'), 0);
        assert_eq!(glyph('@'), SOLID);
        assert!(SCRAMBLE.iter().all(|&b| glyph(b as char) != 0));
    }
}
