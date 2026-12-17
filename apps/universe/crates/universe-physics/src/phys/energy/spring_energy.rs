//! A block on smooth ice tied to a wall by a spring, pulled out and let go, made of its
//! formulas: the spring pulls back, F = −k·x; it keeps U = ½·k·x², the area under its pull;
//! the block's motion holds K = ½·m·v²; the two trade, and together stay what the pull gave.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::of_power;
use crate::math::number::squared;
use crate::phys::dynamics::{accel, pull};
use crate::phys::energy::{kinetic, stored_against};
use crate::phys::kinematics::measure::{kept, mean, time};
use crate::phys::letters::{A, F, K, M, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(0, Range::new("stiffness", 10., 100., 40.));
const PULLED: Slider<Metre> = Slider::new(1, Range::new("pulled out", 0.05, 0.3, 0.2));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("block", 0.2, 2., 1.));

pub const SPRING_ENERGY_PARAMS: &[Param] = &[STIFFNESS.param, PULLED.param, MASS.param];

const X0: Letter<Metre> = Letter::new("x₀");
const U: Letter<Joule> = Letter::new("U");
const KE: Letter<Joule> = Letter::new("K");
const E: Letter<Joule> = Letter::new("U + K");
const U0: Letter<Joule> = Letter::new("½·k·x₀²");
const UF: Letter<Joule> = Letter::new("−∫F·v dt");

/// The energy a spring of stiffness `k` keeps stretched by `x`: ½·k·x², the stretch squared
/// by the power's own law.
fn kept_in<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, <NewtonPerMetre as Unit>::D>,
    x: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.mul3(b.number(0.5), k, squared(b, x))
}

/// The spring's energy, as a part of another lens's form: ½·k·x² a spring of stiffness `k`
/// keeps stretched by `x`, marked there as this lens.
pub fn stored_in_spring<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, <NewtonPerMetre as Unit>::D>,
    x: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.part("spring-energy", "the energy the spring keeps", 0., || {
        kept_in(b, k, x)
    })
}

/// [`stored_in_spring`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let k = b.constant::<NewtonPerMetre>(40., "k");
    stored_in_spring(&b, k, b.constant::<Metre>(0.1, "x"));
    b.finish()
}

/// F = −k·x by Hooke's own law, a = F/m by the second law's; v = ∫a dt, x = ∫v dt from x₀;
/// U = ½·k·x², K = ½·m·v² by kinetic energy's; what it began with, ½·k·x₀²; and the energy
/// kept against its pull since, −∫F·v dt, by potential energy's.
pub fn spring_energy_form() -> Form {
    let b = Build::<Second>::new();
    let k = b.slider(STIFFNESS, K);
    let x0 = b.slider(PULLED, X0);
    let m = b.slider(MASS, M);
    let x = b.named(b.integral::<Metre>(Some(x0)), X);
    let v = b.integral_as(V);
    let f = b.named(pull(&b, k, x), F);
    let a = b.named(accel(&b, f, m), A);
    let u = b.named(kept_in(&b, k, x), U);
    let ke = b.named(kinetic(&b, m, v), KE);
    let e = b.named(b.sum(&[u, ke]), E);
    let u0 = b.named(kept_in(&b, k, x0), U0);
    // The spring's energy at the start, by the same squares: the power's own law, one part
    // however often it is used.
    b.with(|form| {
        let square = |n: usize| form.nodes.get(n).and_then(|n| n.args.last().copied());
        if let (Some(now), Some(start)) = (square(u.id), square(u0.id)) {
            form.join(start, now);
        }
    });
    let against = stored_against(&b, Vector::new(&b, [f]), Vector::new(&b, [v]));
    b.named(against, UF);
    b.feed(v, a);
    b.feed(x, v);
    b.root(e);
    b.finish()
}

/// The energy the spring keeps at time t, worked apart: the block swings as x₀ cos ωt with
/// ω = √(k/m), so U = ½ k x₀² cos² ωt; and the whole, ½ k x₀².
fn law(run: &Run) -> (Q<Joule>, Q<Joule>) {
    let v = &run.params;
    let (k, x0, m) = (STIFFNESS.read(v), PULLED.read(v), MASS.read(v));
    let w: Q<RadianPerSecond> = (k / m).sqrt().to();
    let turn = (w * time::<Second>(run)).to::<Radian>().value();
    let whole: Q<Joule> = (k * x0 * x0).to::<Joule>() * 0.5;
    (whole * turn.cos().powi(2), whole)
}

