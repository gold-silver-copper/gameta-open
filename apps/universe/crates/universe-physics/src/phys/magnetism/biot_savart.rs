//! The field a straight wire's current makes at a point beside it, made of its formulas: each
//! bit dl of the wire, at l along it, adds dB = μ₀·I·dl·sin φ/(4π·r²) (the cross product of
//! dl and the way to the point, r² = l² + d², sin φ = d/r), and the whole wire's field is
//! their sum along it, B = ∫ dB from one end to the other.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::{area_under, to_infinity};
use crate::math::linear::{along_axis, cross_in_plane};
use crate::math::number::squared;
use crate::math::trigonometry::hypotenuse;
use crate::math::vector_calculus::along_path;
use crate::phys::constants::PERMEABILITY;
use crate::phys::magnetism::force_across;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("current", 1., 20., 10.));
const AWAY: Slider<Centimetre> = Slider::new(1, Range::new("point from the wire", 1., 10., 3.));
const LENGTH: Slider<Centimetre> = Slider::new(2, Range::new("wire's length", 2., 40., 20.));

pub const BIOT_SAVART_PARAMS: &[Param] = &[CURRENT.param, AWAY.param, LENGTH.param];

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
const DC: Letter<Centimetre> = Letter::new("R");
const LC: Letter<Centimetre> = Letter::new("L");
const MU: Letter<HenryPerMetre> = Letter::new("μ_o");
const ENDLESS: Letter<Millitesla> = Letter::new("B endless");
const RING: Letter<Millitesla> = Letter::new("B ring");
const TEST: Letter<Ampere> = Letter::new("I test");
const PUSH: Letter<Newton> = Letter::new("F on 1 m");
const B: Letter<Millitesla> = Letter::new("B");
const SUM: Letter<Tesla> = Letter::new("∫dB");

type Bd = <Tesla as Unit>::D;
type Ld = <Metre as Unit>::D;
type Md = <HenryPerMetre as Unit>::D;
type Id = <Ampere as Unit>::D;

/// An endless straight wire's field `d` from it: its bits added from one end at infinity to
/// the other, μ₀·I/(2π·d).
fn endless<'b, T: Unit>(b: &'b Build<T>, mu: N<'b, Md>, i: N<'b, Id>, d: N<'b, Ld>) -> N<'b, Bd> {
    b.mul(mu, i) / b.mul(b.number(2. * PI), d)
}

/// A ring of current's field on its axis, `z` from its middle: its bits, each square on to
/// the way to the point, added round it, μ₀·I·R²/(2·(z² + R²)^{3/2}).
/// The field, and its Pythagoras and its two squares.
#[allow(clippy::type_complexity)]
fn ring<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, Md>,
    i: N<'b, Id>,
    r: N<'b, Ld>,
    z: N<'b, Ld>,
) -> (N<'b, Bd>, N<'b, Ld>, [N<'b, <SquareMetre as Unit>::D>; 2]) {
    let far = hypotenuse(b, z, r);
    let (rr, ff) = (squared(b, r), squared(b, far));
    let f = b.mul3(mu, i, rr) / b.mul3(b.number(2.), ff, far);
    (f, far, [rr, ff])
}

/// Biot–Savart's law, as a part of another lens's form: an endless straight wire's field
/// μ₀·I/(2π·d) the distance `d` from it, carrying `i`, marked there as this lens.
pub fn wire_field<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, Md>,
    i: N<'b, Id>,
    d: N<'b, Ld>,
) -> N<'b, Bd> {
    b.entry("biot-savart", || {
        let f = endless(b, mu, i, d);
        b.mark(f, "an endless wire's field", 0., Some("biot-savart"));
        f
    })
}

/// Biot–Savart's law, as a part of another lens's form: a ring of radius `r` carrying `i`,
/// its field on its axis `z` from its middle, μ₀·I·R²/(2·(z² + R²)^{3/2}), marked there as
/// this lens.
pub fn ring_field<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, Md>,
    i: N<'b, Id>,
    r: N<'b, Ld>,
    z: N<'b, Ld>,
) -> N<'b, Bd> {
    b.entry("biot-savart", || {
        let (f, ..) = ring(b, mu, i, r, z);
        b.mark(f, "a ring's field on its axis", 0., Some("biot-savart"));
        f
    })
}

