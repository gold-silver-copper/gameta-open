//! A walker on a field, made of its formulas: its velocity, a speed and a heading, in its
//! parts across and up, vx = v cos θ and vy = v sin θ; its place x = ∫vx dt, y = ∫vy dt.
//! Its place changes by the same amount every second: the path is a straight line, and the
//! displacement over a time, over that time, is the velocity.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::functions::along_line;
use crate::math::linear::toward;
use crate::phys::kinematics::measure::{heading, kept, marks, time, when};
use crate::phys::kinematics::{displacement_of, time_scale_of};
use crate::phys::letters::{TO_RAD, V, VX, VY, X, Y};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed", 0.2, 3., 1.5));
const HEADING: Slider<Degree> = Slider::new(1, Range::new("heading", -60., 60., 30.));

pub const VELOCITY_PARAMS: &[Param] = &[SPEED.param, HEADING.param];

const TH: Letter<Degree> = Letter::new("θ");

/// The time over which the displacement is taken.
const OVER: Q<Second> = Q::new(1.);
/// The field's width: past it the walker starts again.
const FIELD: f64 = 12.;
/// How far up or down the field reaches.
const REACH: f64 = 3.;

/// A velocity of speed `v` heading `deg` from the first axis, as this lens makes it: its
/// parts v cos θ and v sin θ by the vector's own law, named by `letters`. A lens whose motion has a velocity in a
/// plane is made of this.
pub fn velocity_parts<'b>(
    b: &'b Build<Second>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    deg: N<'b, <Degree as Unit>::D>,
    letters: (Letter<MetrePerSecond>, Letter<MetrePerSecond>),
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <MetrePerSecond as Unit>::D>,
) {
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    let [vx, vy] = toward(b, v, th).xs;
    (b.named(vx, letters.0), b.named(vy, letters.1))
}

static LAW: crate::law::Law = crate::law::Law::new("velocity");

/// Velocity's own law, as a law called: the average velocity, a displacement `dx` over the
/// time `dt` it took.
pub fn average_velocity(dx: Q<Metre>, dt: Q<Second>) -> Q<MetrePerSecond> {
    LAW.gives((dx / dt).to())
}

/// [`velocity_parts`] as a part of another lens, its part across marked there as this lens:
/// its own law, run.
pub fn velocity_part<'b>(
    b: &'b Build<Second>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    deg: N<'b, <Degree as Unit>::D>,
    letters: (Letter<MetrePerSecond>, Letter<MetrePerSecond>),
    name: &'static str,
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <MetrePerSecond as Unit>::D>,
) {
    b.entry("velocity", || {
        let (vx, vy) = velocity_parts(b, v, deg, letters);
        b.mark(vx, name, 0., Some("velocity"));
        (vx, vy)
    })
}

/// vx = v cos θ, vy = v sin θ; x = ∫vx dt, y = ∫vy dt.
pub fn velocity_form() -> Form {
    let b = Build::<Second>::new();
    let v = b.slider(SPEED, V);
    let deg = b.slider(HEADING, TH);
    let (vx, vy) = velocity_parts(&b, v, deg, (VX, VY));
    let x = b.integral_as(X);
    let y = b.integral_as(Y);
    b.feed(x, vx);
    b.feed(y, vy);
    b.root(x);
    b.finish()
}

/// The displacement over the last second, across and up, from the places kept, by
/// position's own law: none until it has walked a whole second.
fn displacement(run: &Run) -> Option<QV<Metre, 2>> {
    let (xs, ys) = (kept::<Second, Metre>(run, X), kept::<Second, Metre>(run, Y));
    let (now, x1) = xs.last().copied()?;
    let back = now - OVER;
    let (x0, y0) = (when(&xs, back)?, when(&ys, back)?);
    let (_, y1) = ys.last().copied()?;
    let from = [x0.value(), y0.value()];
    Some(QV::new(displacement_of(from, [x1.value(), y1.value()])))
}

fn after(run: &mut Run) {
    if run.q(X).value() > FIELD || run.q(Y).value().abs() > REACH {
        run.restart();
    }
}

/// The displacement since the start, by position's own law.
fn since_start(run: &Run) -> QV<Metre, 2> {
    QV::new(displacement_of(
        [0., 0.],
        [run.q(X).value(), run.q(Y).value()],
    ))
}

fn rows(run: &Run) -> Vec<Observable> {
    let mut out = vec![
        Row::new("across", run.q(X)).row(),
        Row::new("up", run.q(Y)).row(),
    ];
    let t = time::<Second>(run);
    // Its place across a line in time, x = 0 + vx·t, by the line's own law.
    let metre: Q<Metre> = Q::new(1.);
    out.push(
        Row::new(
            "across, a line in time",
            metre * along_line(0., run.q(VX).value(), t.value()),
        )
        .against(run.q(X))
        .row(),
    );
    if t.value() > 0. {
        let d = since_start(run).norm();
        // Its own law: the displacement since the start over the time it took.
        out.push(
            Row::new("speed, displacement over time", average_velocity(d, t))
                .against(run.q(V))
                .row(),
        );
        // A length over a speed is a time, by dimensions' own law: the time it took.
        let v = run.q(V).max(Q::new(1e-9));
        out.push(
            Row::new("displacement over speed", time_scale_of(d, v))
                .against(t)
                .row(),
        );
    }
    if let Some(d) = displacement(run) {
        // The law: what it walks in a second is its velocity times the second.
        let walked: Q<Metre> = (run.q(V) * OVER).to();
        out.insert(
            0,
            Row::new("displacement in a second", d.norm())
                .against(walked)
                .row(),
        );
        out.insert(
            1,
            Row::new("its heading", heading(d).to::<Degree>())
                .against(run.q(TH))
                .row(),
        );
    }
    out
}

