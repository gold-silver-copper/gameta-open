//! Electrons leave a first magnet with their spin up along z, and pass a second magnet tilted
//! by α. Along any axis an electron's spin is found only up or down, ±ħ/2: the tilted magnet's
//! up state is the eigenvector of its spin matrix, and an electron up along z is found up
//! along it with chance cos²(α/2). In a field B the two states' energies are apart by 2μ_B·B.

use super::kernel::hbar;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Stat};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::linear::{act_on, turning_of};
use crate::math::number::squared;
use crate::math::probability::{hop_of, mean_of, thrown};
use crate::math::trigonometry::cosine;
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, PLANCK};
use crate::phys::quantum::momentum_size;
use crate::units::*;
use crate::{Anchor, Axis, Count, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::{PI, TAU};

/// The second magnet's tilt from z, and the field the electrons sit in.
const TILT: Slider<Degree> = Slider::new(0, Range::new("second magnet's tilt", 0., 180., 60.));
const FIELD: Slider<Tesla> = Slider::new(1, Range::new("magnetic field", 0.1, 2., 1.));

pub const SPIN_PARAMS: &[Param] = &[TILT.param, FIELD.param];

/// Electrons each round, and the round's length in the form's time.
pub const SPINS: usize = 400;
const ROUND: f64 = 1.;

const ALPHA: Letter<Degree> = Letter::new("α");
const AMP: Letter<Pure> = Letter::new("cos(α/2)");
const UP: Letter<Pure> = Letter::new("up along it?");
const HBAR: Letter<JouleSecond> = Letter::new("ħ");
const HALF: Letter<JouleSecond> = Letter::new("ħ/2");
const S: Letter<JouleSecond> = Letter::new("S");
const MEAN_S: Letter<JouleSecond> = Letter::new("mean S");
const ONE: Q<Pure> = Q::new(1.);
const RADIAN: Q<Radian> = Q::new(1.);
const E: Letter<Coulomb> = Letter::new("e");
const M: Letter<Kilogram> = Letter::new("m");
const B: Letter<Tesla> = Letter::new("B");
const MU: Letter<AmpereSquareMetre> = Letter::new("μ_B");
const SPLIT: Letter<Joule> = Letter::new("ΔE");

/// cos(α/2), the tilted up state's share of up along z; up if a draw u < cos²(α/2); S = ±ħ/2;
/// μ_B = eħ/2m; ΔE = 2μ_B·B; the round's counts gathered.
pub fn spin_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.many(SPINS, crate::step!(ROUND)));
    let alpha = b.slider(TILT, ALPHA);
    let to_rad = b.convert(PI / 180.);
    b.hush(to_rad);
    let half_angle = b.mul(b.number(0.5), b.mul(alpha, to_rad));
    // The tilted magnet's eigenvector: its up part, cos(α/2).
    let amp = b.named(cosine(&b, half_angle), AMP);
    let u = thrown(&b, None, "u");
    // Up along z before, a two-state thing: through the tilted magnet it stays up with the
    // chance cos²(α/2), and is turned down otherwise.
    let chance = squared(&b, amp);
    let up = b.named(
        hop_of(&b, b.number(1.), u, chance, b.number(1.) - chance),
        UP,
    );
    let hbar = b.constant_as(PLANCK.value() / TAU, HBAR);
    let half = b.named(b.mul(b.number(0.5), hbar), HALF);
    b.mark(half, "spin's quanta, ±ħ/2", 0., None);
    let (one, two) = (b.number(1.), b.number(2.));
    let s = b.named(b.mul(half, b.mul(two, up) - one), S);
    let found = b.gather(Stat::Sum, up, "found up");
    mean_of(&b, s, "mean S");
    let e = b.constant_as(ELEMENTARY.value(), E);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let mu = b.named(b.mul(e, hbar) / b.mul(two, m), MU);
    let field = b.slider(FIELD, B);
    b.named(b.mul3(two, mu, field), SPLIT);
    b.root(found);
    b.finish()
}