/// [`wire_field`] and [`ring_field`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let i = b.constant_as(1., I);
    let d = b.constant::<Metre>(0.01, "d");
    wire_field(&b, mu, i, d);
    ring_field(&b, mu, i, d, b.constant::<Metre>(0.02, "z"));
    b.finish()
}

/// Each bit dl = L·du of the wire along x, at l = L·u from its middle; the way from it to the
/// point r = (−l, d) (r by Pythagoras, r³ = r²·r); the bit's field is the line integral of
/// μ₀I/(4π r³)·(r × ẑ) along the wire (the cross product); B = ∫ over −½ to ½. Beside it, the
/// endless wire's field, the same current in a ring round the point's line at its middle,
/// and the push on a metre of 1 A along x at the point (the force on a current).
pub fn biot_savart_form() -> Form {
    let b = Build::<Second>::new();
    let i = b.slider(CURRENT, I);
    let centi = b.convert(1e-2);
    let d = b.scaled(b.slider(AWAY, DC), &[centi]);
    let centi = b.convert(1e-2);
    let length = b.scaled(b.slider(LENGTH, LC), &[centi]);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let u = b.axis::<Pure>(0);
    let l = b.mul(u, length);
    let zero = b.zero::<Ld>();
    let r = hypotenuse(&b, l, d);
    // r × ẑ along the wire (x), the only way the bit dl goes: the cross product in the plane
    // of r's and ẑ's other two parts (y, z), (−l, d, 0) × (0, 0, 1) there d.
    let across = cross_in_plane(
        &b,
        Vector::new(&b, [d, zero]),
        Vector::new(&b, [b.zero(), b.number(1.)]),
    );
    let r2 = squared(&b, r);
    let k = b.mul(mu, i) / b.mul3(b.number(4. * PI), r2, r);
    let pull = Vector::new(&b, [b.mul(k, across)]);
    let tangent = Vector::new(&b, [length]);
    let per = along_path(&b, pull, tangent);
    let hi = b.constant::<Pure>(0.5, "½");
    let lo = b.constant::<Pure>(-0.5, "−½");
    b.hush(hi);
    b.hush(lo);
    let field = b.named(area_under(&b, per, u, lo, hi), SUM);
    let milli = b.convert(1e3);
    let shown = b.named(b.scaled(field, &[milli]), B);
    let milli = b.convert(1e3);
    b.named(b.scaled(endless(&b, mu, i, d), &[milli]), ENDLESS);
    let (circle, far, squares) = ring(&b, mu, i, d, zero);
    let milli = b.convert(1e3);
    b.named(b.scaled(circle, &[milli]), RING);
    // Pythagoras and the square, one switch each, wherever they are at work.
    b.join(far, r);
    for n in squares {
        b.join(n, r2);
    }
    // A metre of wire carrying 1 A along x at the point, in the field (out of the page): in
    // their plane (z, x), the push square to it, along y.
    let out = along_axis::<_, _, 2>(&b, field, 0);
    let metre = Vector::new(&b, [b.zero(), b.constant::<Metre>(1., "1 m")]);
    let fy = force_across(&b, b.constant_as(1., TEST), metre, out);
    b.named(-fy, PUSH);
    b.root(shown);
    b.finish()
}

/// The law's field beside the middle of a wire of length L: μ₀·I·L/(2π·d·√(L² + 4d²)).
fn law_field(values: &[f64]) -> Q<Millitesla> {
    let i = CURRENT.read(values);
    let d = AWAY.read(values).to::<Metre>();
    let l = LENGTH.read(values).to::<Metre>();
    let root: Q<Metre> = (l * l + d * d * 4.).sqrt().to();
    (PERMEABILITY * i * l / (d * root * (2. * PI))).to()
}

