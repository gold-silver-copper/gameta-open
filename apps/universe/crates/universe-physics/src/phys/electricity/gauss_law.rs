//! The flux of a charge's field through a sphere round it, made of its formulas: the field
//! across each ring of the sphere, Eₙ = k·Q·(R − a·cos θ)/(R² − 2aR·cos θ + a²)^{3/2}, added
//! over the whole surface, Φ = 2πR²∫₀^π Eₙ sin θ dθ. Wherever the charge is inside, the flux
//! is Q/ε₀; outside, what goes in comes out.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::linear::toward;
use crate::math::vector_calculus::{divergence_at, flux_through, outward_flux};
use crate::phys::constants::PERMITTIVITY;
use crate::phys::electricity::field_at;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge", -20., 20., 10.));
const OFF: Slider<Centimetre> = Slider::new(1, Range::new("charge from the middle", 0., 3.5, 1.));

pub const GAUSS_LAW_PARAMS: &[Param] = &[CHARGE.param, OFF.param];

/// The sphere's radius; how wide the divergence theorem's check spreads the charge, and the
/// pieces it adds the divergence over along each of r, θ and φ.
const RADIUS: Q<Centimetre> = Q::new(2.);
const SPREAD: Q<Centimetre> = Q::new(0.6);
const SCAN: usize = 16;

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("Q in nC");
const QC: Letter<Coulomb> = Letter::new("Q");
const A: Letter<Centimetre> = Letter::new("a");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const QE: Letter<VoltMetre> = Letter::new("Q/ε₀");
const R: Letter<Metre> = Letter::new("R");
const EN: Letter<VoltPerMetre> = Letter::new("E_n");
const RING: Letter<VoltMetre> = Letter::new("dΦ/dθ");
const FLUX: Letter<VoltMetre> = Letter::new("Φ");

type Qd = <Coulomb as Unit>::D;
type Pd = <FaradPerMetre as Unit>::D;

/// Gauss's law: the flux out of a closed surface is the charge inside it over ε₀.
fn enclosed<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, Qd>,
    eps: N<'b, Pd>,
) -> N<'b, <VoltMetre as Unit>::D> {
    b.name::<VoltMetre>(q / eps, QE.name)
}

/// Gauss's law, as a part of another lens's form: the even field E = Q/(ε₀·A) through a
/// closed surface (or the face of one) of area `area` that the field crosses evenly, with
/// the charge `q` inside, marked there as this lens.
pub fn field_through<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, Qd>,
    eps: N<'b, Pd>,
    area: N<'b, <SquareMetre as Unit>::D>,
) -> N<'b, <VoltPerMetre as Unit>::D> {
    b.entry("gauss-law", || {
        let e = enclosed(b, q, eps) / area;
        b.mark(e, "Gauss's law", 0., Some("gauss-law"));
        e
    })
}

static LAW: crate::law::Law = crate::law::Law::new("gauss-law");

/// Gauss's law, as a law called: the charge inside a closed surface the field's flux `flux`
/// comes out of, ε₀·Φ.
pub fn charge_within(flux: Q<VoltMetre>) -> Q<Coulomb> {
    LAW.gives((PERMITTIVITY * flux).to())
}

/// [`field_through`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    field_through(
        &b,
        b.constant_as(1e-9, QC),
        b.constant_as(PERMITTIVITY.value(), EPS),
        b.constant::<SquareMetre>(0.01, "A"),
    );
    b.finish()
}

/// The sphere's point at θ, R·(cos θ, sin θ), and the charge's field there (its arrow by the
/// field's own law); the ring's flux, the field through its area 2π·(R·sin θ)·R facing out
/// along the normal (cos θ, sin θ), and Φ its integral over θ; Gauss's Q/ε₀ beside it.
pub fn gauss_law_form() -> Form {
    let b = Build::<Second>::new();
    let nano = b.convert(1e-9);
    let q = b.named(b.scaled(b.slider(CHARGE, QN), &[nano]), QC);
    let centi = b.convert(1e-2);
    let a = b.scaled(b.slider(OFF, A), &[centi]);
    let r = b.constant_as(RADIUS.to::<Metre>().value(), R);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    enclosed(&b, q, eps);
    let th = b.axis::<Radian>(0);
    // The point of the sphere at θ, and the outward normal there: one arrow's part.
    let at = toward(&b, r, th);
    let normal = toward(&b, b.number(1.), th);
    let [px, py] = at.xs;
    for n in normal.xs {
        b.join(n, px);
    }
    let [ex, ey] = field_at(&b, q, px - a, py).xs;
    // The ring at θ: round it 2π times its height R·sin θ, across it R·dθ, facing out along
    // the normal; the field's flux through it.
    let turn = b.number(std::f64::consts::TAU);
    let wide = b.mul3(turn, py, r);
    let [nx, ny] = normal.xs;
    let ring = flux_through(
        &b,
        Vector::new(&b, [ex, ey, b.zero()]),
        Vector::new(&b, [b.mul(nx, wide), b.mul(ny, wide), b.zero()]),
    );
    let ring = b.named(ring, RING);
    // The field's part along the normal: the ring's flux for each square metre of it.
    b.named(ring / wide, EN);
    let lo = b.constant::<Radian>(0., "0");
    let hi = b.constant::<Radian>(std::f64::consts::PI, "π");
    b.hush(lo);
    b.hush(hi);
    let flux = b.named(area_under(&b, ring, th, lo, hi), FLUX);
    b.root(flux);
    b.finish()
}

