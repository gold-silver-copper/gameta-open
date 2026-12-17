//! Water along a pipe that changes its width, made of its formulas: each part's area
//! A = (π/4)·d², the flow in Q = A₁·v₁ (an area times a speed: a flux), and the speed out
//! v₂ = Q/A₂, since what goes in must come out. Slices of equal volume, drawn across the pipe,
//! pass the joint as often on each side: thin and slow where it is wide, long and fast where
//! it is narrow.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::number::squared;
use crate::math::vector_calculus::flux_through;
use crate::phys::fluids::density_from;
use crate::phys::kinematics::average_velocity;
use crate::phys::letters::{V1, X1, X2};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Rgb, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed in", 0.1, 1.5, 0.4));
const D_IN: Slider<Centimetre> = Slider::new(1, Range::new("diameter in", 2., 10., 8.));
const D_OUT: Slider<Centimetre> = Slider::new(2, Range::new("diameter out", 2., 10., 4.));

pub const FLOW_CONTINUITY_PARAMS: &[Param] = &[SPEED.param, D_IN.param, D_OUT.param];

/// The letters of the form, each with the unit it is read in.
const D1_CM: Letter<Centimetre> = Letter::new("d₁");
const D2_CM: Letter<Centimetre> = Letter::new("d₂");
const QUARTER_PI: Letter<Pure> = Letter::new("π/4");
const A1: Letter<SquareMetre> = Letter::new("A_1");
const A2: Letter<SquareMetre> = Letter::new("A_2");
const Q_IN: Letter<CubicMetrePerSecond> = Letter::new("Q");
const V2: Letter<MetrePerSecond> = Letter::new("v_2");
const VOL: Letter<CubicMetre> = Letter::new("V");

/// How long the water runs before it starts again, s.
const RUN: f64 = 18.;
/// The volume of one drawn slice, m³ (a fifth of a litre).
const SLICE: f64 = 2e-4;
/// What one slice of water weighs, kg (a fifth of a kilogram).
const SLICE_MASS: f64 = 0.2;
/// Water's density, worked apart, kg/m³.
const WATER: Q<KilogramPerCubicMetre> = Q::new(1000.);
/// The stretch of the wide part the water is timed over from the start, m.
const STRETCH: Q<Metre> = Q::new(1.25);

/// What goes in comes out: the flow `q` leaves through the area `a` at q/A.
fn kept_in<'b, F: Per<A>, A>(q: N<'b, F>, a: N<'b, A>) -> N<'b, <F as Per<A>>::Out> {
    q / a
}

/// Continuity's own law, as a part of another lens's form: what goes in comes out, so the flow
/// `q` (a volume a second, or a speed through a unit of area) leaves through the area `a` (or
/// that area's share) at q/A, marked there as this lens.
pub fn kept_speed<'b, F: Per<A>, A>(
    b: &'b Build<Second>,
    q: N<'b, F>,
    a: N<'b, A>,
) -> N<'b, <F as Per<A>>::Out> {
    b.part("flow-continuity", "what goes in comes out, Q/A", 0., || {
        kept_in(q, a)
    })
}

/// [`kept_speed`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let q = b.constant::<CubicMetrePerSecond>(1e-3, "Q");
    kept_speed(&b, q, b.constant::<SquareMetre>(1e-3, "A"));
    b.finish()
}

/// d = d in cm · 1/100; A = (π/4)·d² (power's own square); Q = A₁·v₁; v₂ = Q/A₂ (what goes in
/// comes out); V = ∫Q dt, x₁ = ∫v₁ dt, x₂ = ∫v₂ dt. The root is v₂.
pub fn flow_continuity_form() -> Form {
    let b = Build::<Second>::new();
    let v1 = b.slider(SPEED, V1);
    let d1cm = b.slider(D_IN, D1_CM);
    let d2cm = b.slider(D_OUT, D2_CM);
    let centi = b.convert(1e-2);
    // The diameters in metres, for the areas.
    let d1 = b.scaled(d1cm, &[centi]);
    let d2 = b.scaled(d2cm, &[centi]);
    let quarter = b.constant_as(std::f64::consts::FRAC_PI_4, QUARTER_PI);
    b.hush(quarter);
    let d1sq = squared(&b, d1);
    let a1 = b.named(b.mul(quarter, d1sq), A1);
    let d2sq = squared(&b, d2);
    b.join(d2sq, d1sq);
    let a2 = b.named(b.mul(quarter, d2sq), A2);
    // The flow in: the water's even speed along the pipe through its cross-section, both along
    // the pipe's axis (the flux's own, v·A).
    let (still, flat) = (b.zero::<Velocity>(), b.zero::<Area>());
    let along = Vector::new(&b, [v1, still, still]);
    let across = Vector::new(&b, [a1, flat, flat]);
    let q = b.named(flux_through(&b, along, across), Q_IN);
    let v2 = b.named(kept_in(q, a2), V2);
    b.mark(v2, "what goes in comes out", 0., None);
    let vol = b.integral_as(VOL);
    b.feed(vol, q);
    let x1 = b.integral_as(X1);
    b.feed(x1, v1);
    let x2 = b.integral_as(X2);
    b.feed(x2, v2);
    b.root(v2);
    b.finish()
}