/// The energy the spring kept, averaged over the last swing (its period by the law, 2π√(m/k)),
/// from the values kept.
fn swing_mean(run: &Run) -> Option<Q<Joule>> {
    let v = &run.params;
    let period: Q<Second> =
        ((MASS.read(v) / STIFFNESS.read(v)).sqrt() * std::f64::consts::TAU).to();
    let us = kept::<Second, Joule>(run, U);
    let (now, _) = us.last().copied()?;
    let since: Vec<Q<Joule>> = us
        .into_iter()
        .filter(|(t, _)| *t > now - period)
        .map(|(_, u)| u)
        .collect();
    if now < period {
        return None;
    }
    mean(&since)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (u, whole) = law(run);
    let joule: Q<Joule> = Q::new(1.);
    let mut out = vec![
        Row::new("energy the spring keeps", run.q(U))
            .against(u)
            .row(),
        Row::new("spring's and motion's together", run.q(E))
            .against(whole)
            .row(),
        // What the spring gave up is the motion's, worked apart.
        Row::new("energy of motion", run.q(KE))
            .against(whole - u)
            .row(),
        // ½·k·x², the area ∫k·x dx by the antiderivatives' own law (of x¹).
        Row::new(
            "½·k·x², the area under the pull",
            joule * (run.q(K).value() * of_power(1., run.q(X).value())),
        )
        .against(run.q(U))
        .row(),
        // What it began with, the stretch at the start squared by the power's own law.
        Row::new("what the spring began with", run.q(U0))
            .against(whole)
            .row(),
        Row::new("kept against its pull since let go", run.q(UF))
            .against(u - whole)
            .row(),
        Row::new("stretch", run.q(X).to::<Centimetre>()).row(),
    ];
    // Over a swing the spring holds half of it on the mean: cos² averages ½.
    if let Some(mean) = swing_mean(run) {
        out.insert(
            1,
            Row::new("kept, a swing's mean", mean)
                .against(whole * 0.5)
                .row(),
        );
    }
    out
}

/// A swing or two, then let go again from the stretch.
fn after(run: &mut Run) {
    if run.t() > 12. {
        run.restart();
    }
}

const WALL: f32 = 0.1;
const SLACK: f32 = 0.45;
const SCALE: f32 = 1.2;
const LINE: f32 = 0.55;

fn end(run: &Run) -> f32 {
    WALL + SLACK + run.q(X).value() as f32 * SCALE
}

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [WALL, LINE - 0.12], [WALL, LINE + 0.06], -1.);
    stage.line(
        [WALL, LINE + 0.06],
        [1.05, LINE + 0.06],
        kit::pen::FINE,
        ink::COOL,
        0.6,
        0.,
    );
    let at = end(run);
    kit::Spring {
        from: [WALL, LINE],
        to: [at, LINE],
        coils: 10,
        radius: 0.015 + 0.0003 * run.q(K).value() as f32,
    }
    .draw(stage);
    let side = 0.03 + 0.025 * run.q(M).value().cbrt() as f32;
    kit::block(
        stage,
        [at, LINE + 0.06 - 2. * side],
        [at + 2. * side, LINE + 0.06],
        ink::COOL,
        0.,
    );
    // A ruler of the stretch from where the spring is slack, every five centimetres.
    let zero = WALL + SLACK;
    for i in -6..=6 {
        let x = zero + i as f32 * 0.05 * SCALE;
        stage.line(
            [x, LINE + 0.09],
            [x, LINE + if i % 2 == 0 { 0.12 } else { 0.105 }],
            kit::pen::HAIR,
            ink::MUTED,
            1.,
            0.,
        );
        if i % 2 == 0 {
            stage.tag(
                [x, LINE + 0.16],
                format!("{} cm", i * 5),
                ink::DIM,
                Anchor::Middle,
            );
        }
    }
    // The two energies as two bars, to one scale: the most the pull can give.
    let most = (STIFFNESS.max() * PULLED.max() * PULLED.max()).to::<Joule>() * 0.5;
    let bars = [
        (run.q(U), ink::VIOLET, "spring"),
        (run.q(KE), ink::GOLD, "motion"),
    ];
    crate::phys::energy::columns(stage, (1.2, 0.15, 0.65), most, &bars);
}

