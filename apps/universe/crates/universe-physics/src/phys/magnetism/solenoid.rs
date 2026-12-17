//! A solenoid, made of its formulas: n turns a metre wound along a length L, each stretch ds
//! of it a loop carrying n·I·ds; on the axis at z each loop adds dB = μ₀·n·I·R²·ds/(2·((z −
//! s)² + R²)^{3/2}) (Biot–Savart, for a loop), and the coil's field there is their sum along
//! it. A probe moves along the axis; inside a long coil the field is μ₀·n·I, as Ampère's law
//! round a rectangle through it gives.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::vector_calculus::line_integral_of;
use crate::phys::constants::PERMEABILITY;
use crate::phys::magnetism::{field_round, ring_field};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("current", 0.5, 5., 2.));
const TURNS: Slider<PerCentimetre> = Slider::new(1, Range::new("turns a centimetre", 2., 20., 10.));
const LENGTH: Slider<Centimetre> = Slider::new(2, Range::new("coil's length", 4., 30., 16.));

pub const SOLENOID_PARAMS: &[Param] = &[CURRENT.param, TURNS.param, LENGTH.param];

/// The coil's radius, and the time the probe takes along the axis and back.
const RADIUS: Q<Centimetre> = Q::new(2.);
const SWEEP: Q<Second> = Q::new(10.);

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
const N: Letter<PerCentimetre> = Letter::new("n");
const LC: Letter<Centimetre> = Letter::new("L");
const R: Letter<Metre> = Letter::new("R");
const MU: Letter<HenryPerMetre> = Letter::new("μ_0");
const Z: Letter<Centimetre> = Letter::new("z");
const B: Letter<Millitesla> = Letter::new("B");
const SUM: Letter<Tesla> = Letter::new("∫dB");
const ENDLESS: Letter<Millitesla> = Letter::new("μ₀nI");
const AMPERE: Q<Ampere> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);

/// The probe swinging along the axis, z = ∫ v dt from the middle, v = ∫ −ω²·z dt from 0.6·L·ω
/// (so z = 0.6·L·sin ωt), and B(z) = ∫ μ₀·n·I·R²/(2((z − s)² + R²)^{3/2}) ds over −L/2..L/2,
/// each ring's field Biot–Savart's.
pub fn solenoid_form() -> Form {
    let b = Build::<Second>::new();
    let i = b.slider(CURRENT, I);
    let per_cm = b.convert(1e2);
    let n = b.scaled(b.slider(TURNS, N), &[per_cm]);
    let centi = b.convert(1e-2);
    let length = b.scaled(b.slider(LENGTH, LC), &[centi]);
    let r = b.constant_as(RADIUS.to::<Metre>().value(), R);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let rate = b.constant::<RadianPerSecond>(TAU / SWEEP.value(), "ω");
    b.hush(rate);
    let z = b.integral::<Metre>(None);
    let v = b.integral::<MetrePerSecond>(Some(b.mul3(b.number(0.6), length, rate)));
    b.feed(z, v);
    let w2 = b.constant::<PerSecondSquared>((TAU / SWEEP.value()).powi(2), "ω²");
    b.hush(w2);
    b.feed(v, -b.mul(w2, z));
    let centi = b.convert(1e2);
    b.named(b.scaled(z, &[centi]), Z);
    let u = b.axis::<Pure>(0);
    let s = b.mul(u, length);
    // Each stretch ds = L·du of the coil, at its share u of the length from the middle, a
    // ring carrying n·I·L·du: its field on the axis (Biot–Savart's).
    let loop_field = ring_field(&b, mu, b.mul3(n, i, length), r, z - s);
    let hi = b.constant::<Pure>(0.5, "½");
    let lo = b.constant::<Pure>(-0.5, "−½");
    b.hush(hi);
    b.hush(lo);
    let field = b.named(area_under(&b, loop_field, u, lo, hi), SUM);
    let milli = b.convert(1e3);
    b.named(b.scaled(field, &[milli]), B);
    let milli = b.convert(1e3);
    b.named(b.scaled(coil(&b, mu, n, i), &[milli]), ENDLESS);
    b.root(field);
    b.finish()
}

