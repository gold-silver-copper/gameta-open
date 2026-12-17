//! A rod swinging on a pin through one of its holes, made of its formulas: its moment of
//! inertia about its middle M·L²/12 and about the pin, d further, I = M·L²/12 + M·d²; the
//! weight's turning τ = −M·g·d·sin θ, α = τ/I, and two integrals moving the spin and the angle
//! on. It swings as a simple pendulum of length ℓ = I/(M·d), with small swings of period
//! 2π√(I/(M·g·d)), quickest with the pin L/√12 from the middle.

use super::{exact_period, exact_swing, small_angle, wide_swing};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::phys::letters::{G, I, M, TAU, TH, W};
use crate::phys::oscillations::{small_swing_period, swing_pull};
use crate::phys::rotation::{about_axis, inertia_of};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const LENGTH: Slider<Metre> = Slider::new(0, Range::new("rod's length", 0.3, 2., 1.));
const PIN: Slider<Percent> = Slider::new(1, Range::new("pin from the middle", 5., 100., 60.));
const LET_GO: Slider<Degree> = Slider::new(2, Range::new("let go at", 2., 60., 15.));

pub const PHYSICAL_PENDULUM_PARAMS: &[Param] = &[LENGTH.param, PIN.param, LET_GO.param];

/// The letters of the form, each with the unit it is read in.
const L: Letter<Metre> = Letter::new("L_rod");
const PIN_PCT: Letter<Percent> = Letter::new("p");
const D: Letter<Metre> = Letter::new("L");
const TWELFTH: Letter<Pure> = Letter::new("1/12");
const ICM: Letter<KilogramSquareMetre> = Letter::new("I_cm");
const TH0: Letter<Degree> = Letter::new("θ₀");
const A: Letter<RadianPerSecondSquared> = Letter::new("α");
const ELL: Letter<Metre> = Letter::new("ℓ");
const T: Letter<Second> = Letter::new("T");

/// The rod's mass, kg (it cancels from the swing).
const MASS: f64 = 1.;

/// d = p·L/2; I_cm = M·L²/12, I = I_cm + M·d² (the moment of inertia's own); ℓ = I/(M·d), α =
/// −(g/ℓ)·sin θ (the simple pendulum's own pull on that length), τ = I·α, ω = ∫α dt, θ = ∫ω dt
/// from θ₀; T = 2π√(ℓ/g) (the simple pendulum's own small swings). The root is θ.
pub fn physical_pendulum_form() -> Form {
    let b = Build::<Second>::new();
    let len = b.slider(LENGTH, L);
    let pct = b.slider(PIN, PIN_PCT);
    let half = b.number(0.5);
    let d = b.named(b.mul3(b.scaled(pct, &[b.convert(1e-2)]), half, len), D);
    let m = b.constant_as(MASS, M);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let twelfth = b.constant_as(1. / 12., TWELFTH);
    b.hush(twelfth);
    // The moment of inertia's own: the rod about its middle, M·L²/12, and about the pin d
    // further, I_cm + M·d² (one part).
    let icm = b.named(inertia_of(&b, twelfth, m, len), ICM);
    let inertia = b.named(about_axis(&b, icm, m, d), I);
    b.join(inertia, icm);
    let deg = b.slider(LET_GO, TH0);
    let start = b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]);
    let th = b.named(b.integral::<Radian>(Some(start)), TH);
    let w = b.integral_as(W);
    // The weight's turning over I is the simple pendulum's pull on the length ℓ = I/(M·d):
    // α = −(g/ℓ)·sin θ, and that is what is stepped; the weight's turning is τ = I·α.
    let md = b.mul(m, d);
    let ell = b.named(inertia / md, ELL);
    let alpha = b.named(swing_pull(&b, g, ell, th), A);
    b.named(b.mul(inertia, alpha), TAU);
    b.feed(w, alpha);
    b.feed(th, w);
    // The simple pendulum's own small swings, on that length: T = 2π√(ℓ/g).
    let small = b.named(small_swing_period(&b, ell, g), T);
    b.join(small, alpha);
    b.root(th);
    b.finish()
}