/// The laws apart: up with chance cos²(α/2); the mean of S, ½ħ·cos α, its spread a round's
/// ½ħ·sin α/√N; the gap 2μ_B·B, μ_B = 5.788 381 8060e-5 eV/T.
pub fn spin_up_chance(alpha: Q<Degree>) -> f64 {
    // cos²(α/2) as (1 + cos α)/2: exactly none when the magnet is turned over.
    (1. + alpha.to::<Radian>().value().cos()) / 2.
}

static LAW: Law = Law::new("spin");

/// Spin's own law, as a law called: how many states along any axis a spin `s` has, 2s + 1;
/// the electron's, s = ½, two.
pub fn spin_states(s: f64) -> f64 {
    LAW.gives(2. * s + 1.)
}

/// The tilted magnet's spin matrix (in ħ/2) acting on its own up state (cos(α/2), sin(α/2)),
/// by the matrix's own law, read along that state: its value there.
fn up_value(alpha: f64) -> f64 {
    let (c, s) = ((alpha / 2.).cos(), (alpha / 2.).sin());
    let [x, y] = act_on(
        [[alpha.cos(), alpha.sin()], [alpha.sin(), -alpha.cos()]],
        [c, s],
    );
    x * c + y * s
}

/// The turn a spin's state takes when its magnet is tilted by `alpha`: the turning matrix's
/// complex eigenvalue e^(iθ), by complex eigenvalues' own law, its height sin θ read back to θ.
fn state_turn(alpha: f64) -> f64 {
    let (c, s) = ((alpha / 2.).cos(), (alpha / 2.).sin());
    turning_of([[c, -s], [s, c]]).map_or(0., |[_, im]| im.clamp(-1., 1.).asin())
}

fn rows(run: &Run) -> Vec<Observable> {
    let n = SPINS as u64;
    let alpha = run.q(ALPHA);
    let a = alpha.to::<Radian>().value();
    let found = run.get("found up").round().max(0.) as u64;
    // The gap 2μ_B·B is the card's own: a row of its own, scored against nothing.
    vec![
        // Up along the tilted magnet is its spin matrix's state of the value +ħ/2.
        Row::new("the tilted spin on its up state, in ħ/2", ONE * up_value(a))
            .against(ONE)
            .row(),
        // Its up state turns by half the tilt: a spin ½ comes back to itself only after two
        // whole turns.
        Row::new(
            "its state turned by",
            (RADIAN * state_turn(a)).to::<Degree>(),
        )
        .against((alpha / 2.).to())
        .row(),
        // An angular momentum in quanta of s = ½: its size √(s(s + 1)) ħ, never ħ/2.
        Row::new("spin's size, in ħ", ONE * momentum_size(0.5))
            .against(ONE * 0.75f64.sqrt())
            .row(),
        Count::new("found up along the tilted magnet", found, "electrons")
            .of_trials(n, spin_up_chance(alpha))
            .row(),
        Row::new("mean spin along it, in ħ", (run.q(MEAN_S) / hbar()).to())
            .against(ONE * (0.5 * a.cos()))
            .spread(ONE * (0.5 * a.sin() / (SPINS as f64).sqrt()).max(1e-9))
            .row(),
        Row::new(
            "the two states' energies apart",
            run.q(SPLIT).to::<ElectronVolt>(),
        )
        .row(),
    ]
}

/// The second magnet's middle, and the screen's spots.
const MAGNET: [f32; 2] = [0.55, 0.5];

