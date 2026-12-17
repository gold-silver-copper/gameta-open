//! A sled pulled across smooth snow by a rope at an angle, made of its formulas: the rope's pull
//! along the way it moves is the pull times the velocity, a dot product, F·v; added up as it
//! goes, W = ∫F·v dt, the work done on it: the pull along the way times the way.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_of;
use crate::math::linear::{dot, part_toward};
use crate::math::vector_calculus::work_along as line_work;
use crate::phys::dynamics::net_force;
use crate::phys::kinematics::displacement_of;
use crate::phys::kinematics::measure::kept;
use crate::phys::letters::{A, F, FV, M, TO_RAD, V};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const PULL: Slider<Newton> = Slider::new(0, Range::new("rope's pull", 5., 50., 30.));
const ANGLE: Slider<Degree> = Slider::new(1, Range::new("rope's angle", 0., 80., 35.));

pub const WORK_PARAMS: &[Param] = &[PULL.param, ANGLE.param];

const TH: Letter<Degree> = Letter::new("θ");
const FX: Letter<Newton> = Letter::new("F cos θ");
const X: Letter<Metre> = Letter::new("r");
const W: Letter<Joule> = Letter::new("W_AB");

/// The sled's mass; the length of the run.
const MASS: f64 = 20.;
const FIELD: f64 = 12.;

/// The work a pull does: the pull along the motion, `p` = F·v, added up as it goes, W = ∫p dt.
fn adding_up<'b>(b: &'b Build<Second>, p: N<'b, <Watt as Unit>::D>) -> N<'b, <Joule as Unit>::D> {
    let w = b.integral::<Joule>(None);
    b.feed(w, p);
    w
}

/// Work's own law, as a part of another lens's form: the work a pull does, the pull along the
/// motion `p` = F·v added up as it goes, W = ∫p dt, marked there as this lens.
pub fn work_done<'b>(
    b: &'b Build<Second>,
    p: N<'b, <Watt as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.part("work", "the work done", 0., || adding_up(b, p))
}

static LAW: crate::law::Law = crate::law::Law::new("work");

/// Work's own law, as a law called: the work F·Δr of a steady force `f` over the
/// displacement `dr`.
pub fn work_along<const K: usize>(f: QV<Newton, K>, dr: QV<Metre, K>) -> Q<Joule> {
    LAW.gives(f.dot(dr).to())
}

/// [`work_done`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    work_done(&b, b.constant::<Watt>(2., "P"));
    b.finish()
}

/// The pull's part along the snow, F cos θ, of the arrow of size F at θ, by the vector's own
/// law (its part up moves nothing on the snow and does no work), the force felt by force's;
/// a = F cos θ/m along the snow; v = ∫a dt, r = ∫v dt; F·v by the dot product's; W = ∫F·v dt.
pub fn work_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(PULL, F);
    let deg = b.slider(ANGLE, TH);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    let along = part_toward(&b, f, th, 0);
    let pull = net_force(&b, Vector::new(&b, [along]), &[]);
    let fx = b.named(pull.xs[0], FX);
    let m = b.constant_as(MASS, M);
    let a = b.named(fx / m, A);
    let v = b.integral_as(V);
    let x = b.integral_as(X);
    let fv = b.named(dot(&b, pull, Vector::new(&b, [v])), FV);
    let w = b.named(adding_up(&b, fv), W);
    b.feed(v, a);
    b.feed(x, v);
    b.root(w);
    b.finish()
}

fn after(run: &mut Run) {
    if run.q(X).value() > FIELD || run.t() > 10. {
        run.restart();
    }
}

/// The work by the pull along the way times the way gone, worked apart: F d cos θ.
fn law(run: &Run) -> Q<Joule> {
    let v = &run.params;
    (PULL.read(v) * run.q(X) * ANGLE.read(v).cos()).to()
}

/// The work as the area under the pull along the way, over the way gone from the start (by
/// position's own law), by the integral's own law.
fn area(run: &Run) -> Q<Joule> {
    let v = &run.params;
    let along = (PULL.read(v) * ANGLE.read(v).cos()).value();
    let [way] = displacement_of([0.], [run.q(X).value()]);
    let joule: Q<Joule> = Q::new(1.);
    joule * area_of(|_| along, 0., way, 16)
}

/// The work along the path from the start to the place gone, the rope's pull at its angle,
/// by the line integral's own law.
fn line_integral(run: &Run) -> Q<Joule> {
    let v = &run.params;
    let (f, th) = (PULL.read(v).value(), ANGLE.read(v).to::<Radian>().value());
    let pull = [f * th.cos(), f * th.sin()];
    let joule: Q<Joule> = Q::new(1.);
    joule * line_work(|_| pull, &[[0., 0.], [run.q(X).value(), 0.]])
}

