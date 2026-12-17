//! An electron's orbital angular momentum, in quanta. Its square is an operator whose values
//! are l(l + 1)ħ², so its size is √(l(l + 1))ħ, never lħ; its part along an axis z takes only
//! the values mħ, m from −l to l. So the momentum stands on a cone about z at the angle whose
//! cosine is m/√(l(l + 1)), turning round it; where the electron is likely found about the
//! axis is |Y_lm|², drawn from its Legendre function.

use super::kernel::hbar;
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::{harmonic_of, inner_of, legendre_coefficients};
use crate::math::linear::symmetric_eigen_of;
use crate::math::number::{square_root, square_root_of};
use crate::math::series::power_sum;
use crate::math::trigonometry::{angle_to, arccosine, cos, leg, short_side, sin};
use crate::phys::quantum::expected_value;
use crate::phys::rotation::angular_momentum;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::{PI, TAU};

/// The quantum numbers l and m (m held to −l..l); at l = 0 the electron does not turn.
const ELL: Slider<Pure> = Slider::new(0, Range::new("quantum number l", 0., 4., 2.).whole());
const EM: Slider<Pure> = Slider::new(
    1,
    Range::new("quantum number m", -4., 4., 1.).whole().sym("m"),
);

pub const QUANTUM_ANGULAR_MOMENTUM_PARAMS: &[Param] = &[ELL.param, EM.param];

const HBAR: Letter<JouleSecond> = Letter::new("ħ");
const L: Letter<Pure> = Letter::new("l");
const M_SET: Letter<Pure> = Letter::new("m set");
const M: Letter<Pure> = Letter::new("m");
const LL: Letter<Pure> = Letter::new("l(l + 1)");
const SIZE: Letter<JouleSecond> = Letter::new("|L|");
const LZ: Letter<JouleSecond> = Letter::new("L_z");
const THETA: Letter<Radian> = Letter::new("θ");
const TURN: Letter<Radian> = Letter::new("φ");

/// m = m set held to −l..l; |L| = √(l(l + 1))·ħ; L_z = mħ; the part across the axis by
/// Pythagoras, √(l(l + 1) − m²)·ħ; θ = atan2(across, L_z); φ = t (the cone's turning, a radian
/// a second, drawn).
pub fn quantum_angular_momentum_form() -> Form {
    let b = Build::<Second>::new();
    let hbar = b.constant_as(hbar().value(), HBAR);
    let l = b.slider(ELL, L);
    let m_set = b.slider(EM, M_SET);
    // Held to l from above and −l from below.
    let over = b.less(l, m_set);
    let high = m_set - b.mul(m_set - l, over);
    let under = b.less(high, -l);
    let m = b.named(high - b.mul(high + l, under), M);
    let one = b.number(1.);
    let ll = b.named(b.mul(l, l + one), LL);
    let root = square_root(&b, ll);
    let size = b.named(b.mul(root, hbar), SIZE);
    let lz = b.named(b.mul(m, hbar), LZ);
    // The part across the axis, the other side of |L| and L_z (m, held to −l..l, is never past
    // |L|; held to it again, for a |L| taken apart).
    let past = b.less(root, m);
    let below = m - b.mul(m - root, past);
    let short = b.less(below, -root);
    let side = below - b.mul(below + root, short);
    let across = b.mul(leg(&b, root, side), hbar);
    b.named(angle_to(&b, across, lz), THETA);
    let rate = b.constant::<RadianPerSecond>(1., "ω");
    b.hush(rate);
    let turn = b.named(b.mul(rate, b.t()), TURN);
    b.hush(turn);
    b.root(size);
    b.finish()
}

const RADIAN: Q<Radian> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// The law apart: L² = l(l + 1)ħ², in ħ².
pub fn l_squared(l: Q<Pure>) -> Q<Pure> {
    (l * (l + ONE)).to()
}

static LAW: Law = Law::new("quantum-angular-momentum");

