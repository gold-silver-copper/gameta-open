//! A flywheel, a disc on an axle, spun by a string pulled off its rim with a steady force, made
//! of its formulas: the pull's turning τ = R·F, the disc's moment of inertia I = ½·M·R², the
//! second law for turning α = τ/I, and two integrals moving the spin and the angle on; the
//! string comes off as far as the rim has turned, s = R·θ.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::phys::dynamics::accel_of;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{F, HALF, I, S, TAU, TH, W};
use crate::phys::rotation::{inertia_of, on_rim_of, torque_in_plane};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const PULL: Slider<Newton> = Slider::new(0, Range::new("pull on the string", 0.5, 10., 2.));
const RADIUS: Slider<Metre> = Slider::new(1, Range::new("disc's radius", 0.1, 0.5, 0.3));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("disc's mass", 1., 10., 4.));

pub const ROTATIONAL_PARAMS: &[Param] = &[PULL.param, RADIUS.param, MASS.param];

/// The letters of the form, each with the unit it is read in.
const R: Letter<Metre> = Letter::new("R");
const M: Letter<Kilogram> = Letter::new("M");
const A: Letter<RadianPerSecondSquared> = Letter::new("α");
const LT: Letter<KilogramSquareMetrePerSecond> = Letter::new("∫τ dt");

/// How long a spin runs before the string is wound back.
const RUN: f64 = 5.5;

/// The angular acceleration a turning `tau` gives a body whose moment of inertia is
/// `inertia`: α = τ/I.
fn spun<'b, T: Unit>(
    _b: &'b Build<T>,
    tau: N<'b, <NewtonMetre as Unit>::D>,
    inertia: N<'b, <KilogramSquareMetre as Unit>::D>,
) -> N<'b, <RadianPerSecondSquared as Unit>::D> {
    tau / inertia
}

/// The second law for turning, as a part of another lens's form: the angular acceleration
/// α = τ/I a turning `tau` gives a body of moment of inertia `inertia`, marked there as this
/// lens.
pub fn angular_accel<'b, T: Unit>(
    b: &'b Build<T>,
    tau: N<'b, <NewtonMetre as Unit>::D>,
    inertia: N<'b, <KilogramSquareMetre as Unit>::D>,
) -> N<'b, <RadianPerSecondSquared as Unit>::D> {
    b.part(
        "rotational-second-law",
        "the turning over the inertia",
        0.,
        || spun(b, tau, inertia),
    )
}

/// The angular momentum a turning `tau` builds from `l0` (from none without one): L = ∫τ dt;
/// the rate as the angular momentum is fed it, and the angular momentum.
fn by_turning<'b>(
    b: &'b Build<Second>,
    l0: Option<N<'b, <KilogramSquareMetrePerSecond as Unit>::D>>,
    tau: N<'b, <NewtonMetre as Unit>::D>,
) -> (
    N<'b, <NewtonMetre as Unit>::D>,
    N<'b, <KilogramSquareMetrePerSecond as Unit>::D>,
) {
    let rate = b.sum(&[tau]);
    let l = b.integral::<KilogramSquareMetrePerSecond>(l0);
    b.feed(l, rate);
    (rate, l)
}

/// The second law for turning in its other shape, as a part of another lens's form: the
/// angular momentum from `l0` a turning `tau` builds, L′ = τ, its rate marked there as this
/// lens (taken away, the angular momentum stays as it was).
pub fn spun_up<'b>(
    b: &'b Build<Second>,
    l0: Option<N<'b, <KilogramSquareMetrePerSecond as Unit>::D>>,
    tau: N<'b, <NewtonMetre as Unit>::D>,
) -> (
    N<'b, <NewtonMetre as Unit>::D>,
    N<'b, <KilogramSquareMetrePerSecond as Unit>::D>,
) {
    b.entry("rotational-second-law", || {
        let (rate, l) = by_turning(b, l0, tau);
        b.mark(
            rate,
            "the turning, L's rate of change",
            0.,
            Some("rotational-second-law"),
        );
        (rate, l)
    })
}

