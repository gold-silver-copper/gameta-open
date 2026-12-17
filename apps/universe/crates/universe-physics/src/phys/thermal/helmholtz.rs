//! Free energy, made of its formulas: a mole of two-level units, a share p of them raised by
//! ε. Their energy is U = p·ε, their entropy (the ways to choose which are raised)
//! S = −R·(p·ln p + (1 − p)·ln(1 − p)), and the free energy F = U − T·S. At a temperature the
//! units settle where F is least, ∂F/∂p = 0: p = 1/(1 + e^(ε/RT)), the Boltzmann share, and
//! there F = −RT·ln Z with Z = 1 + e^(−ε/RT).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::least_on;
use crate::math::functions::ln_of;
use crate::math::vector_calculus::partial_of;
use crate::phys::constants::GAS;
use crate::phys::thermal::partition_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 100., 1000., 400.).sym("T"));
const GAP: Slider<KilojoulePerMole> = Slider::new(1, Range::new("the step up", 1., 10., 4.));

pub const HELMHOLTZ_PARAMS: &[Param] = &[TEMPERATURE.param, GAP.param];

/// How near the ends of the shares the search goes; the units drawn.
const EDGE: f64 = 1e-12;
/// Where F's slope is read, a share raised, and half the chord across it.
const QUARTER: f64 = 0.25;
const CHORD: f64 = 1e-4;
const UNITS: usize = 40;

/// The letters of the form, each with the unit it is read in.
const T: Letter<Kelvin> = Letter::new("T");
const EPS: Letter<KilojoulePerMole> = Letter::new("ε");
const R: Letter<JoulePerMoleKelvin> = Letter::new("R");
const U: Letter<KilojoulePerMole> = Letter::new("U");
const S: Letter<JoulePerMoleKelvin> = Letter::new("S");
const TS: Letter<KilojoulePerMole> = Letter::new("T·S");
const F: Letter<KilojoulePerMole> = Letter::new("F");
const SLOPE: Letter<KilojoulePerMole> = Letter::new("∂F/∂p");
const LEAST: Letter<Pure> = Letter::new("p where F is least");
const Z: Letter<Pure> = Letter::new("Z");
const FZ: Letter<KilojoulePerMole> = Letter::new("−RT·ln Z");

static LAW: Law = Law::new("helmholtz");

/// Helmholtz's free energy, as a law called: F = U − T·S of energy `u` and entropy `s` at `t`.
pub fn free_energy_of(
    u: Q<KilojoulePerMole>,
    t: Q<Kelvin>,
    s: Q<JoulePerMoleKelvin>,
) -> Q<KilojoulePerMole> {
    LAW.gives(u - (t * s).to())
}

/// The share raised at `t` for a step `eps`: 1/(1 + e^(ε/RT)).
pub fn raised_share(eps: Q<KilojoulePerMole>, t: Q<Kelvin>) -> Q<Pure> {
    let x = (eps / (GAS * t)).to::<Pure>().value();
    Q::from_si(1. / (1. + x.exp()))
}

/// The free energy of the units at `t`: −RT·ln(1 + e^(−ε/RT)).
pub fn free_energy(eps: Q<KilojoulePerMole>, t: Q<Kelvin>) -> Q<KilojoulePerMole> {
    let x = (eps / (GAS * t)).to::<Pure>().value();
    (GAS * t * -(-x).exp().ln_1p()).to()
}

/// U = p·ε, S = −R(p ln p + (1 − p) ln(1 − p)), F = U − T·S, its least by ∂F/∂p = 0;
/// −RT·ln Z with Z = 1 + e^(−ε/RT).
pub fn helmholtz_form() -> Form {
    let b = Build::<Second>::new();
    let t = b.slider(TEMPERATURE, T);
    let eps = b.slider(GAP, EPS);
    let r = b.constant_as(GAS.value(), R);
    let p = b.axis::<Pure>(0);
    let u = b.named(b.mul(p, eps), U);
    let one = b.number(1.);
    let edge = b.number(EDGE);
    let q = one - p;
    // The ways counted through the logarithm's own law: taken away, there is no entropy.
    let (lp, lq) = (ln_of(&b, b.sum(&[p, edge])), ln_of(&b, b.sum(&[q, edge])));
    b.join(lq, lp);
    let ways = b.sum(&[b.mul(p, lp), b.mul(q, lq)]);
    let s = b.named(-b.mul(r, ways), S);
    // J/mol as kJ/mol.
    let ts = b.named(b.mul(b.mul(t, s), b.convert(1e-3)), TS);
    let f = b.named(u - ts, F);
    let slope = b.named(partial_of(&b, f, p), SLOPE);
    let lo = b.number(EDGE);
    let hi = b.number(1. - EDGE);
    let least = b.named(b.bisect(slope, p, lo, hi, None), LEAST);
    // kJ/mol over J/mol: the step over RT, a pure number (R again, apart from the entropy's).
    let r_z = b.constant::<JoulePerMoleKelvin>(GAS.value(), "R ");
    b.hush(r_z);
    // Two levels, 0 and ε a mole, at RT a mole: the partition function's own, 1 + e^(−ε/RT).
    let rt = b.mul(r_z, t);
    let z = b.named(
        partition_of(&b, b.mul(eps, b.convert(1e3)), rt, b.number(2.)),
        Z,
    );
    let lz = ln_of(&b, z);
    b.join(lz, lp);
    b.named(-b.mul(b.mul(rt, lz), b.convert(1e-3)), FZ);
    b.root(least);
    b.finish()
}