/// The length of the simple pendulum it swings as, apart: L²/(12d) + d.
fn equivalent(l: Q<Metre>, d: Q<Metre>) -> Q<Metre> {
    (l * l / d).to::<Metre>() / 12. + d
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let ell = equivalent(run.q(L), run.q(D));
    // The kernel's number, in seconds (SI by construction).
    let swing = run
        .form
        .named(TH.name)
        .and_then(|i| run.swing(i))
        .map(|s| Q::<Second>::from_si(s.period));
    let wide = wide_swing(run.q(TH0).to());
    // The length is the form's own formula, shown; the small swings' period against the swing
    // measured, over how much longer a swing let go as wide takes (apart), once a whole swing
    // is; the swing against the exact swing, and its period against the exact period of the
    // simple pendulum of length L²/(12d) + d let go as wide: 4K(k²)√(ℓ/g).
    let small = Row::new("period of small swings", run.q(T));
    let mut out = vec![
        Row::new("angle", run.q(TH).to::<Degree>())
            .against(exact_swing(run.q(TH0).to(), ell, t).to())
            .row(),
        Row::new("as long as a simple pendulum", run.q(ELL)).row(),
        match swing {
            Some(p) => small.against(p * (1. / wide)).row(),
            None => small.row(),
        },
    ];
    if let Some(p) = swing {
        out.push(
            Row::new("swing's period", p)
                .against(exact_period(run.q(TH0).to(), ell))
                .row(),
        );
    }
    out.push(Row::new("time", t).row());
    out
}

/// The pin on the stage and stage units a metre.
const PIVOT: [f32; 2] = [0.5, 0.2];
fn scale() -> f32 {
    0.62 / LENGTH.max().value() as f32
}

