//! A drop of water, or a soap bubble with its two surfaces, made of its formulas: its
//! surface A = 4πr² holds the energy γ·A; growing by dr, its area grows by 8πr·dr and its
//! volume by 4πr²·dr, so the pressure inside pays the surface's energy when
//! Δp = n·γ·(8πr)/(4πr²) = 2nγ/r, n its surfaces. The smaller the drop, the harder it presses.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::volume_by_slices;
use crate::math::number::squared;
use crate::phys::energy::kept_along;
use crate::phys::fluids::pressure_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const TENSION: Slider<NewtonPerMetre> =
    Slider::new(0, Range::new("surface tension", 0.02, 0.08, 0.072));
const RADIUS: Slider<Millimetre> = Slider::new(1, Range::new("radius", 0.2, 5., 1.));
const SURFACES: Slider<count::Sides> = Slider::new(2, Range::new("surfaces", 1., 2., 1.).whole());

pub const SURFACE_TENSION_PARAMS: &[Param] = &[TENSION.param, RADIUS.param, SURFACES.param];

/// The letters of the form, each with the unit it is read in.
const GAMMA: Letter<NewtonPerMetre> = Letter::new("γ");
const R_MM: Letter<Millimetre> = Letter::new("r");
const N: Letter<count::Sides> = Letter::new("n");
const FOUR_PI: Letter<Pure> = Letter::new("4π");
const AREA: Letter<SquareMetre> = Letter::new("A");
const ENERGY: Letter<Joule> = Letter::new("E");
const GROW_A: Letter<Metre> = Letter::new("dA/dr");
const GROW_V: Letter<SquareMetre> = Letter::new("dV/dr");
const SHARE: Letter<PerMetre> = Letter::new("dA/dV");
const DP: Letter<Pascal> = Letter::new("Δp");

/// r = r in mm · 1/1000; A = 4π·r² (power's own square), E = n·γ·A; dA/dr = 2·4π·r,
/// dV/dr = 4π·r²; Δp = (n·γ·dA/dr)/(dV/dr), the surface's pull round over the area it acts on
/// (pressure's own). The root is Δp.
pub fn surface_tension_form() -> Form {
    let b = Build::<Second>::new();
    let gamma = b.slider(TENSION, GAMMA);
    let rmm = b.slider(RADIUS, R_MM);
    let n = b.slider(SURFACES, N);
    // The radius in metres, for the formulas.
    let r = b.scaled(rmm, &[b.convert(1e-3)]);
    let four_pi = b.constant_as(4. * PI, FOUR_PI);
    b.hush(four_pi);
    let r2 = squared(&b, r);
    let area = b.named(b.mul(four_pi, r2), AREA);
    b.named(b.mul3(n, gamma, area), ENERGY);
    let two = b.number(2.);
    let grow_a = b.named(b.mul3(two, four_pi, r), GROW_A);
    let grow_v = b.named(b.mul(four_pi, r2), GROW_V);
    b.named(grow_a / grow_v, SHARE);
    let dp = b.named(pressure_of(&b, b.mul3(n, gamma, grow_a), grow_v), DP);
    b.root(dp);
    b.finish()
}

/// The pressure apart: 2nγ/r.
fn laplace(gamma: Q<NewtonPerMetre>, r: Q<Millimetre>, n: f64) -> Q<Pascal> {
    (gamma / r.to::<Metre>()).to::<Pascal>() * (2. * n)
}

fn rows(run: &Run) -> Vec<Observable> {
    let (gamma, r, n) = (run.q(GAMMA), run.q(R_MM), run.q(N).value());
    let r_m = r.to::<Metre>();
    let surface: Q<Joule> = (gamma * r_m * r_m).to::<Joule>() * (4. * PI * n);
    vec![
        Row::new("pressure inside, above outside", run.q(DP))
            .against(laplace(gamma, r, n))
            .row(),
        // The energy kept growing the drop from nothing against its surface's pull inwards,
        // n·γ·dA/dr, by potential energy's own law, against n·γ·4πr² worked apart.
        Row::new(
            "surface's energy",
            // The law's number, in joules (SI by construction).
            Q::<Joule>::from_si(kept_along(
                |x| -n * gamma.value() * 8. * PI * x,
                0.,
                r_m.value(),
            )),
        )
        .against(surface)
        .row(),
        Row::new("area", run.q(AREA)).row(),
        // The drop's volume, its round slices π(r² − x²) added up across it (a volume by its
        // slices, its own law), against 4πr³/3.
        Row::new(
            "the drop's volume, by its slices",
            // The law's number, in cubic metres (SI by construction).
            Q::<CubicMetre>::from_si(volume_by_slices(
                |x| PI * (r_m.value() * r_m.value() - x * x),
                -r_m.value(),
                r_m.value(),
            )),
        )
        .against(Q::<CubicMetre>::from_si(4. / 3. * PI * r_m.value().powi(3)))
        .row(),
    ]
}