/// [`angular_accel`] and [`spun_up`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let tau = b.constant::<NewtonMetre>(2., "τ");
    angular_accel(&b, tau, b.constant::<KilogramSquareMetre>(0.5, "I"));
    spun_up(&b, None, tau);
    b.finish()
}

/// τ = R·F, the cross product of the rim's place and the pull, by torque's own law; I = ½·M·R²
/// by the moment of inertia's; α = τ/I; ω = ∫α dt, θ = ∫ω dt; s = R·θ by angular motion's;
/// the angular momentum the turning builds, ∫τ dt. The root is ω.
pub fn rotational_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(PULL, F);
    let r = b.slider(RADIUS, R);
    let m = b.slider(MASS, M);
    // The rim's place and the pull lie in the wheel's plane.
    let rim = Vector::new(&b, [r, b.zero()]);
    let pull = Vector::new(&b, [b.zero(), f]);
    let tau = b.named(torque_in_plane(&b, rim, pull), TAU);
    let half = b.constant_as(0.5, HALF);
    b.hush(half);
    let inertia = b.named(inertia_of(&b, half, m, r), I);
    let alpha = b.named(spun(&b, tau, inertia), A);
    let w = b.integral_as(W);
    let th = b.integral_as(TH);
    b.feed(w, alpha);
    b.feed(th, w);
    b.named(on_rim_of(&b, r, th), S);
    // The angular momentum the turning has built, L = ∫τ dt.
    let (_, lt) = by_turning(&b, None, tau);
    b.named(lt, LT);
    b.root(w);
    b.finish()
}

