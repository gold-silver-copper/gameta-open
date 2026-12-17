//! A cart on a track at a steady acceleration, made of its formulas: its speed v = ∫a dt
//! from v₀, its place x = ∫v dt, the speed's area under the time. The place grows as a
//! square of the time, and it reaches a line where the quadratic's root says.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::real_roots_of;
use crate::math::calculus::{area_of, of_power};
use crate::phys::kinematics::measure::{crossing, kept, logged, marks, time};
use crate::phys::kinematics::speeding;
use crate::phys::letters::{A, V, V0, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const START: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed at the start", 0., 6., 1.));
const PUSH: Slider<MetrePerSecondSquared> =
    Slider::new(1, Range::new("acceleration", 0.2, 3., 1.2));
const LINE: Slider<Metre> = Slider::new(2, Range::new("line at", 5., 40., 25.));

pub const CONSTANT_ACCELERATION_PARAMS: &[Param] = &[START.param, PUSH.param, LINE.param];

const D: Letter<Metre> = Letter::new("d");
const X0: Letter<Metre> = Letter::new("x_0");
const T: Letter<Second> = Letter::new("t");

/// The track's length.
const TRACK: Q<Metre> = Q::new(45.);

/// Motion at a steady acceleration `a`, as this lens makes it: its speed v = ∫a dt from v₀
/// (by acceleration's own law) and its place x = ∫v dt from x₀ (from 0 when none), named by
/// `letters`. A lens that moves at a steady acceleration is made of this.
pub fn steady<'b>(
    b: &'b Build<Second>,
    v0: N<'b, <MetrePerSecond as Unit>::D>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
    x0: Option<N<'b, <Metre as Unit>::D>>,
    letters: (Letter<MetrePerSecond>, Letter<Metre>),
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <Metre as Unit>::D>,
) {
    let (_, v) = speeding(b, Some(v0), a);
    let v = b.named(v, letters.0);
    let x = b.named(b.integral::<Metre>(x0), letters.1);
    b.feed(x, v);
    (v, x)
}

/// [`steady`] as a part of another lens, its speed marked there as this lens: its own law, run.
pub fn steady_part<'b>(
    b: &'b Build<Second>,
    v0: N<'b, <MetrePerSecond as Unit>::D>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
    x0: Option<N<'b, <Metre as Unit>::D>>,
    letters: (Letter<MetrePerSecond>, Letter<Metre>),
    name: &'static str,
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <Metre as Unit>::D>,
) {
    b.entry("constant-acceleration", || {
        let (v, x) = steady(b, v0, a, x0, letters);
        b.mark(v, name, 0., Some("constant-acceleration"));
        (v, x)
    })
}

/// v = ∫a dt from v₀, x = ∫v dt.
pub fn constant_acceleration_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(START, V0);
    let a = b.slider(PUSH, A);
    let _ = b.slider(LINE, D);
    // It starts at the track's start, and its clock runs from the start.
    let x0 = b.constant_as(0., X0);
    b.named(b.t(), T);
    let (_, x) = steady(&b, v0, a, Some(x0), (V, X));
    b.root(x);
    b.finish()
}

/// The place at time t by the antiderivative: v₀ t + ½ a t².
fn place(v0: Q<MetrePerSecond>, a: Q<MetrePerSecondSquared>, t: Q<Second>) -> Q<Metre> {
    (v0 * t).to::<Metre>() + (a * t * t).to::<Metre>() * 0.5
}

/// When it reaches the line, the quadratic's root: (−v₀ + √(v₀² + 2 a d)) / a.
fn reach(v0: Q<MetrePerSecond>, a: Q<MetrePerSecondSquared>, d: Q<Metre>) -> Q<Second> {
    let root = (v0 * v0 + a * d * 2.).sqrt().to::<MetrePerSecond>();
    ((root - v0) / a).to()
}

/// When it crossed the line, from the places kept.
fn crossed(run: &Run) -> Option<Q<Second>> {
    crossing(&kept(run, X), run.q(D), true)
}

/// At the track's end, or long after the line, from the start again; each crossing kept.
fn after(run: &mut Run) {
    if let Some(t) = crossed(run) {
        let d = run.q(D).value();
        run.log.retain(|p| (p[0] - d).abs() > 1e-9);
        run.log.push([d, t.value()]);
    }
    if run.q(X) > TRACK || time::<Second>(run) > LONGEST {
        run.restart();
    }
}

/// The longest run before it starts again.
const LONGEST: Q<Second> = Q::new(20.);

/// The place as the area under the speed, v₀ + a·t, from the start, by the integral's own
/// law, and as v₀·t + a·t²/2 by the antiderivatives' own law (of t⁰ and t¹).
fn areas(run: &Run) -> (Q<Metre>, Q<Metre>) {
    let (v0, a) = (run.q(V0).value(), PUSH.read(&run.params).value());
    let t = time::<Second>(run).value();
    let metre: Q<Metre> = Q::new(1.);
    (
        metre * area_of(|s| v0 + a * s, 0., t, 64),
        metre * (v0 * of_power(0., t) + a * of_power(1., t)),
    )
}

