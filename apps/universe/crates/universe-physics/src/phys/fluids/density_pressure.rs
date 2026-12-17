//! A block resting on the floor, made of its formulas: its volume V = a·b·h and its density
//! ρ = m/V, a mass over a volume; its weight w = m·g, the one force F pressing it on the area
//! under it, A = a·b, and the pressure p = F/A, a force over an area. A taller block of the
//! same mass is less dense and presses as hard; a wider one presses less.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{fraction_in, ratio};
use crate::phys::dynamics::{net_force, weight_part};
use crate::phys::letters::{G, H, M, RHO};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("block's mass", 0.5, 20., 4.));
const WIDTH: Slider<Metre> = Slider::new(1, Range::new("width", 0.05, 0.5, 0.2));
const LENGTH: Slider<Metre> = Slider::new(2, Range::new("length", 0.05, 0.5, 0.2));
const HEIGHT: Slider<Metre> = Slider::new(3, Range::new("height", 0.05, 0.5, 0.1));

pub const DENSITY_PRESSURE_PARAMS: &[Param] =
    &[MASS.param, WIDTH.param, LENGTH.param, HEIGHT.param];

/// The letters of the form, each with the unit it is read in.
const WA: Letter<Metre> = Letter::new("a");
const LB: Letter<Metre> = Letter::new("b");
const V: Letter<CubicMetre> = Letter::new("V");
const W: Letter<Newton> = Letter::new("w");
const F: Letter<Newton> = Letter::new("F");
const A: Letter<SquareMetre> = Letter::new("A");
const P: Letter<Pascal> = Letter::new("p");

/// A body's density, its mass `m` over its volume `v`: ρ = m/V, a quotient by fractions' own
/// law.
fn density_in<'b>(b: &'b Build<Second>, m: N<'b, Mass>, v: N<'b, Volume>) -> N<'b, Density> {
    fraction_in(b, m, v)
}

/// The pressure of a force `f` spread over an area `a`: p = F/A, a quotient by fractions' own
/// law.
fn pressure_in<'b>(b: &'b Build<Second>, f: N<'b, Force>, a: N<'b, Area>) -> N<'b, Pressure> {
    fraction_in(b, f, a)
}

/// Density's own law, as a part of another lens's form: the mass `m` over the volume `v` it
/// fills, ρ = m/V, marked there as this lens.
pub fn density_of<'b>(b: &'b Build<Second>, m: N<'b, Mass>, v: N<'b, Volume>) -> N<'b, Density> {
    b.part("density-pressure", "the density, m/V", 0., || {
        density_in(b, m, v)
    })
}

/// Pressure's own law, as a part of another lens's form: the force `f` spread over the area
/// `a`, p = F/A, marked there as this lens.
pub fn pressure_of<'b>(b: &'b Build<Second>, f: N<'b, Force>, a: N<'b, Area>) -> N<'b, Pressure> {
    b.part("density-pressure", "the pressure, F/A", 0., || {
        pressure_in(b, f, a)
    })
}

/// [`density_of`] and [`pressure_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    density_of(
        &b,
        b.constant::<Kilogram>(1., "m"),
        b.constant::<CubicMetre>(1e-3, "V"),
    );
    pressure_of(
        &b,
        b.constant::<Newton>(10., "F"),
        b.constant::<SquareMetre>(0.01, "A"),
    );
    b.finish()
}

static LAW: Law = Law::new("density-pressure");

/// Density's own law, as a law called: the mass `m` (kg) over the volume `v` (m³) it fills,
/// m/V in kg/m³.
pub fn density_from(m: f64, v: f64) -> f64 {
    LAW.gives(m / v)
}

/// Pressure's own law, as a law called: the force `f` (N) spread over the area `a` (m²), F/A
/// in Pa.
pub fn pressure_from(f: f64, a: f64) -> f64 {
    LAW.gives(f / a)
}

/// V = a·b·h, ρ = m/V (density's own); w = m·g (weight's own), the force pressing on the
/// floor F, the forces on the block added (force's own: its weight, nothing pushing on top),
/// A = a·b, p = F/A (pressure's own); both quotients by fractions' own law, one part. The root
/// is p.
pub fn density_pressure_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let wa = b.slider(WIDTH, WA);
    let lb = b.slider(LENGTH, LB);
    let h = b.slider(HEIGHT, H);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let v = b.named(b.mul3(wa, lb, h), V);
    let rho = density_in(&b, m, v);
    b.named(rho, RHO);
    let w = weight_part(&b, m, g, W, "the block's weight, m·g");
    let [f] = net_force(&b, Vector::new(&b, [w]), &[]).xs;
    let f = b.named(f, F);
    let area = b.named(b.mul(wa, lb), A);
    let p = pressure_in(&b, f, area);
    b.join(p, rho);
    let p = b.named(p, P);
    b.root(p);
    b.finish()
}