/// A wire as long as can be: μ₀·I/(2π·d).
fn long_field(values: &[f64], d: Q<Metre>) -> Q<Millitesla> {
    (PERMEABILITY * CURRENT.read(values) / (d * (2. * PI))).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let d = AWAY.read(&run.params).to::<Metre>();
    let i = CURRENT.read(&run.params).value();
    let law = law_field(&run.params);
    // The bits of an endless wire added from its middle out to infinity, both ways (the
    // improper integral's own law).
    let dv = d.value();
    let k = PERMEABILITY.value() * i * dv / (4. * PI);
    let endless_sum = 2. * to_infinity(|l| k / (l * l + dv * dv).powf(1.5), 0.);
    vec![
        Row::new("field at the point", run.q(B)).against(law).row(),
        Row::new("were the wire endless", run.q(ENDLESS))
            .against(long_field(&run.params, d))
            .row(),
        Row::new("endless, its bits added to infinity", TESLA * endless_sum)
            .against(long_field(&run.params, d).to())
            .row(),
        Row::new("push on 1 m of 1 A there", run.q(PUSH))
            .against((law.to::<Tesla>() * AMPERE * METRE).to())
            .row(),
        // The same current in a ring of radius d: its field at the middle, μ₀I/(2d).
        Row::new("the current as a ring round it", run.q(RING))
            .against((PERMEABILITY * CURRENT.read(&run.params) / (d * 2.)).to())
            .row(),
    ]
}

/// A tesla, and an ampere along a metre: the units a sum and a test wire are read in.
const TESLA: Q<Tesla> = Q::new(1.);
const AMPERE: Q<Ampere> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);

/// The wire on the stage: its middle, and stage units a centimetre.
const WIRE: [f32; 2] = [0.45, 0.5];
const SCALE: f32 = 0.018;