fn rows(run: &Run) -> Vec<Observable> {
    let (v0, d) = (run.q(V0), run.q(D));
    let a = PUSH.read(&run.params);
    let (area, antiderivative) = areas(run);
    let mut out = vec![
        Row::new("place", run.q(X))
            .against(place(v0, a, time(run)))
            .row(),
        Row::new("the area under the speed", area)
            .against(run.q(X))
            .row(),
        Row::new("v₀·t + a·t²/2, by antiderivatives", antiderivative)
            .against(run.q(X))
            .row(),
        Row::new("speed", run.q(V)).row(),
    ];
    let last = crossed(run).or_else(|| {
        logged::<Metre, Second>(run)
            .into_iter()
            .find(|(at, _)| (*at - d).abs().value() < 1e-9)
            .map(|(_, t)| t)
    });
    if let Some(at) = last {
        out.insert(
            1,
            Row::new("time to the line", at)
                .against(reach(v0, a, d))
                .row(),
        );
    }
    // ½a·t² + v₀·t − d = 0, its larger root by the quadratic's own law, against the time the
    // root's closed form gives.
    if let Some([root, _]) = real_roots_of(0.5 * a.value(), v0.value(), -d.value()) {
        let second: Q<Second> = Q::new(1.);
        out.push(
            Row::new("the quadratic's root, ½at² + v₀t = d", second * root)
                .against(reach(v0, a, d))
                .row(),
        );
    }
    out
}

const LEFT: f32 = 0.1;
const SCALE: f32 = 0.031;
const RAIL: f32 = 0.6;

fn draw(run: &Run, stage: &mut Stage) {
    let x = |m: f64| LEFT + m as f32 * SCALE;
    kit::block(stage, [0.06, RAIL], [1.54, RAIL + 0.03], ink::WALL, 0.);
    crate::phys::metre_ticks(stage, (0..=45).step_by(5), x, RAIL + 0.03);
    // The line, and where the cart was at every whole second.
    let d = x(run.q(D).value());
    stage.line(
        [d, RAIL - 0.16],
        [d, RAIL + 0.03],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.,
    );
    for p in marks(run.history_of(X), 1.) {
        stage.line(
            [x(p[1]), RAIL - 0.005],
            [x(p[1]), RAIL + 0.03],
            kit::pen::FINE,
            ink::COOL,
            0.8,
            0.,
        );
    }
    let here = x(run.q(X).value());
    kit::block(
        stage,
        [here - 0.04, RAIL - 0.05],
        [here + 0.04, RAIL],
        ink::COOL,
        0.,
    );
    kit::note(
        stage,
        "blue marks: where it was each second; gold: the line",
    );
}

/// The place against the time: a parabola from the start.
fn plot(run: &Run) -> Plot {
    let (v0, a) = (run.q(V0), PUSH.read(&run.params));
    Graph::<Second, Metre>::new(
        Axis::new("time", 0., 10.),
        Axis::new("place", 0., TRACK.value()),
    )
    .law(|t| place(v0, a, t))
    .measured("the cart", Trace::Line, kept(run, X), ink::COOL)
    .level("the line", run.q(D))
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let here = LEFT + run.q(X).value() as f32 * SCALE;
    let d = LEFT + run.q(D).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            X.at([here, RAIL + 0.02]),
            V.at([here + 0.04, RAIL - 0.04]),
            A.at([here - 0.04, RAIL - 0.04]),
            V0.at([LEFT, RAIL - 0.04]),
            D.at([d, RAIL - 0.16]),
        ],
    )
}

pub static CONSTANT_ACCELERATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(constant_acceleration_form, rows, draw, plot, places)
};

/// Where this lens offers its law as a part of another's form: its one entry point,
/// [`steady_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.constant_as(1., V0);
    let a = b.constant_as(1., A);
    steady_part(&b, v0, a, None, (V, X), "constant acceleration");
    b.finish()
}
pub const CONSTANT_ACCELERATION: crate::Lens = crate::Lens {
    scale: Some(1),
    params: CONSTANT_ACCELERATION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    offer: Some(offered),
    formula: Some("constant-acceleration"),
    ..crate::phys::spine::lens_of("constant-acceleration", "4A", |_| {
        Box::new(Algebra::new(
            &CONSTANT_ACCELERATION_SPEC,
            CONSTANT_ACCELERATION_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&CONSTANT_ACCELERATION_SPEC, CONSTANT_ACCELERATION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(7 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_cart_follows_the_square_of_time_and_reaches_the_line_at_the_root() {
        let m = run(&[1., 1.2, 25.], None);
        let t = m.run.t();
        // x = v₀t + ½at², worked here; it reaches 25 m when 0.6t² + t − 25 = 0.
        assert!((m.run.q(X).value() - (t + 0.6 * t * t)).abs() < 1e-6);
        let root = (-1. + (1f64 + 4. * 0.6 * 25.).sqrt()) / (2. * 0.6);
        let at = crossed(&m.run).map_or(0., Q::value);
        assert!((at - root).abs() < 1e-3, "{at} {root}");
    }

    #[test]
    fn without_the_acceleration_it_goes_on_at_its_first_speed() {
        let steady = run(&[1., 1.2, 25.], Some(0));
        assert!((steady.run.q(X).value() - steady.run.t()).abs() < 1e-6);
    }
}
