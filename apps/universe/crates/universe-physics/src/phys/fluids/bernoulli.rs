//! Water up a pipe that rises and narrows, made of its formulas: what goes in comes out, so
//! the speed out is v₂ = v₁/s² for the diameters' share s; per cubic metre the water carries
//! its pressure, its energy of motion ½ρv² and its height's ρgh, and their sum is kept along
//! the pipe: p₂ = (p₁ + ½ρv₁²) − ½ρv₂² − ρgh, the weight's work up the pipe taken off.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{plus_in, power_of, square_root_of, squared};
use crate::math::vector_calculus::work_along;
use crate::phys::energy::energy_kept;
use crate::phys::fluids::{column_of, kept_speed};
use crate::phys::letters::{G, H, RHO, V1, V2, X1, X2};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed in", 0.2, 1.5, 1.));
const NARROW: Slider<Percent> = Slider::new(
    1,
    Range::new("outlet's diameter, of the inlet's", 40., 100., 60.),
);
const RISE: Slider<Metre> = Slider::new(2, Range::new("outlet higher by", 0., 3., 1.));
const PRESSURE: Slider<Kilopascal> = Slider::new(3, Range::new("pressure in", 120., 300., 150.));

pub const BERNOULLI_PARAMS: &[Param] = &[SPEED.param, NARROW.param, RISE.param, PRESSURE.param];

/// The letters of the form, each with the unit it is read in.
const S_PCT: Letter<Percent> = Letter::new("s");
const P1_KPA: Letter<Kilopascal> = Letter::new("p₁");
const K1: Letter<Pascal> = Letter::new("½ρv₁²");
const K2: Letter<Pascal> = Letter::new("½ρv₂²");
const RGH: Letter<Pascal> = Letter::new("ρgh");
const E1: Letter<Pascal> = Letter::new("p₁ + ½ρv₁²");
const P2: Letter<Pascal> = Letter::new("p₂");

/// Water, kg/m³.
const WATER: f64 = 1000.;

/// Each cubic metre's energies along the pipe, kept: its motion's ½ρv₁² and ½ρv₂² (power's own
/// squares, one part), the height's ρgh (a column's, pressure with depth's own), and the
/// pressure left out, p₂ = (p₁ + ½ρv₁²) − ½ρv₂² − ρgh, the sum in by addition's own law. The
/// motions, the height's, p₂ and the sum in.
#[allow(clippy::too_many_arguments)]
fn kept_in<'b>(
    b: &'b Build<Second>,
    p1: N<'b, Pressure>,
    rho: N<'b, Density>,
    v1: N<'b, Velocity>,
    v2: N<'b, Velocity>,
    g: N<'b, Acceleration>,
    h: N<'b, Length>,
) -> [N<'b, Pressure>; 5] {
    let half = b.number(0.5);
    let v1sq = squared(b, v1);
    let v2sq = squared(b, v2);
    b.join(v2sq, v1sq);
    let k1 = b.mul3(half, rho, v1sq);
    let k2 = b.mul3(half, rho, v2sq);
    let rgh = column_of(b, rho, g, h);
    // What is left as pressure for each cubic metre's energy to stay (energy conserved's own).
    let e1 = plus_in(b, p1, k1);
    [k1, k2, rgh, energy_kept(b, &[e1], &[k2, rgh]), e1]
}

/// Bernoulli's own law, as a part of another lens's form: the pressure `h` higher along a
/// stream of density `rho`, in at `p1` and `v1` and out at `v2`, where things fall at `g`,
/// p₂ = p₁ + ½ρv₁² − ½ρv₂² − ρgh, marked there as this lens.
#[allow(clippy::too_many_arguments)]
pub fn pressure_along<'b>(
    b: &'b Build<Second>,
    p1: N<'b, Pressure>,
    rho: N<'b, Density>,
    v1: N<'b, Velocity>,
    v2: N<'b, Velocity>,
    g: N<'b, Acceleration>,
    h: N<'b, Length>,
) -> N<'b, Pressure> {
    b.entry("bernoulli", || {
        let [.., p2, _] = kept_in(b, p1, rho, v1, v2, g, h);
        b.mark(p2, "Bernoulli's pressure out", 0., Some("bernoulli"));
        p2
    })
}