/// The speed out apart: v₁·(d₁/d₂)².
fn speed_out(v1: Q<MetrePerSecond>, d1: Q<Centimetre>, d2: Q<Centimetre>) -> Q<MetrePerSecond> {
    let share = (d1 / d2).to::<Pure>().value();
    v1 * (share * share)
}

/// The flow apart: (π/4)·d₁²·v₁.
fn flow(v1: Q<MetrePerSecond>, d1: Q<Centimetre>) -> Q<CubicMetrePerSecond> {
    let d = d1.to::<Metre>();
    (d * d * v1).to::<CubicMetrePerSecond>() * std::f64::consts::FRAC_PI_4
}

fn rows(run: &Run) -> Vec<Observable> {
    // The kernel's number, in seconds (SI by construction).
    let t = Q::<Second>::from_si(run.t());
    let (v1, d1, d2) = (run.q(V1), run.q(D1_CM), run.q(D2_CM));
    let out: Q<CubicMetrePerSecond> = (run.q(A2) * run.q(V2)).to();
    // The water's density from a slice, its mass over its volume by density's own law.
    let rho = Q::<KilogramPerCubicMetre>::from_si(density_from(SLICE_MASS, SLICE));
    let mut rows = vec![
        Row::new("flow in", run.q(Q_IN).to::<LitrePerSecond>())
            .against(flow(v1, d1).to())
            .row(),
        Row::new(
            "mass in each second",
            (rho * run.q(Q_IN)).to::<KilogramPerSecond>(),
        )
        .against((WATER * flow(v1, d1)).to())
        .row(),
    ];
    // The speed in as a stopwatch finds it: the stretch over the time the water took to carry
    // a slice across it (read at the frame it was past), by velocity's own law.
    if let Some([took, at]) = run.log.first().copied()
        && at == v1.value()
    {
        rows.push(
            Row::new(
                "speed in, timed over a stretch",
                // The kernel's number, in seconds (SI by construction).
                average_velocity(STRETCH, Q::from_si(took)),
            )
            .against(v1)
            .row(),
        );
    }
    rows.extend([
        Row::new("speed out", run.q(V2))
            .against(speed_out(v1, d1, d2))
            .row(),
        Row::new("flow out, A₂·v₂", out.to::<LitrePerSecond>())
            .against(flow(v1, d1).to())
            .row(),
        Row::new("water through", run.q(VOL).to::<Litre>())
            .against((flow(v1, d1) * t).to())
            .row(),
        Row::new("time", t).row(),
    ]);
    rows
}

/// Started again after a while; the time the water took to carry a slice across the stretch,
/// kept with the speed in it was timed at ([time, speed]).
fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
    let v1 = run.q(V1).value();
    if run.q(X1) >= STRETCH && run.log.first().is_none_or(|e| e[1] != v1) {
        run.log = vec![[run.t(), v1]];
    }
}

/// The pipe on the stage: its axis, where it joins, its ends, stage units a metre along it
/// and a centimetre across it.
const AXIS: f32 = 0.5;
const JOINT: f32 = 0.5;
const ENDS: [f32; 2] = [0.06, 0.94];
const ALONG: f32 = 0.7;
const ACROSS: f32 = 0.035;
/// The taper between the two widths, in stage units.
const TAPER: f32 = 0.04;