/// The law's field on the axis at `z`: μ₀nI/2 · ((L/2 − z)/√((L/2 − z)² + R²) + (L/2 +
/// z)/√((L/2 + z)² + R²)).
fn law_field(values: &[f64], z: Q<Centimetre>) -> Q<Millitesla> {
    let n = TURNS.read(values).to::<PerMetre>();
    let i = CURRENT.read(values);
    let half = LENGTH.read(values).to::<Metre>().value() / 2.;
    let (z, r) = (z.to::<Metre>().value(), RADIUS.to::<Metre>().value());
    let side = |u: f64| u / (u * u + r * r).sqrt();
    ((PERMEABILITY * n * i) * (0.5 * (side(half - z) + side(half + z)))).to()
}

/// The endless coil's: μ₀·n·I.
fn endless(values: &[f64]) -> Q<Millitesla> {
    (PERMEABILITY * TURNS.read(values).to::<PerMetre>() * CURRENT.read(values)).to()
}

type Td = <Tesla as Unit>::D;

/// An endless coil's field inside it, μ₀·n·I: its turns `n` a metre carrying `i`.
fn coil<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, <HenryPerMetre as Unit>::D>,
    n: N<'b, <PerMetre as Unit>::D>,
    i: N<'b, <Ampere as Unit>::D>,
) -> N<'b, Td> {
    b.mul3(mu, n, i)
}

/// The solenoid's own law, as a part of another lens's form: the field μ₀·n·I inside a long
/// coil of `n` turns a metre carrying `i` (none outside), marked there as this lens.
pub fn coil_field<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, <HenryPerMetre as Unit>::D>,
    n: N<'b, <PerMetre as Unit>::D>,
    i: N<'b, <Ampere as Unit>::D>,
) -> N<'b, Td> {
    b.entry("solenoid", || {
        let f = coil(b, mu, n, i);
        b.mark(f, "the coil's field inside", 0., Some("solenoid"));
        f
    })
}

/// [`coil_field`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    coil_field(
        &b,
        b.constant_as(PERMEABILITY.value(), MU),
        b.constant::<PerMetre>(1000., "n"),
        b.constant_as(1., I),
    );
    b.finish()
}

/// The rectangle Ampère's law goes round: through the coil's middle, this long along the
/// axis, out past the windings where the field is all but none.
const LEG: Q<Centimetre> = Q::new(4.);

fn rows(run: &Run) -> Vec<Observable> {
    let leg = LEG.to::<Metre>();
    let through: Q<Ampere> =
        (TURNS.read(&run.params).to::<PerMetre>() * leg * CURRENT.read(&run.params)).to();
    // Round the rectangle, its leg along the axis the coil's field there (the line integral's
    // own law; the legs outside add nothing), over μ₀.
    let params = run.params.clone();
    let half = leg.value() / 2.;
    let round = line_integral_of(
        |p: [f64; 2]| {
            [
                law_field(&params, (METRE * p[0]).to())
                    .to::<Tesla>()
                    .value(),
                0.,
            ]
        },
        |u| [-half + u * leg.value(), 0.],
        0.,
        1.,
        32,
    ) / PERMEABILITY.value();
    vec![
        Row::new("magnetic field at the probe", run.q(B))
            .against(law_field(&run.params, run.q(Z)))
            .row(),
        Row::new("were it endless, μ₀nI", run.q(ENDLESS)).row(),
        Row::new(
            "were it endless, by Ampère",
            field_round(through, leg).to::<Millitesla>(),
        )
        .against(endless(&run.params))
        .row(),
        Row::new("round a rectangle through it, over μ₀", AMPERE * round)
            .against(through)
            .row(),
        Row::new("probe from the middle", run.q(Z)).row(),
    ]
}

/// The coil's middle on the stage, and stage units a centimetre.
const MIDDLE: [f32; 2] = [0.75, 0.5];
const SCALE: f32 = 0.035;

