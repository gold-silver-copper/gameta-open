//! The field of a long straight current added round a closed circle, made of its formulas:
//! the wire, out of the page at a from the circle's middle, makes B = μ₀I/(2πρ) round itself
//! (Biot–Savart, for an endless wire); along the circle of radius R each step R·dφ adds B·dl
//! = μ₀·I·R·(R − a·cos φ)/(2π·ρ²) dφ, ρ² = R² − 2aR·cos φ + a². Round the whole circle this
//! is μ₀·I when the wire is inside it and nothing when it is outside.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::linear::{cross_in_plane, toward};
use crate::math::trigonometry::hypotenuse;
use crate::math::vector_calculus::{along_path, circulation_from_curl, curl_at};
use crate::phys::constants::PERMEABILITY;
use crate::phys::magnetism::wire_field;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("current", -10., 10., 5.));
const OFF: Slider<Centimetre> = Slider::new(1, Range::new("wire from the middle", 0., 5., 1.));

pub const AMPERE_LAW_PARAMS: &[Param] = &[CURRENT.param, OFF.param];

/// The circle's radius.
const RADIUS: Q<Centimetre> = Q::new(3.);

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
const AC: Letter<Centimetre> = Letter::new("a");
const R: Letter<Metre> = Letter::new("R");
const MU: Letter<HenryPerMetre> = Letter::new("μ₀");
const ROUND: Letter<Ampere> = Letter::new("∮B·dl/μ₀");

