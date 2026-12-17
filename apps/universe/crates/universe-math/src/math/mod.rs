//! Mathematics: the kernels the whole world is run with, each made visible.
//!
//! One directory per branch of the spine ([`spine::Branch`]), each owning its lenses' files,
//! its [`Lens`] list and the rules first true at its lenses; the whole level's lenses are
//! [`LENSES`], branch by branch in the spine's order, and its rules [`rules::all`].

pub mod algebra;
pub mod calculus;
pub mod differential;
pub mod fourier_pde;
pub mod functions;
pub mod linear;
pub mod networks;
pub mod number;
pub mod probability;
pub mod series;
pub mod statistics;
pub mod trigonometry;
pub mod vector_calculus;

pub mod rules;
pub mod special;
pub mod spine;

pub use algebra::*;
pub use calculus::*;
pub use differential::*;
pub use fourier_pde::*;
pub use functions::*;
pub use linear::*;
pub use number::*;
pub use probability::*;
pub use series::*;
pub use trigonometry::*;
pub use vector_calculus::*;

use crate::Lens;

/// The level's lenses, one list per branch in the spine's order.
pub static LENSES: &[&[Lens]] = &[
    number::LENSES,
    algebra::LENSES,
    functions::LENSES,
    trigonometry::LENSES,
    calculus::LENSES,
    series::LENSES,
    linear::LENSES,
    differential::LENSES,
    probability::LENSES,
    statistics::LENSES,
    networks::LENSES,
    vector_calculus::LENSES,
    fourier_pde::LENSES,
];

/// A real number a kernel of mathematics computes (a limit, a sum, an integral, a root), given
/// its type where it becomes a quantity, once: mathematics' real numbers are pure.
pub(crate) fn pure(x: f64) -> crate::units::Q<crate::units::Pure> {
    crate::units::Q::new(x)
}

/// An angle a kernel of mathematics computes, given its unit where it becomes a quantity.
pub(crate) fn radians(x: f64) -> crate::units::Q<crate::units::Radian> {
    crate::units::Q::new(x)
}

/// A count a kernel of mathematics makes (terms added, zeros found, steps taken), in its
/// counting word, where it becomes a quantity.
pub(crate) fn counted<U: crate::units::Named>(n: f64) -> crate::units::Q<U> {
    const {
        assert!(
            matches!(U::KIND, crate::units::Kind::Counted(_)),
            "a count is in a unit of counting"
        )
    };
    crate::units::Q::new(n)
}

/// A number line: the numbers `span` drawn from `x.0` to `x.1` across the stage at height `y`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NumberLine {
    pub(crate) x: (f32, f32),
    pub(crate) y: f32,
    pub(crate) span: (f64, f64),
}

impl NumberLine {
    /// The place of the number `v` on the line, held to its ends.
    pub(crate) fn at(&self, v: f64) -> [f32; 2] {
        let share = ((v - self.span.0) / (self.span.1 - self.span.0)).clamp(0., 1.) as f32;
        [self.x.0 + (self.x.1 - self.x.0) * share, self.y]
    }

    /// The line with a short tick at every multiple of `step` along it and a long one, numbered,
    /// at every `long`-th (zero's bright).
    pub(crate) fn draw(&self, stage: &mut crate::Stage, step: f64, long: i32) {
        use crate::ink;
        let (lo, hi) = self.span;
        stage.line(self.at(lo), self.at(hi), 0.003, ink::MUTED, 0.9, 0.);
        let (first, last) = ((lo / step).ceil() as i32, (hi / step + 1e-9).floor() as i32);
        // At most a thousand ticks, whatever the step.
        for k in (first..=last).take(1000) {
            let (big, v) = (k % long.max(1) == 0, f64::from(k) * step);
            let [x, y] = self.at(v);
            let reach = if big { 0.03 } else { 0.015 };
            let color = match (k, big) {
                (0, _) => ink::INK,
                (_, true) => ink::MUTED,
                (_, false) => ink::DIM,
            };
            stage.line([x, y - reach], [x, y + reach], 0.002, color, 0.9, 0.);
            if big {
                let label = crate::short(v);
                stage.tag([x, y + 0.08], label, ink::MUTED, crate::Anchor::Middle);
            }
        }
    }
}

/// `v`, or 0 when it is not finite.
pub(crate) fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0. }
}

/// A run's value of node `name`, 0 when there is none or it is not finite.
pub(crate) fn val(run: &crate::algebra::Run, name: &str) -> f64 {
    finite(run.get(name))
}

/// Every lens of the level.
pub fn lenses() -> impl Iterator<Item = &'static Lens> {
    LENSES.iter().flat_map(|l| l.iter())
}

/// Mathematics by branch, as the home shows it: each branch of the spine that has a lens, its
/// name and its lenses' keys in the spine's order.
pub fn branches() -> &'static [(&'static str, Vec<&'static str>)] {
    static BRANCHES: std::sync::OnceLock<Vec<(&'static str, Vec<&'static str>)>> =
        std::sync::OnceLock::new();
    BRANCHES.get_or_init(|| {
        spine::Branch::ALL
            .iter()
            .map(|b| {
                let keys = spine::SPINE
                    .iter()
                    .filter(|c| c.branch == *b && c.lens().is_some())
                    .map(|c| c.key)
                    .collect::<Vec<_>>();
                (b.shelf(), keys)
            })
            .filter(|(_, keys)| !keys.is_empty())
            .collect()
    })
}