/// The density apart: m/(a·b·h).
fn density(m: Q<Kilogram>, a: Q<Metre>, b: Q<Metre>, h: Q<Metre>) -> Q<KilogramPerCubicMetre> {
    (m / (a * b * h)).to()
}

/// The pressure apart: m·g/(a·b).
fn pressure(m: Q<Kilogram>, area: Q<SquareMetre>) -> Q<Pascal> {
    (m * crate::phys::constants::STANDARD_GRAVITY / area).to()
}

/// Water's density, kg/m³.
const WATER: Q<KilogramPerCubicMetre> = Q::new(1000.);

fn rows(run: &Run) -> Vec<Observable> {
    let (m, a, b, h) = (run.q(M), run.q(WA), run.q(LB), run.q(H));
    vec![
        Row::new("density", run.q(RHO))
            .against(density(m, a, b, h))
            .row(),
        // Like over like: the block's density over water's, by the ratio's own law.
        Row::new(
            "times as dense as water",
            // The law's number, of like over like (SI by construction).
            Q::<Pure>::from_si(ratio(run.q(RHO).value(), WATER.value())),
        )
        .against((density(m, a, b, h) / WATER).to())
        .row(),
        Row::new("pressure on the floor", run.q(P))
            .against(pressure(m, (a * b).to()))
            .row(),
        Row::new("weight", run.q(W)).row(),
        Row::new("area underneath", run.q(A)).row(),
    ]
}

/// Stage units a metre, the floor's height, and the block's front face's left edge.
const SCALE: f32 = 0.9;
const FLOOR: f32 = 0.78;
/// How far back and up a metre of the block's length is drawn (an oblique view).
const BACK: f32 = 0.4;

