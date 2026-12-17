//! A mass hung on a spring and let go, made of its formulas: the weight W = m·g and the
//! spring's pull Fs = −k·x add to the force, a = F/m, and two integrals move the speed and the
//! stretch on. It swings about the stretch where the two balance (mg/k), with the period of a
//! mass on a spring whatever the weight.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::phys::dynamics::{accel, pull, weight_part};
use crate::phys::kinematics::measure::time;
use crate::phys::law;
use crate::phys::letters::{A, F, G, K, M, OMEGA, V, X};
use crate::phys::oscillations::{period, rate, swing};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 0.05, 1., 0.2));
const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(1, Range::new("stiffness", 5., 50., 20.));

pub const HANGING_SPRING_PARAMS: &[Param] = &[MASS.param, STIFFNESS.param];

/// The letters of the form, each with the unit it is read in.
const W: Letter<Newton> = Letter::new("W");
const FS: Letter<Newton> = Letter::new("Fs");
const T: Letter<Second> = Letter::new("T");
const BAL: Letter<Metre> = Letter::new("mg/k");
const XS: Letter<Metre> = Letter::new("x_s");

/// x = ∫v dt, v = ∫a dt, a = F/m (Newton's second law's own), F = W + Fs, W = m·g (weight's
/// own), Fs = −k·x; the root is x (m, down). Beside them simple harmonic motion's own: its rate
/// ω = √(k/m), its turn T = 2π/ω, and its swing about the balance mg/k, x_s = mg/k − (mg/k)·cos ωt.
pub fn hanging_spring_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(STIFFNESS, K);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let x = b.integral_as(X);
    let v = b.integral_as(V);
    let w = weight_part(&b, m, g, W, "the weight, m·g");
    let spring = b.named(pull(&b, k, x), FS);
    let force = b.named(b.sum(&[w, spring]), F);
    // Newton's second law: the force over the mass moves the speed on, the speed the
    // stretch.
    let a = b.named(accel(&b, force, m), A);
    b.feed(v, a);
    b.feed(x, v);
    // Simple harmonic motion's rate, turn and swing about the balance: one part, one switch.
    let omega = b.named(rate(&b, k / m), OMEGA);
    let turn = b.named(period(&b, omega), T);
    b.join(turn, omega);
    let bal = b.named(w / k, BAL);
    let about = swing(&b, -bal, omega);
    b.join(about, omega);
    b.named(bal + about, XS);
    b.root(x);
    b.finish()
}

/// The stretch where weight and pull balance.
fn balance(run: &Run) -> Q<Metre> {
    (run.q(M) * run.q(G) / run.q(K)).to()
}

