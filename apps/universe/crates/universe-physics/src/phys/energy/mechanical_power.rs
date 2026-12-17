//! A winch lifting a crate at a steady speed, made of its formulas: the rope pulls up as hard as
//! the crate weighs, F = m·g; the pull along the motion, P = F·v, is the work done a second,
//! and the work W = ∫P dt grows as a line.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{along_axis, dot};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::energy::work_done;
use crate::phys::kinematics::measure::{change_over, kept};
use crate::phys::letters::{F, G, H, M, P, V};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("crate", 10., 200., 80.));
const SPEED: Slider<MetrePerSecond> = Slider::new(1, Range::new("lifting speed", 0.1, 1.5, 0.5));

pub const MECHANICAL_POWER_PARAMS: &[Param] = &[MASS.param, SPEED.param];

const W: Letter<Joule> = Letter::new("W");
const T: Letter<Second> = Letter::new("t");

/// The height it is lifted to before it is set down again.
const TOP: f64 = 6.;

/// The power a pull `f` delivers to a body moving at `v`: the pull along the motion, F·v, by
/// the dot product's own law.
fn delivered<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    f: Vector<'b, <Newton as Unit>::D, K>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> N<'b, <Watt as Unit>::D> {
    dot(b, f, v)
}

/// Mechanical power's own law, as a part of another lens's form: the power P = F·v a pull `f`
/// delivers to a body moving at `v`, marked there as this lens.
pub fn power_delivered<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    f: Vector<'b, <Newton as Unit>::D, K>,
    v: Vector<'b, <MetrePerSecond as Unit>::D, K>,
) -> N<'b, <Watt as Unit>::D> {
    b.part(
        "mechanical-power",
        "the work done a second, F·v",
        0.,
        || delivered(b, f, v),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("mechanical-power");

/// Mechanical power's own law, as a law called: the work `dw` done over the time `dt`, a
/// second's worth.
pub fn power_of_work(dw: Q<Joule>, dt: Q<Second>) -> Q<Watt> {
    LAW.gives((dw / dt).to())
}

/// [`power_delivered`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let f = Vector::new(&b, [b.constant::<Newton>(3., "F")]);
    power_delivered(
        &b,
        f,
        Vector::new(&b, [b.constant::<MetrePerSecond>(2., "v")]),
    );
    b.finish()
}

/// F = m·g up; the pull and the velocity arrows up, by the vector's own law; P = F·v; the
/// work W = ∫P dt by work's; h = ∫v dt.
pub fn mechanical_power_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let v = b.slider(SPEED, V);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let f = b.named(b.mul(m, g), F);
    let up = along_axis::<Second, _, 1>(&b, f, 0);
    let going = along_axis::<Second, _, 1>(&b, v, 0);
    b.join(going.xs[0], up.xs[0]);
    let p = b.named(delivered(&b, up, going), P);
    let w = b.named(work_done(&b, p), W);
    let h = b.integral_as(H);
    b.feed(h, v);
    b.named(b.t(), T);
    b.root(w);
    b.finish()
}

fn after(run: &mut Run) {
    if run.q(H).value() > TOP {
        run.restart();
    }
}

/// The time the work is taken over.
const SECOND: Q<Second> = Q::new(1.);

/// The work done over the last second, from the work kept: none before a whole second.
fn last_second(run: &Run) -> Option<Q<Watt>> {
    let done = change_over(&kept::<Second, Joule>(run, W), SECOND)?;
    Some(power_of_work(done, SECOND))
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    // m g v, worked from the sliders apart from the cards.
    let law: Q<Watt> = (MASS.read(v) * STANDARD_GRAVITY * SPEED.read(v)).to();
    let mut out = vec![
        Row::new("work done", run.q(W)).row(),
        Row::new("lifted", run.q(H)).row(),
    ];
    if let Some(p) = last_second(run) {
        out.insert(
            0,
            Row::new("work done in the last second", p)
                .against(law)
                .row(),
        );
    }
    out
}

const BASE: f32 = 0.88;
const SCALE: f32 = 0.11;
const X: f32 = 0.7;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [X - 0.3, BASE], [X + 0.3, BASE], 1.);
    kit::support(stage, [X - 0.15, 0.06], [X + 0.15, 0.06], -1.);
    stage.disc([X, 0.1], 0.03, kit::shade(ink::MUTED, 0.5), 1., 0.);
    let h = run.q(H).value() as f32;
    let side = 0.04 + 0.0003 * run.q(M).value() as f32;
    let bottom = BASE - h * SCALE;
    stage.line(
        [X, 0.13],
        [X, bottom - 2. * side],
        kit::pen::FINE,
        ink::INK,
        1.,
        0.,
    );
    kit::block(
        stage,
        [X - side, bottom - 2. * side],
        [X + side, bottom],
        ink::WARM,
        0.,
    );
    let w = run.q(W).value();
    stage.tag(
        [X + 0.2, 0.3],
        format!("{} J done", crate::short(w)),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [X + 0.2, 0.36],
        format!("{} W", crate::short(run.q(P).value())),
        ink::GOLD,
        Anchor::Start,
    );
    kit::note(stage, "a winch lifts the crate at a steady speed");
}

/// The work against the time: a line as steep as the power.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let p: Q<Watt> = (MASS.read(v) * STANDARD_GRAVITY * SPEED.read(v)).to();
    let end = TOP / SPEED.read(v).value();
    let top = (MASS.max() * STANDARD_GRAVITY * Q::<Metre>::new(TOP))
        .to::<Joule>()
        .value();
    Graph::<Second, Joule>::new(Axis::new("time", 0., end), Axis::new("work done", 0., top))
        .law(|t| (p * t).to())
        .measured("the winch", Trace::Line, kept(run, W), ink::GOLD)
        .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let h = run.q(H).value() as f32;
    let bottom = BASE - h * SCALE;
    algebra::places(
        run,
        &[
            M.at([X, bottom - 0.04]),
            G.at([X - 0.1, bottom - 0.04]),
            F.at([X + 0.05, bottom - 0.12]),
            V.at([X - 0.05, bottom - 0.12]),
            H.at([X - 0.15, bottom]),
            P.at([X + 0.2, 0.36]),
            W.at([X + 0.2, 0.3]),
        ],
    )
}

pub static MECHANICAL_POWER_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(mechanical_power_form, rows, draw, plot, places)
};

pub const MECHANICAL_POWER: crate::Lens = crate::Lens {
    scale: Some(0),
    params: MECHANICAL_POWER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Set it down again"),
    formula: Some("power"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("mechanical-power", "4A", |_| {
        Box::new(Algebra::new(
            &MECHANICAL_POWER_SPEC,
            MECHANICAL_POWER_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn lifted(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&MECHANICAL_POWER_SPEC, MECHANICAL_POWER_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(3 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_work_done_a_second_is_m_g_v() {
        for (m, v) in [(80., 0.5), (10., 1.5), (200., 0.1)] {
            let r = lifted(&[m, v], None);
            // m g v, worked here.
            let p = m * 9.806_65 * v;
            assert!((last_second(&r.run).map_or(0., Q::value) - p).abs() < 1e-9 * p);
        }
    }

    #[test]
    fn without_the_product_or_the_work_nothing_is_done() {
        for k in [0, 1, 2] {
            let r = lifted(&[80., 0.5], Some(k));
            assert!(last_second(&r.run).map_or(1., Q::value).abs() < 1e-12);
        }
    }
}