fn axis_end(alpha: f64, reach: f32) -> [f32; 2] {
    [
        MAGNET[0] + reach * alpha.sin() as f32,
        MAGNET[1] - reach * alpha.cos() as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.q(ALPHA).to::<Radian>().value();
    algebra::places(
        run,
        &[
            ALPHA.at(axis_end(a, 0.12)),
            AMP.at(axis_end(a, 0.2)),
            UP.at(axis_end(a, 0.28)),
            HALF.at(axis_end(a + PI, 0.2)),
            S.at(axis_end(a + PI, 0.28)),
            MU.at([1.2, 0.3]),
            SPLIT.at([1.3, 0.5]),
            B.at([1.2, 0.7]),
            HBAR.at([0.1, 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The beam from the first magnet, up along z (the arrow from the left); the second
    // magnet's axis at its tilt; along that axis the round's electrons found up (gold, the
    // far side) and down (blue), as many dots as each count; at the right the two states'
    // energies, apart by ΔE, drawn to the field's scale.
    let a = run.q(ALPHA).to::<Radian>().value();
    stage.arrow(
        [0.08, MAGNET[1]],
        [MAGNET[0] - 0.1, MAGNET[1]],
        kit::pen::LINE,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.arrow(
        [0.2, MAGNET[1] + 0.04],
        [0.2, MAGNET[1] - 0.06],
        kit::pen::HAIR,
        ink::GOLD,
        0.9,
        0.,
    );
    stage.tag(
        [0.2, MAGNET[1] + 0.08],
        "up along z",
        ink::MUTED,
        Anchor::Middle,
    );
    stage.line(
        axis_end(a + PI, 0.34),
        axis_end(a, 0.34),
        kit::pen::HAIR,
        ink::DIM,
        0.9,
        0.,
    );
    stage.ring(MAGNET, 0.05, kit::pen::LINE, ink::VIOLET, 0.8, 0.2);
    let found = run.get("found up").round().max(0.) as usize;
    for (count, side, c) in [
        (found, 0., ink::GOLD),
        (SPINS - found.min(SPINS), PI, ink::COOL),
    ] {
        let centre = axis_end(a + side, 0.36);
        for i in 0..count {
            // A spot of dots on a sunflower's spiral, as many as were found there.
            let r = 0.0035 * (i as f32).sqrt();
            let t = i as f64 * 2.399_963;
            kit::ball(
                stage,
                [
                    centre[0] + r * t.cos() as f32,
                    centre[1] + r * t.sin() as f32,
                ],
                0.0025,
                c,
                0.3,
            );
        }
    }
    let gap = run.q(SPLIT).to::<ElectronVolt>().value();
    let most = 2. * 5.79e-5 * FIELD.max().value();
    let h = 0.3 * (gap / most) as f32;
    for (y, c) in [(0.5 - h, ink::GOLD), (0.5 + h, ink::COOL)] {
        stage.line([1.15, y], [1.4, y], kit::pen::LINE, c, 0.9, 0.2);
    }
    stage.tag(
        [1.42, 0.5],
        format!("{} eV", crate::short(gap)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let n = SPINS as f64;
    Graph::<Degree, Pure>::new(
        Axis::new("second magnet's tilt", 0., 180.),
        Axis::new("share found up", 0., 1.),
    )
    .law(|a| ONE * spin_up_chance(a))
    .now((run.q(ALPHA), ONE * (run.get("found up") / n)), ink::COOL)
    .done()
}

pub static SPIN_SPEC: Spec = Spec {
    pace: |_| 1.5 * ROUND,
    ..Spec::new(spin_form, rows, draw, plot, places)
};

pub const SPIN: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("spin"),
    params: SPIN_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("spin", "4E", |_| {
        Box::new(Algebra::new(&SPIN_SPEC, SPIN_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn up_along_the_tilt_with_chance_cos_squared_half_and_the_gap_two_mu_b() {
        for alpha in [0., 60., 120.] {
            let mut m = Algebra::seeded(&SPIN_SPEC, SPIN_PARAMS, 4);
            m.set(&[alpha, 1.5]);
            let (mut up, mut rounds) = (0., 0.);
            for _ in 0..600 {
                m.step(crate::dt!(1. / 60.));
                up += m.run.get("found up");
                rounds += 1.;
            }
            // Closed form apart: cos²(α/2); the rounds overlap, so the spread is taken as at
            // least ten rounds'.
            let p = (alpha.to_radians() / 2.).cos().powi(2);
            let share = up / (rounds * SPINS as f64);
            let sd = (p * (1. - p) / (SPINS as f64 * 10.)).sqrt();
            assert!((share - p).abs() < 4. * sd + 1e-9, "{alpha}: {share} {p}");
            // μ_B = 5.788 381 8060e-5 eV/T, the gap 2μ_B·B.
            let gap = m.run.q(SPLIT).to::<ElectronVolt>().value();
            assert!(
                (gap / (2. * 5.788_381_806e-5 * 1.5) - 1.).abs() < 1e-6,
                "{gap}"
            );
        }
    }

    #[test]
    fn without_the_eigenvector_or_the_half_quanta_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::seeded(&SPIN_SPEC, SPIN_PARAMS, 6);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