/// Whether the charge set is inside the sphere (and its spread ball, for the theorem's check).
fn inside(values: &[f64]) -> bool {
    OFF.read(values) + SPREAD < RADIUS
}

/// The law: Q/ε₀ when the charge is inside.
fn law_flux(values: &[f64]) -> Q<VoltMetre> {
    (CHARGE.read(values).to::<Coulomb>() / PERMITTIVITY).to()
}

/// The charge spread over a small ball round where it sits, `SPREAD` across, densest at
/// its middle (ρ ∝ (1 − r²/s²)²): its field at `p` (m), the share of it within r over r².
fn spread_field(values: &[f64], p: [f64; 3]) -> [f64; 3] {
    let q = CHARGE.read(values).to::<Coulomb>().value();
    let a = OFF.read(values).to::<Metre>().value();
    let s = SPREAD.to::<Metre>().value();
    let d = [p[0] - a, p[1], p[2]];
    let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
    let x = r / s;
    let within = if x < 1. {
        (35. * x.powi(3) - 42. * x.powi(5) + 15. * x.powi(7)) / 8.
    } else {
        1.
    };
    let e = crate::phys::constants::COULOMB.value() * q * within / (r * r * r);
    d.map(|c| e * c)
}

/// The spread charge's density over ε₀ at `p`: ρ/ε₀, ρ = Q·105/(32π·s³)·(1 − r²/s²)²
/// within s of where it sits.
fn density_over_eps(values: &[f64], p: [f64; 3]) -> f64 {
    let q = CHARGE.read(values).to::<Coulomb>().value();
    let a = OFF.read(values).to::<Metre>().value();
    let s = SPREAD.to::<Metre>().value();
    let x2 = ((p[0] - a).powi(2) + p[1] * p[1] + p[2] * p[2]) / (s * s);
    let shape = if x2 < 1. { (1. - x2).powi(2) } else { 0. };
    q * 105. / (32. * std::f64::consts::PI * s.powi(3)) * shape / PERMITTIVITY.value()
}

/// The field's divergence at the spread charge's middle (divergence's own law) over the
/// density there over ε₀.
fn ratio_at_middle(values: &[f64]) -> f64 {
    let at = [OFF.read(values).to::<Metre>().value(), 0., 0.];
    divergence_at(|x| spread_field(values, x), at) / density_over_eps(values, at)
}

/// One: the unit a share is read in.
const ONE: Q<Pure> = Q::new(1.);

/// What the divergence theorem finds on this run: the flux out of the sphere as the field's
/// divergence, the spread charge's density over ε₀, added through the ball.
fn promised(run: &Run) -> Option<Q<VoltMetre>> {
    let values = run.params.clone();
    let radius = RADIUS.to::<Metre>().value();
    outward_flux(|p| density_over_eps(&values, p), [0.; 3], radius, SCAN).map(Q::new)
}

fn rows(run: &Run) -> Vec<Observable> {
    let flux = Row::new("flux through the sphere", run.q(FLUX));
    let found = match promised(run) {
        Some(v) => {
            let row = Row::new("∭∇·E dV, the divergence theorem's", v).checks("divergence-theorem");
            if inside(&run.params) {
                row.against(run.q(FLUX))
            } else {
                row
            }
            .row()
        }
        None => Row::new(
            "the divergence theorem finds nothing",
            Q::<VoltMetre>::new(0.),
        )
        .row(),
    };
    vec![
        if inside(&run.params) {
            flux.against(law_flux(&run.params))
        } else {
            flux
        }
        .row(),
        found,
        // The field's divergence at the spread charge's middle, by its own law, over the
        // density there over ε₀ (Gauss's law at a point): one.
        Row::new(
            "∇·E at the charge, of ρ/ε₀",
            ONE * ratio_at_middle(&run.params),
        )
        .against(ONE)
        .row(),
        Row::new("Q/ε₀", run.q(QE)).row(),
        Row::new("charge from the middle", run.q(A)).row(),
    ]
}

/// The sphere's middle on the stage, and stage units a metre.
const MIDDLE: [f32; 2] = [0.62, 0.52];
const SCALE: f32 = 18.;