/// The front face's corners (left, top) and (right, bottom), and the slant back of the length.
fn block(run: &Run) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let (a, b, h) = (
        run.q(WA).value() as f32,
        run.q(LB).value() as f32,
        run.q(H).value() as f32,
    );
    let left = 0.45 - SCALE * a / 2.;
    let back = [SCALE * BACK * b, -SCALE * BACK * b];
    ([left, FLOOR - SCALE * h], [left + SCALE * a, FLOOR], back)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (lt, rb, back) = block(run);
    let mid = [(lt[0] + rb[0]) / 2., (lt[1] + rb[1]) / 2.];
    algebra::places(
        run,
        &[
            WA.at([mid[0], rb[1] + 0.03]),
            H.at([lt[0] - 0.03, mid[1]]),
            LB.at([rb[0] + back[0] / 2. + 0.02, rb[1] + back[1] / 2.]),
            M.at(mid),
            V.at([mid[0] + back[0] / 2., lt[1] + back[1] / 2.]),
            RHO.at([mid[0] - 0.03, mid[1] + 0.02]),
            G.at([mid[0] + 0.05, mid[1] + 0.04]),
            W.at([mid[0], rb[1] - 0.02]),
            F.at([mid[0] + 0.06, rb[1] + 0.03]),
            A.at([rb[0] + back[0] / 2. - 0.05, rb[1] + back[1] / 2. + 0.02]),
            P.at([mid[0], rb[1] + 0.09]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The floor; the block in an oblique view, its front face a·h, its top a·b slanting back,
    // shaded as dense as the model's ρ against the densest the sliders allow; its weight down
    // from its middle; under it a row of arrows pressing on the floor, as long as the model's
    // pressure against the most the sliders allow (on a square-root scale, so a light wide block
    // still shows).
    let (lt, rb, back) = block(run);
    kit::support(stage, [0.05, FLOOR], [0.95, FLOOR], 1.);
    let most_rho = density(MASS.max(), WIDTH.min(), LENGTH.min(), HEIGHT.min()).value();
    let shade = 0.25 + 0.65 * (run.q(RHO).value() / most_rho).max(0.).sqrt() as f32;
    let colour = kit::shade(ink::GOLD, shade);
    // The top and the side, slanting back, behind the front face.
    let tl = lt;
    let tr = [rb[0], lt[1]];
    let br = rb;
    let shift = |p: [f32; 2]| [p[0] + back[0], p[1] + back[1]];
    for (p, q) in [(tl, shift(tl)), (tr, shift(tr)), (br, shift(br))] {
        stage.line(p, q, kit::pen::FINE, ink::MUTED, 0.9, 0.);
    }
    stage.line(shift(tl), shift(tr), kit::pen::FINE, ink::MUTED, 0.9, 0.);
    stage.line(shift(tr), shift(br), kit::pen::FINE, ink::MUTED, 0.9, 0.);
    kit::block(stage, lt, rb, colour, 0.);
    // The weight, from the middle down.
    let mid = [(lt[0] + rb[0]) / 2., (lt[1] + rb[1]) / 2.];
    let w = (run.q(W) / (MASS.max() * crate::phys::constants::STANDARD_GRAVITY))
        .to::<Pure>()
        .value() as f32;
    kit::push(stage, mid, [0., 0.03 + 0.15 * w], ink::HOT);
    // The pressure on the floor, spread over the width the block stands on.
    let most_p = pressure(MASS.max(), (WIDTH.min() * LENGTH.min()).to()).value();
    let press = 0.015 + 0.1 * (run.q(P).value() / most_p).max(0.).sqrt() as f32;
    let n = 7;
    for i in 0..n {
        let x = lt[0] + (rb[0] - lt[0]) * (i as f32 + 0.5) / n as f32;
        stage.arrow(
            [x, FLOOR + 0.01],
            [x, FLOOR + 0.01 + press],
            kit::pen::FINE,
            ink::COOL,
            0.9,
            0.3,
        );
    }
    stage.tag(
        [0.9, FLOOR + 0.06],
        format!(
            "ρ = {} kg/m³; p = {} Pa",
            crate::short(run.q(RHO).value()),
            crate::short(run.q(P).value())
        ),
        ink::INK,
        Anchor::End,
    );
    stage.tag(
        [0.9, FLOOR + 0.1],
        "red: the weight; blue: the pressure on the floor",
        ink::MUTED,
        Anchor::End,
    );
}

fn plot(run: &Run) -> Plot {
    let m = run.q(M);
    let top = 4. * run.q(P).to::<Kilopascal>().value();
    Graph::<SquareMetre, Kilopascal>::new(
        Axis::new("area underneath", 0., 0.25),
        Axis::new("pressure", 0., top.max(0.1)),
    )
    .law(move |a| pressure(m, a).to())
    .now((run.q(A), run.q(P).to()), ink::COOL)
    .done()
}

pub static DENSITY_PRESSURE_SPEC: Spec = Spec::new(density_pressure_form, rows, draw, plot, places);

pub const DENSITY_PRESSURE: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("pressure-definition"),
    offer: Some(offered),
    params: DENSITY_PRESSURE_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("density-pressure", "4B", |_| {
        Box::new(Algebra::new(
            &DENSITY_PRESSURE_SPEC,
            DENSITY_PRESSURE_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn block(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&DENSITY_PRESSURE_SPEC, DENSITY_PRESSURE_PARAMS);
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
    fn density_is_mass_over_volume_and_pressure_weight_over_area() {
        for (mass, a, b, h) in [
            (4., 0.2, 0.2, 0.1),
            (20., 0.05, 0.05, 0.05),
            (0.5, 0.5, 0.3, 0.5),
        ] {
            let m = block(&[mass, a, b, h], None);
            // Apart: ρ = m/(abh), p = mg/(ab), g = 9.80665 m/s².
            let rho = mass / (a * b * h);
            let p = mass * 9.806_65 / (a * b);
            assert!((m.run.q(RHO).value() / rho - 1.).abs() < 1e-12, "{rho}");
            assert!((m.run.q(P).value() / p - 1.).abs() < 1e-12, "{p}");
            for o in m.observables() {
                assert!(o.off().is_none_or(|x| x < 1e-9), "{}", o.name());
            }
        }
        // Twice as tall: half as dense, pressing as hard; twice as wide: half the pressure.
        let base = block(&[4., 0.2, 0.2, 0.1], None);
        let tall = block(&[4., 0.2, 0.2, 0.2], None);
        let wide = block(&[4., 0.4, 0.2, 0.1], None);
        assert!((tall.run.q(RHO).value() / base.run.q(RHO).value() - 0.5).abs() < 1e-12);
        assert!((tall.run.q(P).value() / base.run.q(P).value() - 1.).abs() < 1e-12);
        assert!((wide.run.q(P).value() / base.run.q(P).value() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn taking_away_the_quotients_breaks_the_density_and_the_pressure() {
        // Part 0: fractions' quotient, m/V and F/A.
        let m = block(&[4., 0.2, 0.2, 0.1], Some(0));
        for name in ["density", "pressure on the floor"] {
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.5),
                "{name}"
            );
        }
    }

    #[test]
    fn taking_away_the_weight_or_the_forces_added_breaks_the_pressure() {
        // Part 1: the block's weight; part 2: force's own, the forces on it added.
        for i in [1, 2] {
            let m = block(&[4., 0.2, 0.2, 0.1], Some(i));
            assert!(
                row(&m, "pressure on the floor")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.5),
                "{i}"
            );
            assert!(
                row(&m, "density")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x < 1e-9),
                "{i}"
            );
        }
    }
}