/// The drop's middle and stage units a millimetre.
const MIDDLE: [f32; 2] = [0.45, 0.5];
const SCALE: f32 = 0.07;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let r = SCALE * run.q(R_MM).value() as f32;
    algebra::places(
        run,
        &[
            R_MM.at([MIDDLE[0] + r / 2., MIDDLE[1] - 0.02]),
            GAMMA.at([MIDDLE[0] - r * 0.7, MIDDLE[1] - r * 0.7]),
            N.at([MIDDLE[0] + r * 0.7, MIDDLE[1] - r * 0.7]),
            AREA.at([MIDDLE[0], MIDDLE[1] - r - 0.04]),
            ENERGY.at([MIDDLE[0] + 0.08, MIDDLE[1] - r - 0.04]),
            GROW_A.at([MIDDLE[0] - r - 0.05, MIDDLE[1]]),
            GROW_V.at([MIDDLE[0] - r - 0.05, MIDDLE[1] + 0.05]),
            SHARE.at([MIDDLE[0] - r * 0.7, MIDDLE[1] + r * 0.7]),
            DP.at([MIDDLE[0], MIDDLE[1] + 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The drop (or the bubble, its film's two surfaces) as large as the model's radius; round
    // its surface, arrows pressing outwards as long as the model's Δp against the most the
    // sliders allow (on a square-root scale), the push the surface holds in.
    let r = SCALE * run.q(R_MM).value() as f32;
    let n = run.q(N).value();
    if n > 1.5 {
        stage.ring(MIDDLE, r, kit::pen::LINE, ink::COOL, 0.9, 0.3);
        stage.ring(MIDDLE, r * 0.97, kit::pen::FINE, ink::COOL, 0.7, 0.2);
    } else {
        stage.disc(MIDDLE, r, kit::shade(ink::COOL, 0.55), 0.9, 0.);
        stage.ring(MIDDLE, r, kit::pen::FINE, ink::COOL, 0.9, 0.3);
    }
    let most = laplace(TENSION.max(), RADIUS.min(), 2.).value();
    let dp = run.q(DP).value();
    let len = 0.02 + 0.12 * (dp / most).max(0.).sqrt() as f32;
    for k in 0..12 {
        let a = f64::from(k) * PI / 6.;
        let (c, s) = (a.cos() as f32, a.sin() as f32);
        let from = [MIDDLE[0] + c * r * 0.6, MIDDLE[1] - s * r * 0.6];
        let to = [from[0] + c * len, from[1] - s * len];
        stage.arrow(from, to, kit::pen::FINE, ink::HOT, 0.85, 0.3);
    }
    stage.tag(
        [MIDDLE[0], MIDDLE[1] + r + 0.08],
        format!("Δp = {dp} Pa", dp = crate::short(dp)),
        ink::INK,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (gamma, n) = (run.q(GAMMA), run.q(N).value());
    let top = laplace(gamma, RADIUS.min(), n).value();
    Graph::<Millimetre, Pascal>::new(
        Axis::new("radius", 0., 5.),
        Axis::new("pressure inside, above outside", 0., top),
    )
    .law(move |r| laplace(gamma, r, n))
    .now((run.q(R_MM), run.q(DP)), ink::HOT)
    .done()
}

pub static SURFACE_TENSION_SPEC: Spec = Spec::new(surface_tension_form, rows, draw, plot, places);

pub const SURFACE_TENSION: crate::Lens = crate::Lens {
    scale: Some(-3),
    params: SURFACE_TENSION_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("surface-tension", "4B", |_| {
        Box::new(Algebra::new(&SURFACE_TENSION_SPEC, SURFACE_TENSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn drop(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&SURFACE_TENSION_SPEC, SURFACE_TENSION_PARAMS);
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
    fn the_pressure_inside_is_two_n_gamma_over_r() {
        for (gamma, mm, n) in [(0.072, 1., 1.), (0.025, 5., 2.), (0.08, 0.2, 1.)] {
            let m = drop(&[gamma, mm, n], None);
            // Apart: Δp = 2nγ/r, E = nγ·4πr².
            let r = mm / 1000.;
            let dp = 2. * n * gamma / r;
            assert!((m.run.q(DP).value() / dp - 1.).abs() < 1e-12, "{dp}");
            let e = n * gamma * 4. * PI * r * r;
            assert!((m.run.q(ENERGY).value() / e - 1.).abs() < 1e-12);
        }
        // A bubble presses twice as hard as a drop of its size; half the size, twice as hard.
        let one = drop(&[0.072, 1., 1.], None).run.q(DP).value();
        let two = drop(&[0.072, 1., 2.], None).run.q(DP).value();
        let half = drop(&[0.072, 0.5, 1.], None).run.q(DP).value();
        assert!((two / one - 2.).abs() < 1e-12 && (half / one - 2.).abs() < 1e-12);
    }

    #[test]
    fn the_surface_s_energy_is_the_energy_kept_growing_it_against_its_pull() {
        let m = drop(&[0.025, 5., 2.], None);
        let energy = || row(&m, "surface's energy").and_then(|o| o.off());
        assert!(energy().is_some_and(|x| x < 1e-6));
        let wrong = crate::law::wrong("potential-energy", energy);
        assert!(wrong.is_some_and(|x| x > 0.2), "{wrong:?}");
    }

    #[test]
    fn taking_away_the_share_or_the_pressure_breaks_it() {
        for i in 0..2 {
            let m = drop(&[0.072, 1., 1.], Some(i));
            assert!(
                row(&m, "pressure inside, above outside")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.5),
                "{i}"
            );
        }
    }
}
