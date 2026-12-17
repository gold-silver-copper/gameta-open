//! A contact sheet of the presets, to look at what the rasterizer draws:
//! each preset a row, its eight sides and three moments of using what it
//! holds, lit by the palette's own rule; under them each preset's
//! first-person hand, at rest and mid-blow. Written as a PPM picture
//! (binary P6), which any viewer opens.
//!
//! `cargo run -p folk --example sheet -- sheet.ppm`

use folk::palette::{Light, Ramp, rgb};
use folk::{
    Character, FIRST_PERSON_SIZE, Pose, SPRITE_SIZE, SpriteSurface, ViewDir, render_character,
    render_first_person,
};

/// A picture being put together: RGB, rows top first.
struct Sheet {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Sheet {
    fn new(width: usize, height: usize) -> Sheet {
        let ground = rgb(Ramp::Stone, 2);
        Sheet {
            width,
            height,
            rgb: ground.repeat(width * height),
        }
    }

    /// `sprite` lit, with its top left corner at (x, y).
    fn stamp(&mut self, sprite: &SpriteSurface, x: usize, y: usize) {
        let lit = sprite.lit(&Light::NOON);
        for (row, texels) in lit.chunks(sprite.width as usize).enumerate() {
            for (column, [r, g, b, a]) in texels.iter().enumerate() {
                let at = ((y + row) * self.width + x + column) * 3;
                if let (true, Some(slot)) = (*a > 0, self.rgb.get_mut(at..at + 3)) {
                    slot.copy_from_slice(&[*r, *g, *b]);
                }
            }
        }
    }
}

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("usage: sheet OUT.ppm")?;
    let presets = Character::presets();
    // Each sprite in a cell of its own size and a texel's margin all round.
    let [cell, tall] = SPRITE_SIZE.map(|side| side as usize + 2);
    let hand = FIRST_PERSON_SIZE.map(|side| side as usize + 2);
    let hand = (hand[0], hand[1]);
    let figures = presets.len() * tall;
    let mut sheet = Sheet::new(
        11 * cell.max(hand.0 * 4 / 11),
        figures + 2 * hand.1 * presets.len().div_ceil(4),
    );
    for (row, who) in presets.iter().enumerate() {
        for dir in ViewDir::ALL {
            let sprite = render_character(who, dir, Pose::Idle, 0);
            sheet.stamp(&sprite, usize::from(dir.index()) * cell + 1, row * tall + 1);
        }
        for moment in 0..3u8 {
            let sprite = render_character(who, ViewDir::new(1), Pose::Use(moment), 0);
            sheet.stamp(
                &sprite,
                (8 + usize::from(moment)) * cell + 1,
                row * tall + 1,
            );
        }
        let (x, y) = ((row % 4) * hand.0, figures + (row / 4) * 2 * hand.1);
        sheet.stamp(&render_first_person(who, 0.0, false), x + 1, y + 1);
        sheet.stamp(&render_first_person(who, 0.5, true), x + 1, y + hand.1 + 1);
    }
    let mut file = format!("P6\n{} {}\n255\n", sheet.width, sheet.height).into_bytes();
    file.extend(&sheet.rgb);
    std::fs::write(&path, file).map_err(|e| format!("{path}: {e}"))
}
