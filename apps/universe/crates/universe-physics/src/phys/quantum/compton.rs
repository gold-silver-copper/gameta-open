//! An X-ray photon strikes an electron at rest and goes off at an angle θ. Energy and
//! momentum are both kept: the photon gives the electron some of its energy, E′ =
//! E/(1 + (E/mc²)(1 − cos θ)), so it comes out longer, by (h/mc)(1 − cos θ) whatever its
//! wavelength; the electron carries off the rest, its energy and momentum those of one body.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::linear::{along_axis, dot, toward};
use crate::math::number::square_root;
use crate::math::trigonometry::cosine;
use crate::phys::constants::{ELECTRON_MASS, LIGHT, PLANCK};
use crate::phys::energy::momentum_left;
use crate::phys::quantum::photon;
use crate::phys::relativity::energy_of_mass;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The photon's wavelength coming in, and the angle it goes off at.
const WAVELENGTH: Slider<Picometre> =
    Slider::new(0, Range::new("X-ray's wavelength", 2., 60., 10.));
const ANGLE: Slider<Degree> = Slider::new(1, Range::new("scattered through", 10., 180., 90.));

pub const COMPTON_PARAMS: &[Param] = &[WAVELENGTH.param, ANGLE.param];

const H: Letter<JouleSecond> = Letter::new("h");
const C: Letter<MetrePerSecond> = Letter::new("c");
const LAMBDA_PM: Letter<Picometre> = Letter::new("λ");
const LAMBDA: Letter<Metre> = Letter::new("λ (m)");
const THETA: Letter<Degree> = Letter::new("θ");
const PER_DEGREE: Letter<PerDegree> = Letter::new("π/180");
const E: Letter<Joule> = Letter::new("E");
const REST: Letter<Joule> = Letter::new("mc²");
const TURN: Letter<Pure> = Letter::new("1 − cos θ");
const RECOIL: Letter<Pure> = Letter::new("E/mc²");
const E_OUT: Letter<Joule> = Letter::new("E′");
const LAMBDA_OUT: Letter<Metre> = Letter::new("λ′");
const K: Letter<Joule> = Letter::new("K");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");
const P_OUT: Letter<KilogramMetrePerSecond> = Letter::new("p′");
const P_E: Letter<KilogramMetrePerSecond> = Letter::new("p_e");

/// λ in metres; E = hc/λ, a photon's; mc² the electron's mass as energy; E′ = E/(1 + (E/mc²)(1 −
/// cos θ)); λ′ = hc/E′; the electron's share K = E − E′; the momenta p = E/c along the way in,
/// p′ = E′/c at θ, as arrows, and the electron's, what is kept, p − p′, its size √((p − p′)·(p − p′)).
pub fn compton_form() -> Form {
    let b = Build::<Second>::new();
    let h = b.constant_as(PLANCK.value(), H);
    let c = b.constant_as(LIGHT.value(), C);
    let pm = b.slider(WAVELENGTH, LAMBDA_PM);
    let to_m = b.convert(1e-12);
    b.hush(to_m);
    let lambda = b.named(b.mul(pm, to_m), LAMBDA);
    let deg = b.slider(ANGLE, THETA);
    let rad = b.constant_as(std::f64::consts::PI / 180., PER_DEGREE);
    b.hush(rad);
    let theta = b.mul(deg, rad);
    let hc = b.mul(h, c);
    let e = b.named(photon(&b, lambda), E);
    let rest = b.constant_as(energy_of_mass(ELECTRON_MASS).value(), REST);
    let one = b.number(1.);
    let turn = b.named(one - cosine(&b, theta), TURN);
    let recoil = b.named(e / rest, RECOIL);
    let e_out = b.named(e / (one + b.mul(recoil, turn)), E_OUT);
    b.named(hc / e_out, LAMBDA_OUT);
    b.named(e - e_out, K);
    let p = b.named(e / c, P);
    let p_out = b.named(e_out / c, P_OUT);
    let p_in = along_axis::<_, _, 2>(&b, p, 0);
    let p_off = toward(&b, p_out, theta);
    // The vector is one part, however many arrows it makes: one switch.
    let [first, _] = p_in.xs;
    for n in p_off.xs {
        b.join(n, first);
    }
    // The momentum kept: what the photon's coming in leaves the electron once the photon going
    // out has its share, its size one card.
    let kept = momentum_left(&b, p_in, &[p_off]);
    for n in kept.xs {
        b.hush(n);
    }
    let square = dot(&b, kept, kept);
    b.hush(square);
    b.named(square_root(&b, square), P_E);
    b.root(e_out);
    b.finish()
}

