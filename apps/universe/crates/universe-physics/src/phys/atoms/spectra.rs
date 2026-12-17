//! A hydrogen atom's electron falls from level n₂ to level n₁ of Bohr's atom and gives the
//! difference as one photon: ΔE = Ry·(1/n₁² − 1/n₂²), Ry = me⁴/(8ε₀²h²), its wavelength
//! λ = hc/ΔE. Each lower level gathers its own series of lines, closing in on hc/(Ry/n₁²).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{fraction_of, squared};
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, LIGHT, PERMITTIVITY, PLANCK};
use crate::phys::{
    bohr_energy_law, bright_line, bright_sine, level, level_energy, wavelength_color,
};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The level fallen to, and how many levels above it the electron starts.
const LOWER: Slider<Pure> = Slider::new(0, Range::new("level fallen to, n₁", 1., 3., 2.).whole());
const ABOVE: Slider<Pure> = Slider::new(
    1,
    Range::new("levels above it it falls from", 1., 6., 1.).whole(),
);

pub const SPECTRA_PARAMS: &[Param] = &[LOWER.param, ABOVE.param];

const H: Letter<JouleSecond> = Letter::new("h");
const N1: Letter<Pure> = Letter::new("n₁");
const K: Letter<Pure> = Letter::new("k");
const N2: Letter<Pure> = Letter::new("n₂");
const E1: Letter<Joule> = Letter::new("E₁");
const E2: Letter<Joule> = Letter::new("E₂");
const SHARE: Letter<Pure> = Letter::new("1/n₁² − 1/n₂²");
const R_INF: Letter<PerMetre> = Letter::new("R∞");
const DE: Letter<Joule> = Letter::new("ΔE");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const F: Letter<Hertz> = Letter::new("f");
const D: Letter<Metre> = Letter::new("d");
const SIN: Letter<Pure> = Letter::new("sin θ");

static LAW: Law = Law::new("spectra");

/// Line spectra's own law, as a law called: the energy of a line's photon of wavelength
/// `lambda`, hc/λ, the gap between the levels it fell between.
pub fn line_photon(lambda: Q<Nanometre>) -> Q<Joule> {
    LAW.gives((PLANCK * LIGHT / lambda).to())
}

/// Line spectra's own law read the other way, as a law called: the wavelength of the photon
/// a fall across the gap `gap` between two levels sends out, hc/ΔE.
pub fn line_of_gap(gap: Q<Joule>) -> Q<Nanometre> {
    LAW.gives((PLANCK * LIGHT / gap).to())
}

/// The grating the light is spread by: its slits this far apart.
const SLITS_APART: Q<Micrometre> = Q::new(2.);

/// n₂ = n₁ + k; the levels E₁ and E₂ of hydrogen, Bohr's; ΔE = E₂ − E₁; f = ΔE/h; the line by
/// Rydberg's formula, 1/λ = R∞·(1/n₁² − 1/n₂²); a grating's first bright line, sin θ = λ/d.
pub fn spectra_form() -> Form {
    let b = Build::<Second>::new();
    let h = b.constant_as(PLANCK.value(), H);
    let n1 = b.slider(LOWER, N1);
    let k = b.slider(ABOVE, K);
    let n2 = b.named(n1 + k, N2);
    // Hydrogen's two levels, each as Bohr's atom builds it: one part, both of them.
    let one = b.number(1.);
    let e1 = b.named(level(&b, n1, one), E1);
    let e2 = b.named(level(&b, n2, one), E2);
    b.join(e2, e1);
    let de = b.named(e2 - e1, DE);
    // Rydberg's formula as it was found, 1/λ = R∞·(1/n₁² − 1/n₂²): a difference of fractions
    // of whole numbers (one part, both of them; the squares one part), R∞ = Ry/(hc) from Bohr's
    // lowest level.
    let (s1, s2) = (squared(&b, n1), squared(&b, n2));
    b.join(s2, s1);
    let (f1, f2) = (fraction_of(&b, one, s1), fraction_of(&b, one, s2));
    b.join(f2, f1);
    let share = b.named(f1 - f2, SHARE);
    let ry = -level_energy(1., 1.).to::<Joule>().value();
    let r_inf = b.constant_as(ry / (PLANCK.value() * LIGHT.value()), R_INF);
    let lambda = b.named(b.number(1.) / b.mul(r_inf, share), LAMBDA);
    let f = b.named(de / h, F);
    b.hush(f);
    let d = b.constant_as(SLITS_APART.to::<Metre>().value(), D);
    b.named(bright_sine(&b, lambda, d), SIN);
    b.root(lambda);
    b.finish()
}

const ONE: Q<Pure> = Q::new(1.);
const RADIAN: Q<Radian> = Q::new(1.);

/// Rydberg's constant for a nucleus that does not move (infinitely heavy), R∞ = me⁴/(8ε₀²h³c).
pub fn rydberg_constant() -> Q<PerMetre> {
    let e2 = ELEMENTARY * ELEMENTARY;
    let h3 = PLANCK * PLANCK * PLANCK;
    (ELECTRON_MASS * e2 * e2 / (PERMITTIVITY * PERMITTIVITY * h3 * LIGHT) * 0.125).to()
}