/// Lines across the bore at each slice's back, on the part from `from` to `to` (stage x),
/// its slices `len` metres long and moved `gone` metres on.
fn slices(stage: &mut Stage, (from, to): (f32, f32), half: f32, len: f64, gone: f64, colour: Rgb) {
    if len <= 0. || !len.is_finite() {
        return;
    }
    let step = ALONG * len as f32;
    let mut x = from + ALONG * gone.rem_euclid(len) as f32;
    let mut n = 0;
    while x < to && n < 400 {
        stage.line(
            [x, AXIS - half],
            [x, AXIS + half],
            kit::pen::FINE,
            colour,
            0.9,
            0.2,
        );
        x += step;
        n += 1;
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let h1 = ACROSS * run.q(D1_CM).value() as f32 / 2.;
    let h2 = ACROSS * run.q(D2_CM).value() as f32 / 2.;
    let w = (ENDS[0] + JOINT) / 2.;
    let n = (JOINT + ENDS[1]) / 2.;
    algebra::places(
        run,
        &[
            V1.at([w, AXIS]),
            D1_CM.at([ENDS[0] + 0.03, AXIS - h1 + 0.02]),
            A1.at([w - 0.1, AXIS + h1 + 0.03]),
            Q_IN.at([JOINT - 0.04, AXIS - h1 - 0.03]),
            X1.at([w + 0.1, AXIS + h1 + 0.03]),
            VOL.at([JOINT, AXIS + h1.max(h2) + 0.06]),
            V2.at([n, AXIS]),
            D2_CM.at([ENDS[1] - 0.03, AXIS - h2 + 0.02]),
            A2.at([n - 0.1, AXIS + h2 + 0.03]),
            X2.at([n + 0.1, AXIS + h2 + 0.03]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The pipe in section: its walls, wide or narrow as the model's diameters; the water in it;
    // across the bore, the back of each fifth of a litre, moved on by the model's x₁ and x₂, so
    // they pass the joint equally often on both sides; an arrow along each part as long as its
    // speed.
    let h1 = ACROSS * run.q(D1_CM).value() as f32 / 2.;
    let h2 = ACROSS * run.q(D2_CM).value() as f32 / 2.;
    let (a, b) = (JOINT - TAPER / 2., JOINT + TAPER / 2.);
    kit::block(stage, [ENDS[0], AXIS - h1], [a, AXIS + h1], ink::COOL, 0.);
    kit::block(stage, [b, AXIS - h2], [ENDS[1], AXIS + h2], ink::COOL, 0.);
    let n = 12;
    for i in 0..n {
        let s = i as f32 / n as f32;
        let (x0, x1) = (a + TAPER * s, a + TAPER * (s + 1. / n as f32));
        let h = h1 + (h2 - h1) * (s + 0.5 / n as f32);
        kit::block(stage, [x0, AXIS - h], [x1, AXIS + h], ink::COOL, 0.);
    }
    for side in [-1., 1.] {
        let wall = |p: f32, h: f32| [p, AXIS + side * (h + 0.006)];
        stage.line(
            wall(ENDS[0], h1),
            wall(a, h1),
            kit::pen::BOLD,
            ink::WALL,
            1.,
            0.,
        );
        stage.line(wall(a, h1), wall(b, h2), kit::pen::BOLD, ink::WALL, 1., 0.);
        stage.line(
            wall(b, h2),
            wall(ENDS[1], h2),
            kit::pen::BOLD,
            ink::WALL,
            1.,
            0.,
        );
    }
    let (a1, a2) = (run.q(A1).value(), run.q(A2).value());
    if run.form.named(Q_IN.name).is_some_and(|i| run.present(i)) {
        slices(
            stage,
            (ENDS[0], a),
            h1,
            SLICE / a1,
            run.q(X1).value(),
            ink::INK,
        );
    }
    if run.form.named(V2.name).is_some_and(|i| run.present(i)) {
        slices(
            stage,
            (b, ENDS[1]),
            h2,
            SLICE / a2,
            run.q(X2).value(),
            ink::INK,
        );
    }
    let most = SPEED.max().value() * 4.;
    for (x, v) in [
        ((ENDS[0] + a) / 2., run.q(V1).value()),
        ((b + ENDS[1]) / 2., run.q(V2).value()),
    ] {
        let len = 0.15 * (v / most).min(1.) as f32;
        kit::push(stage, [x - len / 2., AXIS], [len, 0.], ink::HOT);
    }
    stage.tag(
        [JOINT, AXIS - h1.max(h2) - 0.07],
        format!(
            "{} L/s in, {} L/s out",
            crate::short(run.q(Q_IN).to::<LitrePerSecond>().value()),
            crate::short((run.q(A2) * run.q(V2)).to::<LitrePerSecond>().value())
        ),
        ink::INK,
        Anchor::Middle,
    );
    stage.tag(
        [JOINT, AXIS + h1.max(h2) + 0.11],
        "white: a fifth of a litre each; red: the speed",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (v1, d1) = (run.q(V1), run.q(D1_CM));
    let now = run.q(V2).value();
    let top = (now * 2.).max(v1.value() * 2.);
    let d2 = run.q(D2_CM);
    Graph::<Centimetre, MetrePerSecond>::new(
        Axis::new("diameter out", 0., 10.),
        Axis::new("speed out", 0., top),
    )
    .law(move |d| speed_out(v1, d1, d))
    .now((d2, run.q(V2)), ink::HOT)
    .done()
}

pub static FLOW_CONTINUITY_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(flow_continuity_form, rows, draw, plot, places)
};

pub const FLOW_CONTINUITY: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    formula: Some("flow-continuity"),
    params: FLOW_CONTINUITY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::phys::spine::lens_of("flow-continuity", "4B", |_| {
        Box::new(Algebra::new(&FLOW_CONTINUITY_SPEC, FLOW_CONTINUITY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&FLOW_CONTINUITY_SPEC, FLOW_CONTINUITY_PARAMS);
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
    fn the_speed_goes_as_the_inverse_square_of_the_diameter_and_the_flow_is_kept() {
        for (v1, d1, d2) in [(0.4, 8., 4.), (1.5, 2., 10.), (0.1, 6., 6.)] {
            let m = run(&[v1, d1, d2], None, 120);
            let t = m.run.t();
            // Apart, in SI: A = πd²/4, Q = A₁v₁, v₂ = v₁(d₁/d₂)², V = Qt.
            let a1 = std::f64::consts::PI * (d1 / 100.) * (d1 / 100.) / 4.;
            let q = a1 * v1;
            let v2 = v1 * (d1 / d2) * (d1 / d2);
            assert!((m.run.q(Q_IN).value() / q - 1.).abs() < 1e-12, "{q}");
            assert!((m.run.q(V2).value() / v2 - 1.).abs() < 1e-12, "{v2}");
            assert!((m.run.q(VOL).value() - q * t).abs() < 1e-9 * (1. + q * t));
            assert!((m.run.q(X2).value() - v2 * t).abs() < 1e-6 * (1. + v2 * t));
            // Every row worked by the form agrees (the timed one is read at frames, below).
            for o in m
                .observables()
                .into_iter()
                .filter(|o| o.name() != "speed in, timed over a stretch")
            {
                assert!(
                    o.off().is_none_or(|x| x < 1e-6),
                    "{}: {:?}",
                    o.name(),
                    o.off()
                );
            }
        }
        // Halving the diameter out makes the water four times as fast.
        let wide = run(&[0.4, 8., 8.], None, 1).run.q(V2).value();
        let half = run(&[0.4, 8., 4.], None, 1).run.q(V2).value();
        assert!((half / wide - 4.).abs() < 1e-12);
    }

    #[test]
    fn the_mass_in_each_second_is_the_flow_times_density_s_law() {
        let m = run(&[0.4, 8., 4.], None, 30);
        let mass = || row(&m, "mass in each second").and_then(|o| o.off());
        assert!(mass().is_some_and(|x| x < 1e-9));
        let wrong = crate::law::wrong("density-pressure", mass);
        assert!(wrong.is_some_and(|x| x > 0.2), "{wrong:?}");
    }

    #[test]
    fn the_speed_in_timed_over_the_stretch_is_the_speed_set_by_velocity_s_law() {
        for v1 in [0.1, 0.4, 1.5] {
            let m = run(&[v1, 8., 4.], None, 60 * 14);
            let timed = row(&m, "speed in, timed over a stretch");
            // Read at the frame the slice is past: late by at most a frame, 1/60 s.
            let late = (1. / 60.) / (1.25 / v1);
            assert!(
                timed
                    .and_then(|o| o.off())
                    .is_some_and(|x| x <= late + 1e-9),
                "{v1}: {timed:?}"
            );
            let wrong = crate::law::wrong("velocity", || {
                row(&m, "speed in, timed over a stretch").and_then(|o| o.off())
            });
            assert!(wrong.is_some_and(|x| x > 0.2), "{v1}: {wrong:?}");
        }
        // A new speed is not shown until it is timed.
        let mut m = run(&[0.4, 8., 4.], None, 60 * 4);
        m.set(&[0.5, 8., 4.]);
        m.step(crate::dt!(1. / 60.));
        assert!(row(&m, "speed in, timed over a stretch").is_none());
    }

    #[test]
    fn taking_away_the_flux_or_the_keeping_breaks_the_speed_out() {
        // The parts in the order marked: power's squares, the flux, what goes in comes out.
        for i in 0..3 {
            let m = run(&[0.4, 8., 4.], Some(i), 30);
            assert!(
                row(&m, "speed out")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.5),
                "{i}"
            );
        }
        let m = run(&[0.4, 8., 4.], Some(2), 30);
        assert!(
            row(&m, "flow out, A₂·v₂")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
    }
}