/// The energy the spring keeps against its stretch: a parabola, as steep as k.
fn plot(run: &Run) -> Plot {
    let k = run.q(K);
    let most = PULLED.max().value();
    let top = (STIFFNESS.max() * PULLED.max() * PULLED.max()).to::<Joule>() * 0.5;
    Graph::<Metre, Joule>::new(
        Axis::new("stretch", -most, most),
        Axis::new("energy the spring keeps", 0., top.value()),
    )
    .law(|x| (k * x * x).to::<Joule>() * 0.5)
    .now((run.q(X), run.q(U)), ink::VIOLET)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let at = end(run);
    let mid = (WALL + at) / 2.;
    algebra::places(
        run,
        &[
            K.at([mid, LINE - 0.04]),
            F.at([at - 0.03, LINE - 0.06]),
            X.at([at, LINE + 0.12]),
            X0.at([
                WALL + SLACK + PULLED.read(&run.params).value() as f32 * SCALE,
                LINE + 0.2,
            ]),
            U0.at([mid, LINE + 0.04]),
            UF.at([mid, LINE + 0.08]),
            M.at([at + 0.05, LINE + 0.02]),
            V.at([at + 0.08, LINE - 0.08]),
            A.at([at + 0.04, LINE - 0.1]),
            U.at([1.25, 0.4]),
            KE.at([1.4, 0.4]),
            E.at([1.32, 0.08]),
        ],
    )
}

pub static SPRING_ENERGY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(spring_energy_form, rows, draw, plot, places)
};

pub const SPRING_ENERGY: crate::Lens = crate::Lens {
    scale: Some(0),
    params: SPRING_ENERGY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    formula: Some("spring-potential-energy"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("spring-energy", "4A", |_| {
        Box::new(Algebra::new(&SPRING_ENERGY_SPEC, SPRING_ENERGY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Every node the power's or the vector's law makes in the form is read by a row (the starting energy's square
    /// too, though joined to a node another row reads): asked wrong alone, a row leaves its law.
    #[test]
    fn every_part_made_in_the_form_is_read_by_a_row() {
        let unread = crate::gate::instances_unread(&SPRING_ENERGY);
        assert!(unread.is_empty(), "{unread:?}");
    }

    fn let_go(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&SPRING_ENERGY_SPEC, SPRING_ENERGY_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_spring_keeps_half_k_x_squared_and_trades_it_for_motion() {
        for (k, x0, m) in [(40., 0.2, 1.), (100., 0.05, 0.2), (10., 0.3, 2.)] {
            let r = let_go(&[k, x0, m], None, 100);
            let t = r.run.t();
            // ½ k x₀² cos² ωt, ω = √(k/m), and ½ k x₀² in all: worked here.
            let whole = 0.5 * k * x0 * x0;
            let u = whole * ((k / m).sqrt() * t).cos().powi(2);
            assert!(
                (r.run.q(U).value() - u).abs() < 1e-3 * whole,
                "{k} {x0} {m}"
            );
            assert!((r.run.q(E).value() - whole).abs() < 1e-3 * whole);
            let long = let_go(&[k, x0, m], None, 600);
            let mean = swing_mean(&long.run).map_or(0., Q::value);
            assert!(
                (mean - whole / 2.).abs() < 0.02 * whole,
                "{k} {x0} {m}: {mean}"
            );
        }
    }

    #[test]
    fn without_the_pull_the_square_or_the_energy_kept_a_row_breaks() {
        let whole = 0.5 * 40. * 0.2 * 0.2;
        // No pull: it never swings, U stays whole while the law has it trade.
        let r = let_go(&[40., 0.2, 1.], Some(0), 120);
        assert!((r.run.q(U).value() - whole).abs() < 1e-12);
        assert!((swing_mean(&r.run).map_or(0., Q::value) - whole).abs() < 1e-9);
        // Without the square, ½·k·1 m²: no energy the stretch gives.
        let k = crate::phys::kinematics::measure::switch_of(&spring_energy_form(), "power");
        let r = let_go(&[40., 0.2, 1.], k, 20);
        assert!((r.run.q(U).value() - 20.).abs() < 1e-12);
    }
}