/// Rydberg's formula apart: 1/λ = R∞(1/n₁² − 1/n₂²).
pub fn rydberg_line(n1: f64, n2: f64) -> Q<Nanometre> {
    let share = 1. / (n1 * n1) - 1. / (n2 * n2);
    (ONE / (rydberg_constant() * share)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (n1, n2) = (run.q(N1).value(), run.q(N1).value() + run.q(K).value());
    let fall = bohr_energy_law(n2, 1.) - bohr_energy_law(n1, 1.);
    // The law's R∞ holds the nucleus still: hydrogen's own lines (its proton moving too) are
    // 0.05% longer (Hα 656.47 nm in vacuum, not 656.11 nm).
    vec![
        Row::new(
            "line's wavelength, nucleus held still",
            run.q(LAMBDA).to::<Nanometre>(),
        )
        .against(rydberg_line(n1, n2))
        .row(),
        Row::new("photon's energy", run.q(DE).to::<ElectronVolt>())
            .against(fall)
            .row(),
        Row::new("photon's frequency", run.q(F).to::<TenFourteenHertz>()).row(),
        Row::new("first bright line off a 2 µm grating", angle(run))
            .against(bright_line(1., SLITS_APART, rydberg_line(n1, n2)).unwrap_or(Q::new(90.)))
            .row(),
    ]
}

/// The angle of the grating's first bright line, from the card's sin θ (90° past one).
fn angle(run: &Run) -> Q<Degree> {
    (RADIAN * run.q(SIN).value().clamp(-1., 1.).asin()).to()
}

/// The ladder of levels at the left, by the law, from −13.6 eV up to 0.
const LADDER: [f32; 2] = [0.12, 0.42];

fn level_y(e: Q<ElectronVolt>) -> f32 {
    let low = bohr_energy_law(1., 1.).value();
    0.12 + 0.62 * (e.value() / low).clamp(0., 1.) as f32
}

/// The strip of the spectrum: wavelengths 80 nm to 2000 nm, placed by the photon's energy
/// hc/λ (so a series' lines crowd toward its limit as the levels do).
const STRIP: ([f32; 2], [f32; 2]) = ([0.55, 0.62], [1.42, 0.72]);

fn strip_x(nm: f64) -> f32 {
    let (lo, hi) = (1. / 2000., 1. / 80.);
    let (a, b) = STRIP;
    a[0] + (b[0] - a[0]) * ((1. / nm - lo) / (hi - lo)).clamp(0., 1.) as f32
}

fn colour(nm: f64) -> crate::Rgb {
    if (380. ..=750.).contains(&nm) {
        wavelength_color(nm)
    } else {
        ink::MUTED
    }
}

/// The grating, below the strip, and how long its rays are drawn.
const GRATING: [f32; 2] = [0.66, 0.84];
const RAY: f32 = 0.2;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (n1, n2) = (run.q(N1).value(), run.q(N2).value());
    let (y1, y2) = (
        level_y(bohr_energy_law(n1, 1.)),
        level_y(bohr_energy_law(n2, 1.)),
    );
    let x = strip_x(run.q(LAMBDA).to::<Nanometre>().value());
    algebra::places(
        run,
        &[
            N1.at([LADDER[1] + 0.03, y1]),
            N2.at([LADDER[1] + 0.03, y2]),
            K.at([LADDER[1] + 0.09, (y1 + y2) / 2.]),
            E1.at([LADDER[0] + 0.1, y1]),
            E2.at([LADDER[0] + 0.1, y2]),
            DE.at([LADDER[0] + 0.2, (y1 + y2) / 2.]),
            SHARE.at([LADDER[0] + 0.3, (y1 + y2) / 2.]),
            LAMBDA.at([x, STRIP.0[1] - 0.04]),
            F.at([x + 0.05, STRIP.0[1] - 0.04]),
            SIN.at([GRATING[0] - 0.07, GRATING[1] + 0.07]),
            D.at([GRATING[0] - 0.07, GRATING[1]]),
            H.at([0.7, 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The levels of Bohr's law; the fall from n₂ to n₁ (downward: the atom gives the energy
    // out); the spectrum strip with the series' other lines faint (by Rydberg's law) and this
    // line, from the cards, bright in its colour.
    let (n1, n2) = (run.q(N1).value(), run.q(N2).value());
    for n in 1..=9 {
        let y = level_y(bohr_energy_law(f64::from(n), 1.));
        stage.line(
            [LADDER[0], y],
            [LADDER[1], y],
            kit::pen::HAIR,
            ink::COOL,
            0.7,
            0.,
        );
        if n <= 4 {
            stage.tag(
                [LADDER[0] - 0.02, y],
                format!("{n}"),
                ink::MUTED,
                Anchor::End,
            );
        }
    }
    let x = (LADDER[0] + LADDER[1]) / 2.;
    let lambda = run.q(LAMBDA).to::<Nanometre>().value();
    stage.arrow(
        [x, level_y(bohr_energy_law(n2, 1.))],
        [x, level_y(bohr_energy_law(n1, 1.))],
        kit::pen::LINE,
        colour(lambda),
        0.9,
        0.3,
    );
    let (a, b) = STRIP;
    stage.rect(a, b, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    for nm in [380., 750.] {
        let x = strip_x(nm);
        stage.line(
            [x, b[1]],
            [x, b[1] + 0.02],
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
    }
    for nm in [100., 200., 400., 700., 2000.] {
        stage.tag(
            [strip_x(nm), b[1] + 0.05],
            format!("{nm} nm", nm = crate::short(nm)),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    for up in (n1 as u32 + 1)..(n1 as u32 + 12) {
        let nm = rydberg_line(n1, f64::from(up)).value();
        let x = strip_x(nm);
        stage.line([x, a[1]], [x, b[1]], kit::pen::HAIR, colour(nm), 0.35, 0.);
    }
    let x = strip_x(lambda);
    stage.line(
        [x, a[1]],
        [x, b[1]],
        kit::pen::LINE,
        colour(lambda),
        1.,
        0.6,
    );
    stage.tag(
        [x, a[1] - 0.09],
        format!("{lambda} nm", lambda = crate::short(lambda)),
        colour(lambda),
        Anchor::Middle,
    );
    // The grating: the light straight through, and the first bright line at the card's angle.
    let g = GRATING;
    stage.line(
        [g[0], g[1] - 0.04],
        [g[0], g[1] + 0.04],
        kit::pen::LINE,
        ink::INK,
        0.9,
        0.,
    );
    stage.line(g, [g[0] + RAY, g[1]], kit::pen::HAIR, ink::MUTED, 0.6, 0.);
    let theta = angle(run).to::<Radian>().value() as f32;
    let end = [g[0] + RAY * theta.cos(), g[1] + RAY * theta.sin()];
    stage.line(g, end, kit::pen::LINE, colour(lambda), 0.9, 0.4);
    stage.tag(
        [end[0] + 0.02, end[1]],
        format!("{}°", crate::short(angle(run).value())),
        colour(lambda),
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let n1 = run.q(N1).value();
    Graph::<Pure, Nanometre>::new(
        Axis::new("level fallen from, n₂", n1 + 1., n1 + 7.),
        Axis::new(
            "line's wavelength",
            0.,
            rydberg_line(n1, n1 + 1.).value() * 1.1,
        ),
    )
    .law(move |n2| rydberg_line(n1, n2.value()))
    .now((run.q(N2), run.q(LAMBDA).to::<Nanometre>()), ink::COOL)
    .done()
}

pub static SPECTRA_SPEC: Spec = Spec::new(spectra_form, rows, draw, plot, places);

pub const SPECTRA: crate::Lens = crate::Lens {
    scale: Some(-7),
    formula: Some("rydberg"),
    params: SPECTRA_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("spectra", "4E", |_| {
        Box::new(Algebra::new(&SPECTRA_SPEC, SPECTRA_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_lines_fall_where_rydbergs_formula_puts_them() {
        // Closed form apart: 1/λ = R∞(1/n₁² − 1/n₂²), R∞ = 10 973 731.568 /m.
        for (n1, k) in [(2., 1.), (2., 2.), (1., 1.), (3., 4.)] {
            let mut m = Algebra::new(&SPECTRA_SPEC, SPECTRA_PARAMS);
            m.set(&[n1, k]);
            m.step(crate::dt!(1. / 60.));
            let n2: f64 = n1 + k;
            let law = 1e9 / (10_973_731.568 * (1. / (n1 * n1) - 1. / (n2 * n2)));
            let got = m.run.q(LAMBDA).to::<Nanometre>().value();
            assert!((got / law - 1.).abs() < 1e-6, "{n1} {k}: {got} {law}");
            assert!(m.observables().iter().all(|o| o.off().unwrap_or(0.) < 1e-6));
        }
    }

    #[test]
    fn the_wavelength_row_says_its_nucleus_is_held_still() {
        // Hα (3 to 2) by R∞ = 10 973 731.568 /m: 1/(R∞·(1/4 − 1/9)) = 656.11 nm; hydrogen's own,
        // with the proton's recoil (the reduced mass, R_H = 10 967 758 /m), is 656.47 nm in
        // vacuum (opus): the row must say its nucleus is held still.
        let mut m = Algebra::new(&SPECTRA_SPEC, SPECTRA_PARAMS);
        m.set(&[2., 1.]);
        m.step(crate::dt!(1. / 60.));
        let rows = m.observables();
        let row = rows
            .iter()
            .find(|o| o.name().starts_with("line's wavelength"));
        assert!(
            row.is_some_and(|o| (o.value() - 656.11).abs() < 0.01),
            "{row:?}"
        );
        assert!(
            row.is_some_and(|o| o.name().contains("nucleus held still")),
            "{row:?}"
        );
    }

    #[test]
    fn without_bohrs_levels_or_the_grating_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&SPECTRA_SPEC, SPECTRA_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            // Without the levels there is no gap and no line: no finite number, broken too.
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off.is_nan() || off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