/// [`pressure_along`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let rho = b.constant::<KilogramPerCubicMetre>(WATER, "ρ");
    let g = b.constant::<MetrePerSecondSquared>(9.8, "g");
    let (v1, v2) = (
        b.constant::<MetrePerSecond>(1., "v₁"),
        b.constant::<MetrePerSecond>(2., "v₂"),
    );
    let p1 = b.constant::<Pascal>(1.5e5, "p₁");
    pressure_along(&b, p1, rho, v1, v2, g, b.constant::<Metre>(1., "h"));
    b.finish()
}

static LAW: Law = Law::new("bernoulli");

/// Bernoulli's own law, as a law called: how much less the pressure (Pa) is where a stream of
/// density `rho` (kg/m³) goes at `v2` than where it goes at `v1` (m/s), at one height,
/// ½ρ(v₂² − v₁²).
pub fn pressure_drop(rho: f64, v1: f64, v2: f64) -> f64 {
    LAW.gives(0.5 * rho * (power_of(v2, 2) - power_of(v1, 2)))
}

/// Bernoulli's own law, as a law called: the speed (m/s) a liquid leaves a hole `h` (m) under
/// its still surface, both open to the air, where things fall at `g` (m/s²): its height's ρgh
/// all turned to ½ρv², v = √(2gh).
pub fn outflow_speed(g: f64, h: f64) -> f64 {
    LAW.gives(square_root_of(2. * g * h))
}

/// s = s in % · 1/100; v₂ = v₁/s² (continuity's own: what goes in comes out, through s² of
/// the area); ½ρv₁², ½ρv₂² (power's own squares); ρgh (a column's, pressure with depth's own);
/// p₂ = (p₁ + ½ρv₁²) − ½ρv₂² − ρgh; x₁ = ∫v₁ dt, x₂ = ∫v₂ dt. The root is p₂.
pub fn bernoulli_form() -> Form {
    let b = Build::<Second>::new();
    let v1 = b.slider(SPEED, V1);
    let pct = b.slider(NARROW, S_PCT);
    let h = b.slider(RISE, H);
    let p1k = b.slider(PRESSURE, P1_KPA);
    // The share as a number and the pressure in pascals, for the formulas.
    let s = b.scaled(pct, &[b.convert(1e-2)]);
    let p1 = b.scaled(p1k, &[b.convert(1e3)]);
    let rho = b.constant_as(WATER, RHO);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let s2 = squared(&b, s);
    let v2 = b.named(kept_speed(&b, v1, s2), V2);
    let [k1, k2, rgh, p2, e1] = kept_in(&b, p1, rho, v1, v2, g, h);
    // The speeds' squares are the power's own law as the narrowing's is: one part, however
    // often it is used (at these speeds the energies' squares alone move the pressure out by
    // less than agreement).
    b.with(|form| {
        for k in [k1.id, k2.id] {
            let square = form.nodes.get(k).and_then(|n| n.args.last().copied());
            if let Some(vsq) = square {
                form.join(vsq, s2.id);
            }
        }
    });
    b.named(k1, K1);
    b.named(k2, K2);
    b.named(rgh, RGH);
    b.named(e1, E1);
    let p2 = b.named(p2, P2);
    let x1 = b.integral_as(X1);
    b.feed(x1, v1);
    let x2 = b.integral_as(X2);
    b.feed(x2, v2);
    b.root(p2);
    b.finish()
}