/// Angular momentum in quanta, its own law, as a law called: the size √(l(l + 1)) in ħ of an
/// angular momentum of quantum number `l`, never l.
pub fn momentum_size(l: f64) -> f64 {
    LAW.gives(square_root_of(l * (l + 1.)))
}

/// The laws apart: |L| = √(l(l + 1)) and L_z = m in ħ, the cone's angle acos(m/√(l(l + 1))).
pub fn cone_angle(l: f64, m: f64) -> Q<Degree> {
    (RADIAN * (m / (l * (l + 1.)).sqrt()).clamp(-1., 1.).acos()).to()
}

/// The l(l + 1) a running lens of this kind holds, if it is one: its size |L| in ħ, squared
/// (|L|² = l(l + 1)ħ²), so what its root makes of l(l + 1) is what is read.
pub fn held_l_squared(m: &dyn Model) -> Option<Q<Pure>> {
    m.algebra().map(|a| {
        let size = in_hbar(a.run.q(SIZE));
        (size * size).to()
    })
}

fn in_hbar(q: Q<JouleSecond>) -> Q<Pure> {
    (q / hbar()).to()
}

/// ⟨L_x²⟩ in ħ², the observable's expected value (the operators' own law) over the turning:
/// L_x = L⊥·cos φ at `n` turns φ each as likely, L⊥ the other side of |L| and L_z
/// (Pythagoras's law).
fn across_squared_expected(size: f64, lz: f64, n: usize) -> f64 {
    let across = short_side(size, lz.min(size).max(-size));
    let values: Vec<f64> = (0..n)
        .map(|k| {
            let x = across * cos(TAU * k as f64 / n as f64);
            x * x
        })
        .collect();
    expected_value(&vec![1. / n as f64; n], &values)
}

/// The largest value L along the axis tilted `theta` from z can take at l = 1, in ħ: the
/// largest eigenvalue (the eigenvalues' own law) of cos θ·L_z + sin θ·L_x, L_z = diag(1, 0, −1)
/// and L_x = [[0, 1, 0], [1, 0, 1], [0, 1, 0]]/√2.
fn largest_along(theta: f64) -> f64 {
    let (c, s) = (cos(theta), sin(theta) / square_root_of(2.));
    let ([top, ..], _) = symmetric_eigen_of([[c, s, 0.], [s, 0., s], [0., s, -c]]);
    top
}

/// ⟨P_l, P_l⟩ = ∫ P_l² over −1..1 (the orthogonal functions' own law), P_l by Legendre's own
/// coefficients summed as a power series (its own law): the m = 0 cloud's size.
fn legendre_size(l: usize) -> f64 {
    let p = legendre_coefficients(l);
    let at = |x: f64| power_sum(&p, x);
    inner_of(at, at, -1., 1., 2000)
}

/// The chance of the cloud |Y_lm|² (the spherical harmonics' own law) over every direction:
/// 2π·⟨Y, Y⟩ over cos θ from −1 to 1 (the orthogonal functions' own law), θ its arccosine.
fn cloud_chance(l: usize, m: usize) -> f64 {
    let y = |x: f64| harmonic_of(l, m, arccosine(x));
    TAU * inner_of(y, y, -1., 1., 400)
}

