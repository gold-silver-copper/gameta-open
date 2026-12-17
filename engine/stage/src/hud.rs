//! The dot-matrix HUD: text that decodes in from random glyphs, the sine
//! scroller and the spectrum analyser, as [`Glyph`]s for the renderer.

use crate::font;
use crate::gfx::{Glyph, MAX_GLYPHS};
use crate::music::BANDS;

/// Glyphs being laid out for one frame.
pub struct Hud<'a> {
    pub glyphs: &'a mut Vec<Glyph>,
    /// Pixels per dot-size unit (the frame's height over 1080).
    pub unit: f32,
    /// Demo time, seconds: drives the decoding and the scroller.
    pub t: f32,
    /// The frame's size in pixels.
    pub w: f32,
    pub h: f32,
}

/// A small integer hash (the decoding's random glyphs).
pub fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x
}

/// The scroller's classic rainbow, by hue 0..1.
pub fn rainbow(hue: f32) -> [f32; 3] {
    let c = |shift: f32| (0.5 + 0.5 * (std::f32::consts::TAU * (hue - shift)).cos()) * 1.8;
    [c(0.0), c(0.33), c(0.67)]
}

/// The analyser's green-to-red blocks, by height 0..1.
pub fn heat(f: f32) -> [f32; 3] {
    [0.3 + 1.4 * f, 1.4 - 0.9 * f, 0.5 - 0.4 * f]
}

impl Hud<'_> {
    /// A HUD for a frame `size` pixels big at demo time `t`.
    pub fn new(glyphs: &mut Vec<Glyph>, t: f32, size: [u32; 2]) -> Hud<'_> {
        let [w, h] = [size[0] as f32, size[1] as f32];
        Hud {
            glyphs,
            unit: h / 1080.0,
            t,
            w,
            h,
        }
    }

    /// Width in pixels of `s` at `size` (pixels per dot at 1080p).
    pub fn width(&self, s: &str, size: f32) -> f32 {
        s.chars().count() as f32 * 6.0 * size * self.unit
    }

    /// Draws `s` with its top-left at (x, y) pixels. Characters decode
    /// from random glyphs, one after another, from `start` seconds.
    #[allow(clippy::too_many_arguments)]
    pub fn text_at(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        colour: [f32; 4],
        start: f32,
        glow: f32,
    ) {
        if colour[3] <= 0.001 {
            return;
        }
        let px = size * self.unit;
        for (i, ch) in s.chars().enumerate() {
            let appear = start + i as f32 * 0.025;
            if self.t < appear || ch == ' ' {
                continue;
            }
            let settled = self.t > appear + 0.22;
            let bits = if settled {
                font::glyph(ch)
            } else {
                let r = hash(i as u32, (self.t * 30.0) as u32) as usize;
                let g = font::SCRAMBLE
                    .get(r % font::SCRAMBLE.len())
                    .copied()
                    .unwrap_or(b'#');
                font::glyph(g as char)
            };
            let tint = if settled { 1.0 } else { 1.6 };
            if self.glyphs.len() >= MAX_GLYPHS {
                return;
            }
            self.glyphs.push(Glyph {
                pos: [x + i as f32 * 6.0 * px, y],
                size: px,
                glow,
                colour: [colour[0] * tint, colour[1] * tint, colour[2], colour[3]],
                bits: [bits as u32, (bits >> 32) as u32],
            });
        }
    }

    /// `s` centred across the frame.
    pub fn centred(&mut self, s: &str, y: f32, size: f32, colour: [f32; 4], start: f32, glow: f32) {
        let w = self.width(s, size);
        self.text_at(s, (self.w - w) * 0.5, y, size, colour, start, glow);
    }

    /// `s` against the right margin.
    pub fn right(&mut self, s: &str, y: f32, size: f32, colour: [f32; 4], start: f32) {
        let w = self.width(s, size);
        self.text_at(
            s,
            self.w - w - 60.0 * self.unit,
            y,
            size,
            colour,
            start,
            0.5,
        );
    }

    /// The classic sine scroller: `text` slides in from the right from
    /// `start`, riding a sine wave, coloured by `colour` of a hue that
    /// travels along it.
    pub fn scroller(
        &mut self,
        text: &str,
        y: f32,
        size: f32,
        start: f32,
        speed: f32,
        colour: fn(f32) -> [f32; 3],
    ) {
        let px = size * self.unit;
        let x0 = self.w - (self.t - start) * speed * self.unit;
        let mut buf = [0u8; 4];
        for (i, ch) in text.chars().enumerate() {
            let x = x0 + i as f32 * 6.0 * px;
            if x < -8.0 * px || x > self.w || ch == ' ' {
                continue;
            }
            let wave = (x * 0.006 + self.t * 2.6).sin() * 26.0 * self.unit;
            let rgb = colour((x / self.w * 0.8 + self.t * 0.15).fract());
            let s = ch.encode_utf8(&mut buf);
            self.text_at(
                s,
                x,
                y + wave,
                size,
                [rgb[0], rgb[1], rgb[2], 1.0],
                -100.0,
                1.2,
            );
        }
    }

    /// A twelve-band spectrum analyser in dot-matrix blocks, `margin`
    /// (1080p pixels) from the right edge, its blocks coloured by `colour`
    /// of their height 0..1.
    pub fn spectrum(
        &mut self,
        levels: &[f32; BANDS],
        alpha: f32,
        margin: f32,
        colour: fn(f32) -> [f32; 3],
    ) {
        let u = self.unit;
        let size = 2.2;
        let col_w = 6.0 * size * u;
        let x0 = self.w - margin * u - col_w * BANDS as f32;
        let y0 = self.h - 110.0 * u;
        for (i, l) in levels.iter().enumerate() {
            let rows = (l.clamp(0.0, 1.0) * 8.0).round() as usize;
            for r in 0..rows {
                let [cr, cg, cb] = colour(r as f32 / 7.0);
                self.text_at(
                    "@",
                    x0 + i as f32 * col_w,
                    y0 - r as f32 * 4.5 * size * u,
                    size * 0.6,
                    [cr, cg, cb, alpha * 0.85],
                    -100.0,
                    0.6,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_decodes_then_settles() {
        let mut glyphs = Vec::new();
        let at = |t: f32, glyphs: &mut Vec<Glyph>| {
            glyphs.clear();
            Hud::new(glyphs, t, [1920, 1080]).text_at("AB C", 10.0, 10.0, 2.0, [1.0; 4], 1.0, 0.5);
            glyphs.iter().map(|g| g.bits).collect::<Vec<_>>()
        };
        assert!(at(0.5, &mut glyphs).is_empty(), "nothing before its start");
        let settled = at(5.0, &mut glyphs);
        let a = font::glyph('A');
        assert_eq!(settled.len(), 3, "spaces draw nothing");
        assert_eq!(settled.first(), Some(&[a as u32, (a >> 32) as u32]));
    }

    #[test]
    fn the_analyser_grows_with_the_level() {
        let mut glyphs = Vec::new();
        let mut levels = [0.0; BANDS];
        Hud::new(&mut glyphs, 0.0, [1920, 1080]).spectrum(&levels, 1.0, 60.0, heat);
        assert!(glyphs.is_empty());
        levels[3] = 1.0;
        Hud::new(&mut glyphs, 0.0, [1920, 1080]).spectrum(&levels, 1.0, 60.0, heat);
        assert_eq!(glyphs.len(), 8);
    }
}