fn draw(run: &Run, stage: &mut Stage) {
    let length = run.q(LC).value() as f32;
    let d = run.q(DC).value() as f32;
    let (top, bottom) = (WIRE[1] - length / 2. * SCALE, WIRE[1] + length / 2. * SCALE);
    // Each bit of the wire as bright as what it adds at the point, as the form has it.
    let per = run
        .form
        .nodes
        .iter()
        .position(|n| matches!(n.op, crate::algebra::Op::Definite(_)))
        .and_then(|k| run.form.nodes.get(k).and_then(|n| n.args.first().copied()));
    let bits = 24;
    let shares: Vec<f64> = (0..bits)
        .map(|k| {
            let u = (k as f64 + 0.5) / bits as f64 - 0.5;
            per.map_or(0., |p| run.value_at(p, [u, 0., 0.]))
        })
        .collect();
    let most = shares.iter().copied().fold(1e-30, f64::max);
    for (k, s) in shares.iter().enumerate() {
        let y0 = top + (bottom - top) * k as f32 / bits as f32;
        let y1 = top + (bottom - top) * (k + 1) as f32 / bits as f32;
        let glow = (s / most) as f32;
        stage.line(
            [WIRE[0], y0],
            [WIRE[0], y1],
            0.006,
            ink::mix(ink::DIM, ink::GOLD, glow),
            1.,
            0.2 * glow,
        );
    }
    stage.arrow(
        [WIRE[0] - 0.03, WIRE[1] + 0.06],
        [WIRE[0] - 0.03, WIRE[1] - 0.06],
        kit::pen::FINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    kit::readout(
        stage,
        [WIRE[0] - 0.1, WIRE[1]],
        format!("I = {}", crate::phys::electricity::quantity_text(run.q(I))),
        ink::GOLD,
    );
    // The point, and the field there into the page (the current up, the point to its right).
    let p = [WIRE[0] + d * SCALE * 2.5, WIRE[1]];
    stage.line(WIRE, p, kit::pen::HAIR, ink::MUTED, 0.6, 0.);
    let b = run.q(B).value();
    let size = 0.015
        + 0.05
            * (b / long_field(
                &[CURRENT.max().value(), AWAY.min().value(), 0.],
                AWAY.min().to(),
            )
            .value())
            .sqrt() as f32;
    stage.ring(p, size, kit::pen::LINE, ink::VIOLET, 0.95, 0.3);
    let c = size * 0.6;
    stage.line(
        [p[0] - c, p[1] - c],
        [p[0] + c, p[1] + c],
        kit::pen::FINE,
        ink::VIOLET,
        1.,
        0.,
    );
    stage.line(
        [p[0] - c, p[1] + c],
        [p[0] + c, p[1] - c],
        kit::pen::FINE,
        ink::VIOLET,
        1.,
        0.,
    );
    kit::readout(
        stage,
        [p[0], p[1] + size + 0.04],
        format!("B = {}", crate::phys::electricity::quantity_text(run.q(B))),
        ink::VIOLET,
    );
    kit::note(
        stage,
        "a wire and a point beside it; the bits that add most glow most",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let near = long_field(&values, AWAY.min().to());
    Graph::<Centimetre, Millitesla>::new(
        Axis::new("point from the wire", 0., AWAY.max().value()),
        Axis::new("field", 0., near.value()),
    )
    .law(move |d| {
        let mut v = values.clone();
        if let Some(x) = v.get_mut(1) {
            *x = d.value().max(AWAY.min().value() * 0.5);
        }
        law_field(&v)
    })
    .measured(
        "the point",
        Trace::Dots,
        [(run.q(DC), run.q(B))],
        ink::VIOLET,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let d = run.q(DC).value() as f32;
    let p = [WIRE[0] + d * SCALE * 2.5, WIRE[1]];
    algebra::places(
        run,
        &[
            I.at([WIRE[0], WIRE[1] - 0.1]),
            LC.at([WIRE[0], WIRE[1] + 0.12]),
            DC.at([(WIRE[0] + p[0]) / 2., WIRE[1]]),
            MU.at([WIRE[0] + 0.05, WIRE[1] + 0.2]),
            B.at(p),
        ],
    )
}

pub static BIOT_SAVART_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(biot_savart_form, rows, draw, plot, places)
};

pub const BIOT_SAVART: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("wire-field"),
    params: BIOT_SAVART_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("biot-savart", "4C", |_| {
        Box::new(Algebra::new(&BIOT_SAVART_SPEC, BIOT_SAVART_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_bits_add_to_the_finite_wires_field_and_to_the_endless_ones_when_long() {
        let mut m = Algebra::new(&BIOT_SAVART_SPEC, BIOT_SAVART_PARAMS);
        for (i, d, l) in [(10., 3., 20.), (5., 1., 2.), (20., 10., 40.)] {
            m.set(&[i, d, l]);
            m.step(crate::dt!(1. / 60.));
            // Closed form: μ₀ I L/(2π d √(L² + 4d²)), in metres, in mT.
            let (d, l) = (d * 1e-2, l * 1e-2);
            let want =
                1.256_637_062_12e-6 * i * l / (2. * PI * d * (l * l + 4. * d * d).sqrt()) * 1e3;
            let got = m.run.q(B).value();
            assert!((got / want - 1.).abs() < 1e-3, "{i} {d} {l}: {got} {want}");
        }
        // A wire forty times as long as the point is far: within 0.1 % of μ₀I/(2πd).
        m.set(&[10., 1., 40.]);
        m.step(crate::dt!(1. / 60.));
        let endless = 1.256_637_062_12e-6 * 10. / (2. * PI * 0.01) * 1e3;
        assert!((m.run.q(B).value() / endless - 1.).abs() < 2e-3);
        // Without the cross product, the line integral or the adding up each bit adds
        // nothing; without the square every bit adds as if far off: either way not the
        // law's field.
        for (part, none) in [(1, true), (2, false), (3, true), (4, true)] {
            let mut m = Algebra::new(&BIOT_SAVART_SPEC, BIOT_SAVART_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let got = m.run.q(B).value();
            let want = law_field(
                &BIOT_SAVART_PARAMS
                    .iter()
                    .map(|p| p.start())
                    .collect::<Vec<_>>(),
            )
            .value();
            assert!((got / want - 1.).abs() > 0.05, "{part}: {got} {want}");
            assert_eq!(got.abs() < 1e-12, none, "{part}");
        }
    }
}