/// The free energy at the share `p`, kJ/mol.
fn free_at(run: &Run, p: f64) -> f64 {
    run.form
        .named(F.name)
        .map_or(0., |i| run.value_at(i, [p, 0., 0.]))
}

/// The same, as a quantity (the form's F node is read in kJ/mol, a thousand J/mol).
fn free_energy_at(run: &Run, p: f64) -> Q<KilojoulePerMole> {
    Q::from_si(free_at(run, p) * 1e3)
}

/// The sliders' values (the laws read them there, not from the form).
fn set(run: &Run) -> (Q<KilojoulePerMole>, Q<Kelvin>) {
    (run.slider(GAP), run.slider(TEMPERATURE))
}

/// The cards are read at the share where F is least.
fn after(run: &mut Run) {
    run.here = [run.q(LEAST).value(), 0., 0.];
}

fn rows(run: &Run) -> Vec<Observable> {
    let (eps, t) = set(run);
    let least = run.q(LEAST);
    vec![
        Row::new("share raised, where F is least", least)
            .against(raised_share(eps, t))
            .row(),
        Row::new("F at its least", free_energy_at(run, least.value()))
            .against(free_energy(eps, t))
            .row(),
        Row::new("−RT ln Z, from the cards", run.q(FZ))
            .against(free_energy(eps, t))
            .row(),
        // Where F is least, found by the extrema's own law over the form's F, against the
        // Boltzmann share.
        Row::new(
            "where F is least, by the extrema's law",
            // The law's number, a pure number (SI by construction).
            Q::<Pure>::from_si(least_on(|p| free_at(run, p), EDGE, 1. - EDGE, 64)),
        )
        .against(raised_share(eps, t))
        .row(),
        // F's slope a quarter raised, from the cards, against F's chord across it (the form's
        // F a little either side; kJ/mol, a thousand J/mol).
        Row::new(
            "∂F/∂p a quarter raised, from the cards",
            Q::<KilojoulePerMole>::from_si(run.value_of_x(SLOPE, QUARTER) * 1e3),
        )
        .against(Q::<KilojoulePerMole>::from_si(
            (free_at(run, QUARTER + CHORD) - free_at(run, QUARTER - CHORD)) / (2. * CHORD) * 1e3,
        ))
        .row(),
    ]
}