fn draw(run: &Run, stage: &mut Stage) {
    let half = run.q(LC).value() as f32 / 2. * SCALE;
    let r = RADIUS.value() as f32 * SCALE;
    let turns = (run.q(N).value() * run.q(LC).value()) as usize;
    let drawn = turns.clamp(1, 120);
    // The windings, side on, as many as there are (up to 120).
    for k in 0..drawn {
        let x = MIDDLE[0] - half + 2. * half * (k as f32 + 0.5) / drawn as f32;
        stage.line(
            [x - 0.004, MIDDLE[1] - r],
            [x + 0.004, MIDDLE[1] + r],
            kit::pen::FINE,
            kit::shade(ink::GOLD, 0.3),
            0.9,
            0.,
        );
    }
    kit::glow_path(
        stage,
        &[
            [MIDDLE[0] - half, MIDDLE[1] - r],
            [MIDDLE[0] + half, MIDDLE[1] - r],
        ],
        kit::pen::FINE,
        ink::GOLD,
        0.3 + 0.1 * run.q(I).value() as f32,
    );
    // The field along the axis, as long arrows inside, as the law of the loops gives it.
    stage.arrow(
        [MIDDLE[0] - half - 0.1, MIDDLE[1]],
        [MIDDLE[0] + half + 0.1, MIDDLE[1]],
        kit::pen::HAIR,
        ink::VIOLET,
        0.6,
        0.,
    );
    // The probe where the form has it.
    let z = run.q(Z).value() as f32 * SCALE;
    let p = [MIDDLE[0] + z, MIDDLE[1]];
    stage.ring(p, 0.015, kit::pen::LINE, ink::VIOLET, 1., 0.3);
    kit::readout(
        stage,
        [p[0], MIDDLE[1] + r + 0.06],
        format!("B = {}", crate::phys::electricity::quantity_text(run.q(B))),
        ink::VIOLET,
    );
    kit::note(
        stage,
        format!(
            "{turns} turns of wire, R = {}; a probe along the axis",
            crate::phys::electricity::quantity_text(RADIUS)
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let reach = LENGTH.max().value() * 0.6;
    let top = endless(&values).value() * 1.2;
    Graph::<Centimetre, Millitesla>::new(
        Axis::new("along the axis", -reach, reach),
        Axis::new("field", 0., top),
    )
    .law(move |z| law_field(&values, z))
    .measured(
        "the probe",
        Trace::Dots,
        [(run.q(Z), run.q(B))],
        ink::VIOLET,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let half = run.q(LC).value() as f32 / 2. * SCALE;
    let r = RADIUS.value() as f32 * SCALE;
    let z = run.q(Z).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            I.at([MIDDLE[0] - half, MIDDLE[1] - r]),
            N.at([MIDDLE[0] - half * 0.5, MIDDLE[1] + r]),
            LC.at([MIDDLE[0] + half * 0.5, MIDDLE[1] + r]),
            R.at([MIDDLE[0] + half, MIDDLE[1] - r * 0.5]),
            MU.at([MIDDLE[0], MIDDLE[1] - r - 0.04]),
            Z.at([MIDDLE[0] + z * 0.5, MIDDLE[1] + 0.02]),
            B.at([MIDDLE[0] + z, MIDDLE[1]]),
        ],
    )
}

/// The small step that moves the probe, where it is.
fn spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let z = run.q(Z).value() as f32 * SCALE;
    vec![Some([MIDDLE[0] + z, MIDDLE[1]])]
}

pub static SOLENOID_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    spots,
    ..Spec::new(solenoid_form, rows, draw, plot, places)
};

pub const SOLENOID: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("solenoid-field"),
    params: SOLENOID_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("solenoid", "4C", |_| {
        Box::new(Algebra::new(&SOLENOID_SPEC, SOLENOID_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_loops_add_to_the_coils_field_and_to_mu_n_i_inside_a_long_one() {
        let mut m = Algebra::new(&SOLENOID_SPEC, SOLENOID_PARAMS);
        m.set(&[2., 10., 16.]);
        for _ in 0..300 {
            m.step(crate::dt!(1. / 60.));
            // Closed form at the probe's z (in metres): μ₀nI/2 (u₋/√(u₋² + R²) + u₊/√(u₊² + R²)).
            let z = m.run.q(Z).value() * 1e-2;
            let side = |u: f64| u / (u * u + 4e-4).sqrt();
            let want =
                1.256_637_062_12e-6 * 1000. * 2. / 2. * (side(0.08 - z) + side(0.08 + z)) * 1e3;
            let got = m.run.q(B).value();
            assert!((got / want - 1.).abs() < 1e-3, "{z}: {got} {want}");
        }
        // A coil fifteen times as long as wide: in the middle within 1 % of μ₀nI.
        m.set(&[2., 10., 30.]);
        let mut m = Algebra::new(&SOLENOID_SPEC, SOLENOID_PARAMS);
        m.set(&[2., 10., 30.]);
        m.step(crate::dt!(1e-6));
        let endless = 1.256_637_062_12e-6 * 1000. * 2. * 1e3;
        assert!(
            (m.run.q(B).value() / endless - 1.).abs() < 0.01,
            "{}",
            m.run.q(B).value()
        );
        // Without each ring's field, or without adding them, nothing.
        for part in [0, 1] {
            let mut m = Algebra::new(&SOLENOID_SPEC, SOLENOID_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!(m.run.q(B).value().abs() < 1e-12, "{part}");
        }
    }
}
