//! Physics: the kernels run as matter and motion.
//!
//! One directory per branch of the spine ([`spine::Branch`]), each owning its lenses' files and
//! its [`Lens`] list; the whole level's lenses are [`LENSES`], branch by branch in the spine's
//! order.

/// The SI's defining constants (exact by definition since 2019).
pub const BOLTZMANN: f64 = 1.380_649e-23;
pub const AVOGADRO: f64 = 6.022_140_76e23;
pub const CHARGE: f64 = 1.602_176_634e-19;
/// The molar gas constant and the Faraday constant, their products.
pub const GAS: f64 = BOLTZMANN * AVOGADRO;
pub const FARADAY: f64 = CHARGE * AVOGADRO;

pub mod atoms;
pub mod dynamics;
pub mod electricity;
pub mod energy;
pub mod fluids;
pub mod gravitation;
pub mod kinematics;
pub mod magnetism;
pub mod optics;
pub mod oscillations;
pub mod quantum;
pub mod relativity;
pub mod rotation;
pub mod thermal;
pub mod waves;

pub mod constants;
pub mod law;
pub mod letters;
pub mod spine;

pub use atoms::*;
pub use dynamics::*;
pub use electricity::*;
pub use energy::*;
pub use fluids::*;
pub use gravitation::orbit;
pub use kinematics::*;
pub use magnetism::*;
pub use optics::*;
pub use oscillations::*;
pub use quantum::*;
pub use relativity::*;
pub use rotation::*;
pub use thermal::*;
pub use thermal::{gas_demo, meetings};
pub use waves::sound;
pub use waves::*;

use crate::{Anchor, Lens, Stage, ink, kit};

/// The level's lenses, one list per branch in the spine's order.
pub static LENSES: &[&[Lens]] = &[
    kinematics::LENSES,
    dynamics::LENSES,
    energy::LENSES,
    rotation::LENSES,
    gravitation::LENSES,
    oscillations::LENSES,
    fluids::LENSES,
    thermal::LENSES,
    waves::LENSES,
    electricity::LENSES,
    magnetism::LENSES,
    optics::LENSES,
    relativity::LENSES,
    quantum::LENSES,
    atoms::LENSES,
];

/// Every lens of physics.
pub fn lenses() -> impl Iterator<Item = &'static Lens> {
    LENSES.iter().flat_map(|l| l.iter())
}

/// The branches that have lenses, in the spine's order: each branch's shelf name and its
/// lenses' keys (the home shows physics by branch, as it does mathematics).
pub fn branches() -> &'static [(&'static str, Vec<&'static str>)] {
    static BRANCHES: std::sync::OnceLock<Vec<(&'static str, Vec<&'static str>)>> =
        std::sync::OnceLock::new();
    BRANCHES.get_or_init(|| {
        spine::Branch::ALL
            .iter()
            .zip(LENSES)
            .map(|(b, list)| (b.shelf(), list.iter().map(|l| l.key).collect::<Vec<_>>()))
            .filter(|(_, keys)| !keys.is_empty())
            .collect()
    })
}

/// The demonstrations made of ensembles at this level: not lenses of the app, shown only when
/// it is started with `UNIVERSE_DEMOS` set.
pub static DEMOS: &[Lens] = &[gas_demo::GAS];

/// A metre rule's ticks along the height `rule`: each metre `m` of `metres` at `x(m)`, its
/// number under it.
pub(crate) fn metre_ticks(
    stage: &mut Stage,
    metres: impl Iterator<Item = usize>,
    x: impl Fn(f64) -> f32,
    rule: f32,
) {
    for m in metres {
        let at = x(m as f64);
        stage.line(
            [at, rule],
            [at, rule + 0.015],
            kit::pen::HAIR,
            ink::DIM,
            1.,
            0.,
        );
        stage.tag(
            [at, rule + 0.045],
            format!("{m} m"),
            ink::DIM,
            Anchor::Middle,
        );
    }
}

#[cfg(test)]
mod runs {
    /// Each run of time the pass changed does at most a frame's work, counted in its own time:
    /// asked for 2.7 frames' most (100,000 steps each; not a whole number of them, so a run that
    /// repeats does not come round to where it was) it runs what it runs asked for two (the
    /// most, both), asked for the largest time the same; a time that is not finite or less than
    /// none is no step of time, so none can ask it. Counted in model time, never timed, so no
    /// load on the machine decides it.
    #[test]
    fn an_advance_of_any_time_returns() {
        type Run = (&'static str, fn() -> f64, fn(f64) -> Vec<u64>);
        let runs: [Run; 4] = [
            (
                "decay chain",
                || 0.02,
                |t| {
                    let mut m = super::Chain::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "closed pipe",
                || 1. / super::ClosedPipe::new().air.c / crate::math::PIECES as f64,
                |t| {
                    let mut m = super::ClosedPipe::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "echo",
                || 0.25 / super::Echo::new().speed() / 240.,
                |t| {
                    let mut m = super::Echo::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "induction",
                || super::Induction::new().fall.h.s(),
                |t| {
                    let mut m = super::Induction::new();
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
        ];
        std::thread::scope(|s| {
            for (name, step, run) in runs {
                s.spawn(move || {
                    let most = run(200_000. * step());
                    assert_eq!(
                        run(271_828. * step()),
                        most,
                        "{name}: ran past a frame's most"
                    );
                    assert_eq!(run(crate::Dt::MOST.s()), most, "{name}: the largest time");
                    for t in [f64::INFINITY, f64::NAN, -1.] {
                        assert_eq!(crate::Dt::new(t), None, "{name}: {t}");
                    }
                });
            }
        });
    }
}