static LAW: Law = Law::new("compton");

/// Compton's own law, as a law called: the momentum h/λ a photon of wavelength `lambda`
/// carries.
pub fn photon_momentum(lambda: Q<Metre>) -> Q<KilogramMetrePerSecond> {
    LAW.gives((PLANCK / lambda).to())
}

/// Compton's law apart: the shift (h/mc)(1 − cos θ).
pub fn compton_shift(theta: Q<Degree>) -> Q<Picometre> {
    ((PLANCK / (ELECTRON_MASS * LIGHT)).to::<Metre>() * (1. - theta.cos())).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let shift = (run.q(LAMBDA_OUT) - run.q(LAMBDA)).to::<Picometre>();
    // Apart: the electron as one body, its momentum from the energy it was given,
    // pc = √(K² + 2K·mc²).
    let mc2: Q<Joule> = (ELECTRON_MASS * LIGHT * LIGHT).to();
    let k = run.q(K);
    let p2 = k * k + k * mc2 * 2.;
    let p_law: Q<KiloelectronVoltPerC> = (p2.sqrt() / LIGHT).to();
    let momentum = Row::new(
        "electron's momentum",
        run.q(P_E).to::<KiloelectronVoltPerC>(),
    )
    .against(p_law)
    .row();
    vec![
        Row::new("longer by", shift)
            .against(compton_shift(run.q(THETA)))
            .row(),
        Row::new("electron's energy", run.q(K).to::<ElectronVolt>()).row(),
        // An energy given below none (the photon leaving with more than it brought) has no
        // momentum by the law: none is set against it.
        if p2.value() < 0. {
            momentum.unscored()
        } else {
            momentum
        },
        Row::new("photon out", run.q(LAMBDA_OUT).to::<Picometre>()).row(),
    ]
}

/// The picture's clock: a photon comes in, strikes, and both go off; then again.
const ROUND: f64 = 3.;

fn after(run: &mut Run) {
    if run.t() > ROUND {
        run.again();
    }
}

const HIT: [f32; 2] = [0.62, 0.5];