/// The pressure out apart: p₁ + ½ρ(v₁² − v₂²) − ρgh, v₂ = v₁/s².
fn pressure_out(p1: Q<Kilopascal>, v1: Q<MetrePerSecond>, s: f64, h: Q<Metre>) -> Q<Pascal> {
    let rho = Q::<KilogramPerCubicMetre>::new(WATER);
    let v2 = v1 / (s * s);
    let motion: Q<Pascal> = (rho * (v1 * v1 - v2 * v2)).to::<Pascal>() * 0.5;
    let height: Q<Pascal> = (rho * crate::phys::constants::STANDARD_GRAVITY * h).to();
    p1.to::<Pascal>() + motion - height
}

fn rows(run: &Run) -> Vec<Observable> {
    let (v1, s, h, p1) = (
        run.q(V1),
        run.q(S_PCT).to::<Pure>().value(),
        run.q(H),
        run.q(P1_KPA),
    );
    let rho = Q::<KilogramPerCubicMetre>::new(WATER);
    let v2 = v1 / (s * s);
    vec![
        Row::new("pressure out", run.q(P2).to::<Kilopascal>())
            .against(pressure_out(p1, v1, s, h).to())
            .row(),
        Row::new("speed out", run.q(V2)).against(v2).row(),
        // Each cubic metre's energies, each against its own worked apart: of its motion in and
        // out, ½ρv², and of its height, ρgh.
        Row::new("motion's energy a cubic metre, in", run.q(K1))
            .against((rho * v1 * v1).to::<Pascal>() * 0.5)
            .row(),
        Row::new("motion's energy a cubic metre, out", run.q(K2))
            .against((rho * v2 * v2).to::<Pascal>() * 0.5)
            .row(),
        Row::new("height's energy a cubic metre", run.q(RGH))
            .against((rho * crate::phys::constants::STANDARD_GRAVITY * h).to())
            .row(),
        // The weight's work on a cubic metre carried up the pipe, a line integral's own law of
        // the weight ρ·g down along the climb, against ρ·g·h.
        Row::new(
            "the weight's work up the pipe, a cubic metre",
            // The law's number, in pascals (SI by construction).
            Q::<Pascal>::from_si(-work_along(
                |_| {
                    [
                        0.,
                        -WATER * crate::phys::constants::STANDARD_GRAVITY.value(),
                    ]
                },
                &[[0., 0.], [0., h.value()]],
            )),
        )
        .against((rho * crate::phys::constants::STANDARD_GRAVITY * h).to())
        .row(),
    ]
}

/// The pipe on the stage: the inlet's run and the outlet's, how high the inlet lies, stage
/// units a metre up, the inlet's half-width.
const INLET: [f32; 2] = [0.05, 0.4];
const OUTLET: [f32; 2] = [0.55, 0.95];
const LOW: f32 = 0.8;
const UP: f32 = 0.12;
const HALF_W: f32 = 0.04;
/// The drawn spacing of the marks carried along the inlet, m (equal volumes between them).
const MARK: f64 = 0.25;
/// Stage units along the pipe a metre.
const ALONG: f32 = 0.12;

/// The outlet's height on the stage and its half-width.
fn outlet(run: &Run) -> (f32, f32) {
    (
        LOW - UP * run.q(H).value() as f32,
        HALF_W * run.q(S_PCT).to::<Pure>().value() as f32,
    )
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (y2, w2) = outlet(run);
    let (a, b) = ((INLET[0] + INLET[1]) / 2., (OUTLET[0] + OUTLET[1]) / 2.);
    algebra::places(
        run,
        &[
            V1.at([a, LOW]),
            P1_KPA.at([a - 0.1, LOW + HALF_W + 0.03]),
            K1.at([a + 0.05, LOW + HALF_W + 0.03]),
            E1.at([a + 0.12, LOW + HALF_W + 0.03]),
            X1.at([a, LOW - HALF_W - 0.03]),
            S_PCT.at([OUTLET[1] - 0.05, y2 - w2 - 0.03]),
            V2.at([b, y2]),
            P2.at([b - 0.05, y2 + w2 + 0.03]),
            K2.at([b + 0.05, y2 + w2 + 0.03]),
            X2.at([b, y2 - w2 - 0.03]),
            H.at([(INLET[1] + OUTLET[0]) / 2. + 0.05, (LOW + y2) / 2.]),
            RGH.at([(INLET[1] + OUTLET[0]) / 2. + 0.05, (LOW + y2) / 2. + 0.04]),
            RHO.at([(INLET[1] + OUTLET[0]) / 2. - 0.05, (LOW + y2) / 2. + 0.06]),
            G.at([(INLET[1] + OUTLET[0]) / 2. - 0.05, (LOW + y2) / 2. + 0.1]),
        ],
    )
}