/// r × p's part along z, in ħ (angular momentum's own law), of an electron going round the
/// cone's momentum at the tilt `theta` and turn `phi`: r of one Bohr radius across it, p of
/// |L|/r square to both.
fn orbit_lz(size: Q<JouleSecond>, theta: f64, phi: f64) -> f64 {
    let a0 = 5.291_772_1e-11;
    let (c, s) = (cos(theta), sin(theta));
    let r = QV::<Metre, 3>::new([-sin(phi) * a0, cos(phi) * a0, 0.]);
    let p = QV::<KilogramMetrePerSecond, 3>::new([-c * cos(phi), -c * sin(phi), s])
        * (size.value() / a0);
    angular_momentum(r, p).get(2).value() / hbar().value()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (l, m) = (run.q(L), run.q(M));
    let mut out = vec![
        Row::new("|L|, in ħ", in_hbar(run.q(SIZE)))
            .against(l_squared(l).sqrt().to())
            .row(),
        Row::new("L_z, in ħ", in_hbar(run.q(LZ))).against(m).row(),
    ];
    let (lv, mv) = (l.value(), m.value());
    let theta = run.q(THETA).value();
    // At l = 0 there is no turning, and no cone to stand at an angle.
    if lv > 0. {
        out.push(
            Row::new("angle to the z axis", run.q(THETA).to::<Degree>())
                .against(cone_angle(lv, mv))
                .row(),
        );
        out.push(
            Row::new(
                "an orbit's r × p along z, in ħ",
                ONE * orbit_lz(run.q(SIZE), theta, run.q(TURN).value()),
            )
            .against(m)
            .row(),
        );
    }
    out.push(
        Row::new(
            "⟨L_x²⟩ over the turning, in ħ²",
            ONE * across_squared_expected(
                in_hbar(run.q(SIZE)).value(),
                in_hbar(run.q(LZ)).value(),
                64,
            ),
        )
        .against(ONE * ((lv * (lv + 1.) - mv * mv) / 2.))
        .row(),
    );
    out.push(
        Row::new(
            "at l = 1, L along the cone's tilt at most, in ħ",
            ONE * largest_along(theta),
        )
        .against(ONE)
        .row(),
    );
    out.push(
        Row::new(
            "the m = 0 cloud's size, ⟨P_l, P_l⟩",
            ONE * legendre_size(lv.round().max(0.) as usize),
        )
        .against(ONE * (2. / (2. * lv + 1.)))
        .row(),
    );
    out.push(
        Row::new(
            "the cloud's chance over every direction",
            ONE * cloud_chance(lv.round().max(0.) as usize, mv.abs().round() as usize),
        )
        .against(ONE)
        .row(),
    );
    out
}

fn after(run: &mut Run) {
    if run.t() > TAU {
        run.again();
    }
}

/// The cone's apex, and how many stage units ħ is.
const APEX: [f32; 2] = [0.42, 0.5];
const UNIT: f32 = 0.1;
/// The middle of the |Y|² picture.
const CLOUD: [f32; 2] = [1.12, 0.5];