/// The start on the stage and stage units a metre.
const START: [f32; 2] = [0.1, 0.5];
const SCALE: f32 = 0.11;

fn at(x: f64, y: f64) -> [f32; 2] {
    [START[0] + x as f32 * SCALE, START[1] - y as f32 * SCALE]
}

fn draw(run: &Run, stage: &mut Stage) {
    for i in 0..=13 {
        let x = START[0] + i as f32 * SCALE;
        stage.line([x, 0.06], [x, 0.94], kit::pen::HAIR, ink::DIM, 0.25, 0.);
    }
    for j in -4..=4 {
        let y = START[1] - j as f32 * SCALE;
        stage.line([0.02, y], [1.58, y], kit::pen::HAIR, ink::DIM, 0.25, 0.);
    }
    // A footprint every half second, the path so far.
    let path = run.history_of(X).into_iter().zip(run.history_of(Y));
    for [_, x, y] in marks(path.map(|([t, x], [_, y])| [t, x, y]), 0.5) {
        stage.disc(at(x, y), 0.006, ink::MUTED, 0.8, 0.);
    }
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let (vx, vy) = (run.q(VX).value(), run.q(VY).value());
    let here = at(x, y);
    // The velocity: what the place becomes in one second, and its parts.
    stage.arrow(here, at(x + vx, y), kit::pen::FINE, ink::VIOLET, 0.8, 0.);
    stage.arrow(here, at(x, y + vy), kit::pen::FINE, ink::VIOLET, 0.8, 0.);
    stage.arrow(here, at(x + vx, y + vy), kit::pen::LINE, ink::GOLD, 1., 0.3);
    kit::ball(stage, here, 0.016, ink::WARM, 0.3);
    kit::note(
        stage,
        "gold: where it is a second on; violet: across and up; dots every half second",
    );
}

/// The place across against the time: a straight line whose slope is vx.
fn plot(run: &Run) -> Plot {
    let vx = run.q(VX);
    let end = (FIELD / SPEED.min().value()).min(20.);
    Graph::<Second, Metre>::new(
        Axis::new("time", 0., end.min(FIELD / vx.value().max(0.1))),
        Axis::new("across", 0., FIELD),
    )
    .law(|t| (vx * t).to())
    .measured("walked", Trace::Line, kept(run, X), ink::WARM)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let (vx, vy) = (run.q(VX).value(), run.q(VY).value());
    algebra::places(
        run,
        &[
            X.at(at(x, y - 0.4)),
            Y.at(at(x - 0.4, y)),
            VX.at(at(x + vx, y)),
            VY.at(at(x, y + vy)),
            V.at(at(x + vx, y + vy)),
            TH.at(at(x + 0.3, y + 0.1)),
        ],
    )
}

pub static VELOCITY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(velocity_form, rows, draw, plot, places)
};

/// Where this lens offers its law as a part of another's form: its one entry point,
/// [`velocity_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = b.constant_as(1., V);
    let deg = b.constant_as(30., TH);
    velocity_part(&b, v, deg, (VX, VY), "velocity");
    b.finish()
}
pub const VELOCITY: crate::Lens = crate::Lens {
    scale: Some(1),
    params: VELOCITY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    offer: Some(offered),
    formula: Some("average-velocity"),
    ..crate::phys::spine::lens_of("velocity", "4A", |_| {
        Box::new(Algebra::new(&VELOCITY_SPEC, VELOCITY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn walked(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&VELOCITY_SPEC, VELOCITY_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..150 {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_place_moves_on_at_the_velocity_in_a_straight_line() {
        let m = walked(&[1.5, 30.], None);
        let t = m.run.t();
        // x = v t cos θ, y = v t sin θ, worked here.
        let a = 30f64.to_radians();
        assert!((m.run.q(X).value() - 1.5 * t * a.cos()).abs() < 1e-9);
        assert!((m.run.q(Y).value() - 1.5 * t * a.sin()).abs() < 1e-9);
        let [vx, vy] = displacement(&m.run).map_or([0.; 2], QV::values);
        assert!((vx.hypot(vy) - 1.5).abs() < 1e-9 && (vy.atan2(vx) - a).abs() < 1e-9);
    }

    #[test]
    fn without_its_parts_the_walker_goes_the_wrong_way() {
        let m = walked(&[1.5, 30.], Some(0));
        let [vx, vy] = displacement(&m.run).map_or([0.; 2], QV::values);
        assert!(vx.abs() < 1e-12 && vy.abs() < 1e-12);
    }

    /// A displacement is a length: three quarters of a second in at 1.5 m/s the walker has
    /// gone 1.125 m, not a whole second's 1.5 m; a whole second in, 1.5 m (v × 1 s).
    #[test]
    fn the_displacement_in_a_second_is_metres_walked_in_a_whole_second() {
        let mut m = Algebra::new(&VELOCITY_SPEC, VELOCITY_PARAMS);
        let row = |m: &Algebra| {
            m.observables()
                .into_iter()
                .find(|o| o.name() == "displacement in a second")
        };
        for _ in 0..45 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(row(&m).is_none(), "{:?}", row(&m));
        for _ in 0..45 {
            m.step(crate::dt!(1. / 60.));
        }
        let o = row(&m).map(|o| (o.value(), o.measure().symbol));
        assert!(
            o.is_some_and(|(v, u)| (v - 1.5).abs() < 1e-9 && u == "m"),
            "{o:?}"
        );
    }
}