/// The middle of the last whole swing; with none, where the block rests if it has stood still
/// a period of the law long; none before either is measured.
fn middle(run: &Run) -> Option<Q<Metre>> {
    match run.swing(run.form.root) {
        // The swing's middle, in metres.
        Some(s) => Some(Q::from_si(s.middle)),
        None => {
            let still = run.q(V).value() == 0.;
            let long = time::<Second>(run) > law::spring_period(run.q(M), run.q(K));
            (still && long).then(|| run.q(X))
        }
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = law::spring_period(run.q(M), run.q(K));
    let middle_row = |x: Q<Metre>| {
        Row::new("middle of the swing", x.to::<Centimetre>())
            .against(balance(run).to())
            .row()
    };
    // The kernel's number, in seconds (SI by construction).
    let measured = run
        .swing(run.form.root)
        .map(|s| Q::<Second>::from_si(s.period));
    // The swing's time as the cards work it out, ω from k and m, then 2π/ω, against the
    // period measured once a whole swing is.
    let cards = Row::new("2π/ω, from the cards", run.q(T));
    let mut out = vec![
        // Before a whole swing, the stretch now, its law shown and not judged.
        middle(run).map_or_else(|| middle_row(run.q(X)).waiting(), middle_row),
        match measured {
            Some(p) => cards.against(p).row(),
            None => cards.row(),
        },
        // Simple harmonic motion's swing about the balance, against the stretch stepped.
        Row::new("the swing about the balance", run.q(XS).to::<Centimetre>())
            .against(run.q(X).to())
            .row(),
        Row::new("stretch now", run.q(X).to::<Centimetre>()).row(),
    ];
    if let Some(p) = measured {
        out.insert(1, Row::new("period", p).against(law).row());
    }
    out
}

fn after(run: &mut Run) {
    if let Some(s) = run.swing(run.form.root) {
        let mass = run.q(M).value();
        run.log.retain(|q| (q[0] - mass).abs() > 0.01);
        run.log.push([mass, s.period]);
    }
}

/// The ceiling's height, the spring's line, the stage units a metre of stretch, the block's
/// size and its top.
fn geometry(run: &Run) -> (f32, f32, f32, f32, f32) {
    let (top, x) = (0.1f32, 0.8f32);
    // Twice the balancing stretch fills the drop below the ceiling.
    let scale = 0.5 / (2. * balance(run).value()).max(0.01) as f32;
    let block = 0.05 + 0.05 * (run.q(M).value() as f32).cbrt();
    let y = top + 0.18 + run.q(X).value() as f32 * scale;
    (top, x, scale, block, y)
}

/// Each formula where it is at work: the stiffness at the ceiling, the pull along the coil,
/// the weight, the force and the mass on the block, the speed beside it, the stretch on the
/// ruler.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (top, x, _, block, y) = geometry(run);
    algebra::places(
        run,
        &[
            K.at([x, top + 0.02]),
            FS.at([x, (top + y) / 2.]),
            M.at([x, y + block / 2.]),
            W.at([x - block / 2. - 0.04, y + block / 2. + 0.06]),
            G.at([x - block / 2. - 0.04, y + block + 0.1]),
            F.at([x + block / 2. + 0.03, y + block / 2.]),
            A.at([x + block / 2. + 0.08, y + block / 2.]),
            V.at([x + block / 2. + 0.13, y + block / 2.]),
            X.at([1.12, y]),
            OMEGA.at([x + 0.08, top + 0.02]),
            T.at([x + 0.16, top + 0.02]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    let mass = run.q(M);
    let (top, x, scale, block, y) = geometry(run);
    kit::support(stage, [x - 0.22, top], [x + 0.22, top], -1.);
    if run.form.named(FS.name).is_some_and(|i| run.present(i)) {
        kit::Spring {
            from: [x, top],
            to: [x, y],
            coils: 14,
            radius: 0.035,
        }
        .draw(stage);
    }
    kit::block(
        stage,
        [x - block / 2., y],
        [x + block / 2., y + block],
        ink::COOL,
        0.3,
    );
    // A ruler of the stretch, a mark a centimetre or ten, and where the law balances.
    let step = if balance(run).value() > 0.2 {
        0.1
    } else {
        0.01
    };
    let n = ((0.5 / scale) as f64 / step).floor() as usize;
    for i in 0..=n.min(60) {
        let s = (i as f64 * step) as f32;
        let yy = top + 0.18 + s * scale;
        let long = i % 5 == 0;
        stage.line(
            [1.12, yy],
            [if long { 1.16 } else { 1.14 }, yy],
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
        if long {
            let cm = i as f64 * step * 100.;
            stage.tag(
                [1.18, yy + 0.01],
                format!("{cm} cm", cm = crate::short(cm)),
                ink::MUTED,
                Anchor::Start,
            );
        }
    }
    let rest = top + 0.18 + balance(run).value() as f32 * scale;
    stage.line(
        [x - 0.16, rest],
        [1.12, rest],
        kit::pen::HAIR,
        ink::INK,
        0.7,
        0.2,
    );
    // The forces on the block, to one scale, each the value of its node: W down, Fs up.
    let f = 0.12 / (mass * run.q(G)).value().max(1e-9) as f32;
    let c = [x - block / 2. - 0.04, y + block / 2.];
    let w = run.q(W).value() as f32 * f;
    kit::push(stage, c, [0., w], ink::GOLD);
    kit::push(stage, c, [0., run.q(FS).value() as f32 * f], ink::HOT);
    stage.tag(
        [0.06, 0.93],
        "W = m·g (gold), Fs = −k·x (red)",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let k = run.q(K);
    let top = law::spring_period(Q::<Kilogram>::new(1.05), STIFFNESS.min());
    Graph::<Kilogram, Second>::new(
        Axis::new("mass", 0., 1.05),
        Axis::new("period", 0., top.value()),
    )
    .law(|m| law::spring_period(m, k))
    .measured(
        "measured",
        Trace::Dots,
        // The log holds kilograms and seconds.
        crate::phys::kinematics::measure::logged(run),
        ink::COOL,
    )
    .done()
}

pub static HANGING_SPRING_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(hanging_spring_form, rows, draw, plot, places)
};

pub const HANGING_SPRING: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some(law::SPRING_PERIOD.key),
    params: HANGING_SPRING_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("hanging-spring", "4A", |_| {
        Box::new(Algebra::new(&HANGING_SPRING_SPEC, HANGING_SPRING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn it_swings_about_mg_over_k_with_the_springs_period_and_hangs_slack_without_weight() {
        for (m, k) in [(0.2, 20.), (0.8, 10.)] {
            let mut h = Algebra::new(&HANGING_SPRING_SPEC, HANGING_SPRING_PARAMS);
            h.set(&[m, k]);
            for _ in 0..600 {
                h.step(crate::dt!(1. / 60.));
            }
            // Closed forms: the balance of weight and pull, and the period 2π√(m/k).
            let rest = m * 9.806_65 / k;
            let mid = middle(&h.run).map_or(0., Q::value);
            assert!((mid / rest - 1.).abs() < 0.01, "{m} {k}: {mid} {rest}");
            let t = std::f64::consts::TAU * (m / k).sqrt();
            let p = h.run.swing(h.run.form.root).map_or(0., |s| s.period);
            assert!((p / t - 1.).abs() < 0.01, "{m} {k}: {p} {t}");
        }
        let mut h = Algebra::new(&HANGING_SPRING_SPEC, HANGING_SPRING_PARAMS);
        h.switch(0, false);
        for _ in 0..600 {
            h.step(crate::dt!(1. / 60.));
        }
        assert!(middle(&h.run).is_some_and(|x| x.value().abs() < 1e-9));
        assert!(h.run.swing(h.run.form.root).is_none());
    }

    /// Over the first swing and a half, frame by frame, every row judged agrees with its law:
    /// a row with no measurement yet (the middle of a swing not yet whole) is not judged.
    #[test]
    fn no_row_is_judged_before_its_swing_is_measured() {
        for (m, k) in [(0.2, 20.), (1., 5.), (0.05, 50.)] {
            let mut h = Algebra::new(&HANGING_SPRING_SPEC, HANGING_SPRING_PARAMS);
            h.set(&[m, k]);
            let frames = (1.5 * std::f64::consts::TAU * f64::sqrt(m / k) * 60.).ceil() as usize;
            for _ in 0..frames {
                h.step(crate::dt!(1. / 60.));
                for o in h.observables() {
                    let off = o.off().unwrap_or(0.);
                    assert!(off <= 0.05, "{m} {k} at {}: {o:?}", h.run.t());
                }
            }
        }
    }

    #[test]
    fn the_composed_spring_is_the_closed_form_about_its_balance() {
        // x(t) = (mg/k)(1 − cos ωt), ω = √(k/m): the composed form against the closed form.
        let mut h = Algebra::new(&HANGING_SPRING_SPEC, HANGING_SPRING_PARAMS);
        let (m, k) = (0.2, 20.);
        let (a, w) = (
            m * crate::phys::constants::STANDARD_GRAVITY.value() / k,
            (k / m).sqrt(),
        );
        for _ in 0..300 {
            h.step(crate::dt!(1. / 60.));
            let t = h.run.t();
            let x = h.run.value(h.run.form.root);
            assert!(
                (x - a * (1. - (w * t).cos())).abs() < 1e-6 * a.max(1.),
                "{t}: {x}"
            );
        }
    }
}
