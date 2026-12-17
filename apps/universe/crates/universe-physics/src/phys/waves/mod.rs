//! Physics, the branch of waves and sound (`spine::Branch`): its lenses, one file each, and their list.

mod beats;
pub use beats::*;
mod closed_pipe;
pub use closed_pipe::*;
mod dispersion;
pub use dispersion::*;
mod doppler;
pub use doppler::*;
mod echo;
pub use echo::*;
mod interference;
pub use interference::*;
pub mod sound;
mod sound_waves;
pub use sound_waves::*;
mod standing_wave;
pub use standing_wave::*;
mod string_wave;
pub use string_wave::*;
mod wave_energy;
pub use wave_energy::*;
mod wave_motion;
pub use wave_motion::*;
mod wave_spectrum;
pub use wave_spectrum::*;

use crate::kit;
use crate::units::{Metre, Q};
use crate::{Anchor, Lens, Stage, ink};

/// The branch's lenses, in the spine's order.
pub static LENSES: &[Lens] = &[
    WAVE_MOTION,
    INTERFERENCE,
    SOUND_WAVES,
    STRING_WAVE,
    WAVE_SPECTRUM,
    DISPERSION,
    STANDING,
    CLOSED_PIPE,
    WAVE_ENERGY,
    ECHO,
    DOPPLER,
    BEATS,
    sound::SOUND,
];

/// The tops of `ys`, samples `dx` apart (higher than both neighbours and than `least`), each
/// set at the top of the parabola through it and its neighbours.
pub(crate) fn tops(ys: &[f64], dx: f64, least: f64) -> Vec<f64> {
    ys.windows(3)
        .enumerate()
        .filter_map(|(i, w)| match w {
            [a, b, c] if b > a && b >= c && *b > least => {
                let bend = a - 2. * b + c;
                let off = if bend.abs() > 1e-12 {
                    0.5 * (a - c) / bend
                } else {
                    0.
                };
                Some((i as f64 + 1. + off) * dx)
            }
            _ => None,
        })
        .collect()
}

/// The metre rule at the height `rule` under a wave drawn `shown` metres long at `x(m)`: a
/// tick and its number each metre, and the wavelength `lambda` in gold from its left end.
pub(crate) fn wavelength_rule(
    stage: &mut Stage,
    x: fn(f64) -> f32,
    shown: f64,
    rule: f32,
    lambda: Q<Metre>,
) {
    stage.line(
        [x(0.), rule],
        [x(shown), rule],
        kit::pen::FINE,
        ink::DIM,
        1.,
        0.,
    );
    crate::phys::metre_ticks(stage, 0..=shown as usize, x, rule);
    let lam = lambda.value();
    stage.line(
        [x(0.), rule - 0.03],
        [x(lam), rule - 0.03],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    stage.tag(
        [x(lam / 2.), rule - 0.045],
        format!("λ {lam} m", lam = crate::short(lam)),
        ink::GOLD,
        Anchor::Middle,
    );
}