fn draw(run: &Run, stage: &mut Stage) {
    let q = run.q(QN).value();
    let a = run.q(A).to::<Metre>().value() as f32;
    let r = RADIUS.to::<Metre>().value() as f32 * SCALE;
    let at = [MIDDLE[0] + a * SCALE, MIDDLE[1]];
    if q != 0. {
        kit::FieldLines {
            charges: vec![(at, q)],
            per: 16,
            color: ink::mix(ink::VIOLET, ink::COOL, 0.4),
            arrows: false,
        }
        .draw(stage);
    }
    kit::wash(
        stage,
        [MIDDLE[0] - r, MIDDLE[1] - r],
        [MIDDLE[0] + r, MIDDLE[1] + r],
        ink::GREEN,
        0.0,
    );
    stage.ring(MIDDLE, r, kit::pen::LINE, ink::GREEN, 0.8, 0.2);
    // Across each ring of the sphere, the field's part along the normal, as the form has it:
    // green going out, red coming in, to one scale.
    let Some(en) = run.form.named(EN.name) else {
        return;
    };
    let vals: Vec<(f32, f64)> = (0..36)
        .map(|i| {
            let th = std::f64::consts::PI * (f64::from(i) + 0.5) / 36. * 2.;
            let side = if th > std::f64::consts::PI { -1f32 } else { 1. };
            let theta = if th > std::f64::consts::PI {
                std::f64::consts::TAU - th
            } else {
                th
            };
            (side * theta as f32, run.value_at(en, [theta, 0., 0.]))
        })
        .collect();
    let top = vals.iter().map(|v| v.1.abs()).fold(1e-12, f64::max);
    for (th, e) in vals {
        let n = [th.cos(), -th.sin()];
        let p = [MIDDLE[0] + n[0] * r, MIDDLE[1] + n[1] * r];
        let len = (e / top) as f32 * 0.07;
        let c = if e >= 0. { ink::GREEN } else { ink::HOT };
        stage.arrow(
            p,
            [p[0] + n[0] * len, p[1] + n[1] * len],
            kit::pen::FINE,
            c,
            0.9,
            0.3,
        );
    }
    let c = if q >= 0. { ink::HOT } else { ink::COOL };
    kit::ball(stage, at, 0.022, c, 0.4);
    if q != 0. {
        kit::sign(stage, at, 0.016, q > 0., ink::INK);
    }
    kit::readout(
        stage,
        [1.3, 0.3],
        format!("Φ = {}", super::quantity_text(run.q(FLUX))),
        ink::GREEN,
    );
    kit::note(
        stage,
        "a sphere round a charge; arrows: the field across it, out (green) or in (red)",
    );
}

fn plot(run: &Run) -> Plot {
    // The flux against where the charge is: Q/ε₀ inside, none outside; and the form's now.
    let values = run.params.clone();
    let full = law_flux(&values).value().abs().max(1e-9);
    Graph::<Centimetre, VoltMetre>::new(
        Axis::new("charge from the middle", 0., 3.5),
        Axis::new("flux", -full * 1.2, full * 1.2),
    )
    .law(move |a| {
        if a < RADIUS {
            law_flux(&values)
        } else {
            Q::new(0.)
        }
    })
    .measured("now", Trace::Dots, [(run.q(A), run.q(FLUX))], ink::GREEN)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.q(A).to::<Metre>().value() as f32;
    let r = RADIUS.to::<Metre>().value() as f32 * SCALE;
    let at = [MIDDLE[0] + a * SCALE, MIDDLE[1]];
    algebra::places(
        run,
        &[
            QC.at([at[0] + 0.04, at[1]]),
            R.at([MIDDLE[0] + r * 0.5, MIDDLE[1] + 0.02]),
            EN.at([MIDDLE[0] + r * 0.72, MIDDLE[1] - r * 0.72]),
            RING.at([MIDDLE[0] - r * 0.72, MIDDLE[1] - r * 0.72]),
            FLUX.at([1.3, 0.3]),
            QE.at([MIDDLE[0], MIDDLE[1] + r + 0.06]),
        ],
    )
}

pub static GAUSS_LAW_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(gauss_law_form, rows, draw, plot, places)
};

pub const GAUSS_LAW: crate::Lens = crate::Lens {
    scale: Some(-2),
    params: GAUSS_LAW_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("gauss-law", "4C", |_| {
        Box::new(Algebra::new(&GAUSS_LAW_SPEC, GAUSS_LAW_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_flux_is_q_over_epsilon_inside_wherever_the_charge_and_none_outside() {
        let mut m = Algebra::new(&GAUSS_LAW_SPEC, GAUSS_LAW_PARAMS);
        // Closed form: Q/ε₀ = 10 nC / 8.854 187 8128 pF/m.
        let want = 10e-9 / 8.854_187_812_8e-12;
        for a in [0., 0.5, 1., 1.5] {
            m.set(&[10., a]);
            m.step(crate::dt!(1. / 60.));
            let flux = m.run.q(FLUX).value();
            assert!((flux / want - 1.).abs() < 1e-3, "{a}: {flux} {want}");
        }
        for a in [2.5, 3.5] {
            m.set(&[10., a]);
            m.step(crate::dt!(1. / 60.));
            let flux = m.run.q(FLUX).value();
            assert!(flux.abs() < 1e-3 * want, "{a}: {flux}");
        }
        // Without the field, or without adding it over the surface, no flux.
        for part in [1, 3] {
            let mut m = Algebra::new(&GAUSS_LAW_SPEC, GAUSS_LAW_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!(m.run.q(FLUX).value().abs() < 1e-9 * want);
        }
    }
}