fn rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("work done", run.q(W)).against(law(run)).row(),
        Row::new("area under the pull along the way", area(run))
            .against(run.q(W))
            .row(),
        Row::new("way gone", run.q(X)).row(),
        Row::new("pull along the way", run.q(FX)).row(),
        // ∫F·dr along the snow, by the line integral's own law.
        Row::new("work along the path, Σ F·Δr", line_integral(run))
            .against(run.q(W))
            .row(),
    ]
}

const SNOW: f32 = 0.7;
const LEFT: f32 = 0.12;
const SCALE: f32 = 0.1;

fn draw(run: &Run, stage: &mut Stage) {
    kit::wash(stage, [0.03, SNOW], [1.57, 0.95], ink::INK, 0.08);
    stage.line(
        [0.03, SNOW],
        [1.57, SNOW],
        kit::pen::FINE,
        ink::MUTED,
        0.8,
        0.,
    );
    let x = |m: f64| LEFT + m as f32 * SCALE;
    crate::phys::metre_ticks(stage, (0..=12).step_by(2), x, SNOW + 0.005);
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    kit::block(
        stage,
        [x - 0.08, SNOW - 0.05],
        [x, SNOW - 0.01],
        ink::WARM,
        0.,
    );
    stage.line(
        [x - 0.09, SNOW - 0.005],
        [x + 0.01, SNOW - 0.005],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    // The rope and its pull, and the pull's part along the way.
    let th = run.q(TH).to::<Radian>().value() as f32;
    let per = 0.006;
    let (f, fx) = (run.q(F).value() as f32, run.q(FX).value() as f32);
    let c = [x, SNOW - 0.03];
    kit::push(
        stage,
        c,
        [th.cos(), -th.sin()].map(|u| f * per * u),
        ink::VIOLET,
    );
    stage.arrow(
        c,
        [c[0] + fx * per, c[1]],
        kit::pen::FINE,
        ink::GOLD,
        1.,
        0.2,
    );
    // The work done, a bar filling as it is added up.
    let w = run.q(W).value() as f32;
    let full = (PULL.max() * Q::<Metre>::new(FIELD)).to::<Joule>().value() as f32;
    kit::glass(stage, [1.4, 0.1], [1.5, 0.55]);
    kit::liquid(
        stage,
        [1.405, 0.55 - 0.45 * (w / full).min(1.)],
        [1.495, 0.55],
        ink::GOLD,
        0.9,
    );
    stage.tag(
        [1.45, 0.6],
        format!("{} J", crate::short(f64::from(w))),
        ink::GOLD,
        Anchor::Middle,
    );
    kit::note(
        stage,
        "violet: the rope's pull; gold: its part along the way, and the work it has done",
    );
}

/// The work against the way gone: a line as steep as the pull along the way.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let along: Q<Newton> = PULL.read(v) * ANGLE.read(v).cos();
    let (x, w) = (kept::<Second, Metre>(run, X), kept::<Second, Joule>(run, W));
    Graph::<Metre, Joule>::new(
        Axis::new("way gone", 0., FIELD),
        Axis::new(
            "work done",
            0.,
            (PULL.max() * Q::<Metre>::new(FIELD)).to::<Joule>().value(),
        ),
    )
    .law(|d| (along * d).to())
    .measured(
        "the sled",
        Trace::Line,
        x.into_iter().zip(w).map(|((_, a), (_, b))| (a, b)),
        ink::GOLD,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = LEFT + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            F.at([x + 0.12, SNOW - 0.12]),
            TH.at([x + 0.05, SNOW - 0.04]),
            FX.at([x + 0.12, SNOW - 0.03]),
            M.at([x - 0.04, SNOW - 0.03]),
            A.at([x - 0.04, SNOW - 0.1]),
            V.at([x + 0.02, SNOW - 0.1]),
            X.at([x, SNOW + 0.02]),
            FV.at([1.3, 0.45]),
            W.at([1.45, 0.3]),
        ],
    )
}

pub static WORK_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(work_form, rows, draw, plot, places)
};

pub const WORK: crate::Lens = crate::Lens {
    scale: Some(0),
    params: WORK_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    formula: Some("work"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("work", "4A", |_| {
        Box::new(Algebra::new(&WORK_SPEC, WORK_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn pulled(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&WORK_SPEC, WORK_PARAMS);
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
    fn the_work_is_the_pull_along_the_way_times_the_way() {
        for (f, th) in [(30., 35.), (50., 0.), (5., 80.)] {
            let r = pulled(&[f, th], None);
            // W = F d cos θ, worked here.
            let w = f * r.run.q(X).value() * f64::to_radians(th).cos();
            assert!(
                (r.run.q(W).value() - w).abs() < 1e-6 * w.max(1.),
                "{f} {th}"
            );
        }
    }

    #[test]
    fn without_the_dot_product_no_work_shows() {
        let k = crate::phys::kinematics::measure::switch_of(&work_form(), "dot-product");
        let r = pulled(&[30., 35.], k);
        assert!(k.is_some() && r.run.q(W).value().abs() < 1e-12 && r.run.q(X).value() > 1.);
    }
}
