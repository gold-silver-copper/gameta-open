//! A block sent sliding along a rough floor, made of its formulas: the floor rubs back with
//! f = μ·m·g while it moves; the rubbing turns its motion into heat, added up as it goes,
//! Q = ∫f·v dt; the motion's energy and the heat together stay what it was given.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::area_of;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::{accel, rubbing};
use crate::phys::energy::{energy_kept, kinetic};
use crate::phys::kinematics::measure::{paired, time};
use crate::phys::letters::{A, G, HEAT, M, V, V0, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed given", 2., 7., 6.));
const RUB: Slider<Pure> = Slider::new(1, Range::new("rubbing (μk)", 0.2, 0.6, 0.3));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("block", 1., 10., 4.));

pub const DISSIPATION_PARAMS: &[Param] = &[SPEED.param, RUB.param, MASS.param];

const MU: Letter<Pure> = Letter::new("μk");
const TINY: Letter<MetrePerSecond> = Letter::new("ε");
const MOVING: Letter<Pure> = Letter::new("moving");
const F: Letter<Newton> = Letter::new("f");
const FV: Letter<Watt> = Letter::new("f·v");
const K: Letter<Joule> = Letter::new("K");
const E: Letter<Joule> = Letter::new("K + Q");
const K0: Letter<Joule> = Letter::new("½·m·v₀²");
const REMAINS: Letter<Joule> = Letter::new("½·m·v₀² − Q");

/// f = μ·m·g while v > ε; a = −f/m; v = ∫a dt from v₀; x = ∫v dt; Q = ∫f·v dt; K = ½·m·v².
pub fn dissipation_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(SPEED, V0);
    let mu = b.slider(RUB, MU);
    let m = b.slider(MASS, M);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let tiny = b.constant_as(1e-6, TINY);
    b.hush(tiny);
    let v = b.named(b.integral::<MetrePerSecond>(Some(v0)), V);
    let x = b.integral_as(X);
    let moving = b.named(b.less(tiny, v), MOVING);
    let f = b.named(b.scaled(rubbing(&b, mu, b.mul(m, g)), &[moving]), F);
    let a = b.named(-accel(&b, f, m), A);
    let fv = b.named(b.mul(f, v), FV);
    let heat = b.integral_as(HEAT);
    let k = b.named(kinetic(&b, m, v), K);
    let k0 = b.named(kinetic(&b, m, v0), K0);
    b.join(k0, k);
    let e = b.named(b.sum(&[k, heat]), E);
    b.term(e, "motion and heat together");
    // What the motion has left, by energy conserved's own law: what it was given less the heat.
    b.named(energy_kept(&b, &[k0], &[heat]), REMAINS);
    b.feed(v, a);
    b.feed(x, v);
    b.feed(heat, fv);
    b.root(e);
    b.finish()
}

/// The slide worked apart: slowing at μg, it stops after v₀/(μg), having gone v₀t − ½μgt².
fn slide(run: &Run, t: Q<Second>) -> (Q<MetrePerSecond>, Q<Metre>) {
    let v = &run.params;
    let (v0, mu) = (SPEED.read(v), RUB.read(v).value());
    let slow = STANDARD_GRAVITY * mu;
    let stop: Q<Second> = (v0 / slow).to();
    let t = t.min(stop);
    let speed = v0 - (slow * t).to::<MetrePerSecond>();
    let gone = (v0 * t).to::<Metre>() - (slow * t * t).to::<Metre>() * 0.5;
    (speed, gone)
}

/// How long it lies stopped before it is sent off again.
const AFTER: Q<Second> = Q::new(1.);

/// Stopped a second ago: sent off again.
fn after(run: &mut Run) {
    let v = &run.params;
    let stop: Q<Second> = (SPEED.read(v) / STANDARD_GRAVITY).to::<Second>() / RUB.read(v).value();
    if time(run) > stop + AFTER {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    let (speed, gone) = slide(run, time::<Second>(run));
    let m = MASS.read(v);
    let heat: Q<Joule> = (m * STANDARD_GRAVITY * gone).to::<Joule>() * RUB.read(v).value();
    let given: Q<Joule> = (m * SPEED.read(v) * SPEED.read(v)).to::<Joule>() * 0.5;
    let rub = (m * STANDARD_GRAVITY).to::<Newton>().value() * RUB.read(v).value();
    let joule: Q<Joule> = Q::new(1.);
    vec![
        Row::new("speed", run.q(V)).against(speed).row(),
        Row::new("heat made by the rubbing", run.q(HEAT))
            .against(heat)
            .row(),
        Row::new("motion and heat together", run.q(E))
            .against(given)
            .row(),
        Row::new("slid", run.q(X)).row(),
        // The heat as the area under the rubbing over the way slid, by the integral's own law.
        Row::new(
            "heat, the area under the rubbing",
            joule * area_of(|_| rub, 0., run.q(X).value(), 16),
        )
        .against(run.q(HEAT))
        .row(),
        Row::new("motion left, what the heat leaves", run.q(REMAINS))
            .against(run.q(K))
            .row(),
    ]
}

const FLOOR: f32 = 0.62;
const LEFT: f32 = 0.1;
const SCALE: f32 = 0.08;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [0.03, FLOOR], [1.15, FLOOR], 1.);
    let x = |m: f64| LEFT + m as f32 * SCALE;
    crate::phys::metre_ticks(stage, (0..=12).step_by(2), x, FLOOR + 0.025);
    // The floor warmed where it has been rubbed: the heat a metre, as the model made it.
    let (xs, qs) = (run.history_of(X), run.history_of(HEAT));
    let pts: Vec<[f32; 2]> = xs
        .iter()
        .map(|p| [LEFT + p[1] as f32 * SCALE, FLOOR - 0.004])
        .collect();
    let warm = qs.last().map_or(0., |q| q[1]) as f32;
    if warm > 1e-6 {
        kit::glow_path(
            stage,
            &pts,
            0.003,
            ink::HOT,
            0.4 + 0.5 * (warm / 300.).min(1.),
        );
    }
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    let side = 0.03 + 0.012 * run.q(M).value().cbrt() as f32;
    kit::block(
        stage,
        [x, FLOOR - 2. * side],
        [x + 2. * side, FLOOR],
        ink::COOL,
        0.,
    );
    let f = run.q(F).value() as f32;
    kit::push(stage, [x + side, FLOOR - 0.01], [-f * 0.004, 0.], ink::HOT);
    // Two bars to one scale: the motion's energy and the heat.
    let most = (MASS.max() * SPEED.max() * SPEED.max()).to::<Joule>() * 0.5;
    let bars = [
        (run.q(K), ink::GOLD, "motion"),
        (run.q(HEAT), ink::HOT, "heat"),
    ];
    crate::phys::energy::columns(stage, (1.25, 0.15, 0.6), most, &bars);
    kit::note(
        stage,
        "red: the floor's rubbing, and where it warmed the floor",
    );
}