/// A point of the momentum's tip at angle θ from z and turned φ about it, drawn with z up
/// and the turning seen a little from above.
fn tip(size: f32, theta: f64, phi: f64) -> [f32; 2] {
    let (r, z) = (size * theta.sin() as f32, size * theta.cos() as f32);
    [
        APEX[0] + r * phi.cos() as f32,
        APEX[1] - z - 0.25 * r * phi.sin() as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let size = UNIT * in_hbar(run.q(SIZE)).value() as f32;
    let end = tip(size, run.q(THETA).value(), run.q(TURN).value());
    let lz = APEX[1] - UNIT * in_hbar(run.q(LZ)).value() as f32;
    algebra::places(
        run,
        &[
            SIZE.at(end),
            LL.at([end[0] + 0.05, end[1]]),
            LZ.at([APEX[0] - 0.02, lz]),
            M.at([APEX[0] - 0.08, lz]),
            THETA.at([APEX[0] + 0.03, APEX[1] - 0.06]),
            L.at([CLOUD[0], CLOUD[1] + 0.4]),
            M_SET.at([CLOUD[0] + 0.08, CLOUD[1] + 0.4]),
            HBAR.at([0.1, 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The z axis with a tick at each allowed L_z = mħ; the cone the momentum stands on, its
    // rim a ring seen a little from above; the momentum from the apex to its tip; at the
    // right |Y_lm(θ)|² about the z axis, as far out as it is likely, scaled to its largest.
    let (l, m) = (run.q(L).value(), run.q(M).value());
    let (theta, phi) = (run.q(THETA).value(), run.q(TURN).value());
    let size = UNIT * in_hbar(run.q(SIZE)).value() as f32;
    let reach = UNIT * 4.6;
    stage.arrow(
        [APEX[0], APEX[1] + reach],
        [APEX[0], APEX[1] - reach],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.tag(
        [APEX[0], APEX[1] - reach - 0.03],
        "z",
        ink::MUTED,
        Anchor::Middle,
    );
    for k in -(l as i32)..=(l as i32) {
        let y = APEX[1] - UNIT * k as f32;
        stage.line(
            [APEX[0] - 0.012, y],
            [APEX[0] + 0.012, y],
            kit::pen::HAIR,
            ink::COOL,
            0.8,
            0.,
        );
    }
    let rim: Vec<[f32; 2]> = (0..=96)
        .map(|i| tip(size, theta, TAU * f64::from(i) / 96.))
        .collect();
    stage.path(&rim, kit::pen::HAIR, ink::GOLD, 0.6, 0.);
    for a in [0., PI] {
        stage.line(
            APEX,
            tip(size, theta, a),
            kit::pen::HAIR,
            ink::GOLD,
            0.35,
            0.,
        );
    }
    stage.arrow(
        APEX,
        tip(size, theta, phi),
        kit::pen::LINE,
        ink::GOLD,
        0.95,
        0.3,
    );
    let (lu, mu) = (l.round().max(0.) as usize, m.abs().round() as usize);
    let density: Vec<f64> = (0..=180)
        .map(|i| harmonic_of(lu, mu, PI * f64::from(i) / 180.).powi(2))
        .collect();
    let top = density.iter().copied().fold(1e-30, f64::max);
    for side in [1., -1.] {
        let pts: Vec<[f32; 2]> = density
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let a = PI * i as f64 / 180.;
                let r = 0.3 * (d / top) as f32;
                [
                    CLOUD[0] + side * r * a.sin() as f32,
                    CLOUD[1] - r * a.cos() as f32,
                ]
            })
            .collect();
        kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    }
    stage.tag(
        [CLOUD[0], CLOUD[1] + 0.35],
        "|Y_lm|²",
        ink::COOL,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let l = run.q(L).value();
    let wide = l.max(1.);
    Graph::<Pure, Degree>::new(
        Axis::new("quantum number m", -wide, wide),
        Axis::new("angle to the z axis", 0., 180.),
    )
    .law(move |m| cone_angle(l, m.value()))
    .now((run.q(M), run.q(THETA).to::<Degree>()), ink::COOL)
    .done()
}

pub static QUANTUM_ANGULAR_MOMENTUM_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(quantum_angular_momentum_form, rows, draw, plot, places)
};

pub const QUANTUM_ANGULAR_MOMENTUM: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("angular-momentum-quantization"),
    params: QUANTUM_ANGULAR_MOMENTUM_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("quantum-angular-momentum", "4E", |_| {
        Box::new(Algebra::new(
            &QUANTUM_ANGULAR_MOMENTUM_SPEC,
            QUANTUM_ANGULAR_MOMENTUM_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_size_is_root_l_l_plus_one_and_m_is_held_to_l() {
        let hbar = 6.626_070_15e-34 / TAU;
        for (l, m, held) in [(1., 1., 1.), (2., -1., -1.), (2., 4., 2.), (3., -4., -3.)] {
            let mut a = Algebra::new(
                &QUANTUM_ANGULAR_MOMENTUM_SPEC,
                QUANTUM_ANGULAR_MOMENTUM_PARAMS,
            );
            a.set(&[l, m]);
            a.step(crate::dt!(1. / 60.));
            // Closed forms apart: |L| = √(l(l + 1))ħ, L_z = mħ, cos θ = m/√(l(l + 1)).
            let size: f64 = (l * (l + 1.)).sqrt();
            assert!((a.run.q(SIZE).value() / (size * hbar) - 1.).abs() < 1e-12);
            assert!((a.run.q(LZ).value() - held * hbar).abs() < 1e-12 * hbar);
            assert!((a.run.q(THETA).value().cos() - held / size).abs() < 1e-9);
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..3 {
            let mut a = Algebra::new(
                &QUANTUM_ANGULAR_MOMENTUM_SPEC,
                QUANTUM_ANGULAR_MOMENTUM_PARAMS,
            );
            a.switch(part, false);
            a.step(crate::dt!(1. / 60.));
            let broken = a
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