/// The circle's point at φ and its way round, R·(cos φ, sin φ) and R·(−sin φ, cos φ); from the
/// wire to the point ρ (its length by Pythagoras); the wire's field there, the endless wire's
/// μ₀I/(2πρ) (Biot–Savart), round the wire, along ẑ × ρ/ρ (the cross product); B·dl/dφ the
/// field along the way round (the line integral), its sum round the circle (the integral)
/// over μ₀.
pub fn ampere_law_form() -> Form {
    let b = Build::<Second>::new();
    let i = b.slider(CURRENT, I);
    let centi = b.convert(1e-2);
    let a = b.scaled(b.slider(OFF, AC), &[centi]);
    let r = b.constant_as(RADIUS.to::<Metre>().value(), R);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let phi = b.axis::<Radian>(0);
    let at = toward(&b, r, phi);
    let way = toward(&b, r, phi + b.number(FRAC_PI_2));
    let [px, py] = at.xs;
    for n in way.xs {
        b.join(n, px);
    }
    let (dx, dy) = (px - a, py);
    let rho = hypotenuse(&b, dx, dy);
    let field = wire_field(&b, mu, i, rho);
    // Round the wire: ẑ × ρ, over ρ, times the field. ẑ and ρ lie square to each other, so
    // the cross product's two parts in the page are each the cross product in the plane of
    // the two parts of ẑ and ρ they are made of: (ẑ × ρ)x of (y, z), (ẑ × ρ)y of (z, x).
    let (one, none) = (b.number(1.), b.number(0.));
    let cx = cross_in_plane(
        &b,
        Vector::new(&b, [none, one]),
        Vector::new(&b, [dy, b.zero()]),
    );
    let cy = cross_in_plane(
        &b,
        Vector::new(&b, [one, none]),
        Vector::new(&b, [b.zero(), dx]),
    );
    b.join(cy, cx);
    let k = field / rho;
    let round_it = Vector::new(&b, [b.mul(k, cx), b.mul(k, cy)]);
    let per = along_path(&b, round_it, way);
    let lo = b.constant::<Radian>(0., "0");
    let hi = b.constant::<Radian>(TAU, "2π");
    b.hush(lo);
    b.hush(hi);
    let circulation = area_under(&b, per, phi, lo, hi);
    let round = b.named(circulation / mu, ROUND);
    b.root(round);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("ampere-law");

/// Ampère's law, as a law called: the field all along a closed path `length` long that it
/// runs along evenly, round the current `enclosed` through it: B·ℓ = μ₀·I, B = μ₀·I/ℓ.
pub fn field_round(enclosed: Q<Ampere>, length: Q<Metre>) -> Q<Tesla> {
    LAW.gives((PERMEABILITY * enclosed / length).to())
}

/// How wide the checks spread the wire's current.
const SPREAD: Q<Centimetre> = Q::new(0.5);

/// The wire's current spread over a disc `SPREAD` across round where it sits, densest at its
/// middle (J ∝ (1 − r²/s²)²): μ₀ times its current a square metre at `p` (m).
fn mu_j(values: &[f64], p: [f64; 3]) -> f64 {
    let i = CURRENT.read(values).value();
    let a = OFF.read(values).to::<Metre>().value();
    let s = SPREAD.to::<Metre>().value();
    let x2 = ((p[0] - a).powi(2) + p[1] * p[1]) / (s * s);
    let shape = if x2 < 1. { (1. - x2).powi(2) } else { 0. };
    PERMEABILITY.value() * 3. * i / (PI * s * s) * shape
}

/// The spread current's field at `p` (m): μ₀ times the current within r over 2πr, round it.
fn spread_field(values: &[f64], p: [f64; 3]) -> [f64; 3] {
    let i = CURRENT.read(values).value();
    let a = OFF.read(values).to::<Metre>().value();
    let s = SPREAD.to::<Metre>().value();
    let (dx, dy) = (p[0] - a, p[1]);
    let r2 = (dx * dx + dy * dy).max(1e-18);
    let x2 = r2 / (s * s);
    let within = if x2 < 1. {
        3. * x2 - 3. * x2 * x2 + x2 * x2 * x2
    } else {
        1.
    };
    let b = PERMEABILITY.value() * i * within / (2. * PI * r2);
    [-b * dy, b * dx, 0.]
}

/// What Stokes's theorem finds on this run: the circulation round the circle as the field's
/// curl, μ₀J of the spread current, added over the disc it bounds (over μ₀).
fn stokes(values: &[f64]) -> Option<Q<Ampere>> {
    let radius = RADIUS.to::<Metre>().value();
    circulation_from_curl(|p| mu_j(values, p), [0.; 3], [0., 0., 1.], radius, 16)
        .map(|c| AMPERE * (c / PERMEABILITY.value()))
}

/// The spread field's curl at the wire's middle (the curl's own law) over μ₀J there.
fn curl_over(values: &[f64]) -> f64 {
    let at = [OFF.read(values).to::<Metre>().value(), 0., 0.];
    let [.., z] = curl_at(|p| spread_field(values, p), at);
    z / mu_j(values, at)
}

/// An ampere and one: the units a circulation over μ₀ and a share are read in.
const AMPERE: Q<Ampere> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// Whether the wire is inside the circle.
fn inside(values: &[f64]) -> bool {
    OFF.read(values) < RADIUS
}

/// Whether the wire and the spread the checks give it are inside the circle.
fn inside_whole(values: &[f64]) -> bool {
    OFF.read(values) + SPREAD < RADIUS
}

/// The law: the current the circle holds inside it.
fn law_round(values: &[f64]) -> Q<Ampere> {
    if inside(values) {
        CURRENT.read(values)
    } else {
        Q::new(0.)
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let found = match stokes(&run.params) {
        Some(c) => {
            let row = Row::new("∬∇×B·dA over μ₀, Stokes's", c).checks("stokes");
            if inside_whole(&run.params) {
                row.against(run.q(ROUND))
            } else {
                row
            }
            .row()
        }
        None => Row::new("Stokes's theorem finds nothing", AMPERE * 0.).row(),
    };
    let curl = Row::new("∇×B at the wire, of μ₀J", ONE * curl_over(&run.params));
    vec![
        Row::new("round the circle, over μ₀", run.q(ROUND))
            .against(law_round(&run.params))
            .row(),
        found,
        if CURRENT.read(&run.params).value().abs() > 0. {
            curl.against(ONE)
        } else {
            curl
        }
        .row(),
        Row::new("current through the wire", run.q(I)).row(),
        // Were the wire at the circle's middle, the field all along it, by Ampère's law.
        Row::new(
            "field on the circle, the wire at its middle",
            field_round(run.q(I), RADIUS.to::<Metre>() * TAU).to::<Millitesla>(),
        )
        .against((PERMEABILITY * run.q(I) / (RADIUS.to::<Metre>() * TAU)).to())
        .row(),
    ]
}

/// The circle's middle on the stage, and stage units a centimetre.
const MIDDLE: [f32; 2] = [0.6, 0.5];
const SCALE: f32 = 0.1;

fn draw(run: &Run, stage: &mut Stage) {
    let i = run.q(I).value();
    let a = run.q(AC).value() as f32;
    let r = RADIUS.value() as f32 * SCALE;
    let wire = [MIDDLE[0] + a * SCALE, MIDDLE[1]];
    // The wire's field lines: circles round it, their way set by the current's sign.
    for k in 1..=6 {
        let rr = 0.04 * k as f32;
        stage.ring(wire, rr, kit::pen::HAIR, ink::VIOLET, 0.35, 0.);
    }
    // The circle walked round, and along it B·dl at each step, as the form has it: green
    // where it adds, red where it takes away.
    stage.ring(MIDDLE, r, kit::pen::LINE, ink::GREEN, 0.8, 0.2);
    let per = run
        .form
        .nodes
        .iter()
        .find(|n| matches!(n.op, crate::algebra::Op::Definite(_)))
        .and_then(|n| n.args.first().copied());
    let steps = 36;
    let vals: Vec<f64> = (0..steps)
        .map(|k| {
            let phi = TAU * (f64::from(k) + 0.5) / f64::from(steps);
            per.map_or(0., |p| run.value_at(p, [phi, 0., 0.]))
        })
        .collect();
    // To the circle's own largest, shortened as the current is below its most.
    let share = (i.abs() / CURRENT.max().value()).max(1e-9);
    let most = vals.iter().fold(1e-30, |m: f64, v| m.max(v.abs())) / share;
    for (k, v) in vals.iter().enumerate() {
        let phi = TAU as f32 * (k as f32 + 0.5) / steps as f32;
        let p = [MIDDLE[0] + r * phi.cos(), MIDDLE[1] - r * phi.sin()];
        let t = [-phi.sin(), -phi.cos()];
        let len = 0.1 * (*v / most) as f32;
        let c = if *v >= 0. { ink::GREEN } else { ink::HOT };
        stage.arrow(
            p,
            [p[0] + t[0] * len, p[1] + t[1] * len],
            kit::pen::FINE,
            c,
            0.9,
            0.2,
        );
    }
    // The wire, its current out of the page (⊙) or into it (⊗).
    kit::ball(stage, wire, 0.018, ink::GOLD, 0.4);
    if i > 0. {
        stage.disc(wire, 0.006, ink::INK, 1., 0.);
    } else if i < 0. {
        let d = 0.009;
        stage.line(
            [wire[0] - d, wire[1] - d],
            [wire[0] + d, wire[1] + d],
            kit::pen::FINE,
            ink::INK,
            1.,
            0.,
        );
        stage.line(
            [wire[0] - d, wire[1] + d],
            [wire[0] + d, wire[1] - d],
            kit::pen::FINE,
            ink::INK,
            1.,
            0.,
        );
    }
    kit::readout(
        stage,
        [MIDDLE[0] + r + 0.25, MIDDLE[1] - 0.2],
        format!(
            "∮B·dl/μ₀ = {}",
            crate::phys::electricity::quantity_text(run.q(ROUND))
        ),
        ink::GREEN,
    );
    kit::note(
        stage,
        "a wire out of the page and a circle round; arrows: B·dl along it",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let top = CURRENT.max().value();
    Graph::<Centimetre, Ampere>::new(
        Axis::new("wire from the middle", 0., OFF.max().value()),
        Axis::new("round the circle, over μ₀", -top, top),
    )
    .law(move |a| {
        let mut v = values.clone();
        if let Some(x) = v.get_mut(1) {
            *x = a.value();
        }
        law_round(&v)
    })
    .measured("now", Trace::Dots, [(run.q(AC), run.q(ROUND))], ink::GREEN)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.q(AC).value() as f32;
    let r = RADIUS.value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            I.at([MIDDLE[0] + a * SCALE, MIDDLE[1] - 0.03]),
            AC.at([MIDDLE[0] + a * SCALE * 0.5, MIDDLE[1] + 0.02]),
            R.at([MIDDLE[0] - r * 0.5, MIDDLE[1] + 0.02]),
            MU.at([MIDDLE[0], MIDDLE[1] + r + 0.06]),
            ROUND.at([MIDDLE[0] + r, MIDDLE[1] - r * 0.3]),
        ],
    )
}

pub static AMPERE_LAW_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(ampere_law_form, rows, draw, plot, places)
};

pub const AMPERE_LAW: crate::Lens = crate::Lens {
    scale: Some(-2),
    params: AMPERE_LAW_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("ampere-law", "4C", |_| {
        Box::new(Algebra::new(&AMPERE_LAW_SPEC, AMPERE_LAW_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn round_the_circle_the_field_adds_to_mu_i_inside_and_none_outside() {
        let mut m = Algebra::new(&AMPERE_LAW_SPEC, AMPERE_LAW_PARAMS);
        // Closed form: μ₀I/μ₀ = I wherever the wire is inside; 0 outside.
        for (i, a, want) in [
            (5., 0., 5.),
            (5., 2., 5.),
            (-7., 1.5, -7.),
            (5., 4., 0.),
            (5., 5., 0.),
        ] {
            m.set(&[i, a]);
            m.step(crate::dt!(1. / 60.));
            let got = m.run.q(ROUND).value();
            assert!((got - want).abs() < 1e-3 * 5., "{i} {a}: {got}");
        }
        // Without the wire's field, or without adding round the circle, nothing.
        for part in [2, 5] {
            let mut m = Algebra::new(&AMPERE_LAW_SPEC, AMPERE_LAW_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!(m.run.q(ROUND).value().abs() < 1e-12, "{part}");
        }
    }
}
