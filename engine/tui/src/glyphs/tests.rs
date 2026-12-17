//! What the glyphs promise, cell by cell: no device needed.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use super::*;

fn cell(c: char, dot: u32) -> Vec<u8> {
    let mut px = vec![0; (CELL[0] * CELL[1] * dot * dot) as usize];
    draw(c, false, dot, &mut px);
    px
}

/// A full block is every pixel of its cell, and each pair of blocks
/// that are two halves of a cell cover it once, with no pixel twice and
/// none left out, at every dot size.
#[test]
fn blocks_fill_the_cell_edge_to_edge_at_every_dot() {
    for dot in 1..=MAX_DOT {
        assert!(cell('█', dot).iter().all(|&p| p == 255), "dot {dot}");
        for (a, b) in [('▀', '▄'), ('▌', '▐'), ('▘', '▟'), ('▚', '▞'), ('▛', '▗')]
        {
            let (a, b) = (cell(a, dot), cell(b, dot));
            assert!(
                a.iter()
                    .zip(&b)
                    .all(|(a, b)| u16::from(*a) + u16::from(*b) == 255),
                "dot {dot}"
            );
        }
    }
}

/// The eighths grow by a step from one to the next and reach the
/// cell's edges: the lower ones stand on the bottom row, the left ones
/// on the left column, each at its full width or height.
#[test]
fn eighth_blocks_grow_from_the_edge() {
    for dot in [1, 2, 3, 5] {
        let (w, h) = ((CELL[0] * dot) as usize, (CELL[1] * dot) as usize);
        let rows = |c| {
            cell(c, dot)
                .chunks(w)
                .filter(|r| r.iter().all(|&p| p == 255))
                .count()
        };
        let mut last = 0;
        for c in '▁'..='█' {
            let px = cell(c, dot);
            let n = rows(c);
            assert!(n > last, "{c} at dot {dot}");
            assert!(px[(h - n) * w..].iter().all(|&p| p == 255));
            assert!(px[..(h - n) * w].iter().all(|&p| p == 0));
            last = n;
        }
        // Seven widths do not fit six pixels: at a dot of 1 two may be the same.
        let mut last = w - 1;
        for c in '▉'..='▏' {
            let px = cell(c, dot);
            let n = px[..w].iter().filter(|&&p| p == 255).count();
            assert!(n <= last && n > 0, "{c} at dot {dot}");
            assert!(px.chunks(w).all(|r| r[..n].iter().all(|&p| p == 255)));
            last = n;
        }
    }
}

/// A line that leaves a cell by an edge reaches that edge, at the same
/// pixels as the line that enters the next cell there: a frame's sides
/// and corners join, light, heavy, double or mixed.
#[test]
fn box_lines_meet_at_the_cell_edges() {
    for dot in [1, 2, 3, 4] {
        let (w, h) = ((CELL[0] * dot) as usize, (CELL[1] * dot) as usize);
        let edges = |c: char| {
            let px = cell(c, dot);
            let col = |x: usize| px.chunks(w).map(|r| r[x]).collect::<Vec<_>>();
            // Up, right, down, left.
            [
                px[..w].to_vec(),
                col(w - 1),
                px[(h - 1) * w..].to_vec(),
                col(0),
            ]
        };
        let line = |weight: u8, upright: bool| match (weight, upright) {
            (b'1', true) => '│',
            (b'2', true) => '┃',
            (b'3', true) => '║',
            (b'1', false) => '─',
            (b'2', false) => '━',
            _ => '═',
        };
        for (i, arms) in ARMS.iter().enumerate() {
            let c = char::from_u32(0x2500 + i as u32).unwrap();
            if ('╱'..='╳').contains(&c) {
                continue;
            }
            let got = edges(c);
            for (side, &weight) in arms.iter().enumerate() {
                let edge = &got[side];
                if weight == b'0' {
                    assert!(edge.iter().all(|&p| p == 0), "{c} side {side} dot {dot}");
                } else {
                    let want = &edges(line(weight, side % 2 == 0))[side];
                    assert_eq!(edge, want, "{c} side {side} dot {dot}");
                }
            }
        }
    }
}

#[test]
fn braille_has_a_dot_for_each_bit() {
    for dot in [1, 2, 4] {
        let ink = |bits: u32| {
            let c = char::from_u32(0x2800 + bits).unwrap();
            cell(c, dot).iter().filter(|&&p| p == 255).count() as u32
        };
        assert_eq!(ink(0), 0);
        for bit in 0..8 {
            assert_eq!(ink(1 << bit), dot * dot, "bit {bit} dot {dot}");
        }
        assert_eq!(ink(0xFF), 8 * dot * dot);
    }
}

/// A glyph is drawn once and keeps its slot, through a change of dot
/// too; bold letters are their own glyphs, bold lines are not.
#[test]
fn a_glyph_keeps_its_slot() {
    let mut atlas = Atlas::new(1);
    assert_eq!(atlas.slot(' ', false), 0);
    assert_eq!(atlas.fresh(), [None]);
    atlas.sent();
    let a = atlas.slot('A', false);
    assert_ne!(a, atlas.slot('A', true));
    let line = atlas.slot('─', false);
    assert_eq!(atlas.slot('─', true), line);
    assert_eq!(atlas.fresh(), [Some(line)]);
    atlas.sent();
    assert_eq!(atlas.slot('─', false), line);
    assert!(atlas.fresh().is_empty());
    atlas.set_dot(3);
    assert_eq!((atlas.slot('A', false), atlas.slot('─', false)), (a, line));
    let [x, y] = atlas.origin(line);
    let [w, _] = atlas.size();
    // The line's middle row, in its slot, is ink from side to side.
    let row = ((y + 15) * w + x) as usize;
    assert!(atlas.pixels()[row..row + 18].iter().all(|&p| p == 255));
}

/// Every glyph there is has a slot of its own, with room to spare, and
/// a character with no glyph takes none: it is the font's `?`.
#[test]
fn every_glyph_fits_the_atlas() {
    let mut atlas = Atlas::new(1);
    let unknown = atlas.slot('?', false);
    let mut seen = std::collections::HashSet::new();
    for c in (0..0x3_0000).filter_map(char::from_u32) {
        for bold in [false, true] {
            let slot = atlas.slot(c, bold);
            assert!(slot < SLOTS);
            if known(c) && c != '?' {
                assert_ne!(slot, unknown, "{c:?}");
            }
            seen.insert(slot);
        }
    }
    assert_eq!(atlas.slot('語', false), unknown);
    assert_eq!(seen.len(), atlas.taken.len());
    assert!(
        atlas.taken.len() < usize::from(SLOTS),
        "{}",
        atlas.taken.len()
    );
}