/// The units on the stage, and the bars of U, −T·S and F.
const ROW: (f32, f32, f32) = (0.12, 0.98, 0.3);
const BARS: (f32, f32) = (1.12, 0.62);

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            T.at([ROW.0, ROW.2 + 0.12]),
            EPS.at([ROW.0 + 0.1, ROW.2 - 0.06]),
            R.at([ROW.1, ROW.2 + 0.12]),
            U.at([BARS.0, BARS.1 - 0.2]),
            S.at([BARS.0 + 0.12, BARS.1 + 0.08]),
            TS.at([BARS.0 + 0.12, BARS.1 + 0.15]),
            F.at([BARS.0 + 0.24, BARS.1 + 0.1]),
            SLOPE.at([0.55, 0.82]),
            LEAST.at([0.55, ROW.2 + 0.12]),
            Z.at([1.4, 0.2]),
            FZ.at([1.4, 0.3]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Forty units in a row, each a low and a high level, as many raised as the share where F
    // is least; beside them, at that share, the bars of U, −T·S and F (kJ/mol, down is less).
    let p = run.q(LEAST).value().clamp(0., 1.);
    let raised = (p * UNITS as f64).round() as usize;
    let (x0, x1, y) = ROW;
    let w = (x1 - x0) / UNITS as f32;
    for i in 0..UNITS {
        let x = x0 + (i as f32 + 0.5) * w;
        for level in [y + 0.03, y - 0.03] {
            stage.line(
                [x - w * 0.35, level],
                [x + w * 0.35, level],
                kit::pen::HAIR,
                ink::DIM,
                0.9,
                0.,
            );
        }
        let up = i < raised;
        kit::ball(
            stage,
            [x, if up { y - 0.03 } else { y + 0.03 }],
            w * 0.25,
            if up { ink::GOLD } else { ink::COOL },
            if up { 0.4 } else { 0. },
        );
    }
    stage.tag(
        [x0, y - 0.08],
        format!("{raised} of {UNITS} raised, share {p}", p = crate::short(p)),
        ink::MUTED,
        Anchor::Start,
    );
    let u = run
        .form
        .named(U.name)
        .map_or(0., |i| run.value_at(i, [p, 0., 0.]));
    let ts = run
        .form
        .named(TS.name)
        .map_or(0., |i| run.value_at(i, [p, 0., 0.]));
    let f = free_at(run, p);
    let scale = 0.04f32;
    let (bx, base) = BARS;
    stage.line(
        [bx - 0.05, base],
        [bx + 0.36, base],
        kit::pen::HAIR,
        ink::DIM,
        1.,
        0.,
    );
    for (k, (v, c, name)) in [
        (u, ink::HOT, "U"),
        (-ts, ink::COOL, "−T·S"),
        (f, ink::GOLD, "F"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = bx + 0.12 * k as f32;
        let h = scale * v as f32;
        let (top, bottom) = if h > 0. {
            (base - h, base)
        } else {
            (base, base - h)
        };
        stage.rect([x - 0.035, top], [x + 0.035, bottom], 0., c, 0.85, 0.2);
        stage.tag([x, base + 0.24], name, c, Anchor::Middle);
        stage.tag([x, base + 0.28], crate::short(v), c, Anchor::Middle);
    }
}

fn plot(run: &Run) -> Plot {
    // F against the share raised, the least found, and −RT·ln Z.
    let (eps, t) = set(run);
    let fz = free_energy(eps, t);
    let n = 200;
    let curve: Vec<(Q<Pure>, Q<KilojoulePerMole>)> = (0..=n)
        .map(|i| {
            let p = i as f64 / n as f64;
            // The kernel's number is in SI by construction.
            (Q::from_si(p), free_energy_at(run, p))
        })
        .collect();
    let (lo, hi) = curve.iter().fold((fz.value(), 0f64), |(lo, hi), (_, f)| {
        (lo.min(f.value()), hi.max(f.value()))
    });
    let least = run.q(LEAST);
    Graph::<Pure, KilojoulePerMole>::new(
        Axis::new("share raised", 0., 1.),
        Axis::new(
            "free energy",
            lo - 0.1 * (hi - lo + 0.1),
            hi + 0.1 * (hi - lo + 0.1),
        ),
    )
    .measured("F", Trace::Line, curve, ink::GOLD)
    .measured(
        "least",
        Trace::Dots,
        [(least, free_energy_at(run, least.value()))],
        ink::HOT,
    )
    .level("−RT ln Z", fz)
    .done()
}

pub static HELMHOLTZ_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(helmholtz_form, rows, draw, plot, places)
};

pub const HELMHOLTZ: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("helmholtz-energy"),
    params: HELMHOLTZ_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("helmholtz", "5E", |_| {
        Box::new(Algebra::new(&HELMHOLTZ_SPEC, HELMHOLTZ_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&HELMHOLTZ_SPEC, HELMHOLTZ_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn f_is_least_at_the_boltzmann_share_and_there_minus_rt_ln_z() {
        for v in [[400., 4.], [100., 10.], [1000., 1.]] {
            let a = run(&v, None);
            // Closed forms: x = ε/RT, p = 1/(1 + eˣ), F = −RT ln(1 + e⁻ˣ), in kJ/mol.
            let rt = 8.314_462_618 * v[0] / 1000.;
            let x = v[1] / rt;
            let p = 1. / (1. + x.exp());
            let f = -rt * (1. + (-x).exp()).ln();
            let least = a.run.q(LEAST).value();
            assert!((least / p - 1.).abs() < 1e-5, "{v:?}: {least} {p}");
            assert!((free_at(&a.run, least) / f - 1.).abs() < 1e-5, "{v:?}");
            assert!((a.run.q(FZ).value() / f - 1.).abs() < 1e-9, "{v:?}");
            // Least: a step either way is more.
            for d in [-0.01, 0.01] {
                assert!(free_at(&a.run, (least + d).clamp(0., 1.)) > f);
            }
        }
    }

    #[test]
    fn without_the_entropy_the_search_or_z_a_row_breaks() {
        let v = [400., 4.];
        let whole = run(&v, None);
        for name in [
            "share raised, where F is least",
            "F at its least",
            "−RT ln Z, from the cards",
        ] {
            assert!(off(&whole, name) < 1e-6, "{name}");
        }
        // Marks in order: the logarithm (the entropy's ways, and ln Z), the slope (the partial
        // derivative), Z (the partition function). Without the ways counted F is U alone, p·ε.
        assert!(off(&run(&v, Some(0)), "F at its least") > 0.2);
        assert!(off(&run(&v, Some(1)), "share raised, where F is least") > 0.2);
        assert!(off(&run(&v, Some(2)), "−RT ln Z, from the cards") > 0.5);
    }
}
