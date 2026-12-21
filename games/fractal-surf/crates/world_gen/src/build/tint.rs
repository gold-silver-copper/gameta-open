//! How a visit colours its world: the palette and grade dials (`Dials::tint`).
//!
//! A world's palettes are authored once, one to a kit. A visit turns its
//! kit's palette round the hue wheel, pushes its chroma and its contrast,
//! lifts or sinks it, drifts it part way toward a neighbouring kit's
//! palette and paints from a narrower or wider span of it; its grade leans
//! warmer or cooler, softer or punchier. Continuous, so no two visits are
//! painted the same.

use crate::art::field::{Palette, linear_to_oklch, linear_to_srgb, oklch_to_linear, srgb_to_linear};

use super::world::WorldGrade;

/// A visit's colouring of its world. [`Tint::NONE`] is the world as
/// authored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// A rotation of every colour's hue, degrees.
    pub hue: f32,
    /// A multiplier on every colour's chroma.
    pub chroma: f32,
    /// How far the palette's lightness spreads about its middle: 1 as
    /// authored.
    pub contrast: f32,
    /// An offset on the palette's lightness, OKLCH L.
    pub lift: f32,
    /// How far the palette drifts toward a neighbouring kit's: toward the
    /// next kit's if positive, the previous one's if negative, 0 to 1.
    pub drift: f32,
    /// The span of the palette the world is painted from: tones 0 to 1 take
    /// the palette from `span.0` to `span.1`.
    pub span: (f32, f32),
    /// The grade's leanings: added to its temperature and green-magenta
    /// tint, to its bloom, and multiplied into its saturation and contrast.
    pub warmth: f32,
    pub green: f32,
    pub bloom: f32,
    pub saturation: f32,
    pub punch: f32,
}

impl Tint {
    /// The world as authored.
    pub const NONE: Self = Self {
        hue: 0.0,
        chroma: 1.0,
        contrast: 1.0,
        lift: 0.0,
        drift: 0.0,
        span: (0.0, 1.0),
        warmth: 0.0,
        green: 0.0,
        bloom: 0.0,
        saturation: 1.0,
        punch: 1.0,
    };

    /// A visit's tint, from its rolls in `[0, 1)`: half the visits keep the
    /// authored hue and the rest turn it; everything else varies on every
    /// visit.
    pub fn rolled(roll: impl Fn(u64) -> f32) -> Self {
        let signed = |salt: u64| roll(salt) * 2.0 - 1.0;
        let hue = if roll(2) < 0.5 {
            0.0
        } else {
            signed(3) * super::MAX_HUE_SHIFT
        };
        Self {
            hue,
            chroma: 0.7 + 0.5 * roll(6),
            contrast: 0.8 + 0.4 * roll(7),
            lift: signed(8) * 0.05,
            drift: signed(9) * 0.55,
            span: (0.15 * roll(10), 1.0 - 0.15 * roll(11)),
            warmth: signed(12) * 0.12,
            green: signed(13) * 0.05,
            bloom: signed(14) * 0.04,
            saturation: 0.85 + 0.3 * roll(15),
            punch: 0.9 + 0.2 * roll(16),
        }
    }

    /// This tint with only its hue kept: the gentlest a guard falls back to.
    pub fn hue_only(self) -> Self {
        Self {
            hue: self.hue,
            ..Self::NONE
        }
    }

    /// The palette a world paints with this visit: `own`, drifted toward
    /// `next` or `previous` (its neighbouring kits'), taken over the span,
    /// its colours turned, pushed and lifted. The authored palette itself
    /// when nothing is turned.
    pub fn palette(&self, own: Palette, previous: &Palette, next: &Palette) -> Palette {
        if *self == Self::NONE {
            return own;
        }
        if self.hue_only() == *self {
            return own.turned(self.hue);
        }
        let toward = if self.drift < 0.0 { previous } else { next };
        let drift = self.drift.abs().min(1.0);
        let (lo, hi) = self.span;
        let width = (hi - lo).max(1e-3);
        // Every stop of either palette inside the span keeps its place, and
        // a few between keep a drift's blend smooth.
        let mut at: Vec<f32> = own
            .stops
            .iter()
            .chain(&toward.stops)
            .map(|(t, _)| (t - lo) / width)
            .filter(|t| (0.0..=1.0).contains(t))
            .chain((0..=4).map(|i| crate::num::int(i) / 4.0))
            .collect();
        at.sort_by(f32::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        Palette::new(
            at.into_iter()
                .map(|t| {
                    let source = lo + t * width;
                    let ([ar, ag, ab], [br, bg, bb]) = (own.at(source), toward.at(source));
                    let mix = |x: f32, y: f32| x + (y - x) * drift;
                    (t, self.srgb([mix(ar, br), mix(ag, bg), mix(ab, bb)]))
                })
                .collect(),
        )
    }

    /// An sRGB palette colour, turned, pushed and lifted.
    fn srgb(&self, c: [f32; 3]) -> [f32; 3] {
        let [l, chroma, hue] = linear_to_oklch(c.map(srgb_to_linear));
        let l = (0.5 + (l - 0.5) * self.contrast + self.lift).clamp(0.0, 1.0);
        oklch_to_linear([l, chroma * self.chroma, (hue + self.hue).rem_euclid(360.0)])
            .map(linear_to_srgb)
    }

    /// A linear colour of the sky or the air, turned and pushed as the
    /// palette is; its lightness is the sky's own.
    pub fn linear(&self, c: [f32; 3]) -> [f32; 3] {
        if self.hue == 0.0 && self.chroma == 1.0 {
            return c;
        }
        let [l, chroma, hue] = linear_to_oklch(c);
        oklch_to_linear([l, chroma * self.chroma, (hue + self.hue).rem_euclid(360.0)])
    }

    /// The grade, leaned this visit's way.
    pub fn grade(&self, grade: WorldGrade) -> WorldGrade {
        WorldGrade {
            bloom: (grade.bloom + self.bloom).max(0.0),
            temperature: (grade.temperature + self.warmth).clamp(-1.0, 1.0),
            tint: (grade.tint + self.green).clamp(-1.0, 1.0),
            saturation: grade.saturation * self.saturation,
            contrast: grade.contrast * self.punch,
            ..grade
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untinted_palette_is_the_authored_one() {
        let own = Palette::new(vec![(0.0, [0.1, 0.2, 0.3]), (1.0, [0.9, 0.8, 0.7])]);
        let other = Palette::new(vec![(0.0, [0.5, 0.0, 0.0]), (1.0, [0.0, 0.5, 0.0])]);
        assert_eq!(Tint::NONE.palette(own.clone(), &other, &other), own);
        // A tinted one is still a palette from dark to light.
        let tint = Tint::rolled(|salt| crate::num::count32(crate::num::low32(salt * 7 % 10)) / 10.0);
        let tinted = tint.palette(own, &other, &other);
        assert!(tinted.stops.len() >= 2);
        assert!(tinted.stops.windows(2).all(|w| w[0].0 <= w[1].0));
    }
}