/// The angular acceleration the closed form gives: R F / (½ M R²) = 2F/(MR).
fn law_alpha(run: &Run) -> Q<RadianPerSecondSquared> {
    (run.q(F) * 2. / (run.q(M) * run.q(R))).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let alpha = law_alpha(run);
    vec![
        // τ/I as the form makes it: the law's own term, shown, not scored.
        Row::new("angular acceleration", run.q(A)).row(),
        Row::new("spin", run.q(W)).against((alpha * t).to()).row(),
        Row::new("string pulled off", run.q(S))
            .against((run.q(F) / run.q(M) * t * t).to())
            .row(),
        // The rim speeds up as if the pull moved half the disc's mass, by the second law.
        Row::new(
            "the pull over half the disc's mass",
            accel_of(run.q(F), run.q(M) * 0.5),
        )
        .against((run.q(R) * run.q(A)).to())
        .row(),
        Row::new("angular momentum, ∫τ dt", run.q(LT))
            .against((run.q(I) * run.q(W)).to())
            .row(),
        Row::new("time", t).row(),
    ]
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The axle on the stage and the drawn radius (0.3 of the stage at the largest disc).
fn wheel(run: &Run) -> ([f32; 2], f32) {
    let r = (run.q(R) / RADIUS.max()).to::<Pure>().value() as f32;
    ([0.6, 0.38], 0.26 * r)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, k) = wheel(run);
    algebra::places(
        run,
        &[
            F.at([c[0] + k + 0.04, 0.8]),
            R.at([c[0] + k / 2., c[1] - 0.02]),
            M.at([c[0] - k / 2., c[1] + k / 2.]),
            TAU.at([c[0] + k, c[1] - k * 0.6]),
            I.at([c[0] - k * 0.6, c[1] - k * 0.6]),
            A.at([c[0] - 0.05, c[1] + 0.04]),
            W.at([c[0] + 0.05, c[1] + 0.04]),
            TH.at([c[0], c[1] - 0.05]),
            S.at([c[0] + k + 0.04, 0.62]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The disc on its axle and stand, its spokes turned to the model's angle (clockwise as the
    // string on its right is pulled down); the string from the rim's right edge straight down,
    // a mark every 10 cm along it moving down as it comes off; the pull at its end.
    let (c, k) = wheel(run);
    let th = run.q(TH).value();
    kit::support(stage, [c[0] - 0.1, 0.9], [c[0] + 0.1, 0.9], 1.);
    stage.line(c, [c[0], 0.9], kit::pen::BOLD, ink::WALL, 1., 0.);
    let shade = 0.25 + 0.5 * (run.q(M) / MASS.max()).to::<Pure>().value() as f32;
    stage.disc(c, k, kit::shade(ink::MUTED, shade), 1., 0.);
    stage.ring(c, k, kit::pen::LINE, ink::INK, 0.8, 0.);
    kit::spokes(stage, c, k, -th, 8, ink::INK);
    stage.disc(c, 0.012, ink::INK, 1., 0.);
    let x = c[0] + k;
    let bottom = 0.82;
    stage.line([x, c[1]], [x, bottom], kit::pen::FINE, ink::GOLD, 1., 0.);
    // The marks on the string: one each 10 cm, carried down as far as the string has come off.
    let s = run.q(S).value();
    let per = 0.06f32;
    let shift = ((s * 10.).fract() as f32) * per;
    let mut y = c[1] + shift;
    while y < bottom {
        stage.line(
            [x - 0.008, y],
            [x + 0.008, y],
            kit::pen::HAIR,
            ink::INK,
            0.9,
            0.,
        );
        y += per;
    }
    let pull = 0.03 + 0.1 * (run.q(F) / PULL.max()).to::<Pure>().value() as f32;
    stage.arrow(
        [x, bottom],
        [x, bottom + pull],
        kit::pen::BOLD,
        ink::HOT,
        1.,
        0.6,
    );
    stage.tag(
        [x + 0.03, bottom + pull / 2.],
        format!("F = {} N", crate::short(run.q(F).value())),
        ink::HOT,
        Anchor::Start,
    );
    stage.tag(
        [c[0] - 0.04, 0.84],
        format!(
            "spin {} rad/s; {} m of string off",
            crate::short(run.q(W).value()),
            crate::short(s)
        ),
        ink::INK,
        Anchor::End,
    );
}

fn plot(run: &Run) -> Plot {
    let alpha = law_alpha(run);
    let top = (alpha * Q::<Second>::new(RUN))
        .to::<RadianPerSecond>()
        .value();
    Graph::<Second, RadianPerSecond>::new(
        Axis::new("time", 0., RUN),
        Axis::new("spin", 0., top * 1.1 + 0.1),
    )
    .law(|t| (alpha * t).to())
    .measured("stepped", Trace::Line, kept(run, W), ink::COOL)
    .done()
}

pub static ROTATIONAL_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(rotational_form, rows, draw, plot, places)
};

pub const ROTATIONAL_SECOND_LAW: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("rotational-second-law"),
    params: ROTATIONAL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Wind it back"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("rotational-second-law", "4A", |_| {
        Box::new(Algebra::new(&ROTATIONAL_SPEC, ROTATIONAL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ROTATIONAL_SPEC, ROTATIONAL_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_disc_spins_up_at_two_f_over_m_r() {
        for (f, r, mass) in [(6., 0.3, 4.), (20., 0.1, 1.), (1., 0.5, 10.)] {
            let m = spun(&[f, r, mass], None, 180);
            let t = m.run.t();
            // Apart: α = R F / (½ M R²); ω = αt; the string off R·½αt² = (F/M) t².
            let alpha = r * f / (0.5 * mass * r * r);
            assert!((m.run.q(A).value() / alpha - 1.).abs() < 1e-12);
            assert!((m.run.q(W).value() - alpha * t).abs() < 1e-6 * alpha.max(1.));
            assert!((m.run.q(S).value() - f / mass * t * t).abs() < 1e-5);
        }
    }

    #[test]
    fn taking_away_the_turning_or_the_inertia_breaks_the_spin() {
        for i in 0..2 {
            let m = spun(&[6., 0.3, 4.], Some(i), 120);
            let spin = m.observables().into_iter().find(|o| o.name() == "spin");
            assert!(spin.and_then(|o| o.off()).is_some_and(|x| x > 0.5), "{i}");
        }
    }
}
