//! Electrons from a gun of voltage V strike a crystal whose rows of atoms are d apart, and
//! come off brightest at the angle where waves from neighbouring rows meet in step, sin θ =
//! λ/d, as light off a grating does: their wavelength is de Broglie's λ = h/p, the photon's
//! p = h/λ turned round, with p = √(2m·eV) from the gun.

use super::kernel::with_numbers;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{ratio_of, square_root};
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, PLANCK};
use crate::phys::quantum::photon_momentum;
use crate::phys::waves::phase_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The gun's voltage and the crystal's spacing of rows.
const VOLTAGE: Slider<Volt> = Slider::new(0, Range::new("gun's voltage", 35., 200., 54.));
const SPACING: Slider<Picometre> =
    Slider::new(1, Range::new("rows of atoms apart", 150., 400., 215.));

pub const DE_BROGLIE_PARAMS: &[Param] = &[VOLTAGE.param, SPACING.param];

const H: Letter<JouleSecond> = Letter::new("h");
const M: Letter<Kilogram> = Letter::new("m");
const Q_E: Letter<Coulomb> = Letter::new("e");
const V: Letter<Volt> = Letter::new("V");
const K: Letter<Joule> = Letter::new("eV");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const D_PM: Letter<Picometre> = Letter::new("d");
const D: Letter<Metre> = Letter::new("d (m)");
const SIN: Letter<Pure> = Letter::new("sin θ");
const TURNS: Letter<Radian> = Letter::new("Δφ");

/// Planck's constant over `x`: a momentum's wavelength h/p, or a wavelength's momentum h/λ.
fn planck_over<'b, D: Dimension>(h: N<'b, Action>, x: N<'b, D>) -> N<'b, <Action as Per<D>>::Out>
where
    Action: Per<D>,
{
    h / x
}

/// De Broglie's own law, as a part of another lens's form: the momentum h/λ of a wave of matter
/// of wavelength `lambda`, marked there as this lens.
pub fn wave_momentum<'b, T: Unit>(b: &'b Build<T>, lambda: N<'b, Length>) -> N<'b, Momentum> {
    b.entry("de-broglie", || {
        let h = b.constant::<JouleSecond>(PLANCK.value(), "h");
        let p = planck_over(h, lambda);
        b.mark(
            p,
            "a wave of matter's momentum, h/λ",
            0.,
            Some("de-broglie"),
        );
        p
    })
}

/// De Broglie's own law, as a part of another lens's form: the wavelength h/p of a body
/// carrying the momentum `p`, marked there as this lens.
pub fn matter_wavelength<'b, T: Unit>(b: &'b Build<T>, p: N<'b, Momentum>) -> N<'b, Length> {
    b.entry("de-broglie", || {
        let h = b.constant::<JouleSecond>(PLANCK.value(), "h");
        let lambda = planck_over(h, p);
        b.mark(lambda, "a body's wavelength, h/p", 0., Some("de-broglie"));
        lambda
    })
}

/// [`wave_momentum`] and [`matter_wavelength`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    wave_momentum(&b, b.constant::<Metre>(1e-10, "λ"));
    matter_wavelength(&b, b.constant::<KilogramMetrePerSecond>(1e-24, "p"));
    b.finish()
}

/// eV = e·V, p = √(2m·eV), λ = h/p, sin θ = λ/d.
pub fn de_broglie_form() -> Form {
    let b = Build::<Second>::new();
    let h = b.constant_as(PLANCK.value(), H);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let e = b.constant_as(ELEMENTARY.value(), Q_E);
    let v = b.slider(VOLTAGE, V);
    let k = b.named(b.mul(e, v), K);
    let two = b.number(2.);
    let p = b.named(square_root(&b, b.mul3(two, m, k)), P);
    // The photon's p = h/λ, turned round.
    let lambda = b.named(planck_over(h, p), LAMBDA);
    let pm = b.slider(SPACING, D_PM);
    let to_m = b.convert(1e-12);
    b.hush(to_m);
    let d = b.named(b.mul(pm, to_m), D);
    // Waves from neighbouring rows in step: the wavelength a share of the rows' spacing, so the
    // paths from neighbouring rows differ by d·sin θ, a turn apart.
    let sin = b.named(ratio_of(&b, lambda, d), SIN);
    b.named(phase_of(&b, b.mul(d, sin), lambda), TURNS);
    b.root(sin);
    b.finish()
}

const RADIAN: Q<Radian> = Q::new(1.);

/// De Broglie's law apart: λ = h/√(2m·eV).
pub fn electron_wavelength(v: Q<Volt>) -> Q<Picometre> {
    let p = (ELECTRON_MASS * (ELEMENTARY * v) * 2.).sqrt();
    (PLANCK / p).to()
}

/// The brightest angle apart, from the law's wavelength and the spacing.
fn bright_angle(v: Q<Volt>, d: Q<Picometre>) -> Q<Degree> {
    let s: Q<Pure> = (electron_wavelength(v) / d).to();
    (RADIAN * s.value().min(1.).asin()).to()
}

fn angle(run: &Run) -> Q<Degree> {
    (RADIAN * run.q(SIN).value().clamp(-1., 1.).asin()).to()
}