/// A stacked bar at `x` from `foot` up: pressure, energy of motion, height's, each a share
/// of `most` of `tall`.
fn stack(stage: &mut Stage, x: f32, foot: f32, parts: [f64; 3], most: f64) {
    let tall = 0.3;
    let mut y = foot;
    for (v, c) in parts.into_iter().zip([ink::COOL, ink::HOT, ink::GOLD]) {
        let h = tall * (v / most).max(0.) as f32;
        kit::block(stage, [x - 0.02, y - h], [x + 0.02, y], c, 0.1);
        y -= h;
    }
}

fn draw(run: &Run, stage: &mut Stage) {
    // The pipe: the wide inlet low, a rise, the narrower outlet as high as the model's h; the
    // water in it, marks carried along at the model's speeds, equal volumes apart; above each
    // end a bar of the model's energies per volume: pressure (blue), motion (red), height
    // (gold), stacked, the two bars as tall as their sums.
    let (y2, w2) = outlet(run);
    kit::block(
        stage,
        [INLET[0], LOW - HALF_W],
        [INLET[1], LOW + HALF_W],
        ink::COOL,
        0.,
    );
    kit::block(
        stage,
        [OUTLET[0], y2 - w2],
        [OUTLET[1], y2 + w2],
        ink::COOL,
        0.,
    );
    let n = 16;
    for i in 0..n {
        let s = i as f32 / n as f32;
        let x0 = INLET[1] + (OUTLET[0] - INLET[1]) * s;
        let x1 = INLET[1] + (OUTLET[0] - INLET[1]) * (s + 1. / n as f32);
        let mid = s + 0.5 / n as f32;
        let y = LOW + (y2 - LOW) * mid;
        let w = HALF_W + (w2 - HALF_W) * mid;
        kit::block(stage, [x0, y - w], [x1, y + w], ink::COOL, 0.);
    }
    for side in [-1., 1.] {
        let wall = |x: f32, y: f32, w: f32| [x, y + side * (w + 0.005)];
        stage.line(
            wall(INLET[0], LOW, HALF_W),
            wall(INLET[1], LOW, HALF_W),
            kit::pen::LINE,
            ink::WALL,
            1.,
            0.,
        );
        stage.line(
            wall(INLET[1], LOW, HALF_W),
            wall(OUTLET[0], y2, w2),
            kit::pen::LINE,
            ink::WALL,
            1.,
            0.,
        );
        stage.line(
            wall(OUTLET[0], y2, w2),
            wall(OUTLET[1], y2, w2),
            kit::pen::LINE,
            ink::WALL,
            1.,
            0.,
        );
    }
    let s = run.q(S_PCT).to::<Pure>().value();
    for (from, to, y, w, gap, gone) in [
        (INLET[0], INLET[1], LOW, HALF_W, MARK, run.q(X1).value()),
        (
            OUTLET[0],
            OUTLET[1],
            y2,
            w2,
            MARK / (s * s),
            run.q(X2).value(),
        ),
    ] {
        if gap > 0. && gap.is_finite() {
            let mut x = from + ALONG * gone.rem_euclid(gap) as f32;
            let mut k = 0;
            while x < to && k < 200 {
                stage.line([x, y - w], [x, y + w], kit::pen::FINE, ink::INK, 0.8, 0.);
                x += ALONG * gap as f32;
                k += 1;
            }
        }
    }
    let most = PRESSURE.max().to::<Pascal>().value() + 0.5 * WATER * 100.;
    let (a, b) = ((INLET[0] + INLET[1]) / 2., (OUTLET[0] + OUTLET[1]) / 2.);
    stack(
        stage,
        a,
        LOW - HALF_W - 0.06,
        [run.q(P1_KPA).to::<Pascal>().value(), run.q(K1).value(), 0.],
        most,
    );
    stack(
        stage,
        b,
        y2 - w2 - 0.06,
        [run.q(P2).value(), run.q(K2).value(), run.q(RGH).value()],
        most,
    );
    stage.tag(
        [0.5, 0.95],
        "per cubic metre: blue, pressure; red, motion ½ρv²; gold, height ρgh",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (p1, v1, h) = (run.q(P1_KPA), run.q(V1), run.q(H));
    Graph::<Percent, Kilopascal>::new(
        Axis::new("outlet's diameter, of the inlet's", 40., 100.),
        Axis::new("pressure out", 0., PRESSURE.max().value()),
    )
    .law(move |pct| pressure_out(p1, v1, pct.to::<Pure>().value(), h).to())
    .now((run.q(S_PCT), run.q(P2).to()), ink::COOL)
    .done()
}

pub static BERNOULLI_SPEC: Spec = Spec::new(bernoulli_form, rows, draw, plot, places);

pub const BERNOULLI: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    formula: Some("bernoulli"),
    params: BERNOULLI_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("bernoulli", "4B", |_| {
        Box::new(Algebra::new(&BERNOULLI_SPEC, BERNOULLI_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn piped(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&BERNOULLI_SPEC, BERNOULLI_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        m.step(crate::dt!(1. / 60.));
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn pressure_motion_and_height_add_to_the_same_along_the_pipe() {
        for (v1, pct, h, kpa) in [
            (1., 60., 1., 150.),
            (1.5, 40., 3., 120.),
            (0.2, 100., 0., 300.),
        ] {
            let m = piped(&[v1, pct, h, kpa], None);
            // Apart: v₂ = v₁/s², p₂ = p₁ + ½ρ(v₁² − v₂²) − ρgh, ρ = 1000 kg/m³.
            let s = pct / 100.;
            let v2 = v1 / (s * s);
            let p2 = kpa * 1e3 + 500. * (v1 * v1 - v2 * v2) - 1000. * 9.806_65 * h;
            assert!((m.run.q(V2).value() / v2 - 1.).abs() < 1e-12);
            assert!((m.run.q(P2).value() - p2).abs() < 1e-6 * kpa * 1e3, "{p2}");
            let out = m.run.q(P2).value() + 500. * v2 * v2 + 1000. * 9.806_65 * h;
            assert!((out - (kpa * 1e3 + 500. * v1 * v1)).abs() < 1e-6 * kpa * 1e3);
        }
    }

    /// p₂ + ½ρv₂² + ρgh against p₁ + ½ρv₁² was the form's own sum read back (p₂ is made as
    /// (p₁ + ½ρv₁²) − ½ρv₂² − ρgh): it agreed whatever the pipe did. The sum is proven on the
    /// pressure out instead, which the parts' removal breaks.
    #[test]
    fn no_row_reads_the_forms_own_sum_back() {
        let m = piped(&[1., 60., 1., 150.], None);
        assert!(row(&m, "energy per volume out").is_none());
    }

    #[test]
    fn taking_away_each_part_breaks_the_pressure_out() {
        // The parts in the order marked: power's squares (s², and v² with it), continuity, the
        // column's ρgh, energy kept. A fast narrow climb, so each part is a large share of the
        // pressure.
        for i in 0..4 {
            let m = piped(&[1.5, 40., 3., 120.], Some(i));
            assert!(
                row(&m, "pressure out")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.2),
                "{i}"
            );
        }
    }
}