/// The point `r` metres along the rod from the pin (down the rod when the rod hangs).
fn along(run: &Run, r: f64) -> [f32; 2] {
    let th = run.q(TH).value();
    [
        PIVOT[0] + scale() * (r * th.sin()) as f32,
        PIVOT[1] + scale() * (r * th.cos()) as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (l, d) = (run.q(L).value(), run.q(D).value());
    let mid = along(run, d);
    algebra::places(
        run,
        &[
            L.at(along(run, d + l / 2.)),
            PIN_PCT.at([PIVOT[0] - 0.05, PIVOT[1] - 0.02]),
            D.at(along(run, d / 2.)),
            M.at(mid),
            ICM.at([mid[0] + 0.05, mid[1]]),
            I.at([PIVOT[0] + 0.05, PIVOT[1]]),
            G.at([mid[0], mid[1] + 0.08]),
            TAU.at([PIVOT[0] - 0.06, PIVOT[1] + 0.03]),
            A.at([PIVOT[0] + 0.06, PIVOT[1] + 0.05]),
            W.at([PIVOT[0] + 0.1, PIVOT[1] + 0.02]),
            TH.at([PIVOT[0] + 0.03, PIVOT[1] + 0.1]),
            TH0.at([PIVOT[0] - 0.03, PIVOT[1] + 0.1]),
            ELL.at(along(run, run.q(ELL).value())),
            T.at([PIVOT[0] + 0.15, PIVOT[1] - 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A wall bracket with the pin; the rod at the model's angle, the pin d from its middle, its holes
    // every tenth of a half; its middle, with the weight down from it; a dashed line down from
    // the pin where the rod hangs at rest; a gold bob on the rod's line at the model's ℓ, where
    // a simple pendulum of the same swing would hang.
    let (l, d) = (run.q(L).value(), run.q(D).value());
    // The pin stands out from a wall on the left, so the rod swings clear of its stand.
    kit::support(
        stage,
        [PIVOT[0] - 0.2, PIVOT[1] - 0.06],
        [PIVOT[0] - 0.2, PIVOT[1] + 0.06],
        -1.,
    );
    stage.line(
        [PIVOT[0] - 0.2, PIVOT[1]],
        PIVOT,
        kit::pen::LINE,
        ink::WALL,
        1.,
        0.,
    );
    let down = [PIVOT[0], PIVOT[1] + 0.7];
    kit::dashed(stage, PIVOT, down, 12, kit::pen::HAIR, ink::DIM, 0.7);
    let (top, bottom) = (along(run, d - l / 2.), along(run, d + l / 2.));
    stage.line(top, bottom, 0.012, ink::GOLD, 1., 0.);
    for k in -10..=10 {
        let p = along(run, d + f64::from(k) * l / 20.);
        stage.disc(p, 0.004, ink::WALL, 1., 0.);
    }
    stage.disc(PIVOT, 0.009, ink::INK, 1., 0.);
    let mid = along(run, d);
    stage.disc(mid, 0.008, ink::HOT, 1., 0.3);
    kit::push(stage, mid, [0., 0.08], ink::HOT);
    let ell = run.q(ELL).value();
    if ell.is_finite() {
        let p = along(run, ell);
        stage.line(PIVOT, p, kit::pen::HAIR, ink::GOLD, 0.6, 0.);
        kit::ball(stage, p, 0.012, ink::GOLD, 0.3);
    }
    stage.tag(
        [PIVOT[0] + 0.12, PIVOT[1] - 0.06],
        format!(
            "T = {} s; ℓ = {} m",
            crate::short(run.q(T).value()),
            crate::short(ell)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let l = run.q(L);
    let law = move |d: Q<Metre>| small_angle(equivalent(l, d));
    let top = law(l * 0.025).value();
    Graph::<Metre, Second>::new(
        Axis::new("pin from the middle", 0., l.value() / 2.),
        Axis::new("period of small swings", 0., top),
    )
    .law(law)
    .now((run.q(D), run.q(T)), ink::GOLD)
    .done()
}

pub static PHYSICAL_PENDULUM_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(physical_pendulum_form, rows, draw, plot, places)
};

pub const PHYSICAL_PENDULUM: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("physical-pendulum"),
    params: PHYSICAL_PENDULUM_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("physical-pendulum", "4A", |_| {
        Box::new(Algebra::new(
            &PHYSICAL_PENDULUM_SPEC,
            PHYSICAL_PENDULUM_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn swung(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&PHYSICAL_PENDULUM_SPEC, PHYSICAL_PENDULUM_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_rod_swings_as_a_simple_pendulum_of_length_i_over_md() {
        for (l, pin, deg) in [(1., 60., 15.), (2., 100., 2.), (0.3, 5., 60.)] {
            let m = swung(&[l, pin, deg], None, 200);
            // Apart: d = (pin/100)(L/2); I = L²/12 + d² (M = 1 kg); ℓ = I/d;
            // T = 2π√(I/(g d)), g standard gravity.
            let d = pin / 100. * l / 2.;
            let i = l * l / 12. + d * d;
            let period = std::f64::consts::TAU
                * (i / (crate::phys::constants::STANDARD_GRAVITY.value() * d)).sqrt();
            assert!((m.run.q(ELL).value() / (i / d) - 1.).abs() < 1e-12);
            assert!((m.run.q(T).value() / period - 1.).abs() < 1e-12);
            // The angle keeps with the exact swing of that simple pendulum.
            let t = Q::<Second>::new(m.run.t());
            let exact = exact_swing(Q::<Degree>::new(deg).to(), Q::new(i / d), t).value();
            let th0 = deg.to_radians();
            assert!(
                (m.run.q(TH).value() - exact).abs() < 2e-3 * th0,
                "{l} {pin} {deg}"
            );
        }
        // Quickest with the pin L/√12 from the middle: nearer or further swings slower.
        let t_at = |pin: f64| swung(&[1., pin, 10.], None, 1).run.q(T).value();
        let best = 200. / 12f64.sqrt();
        assert!(t_at(best) < t_at(best - 15.) && t_at(best) < t_at(best + 15.));
    }

    /// Let go at 60°, the rod swings slower than its small swings: by the elliptic integral,
    /// at L = 1 m, pin 60% (d = 0.3 m, I = 1/12 + 0.09 = 0.17333 kg m², ℓ = I/d = 0.57778 m)
    /// small swings take 2π√(ℓ/g) = 1.5251 s and a 60° swing 4 K(¼)√(ℓ/g) = 1.6367 s
    /// (K(¼) = 1.68575); the measured swing is scored against the latter.
    #[test]
    fn a_wide_swings_period_is_scored_against_the_exact_period() {
        let m = swung(&[1., 60., 60.], None, 6 * 60);
        let ell = 0.17333333333333334 / 0.3;
        let small = small_angle(Q::new(ell)).value();
        assert!((small - 1.5251).abs() < 1e-3, "{small}");
        let exact = exact_period(Q::<Degree>::new(60.).to(), Q::new(ell)).value();
        assert!((exact - 1.6367).abs() < 1e-3, "{exact}");
        let o = row(&m, "swing's period");
        let (got, law) = (
            o.map_or(0., |o| o.value()),
            o.and_then(|o| o.predicted()).unwrap_or(0.),
        );
        assert!((law - exact).abs() < 1e-9, "{law}");
        assert!((got / exact - 1.).abs() < 0.005, "{got} {exact}");
    }

    #[test]
    fn taking_away_the_inertia_or_the_stepping_breaks_a_row() {
        // The parts in the form's order: the moment of inertia, the simple pendulum's pull on
        // the length it swings as. Each takes the swing off the exact swing of the rod's own ℓ.
        for (part, frames) in [(0, 240), (1, 60)] {
            let mut m = swung(&[1., 20., 15.], Some(part), 0);
            let mut most = 0f64;
            for _ in 0..frames {
                m.step(crate::dt!(1. / 60.));
                most = most.max(row(&m, "angle").and_then(|o| o.off()).unwrap_or(0.));
            }
            assert!(most > 0.5, "{part}: {most}");
        }
    }
}