/// The rows that have a number (see [`with_numbers`]).
fn rows(run: &Run) -> Vec<Observable> {
    let v = run.q(V);
    with_numbers(vec![
        Row::new("wavelength", run.q(LAMBDA).to::<Picometre>())
            .against(electron_wavelength(v))
            .row(),
        Row::new("brightest off the crystal at", angle(run))
            .against(bright_angle(v, run.q(D_PM)))
            .row(),
        Row::new("momentum", run.q(P)).row(),
        Row::new(
            "neighbouring rows' waves, apart in their turns",
            run.q(TURNS),
        )
        .against(Q::<Radian>::new(std::f64::consts::TAU))
        .row(),
        // Turned round: a photon of the electron's wavelength carries the electron's momentum.
        Row::new(
            "a photon of that wavelength carries",
            photon_momentum(run.q(LAMBDA)).to::<KiloelectronVoltPerC>(),
        )
        .against((ELECTRON_MASS * (ELEMENTARY * v) * 2.).sqrt().to())
        .row(),
    ])
}

fn after(run: &mut Run) {
    if run.t() > 2. {
        run.again();
    }
}

const CRYSTAL: [f32; 2] = [0.7, 0.66];

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            V.at([0.12, 0.2]),
            K.at([0.2, 0.2]),
            P.at([0.35, 0.36]),
            LAMBDA.at([0.42, 0.42]),
            D_PM.at([CRYSTAL[0], CRYSTAL[1] + 0.12]),
            D.at([CRYSTAL[0] + 0.06, CRYSTAL[1] + 0.12]),
            SIN.at([CRYSTAL[0] + 0.14, CRYSTAL[1] - 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The gun above left, its electrons coming down onto the crystal as a wave (its crests
    // λ apart, to one scale), the crystal's rows of atoms d apart (to the same scale), and the
    // bright beam leaving at θ from the straight-up line, as long as the electrons have gone.
    let scale = 0.0006; // stage units a picometre
    let lambda = run.q(LAMBDA).to::<Picometre>().value() as f32 * scale;
    let d = run.q(D_PM).value() as f32 * scale;
    let t = run.t() as f32;
    let gun = [0.2, 0.2];
    kit::block(
        stage,
        [gun[0] - 0.05, gun[1] - 0.04],
        [gun[0] + 0.05, gun[1] + 0.04],
        ink::MUTED,
        0.,
    );
    let (dx, dy) = (CRYSTAL[0] - gun[0], CRYSTAL[1] - gun[1]);
    let len = dx.hypot(dy);
    let reach = (t / 1.).min(1.) * len;
    let pts: Vec<[f32; 2]> = (0..=200)
        .map(|i| {
            let s = reach * i as f32 / 200.;
            let w = 0.012 * (std::f32::consts::TAU * s / lambda.max(1e-4)).sin();
            [
                gun[0] + dx / len * s - dy / len * w,
                gun[1] + dy / len * s + dx / len * w,
            ]
        })
        .collect();
    stage.path(&pts, kit::pen::FINE, ink::COOL, 0.9, 0.4);
    for i in -6..=6 {
        for j in 0..3 {
            kit::ball(
                stage,
                [CRYSTAL[0] + i as f32 * d, CRYSTAL[1] + 0.02 + j as f32 * d],
                0.006,
                ink::MUTED,
                0.,
            );
        }
    }
    stage.line(
        [CRYSTAL[0], CRYSTAL[1]],
        [CRYSTAL[0], CRYSTAL[1] - 0.4],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    if t > 1. {
        let a = angle(run).to::<Radian>().value() as f32;
        let out = 0.45 * ((t - 1.) / 1.).min(1.);
        let end = [CRYSTAL[0] + out * a.sin(), CRYSTAL[1] - out * a.cos()];
        stage.line(CRYSTAL, end, kit::pen::BOLD, ink::GOLD, 0.9, 0.6);
    }
    stage.tag(
        [0.06, 0.93],
        format!(
            "electrons of {} eV: λ = {} pm; brightest at {}°",
            crate::short(run.q(V).value()),
            crate::short(run.q(LAMBDA).to::<Picometre>().value()),
            crate::short(angle(run).value())
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<Volt, Picometre>::new(
        Axis::new("gun's voltage", 0., 200.),
        Axis::new("wavelength", 0., 400.),
    )
    .law(|v| electron_wavelength(v.max(Q::new(1.))))
    .now((run.q(V), run.q(LAMBDA).to()), ink::COOL)
    .done()
}

pub static DE_BROGLIE_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(de_broglie_form, rows, draw, plot, places)
};

pub const DE_BROGLIE: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("de-broglie"),
    params: DE_BROGLIE_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("de-broglie", "4E", |_| {
        Box::new(Algebra::new(&DE_BROGLIE_SPEC, DE_BROGLIE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn electrons_of_54_volts_come_off_nickel_near_50_degrees() {
        // Closed form apart: λ = h/√(2meV); at 54 V, 167 pm; off rows 215 pm apart, sin θ = λ/d.
        let mut m = Algebra::new(&DE_BROGLIE_SPEC, DE_BROGLIE_PARAMS);
        m.set(&[54., 215.]);
        m.step(crate::dt!(1. / 60.));
        let lambda = m.run.q(LAMBDA).value();
        let law = 6.626_070_15e-34 / (2. * 9.109_383_701_5e-31 * 1.602_176_634e-19 * 54f64).sqrt();
        assert!((lambda / law - 1.).abs() < 1e-9 && (law * 1e12 - 166.9).abs() < 0.1);
        let a = angle(&m.run).value();
        assert!((a - (law / 215e-12).asin().to_degrees()).abs() < 1e-6 && (a - 50.9).abs() < 0.2);
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&DE_BROGLIE_SPEC, DE_BROGLIE_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