/// A wave from `a` toward `b`, `n` crests long a `lambda` stage units each, its front at `b`.
fn wave(stage: &mut Stage, a: [f32; 2], b: [f32; 2], lambda: f32, color: crate::Rgb) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(1e-6);
    let (ux, uy) = (dx / len, dy / len);
    let pts: Vec<[f32; 2]> = (0..=160)
        .map(|i| {
            let s = len * i as f32 / 160.;
            let w = 0.02 * (std::f32::consts::TAU * s / lambda.max(1e-3)).sin();
            [a[0] + ux * s - uy * w, a[1] + uy * s + ux * w]
        })
        .collect();
    stage.path(&pts, kit::pen::FINE, color, 0.9, 0.4);
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.q(THETA).to::<Radian>().value() as f32;
    let out = [HIT[0] + 0.3 * a.cos(), HIT[1] - 0.3 * a.sin()];
    algebra::places(
        run,
        &[
            LAMBDA.at([0.3, HIT[1] - 0.06]),
            E.at([0.3, HIT[1] + 0.06]),
            LAMBDA_OUT.at([out[0], out[1] - 0.05]),
            E_OUT.at([out[0], out[1] + 0.05]),
            THETA.at([HIT[0] + 0.08, HIT[1] - 0.04]),
            TURN.at([HIT[0] + 0.14, HIT[1] - 0.04]),
            REST.at([HIT[0] - 0.06, HIT[1] + 0.05]),
            RECOIL.at([HIT[0] - 0.12, HIT[1] + 0.05]),
            K.at([HIT[0] + 0.1, HIT[1] + 0.12]),
            P_E.at([HIT[0] + 0.1, HIT[1] + 0.18]),
            P.at([0.3, HIT[1] + 0.12]),
            P_OUT.at([out[0], out[1] + 0.11]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The photon coming in from the left as a wave of its wavelength (to one scale for every
    // photon), the electron at rest; after the strike the photon going off at θ, longer as
    // the form has it, and the electron off along the momentum it was given.
    let scale = 0.004; // stage units a picometre
    let t = run.t() as f32;
    let strike = 1.;
    let lambda = run.q(LAMBDA).to::<Picometre>().value() as f32 * scale;
    let lambda_out = run.q(LAMBDA_OUT).to::<Picometre>().value() as f32 * scale;
    let a = run.q(THETA).to::<Radian>().value() as f32;
    if t < strike {
        let front = [0.1 + (HIT[0] - 0.1) * t / strike, HIT[1]];
        wave(stage, [0.1, HIT[1]], front, lambda, ink::VIOLET);
        kit::ball(stage, HIT, 0.012, ink::COOL, 0.6);
    } else {
        let gone = ((t - strike) / (ROUND as f32 - strike)).min(1.);
        let end = [HIT[0] + 0.5 * gone * a.cos(), HIT[1] - 0.5 * gone * a.sin()];
        wave(stage, HIT, end, lambda_out, ink::VIOLET);
        // The electron off along its momentum: p_in − p_out, from the form's energies.
        let (p, q) = (run.q(E).value(), run.q(E_OUT).value());
        let (ex, ey) = (p - q * f64::from(a.cos()), q * f64::from(a.sin()));
        let len = ex.hypot(ey).max(1e-30);
        let reach = 0.3 * gone;
        let at = [
            HIT[0] + reach * (ex / len) as f32,
            HIT[1] + reach * (ey / len) as f32,
        ];
        stage.line(HIT, at, kit::pen::HAIR, ink::COOL, 0.6, 0.);
        kit::ball(stage, at, 0.012, ink::COOL, 0.6);
    }
    stage.line(
        [HIT[0], HIT[1]],
        [HIT[0] + 0.25, HIT[1]],
        kit::pen::HAIR,
        ink::DIM,
        0.6,
        0.,
    );
    kit::note(
        stage,
        format!(
            "in {} pm, out {} pm at {}°",
            crate::short(run.q(LAMBDA).to::<Picometre>().value()),
            crate::short(run.q(LAMBDA_OUT).to::<Picometre>().value()),
            crate::short(run.q(THETA).value())
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let shift = (run.q(LAMBDA_OUT) - run.q(LAMBDA)).to::<Picometre>();
    Graph::<Degree, Picometre>::new(
        Axis::new("scattered through", 0., 180.),
        Axis::new("longer by", 0., 5.5),
    )
    .law(compton_shift)
    .now((run.q(THETA), shift), ink::COOL)
    .done()
}

pub static COMPTON_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(compton_form, rows, draw, plot, places)
};

pub const COMPTON: crate::Lens = crate::Lens {
    scale: Some(-12),
    formula: Some("compton"),
    params: COMPTON_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("compton", "4E", |_| {
        Box::new(Algebra::new(&COMPTON_SPEC, COMPTON_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_photon_comes_out_longer_by_comptons_shift_whatever_its_wavelength() {
        for (pm, deg) in [(2f64, 90f64), (10., 180.), (60., 45.)] {
            let mut m = Algebra::new(&COMPTON_SPEC, COMPTON_PARAMS);
            m.set(&[pm, deg]);
            m.step(crate::dt!(1. / 60.));
            // Closed form apart: h/mc = 2.42631 pm.
            let law = 2.426_310_24 * (1. - deg.to_radians().cos());
            let got = (m.run.q(LAMBDA_OUT).value() - m.run.q(LAMBDA).value()) * 1e12;
            assert!((got - law).abs() < 1e-6, "{pm} {deg}: {got} {law}");
            // The momentum it was given is that of a body of the energy it was given.
            let rows = m.observables();
            let p = rows.iter().find(|o| o.name() == "electron's momentum");
            assert!(p.and_then(|o| o.off()).is_some_and(|off| off < 1e-6));
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..5 {
            let mut m = Algebra::new(&COMPTON_SPEC, COMPTON_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let off = m
                .observables()
                .iter()
                .filter_map(|o| o.off())
                .fold(0., f64::max);
            assert!(off > 0.05, "part {part}: {off}");
        }
    }
}