/// The heat against the way slid: a line as steep as the rubbing, μ·m·g.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let rub: Q<Newton> = (MASS.read(v) * STANDARD_GRAVITY).to::<Newton>() * RUB.read(v).value();
    let far = (SPEED.max() * SPEED.max() / (STANDARD_GRAVITY * RUB.min().value() * 2.))
        .to::<Metre>()
        .value();
    let pts = paired(run, X, HEAT);
    let top = (MASS.max() * SPEED.max() * SPEED.max())
        .to::<Joule>()
        .value()
        * 0.5;
    Graph::<Metre, Joule>::new(
        Axis::new("slid", 0., far.min(12.)),
        Axis::new("heat", 0., top),
    )
    .law(|x| (rub * x).to())
    .measured("the block", Trace::Line, pts, ink::HOT)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            F.at([x - 0.03, FLOOR - 0.01]),
            MU.at([x - 0.06, FLOOR + 0.03]),
            M.at([x + 0.04, FLOOR - 0.04]),
            G.at([x + 0.04, FLOOR - 0.12]),
            MOVING.at([x + 0.04, FLOOR - 0.16]),
            A.at([x + 0.1, FLOOR - 0.12]),
            V.at([x + 0.1, FLOOR - 0.06]),
            V0.at([LEFT, FLOOR - 0.1]),
            X.at([x, FLOOR + 0.03]),
            FV.at([x - 0.1, FLOOR + 0.03]),
            HEAT.at([1.45, 0.4]),
            K.at([1.3, 0.4]),
            E.at([1.37, 0.08]),
        ],
    )
}

pub static DISSIPATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(dissipation_form, rows, draw, plot, places)
};

pub const DISSIPATION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: DISSIPATION_PARAMS,
    // Judged a second in, while the block still slides.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(1.)],
    poke: Some("Send it again"),
    ..crate::phys::spine::lens_of("dissipation", "4A", |_| {
        Box::new(Algebra::new(&DISSIPATION_SPEC, DISSIPATION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn sent(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&DISSIPATION_SPEC, DISSIPATION_PARAMS);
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
    fn the_rubbing_makes_as_much_heat_as_the_motion_loses() {
        let g = 9.806_65;
        for (v0, mu, m) in [(6., 0.3, 4.), (7., 0.2, 10.), (2., 0.6, 1.)] {
            // Stopped: it slid v₀²/(2μg) and made ½ m v₀² of heat, worked here.
            let stop = v0 / (mu * g);
            let r = sent(&[v0, mu, m], None, ((stop + 0.5) * 60.) as usize);
            let given = 0.5 * m * v0 * v0;
            assert!(
                (r.run.q(X).value() - v0 * v0 / (2. * mu * g)).abs()
                    < 0.01 * v0 * v0 / (2. * mu * g)
            );
            assert!(
                (r.run.q(HEAT).value() - given).abs() < 0.01 * given,
                "{v0} {mu} {m}"
            );
            assert!((r.run.q(E).value() - given).abs() < 0.01 * given);
        }
    }

    #[test]
    fn without_the_rubbing_the_adding_or_the_sum_a_row_breaks() {
        let r = sent(&[6., 0.3, 4.], Some(0), 60);
        assert!((r.run.q(V).value() - 6.).abs() < 1e-12 && r.run.q(HEAT).value().abs() < 1e-12);
        let k = crate::phys::kinematics::measure::switch_of(&dissipation_form(), "kinetic-energy");
        let r = sent(&[6., 0.3, 4.], k, 60);
        assert!(k.is_some() && (r.run.q(E).value() - r.run.q(HEAT).value()).abs() < 1e-12);
    }
}
