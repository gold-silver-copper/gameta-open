//! A liquid between two still plates, set going from rest by a steady pressure drop, made of
//! the Navier–Stokes equation for flow along the channel: each thin layer's speed grows by
//! ∂u/∂t = G/ρ + ν·∂²u/∂y², the pressure's gradient pushing and the laplacian of the speed
//! (each layer against its two neighbours) dragging, the liquid at rest against both plates.
//! It settles into the parabola u = (G/2η)·y·(h − y), as the closed form's series of dying
//! sines says.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::vector_calculus::{gradient_in, laplacian_on, slope_along};
use crate::phys::fluids::spreading;
use crate::phys::letters::{RHO, U, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The layers the channel's height is cut into (odd, so one lies in the middle).
pub const LAYERS: usize = 31;

/// The sliders, each in its unit.
const DROP: Slider<PascalPerMetre> =
    Slider::new(0, Range::new("pressure drop a metre", 2., 50., 20.));
const ETA: Slider<MilliPascalSecond> = Slider::new(1, Range::new("viscosity", 1., 50., 10.));
const HEIGHT: Slider<Millimetre> = Slider::new(2, Range::new("channel's height", 2., 20., 10.));

pub const NAVIER_STOKES_PARAMS: &[Param] = &[DROP.param, ETA.param, HEIGHT.param];

/// The letters of the form, each with the unit it is read in.
const G: Letter<PascalPerMetre> = Letter::new("G");
const ETA_M: Letter<MilliPascalSecond> = Letter::new("η");
const H_MM: Letter<Millimetre> = Letter::new("h");
const DY: Letter<Metre> = Letter::new("Δy");
const NU: Letter<SquareMetrePerSecond> = Letter::new("ν");
const S: Letter<Pure> = Letter::new("s");
const BELOW: Letter<MetrePerSecond> = Letter::new("u₋");
const ABOVE: Letter<MetrePerSecond> = Letter::new("u₊");
const DRAG: Letter<MetrePerSecondSquared> = Letter::new("ν·∂²u/∂y²");
const FALL: Letter<Pascal> = Letter::new("p₀ − p");
const SLOPE: Letter<PascalPerMetre> = Letter::new("∇(p₀ − p)");
const PUSH: Letter<MetrePerSecondSquared> = Letter::new("∇(p₀ − p)/ρ");
const RATE: Letter<MetrePerSecondSquared> = Letter::new("∂u/∂t");

/// Water's density, kg/m³.
const DENSITY: f64 = 1000.;

/// Δy = h/N; per layer j: u = ∫ ∂u/∂t dt from rest,
/// ∂u/∂t = ∇(p₀ − p)/ρ + ν·(u₊ − 2u + u₋)/Δy², the push the gradient's own of the
/// pressure's fall along the channel, p₀ − p = G·x; ν = η/ρ; past either plate the liquid's
/// mirror, so the plate, half a layer out, is at rest:
/// u± = u(j ± 1) − u·(1 − s(j ± 1)), s = 1 in every layer (0 past the plates).
/// x = ∫u dt, how far the layer has carried its dye. The root is u.
pub fn navier_stokes_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(LAYERS));
    let g = b.slider(DROP, G);
    let eta = b.slider(ETA, ETA_M);
    let hmm = b.slider(HEIGHT, H_MM);
    let rho = b.constant_as(DENSITY, RHO);
    let milli = b.convert(1e-3);
    let per = b.number(1. / LAYERS as f64);
    let dy = b.named(b.scaled(hmm, &[milli, per]), DY);
    let one = b.number(1.);
    let u = b.integral_as(U);
    let layer = b.named(b.integral::<Pure>(Some(one)), S);
    let still = b.constant::<PerSecond>(0., "");
    b.feed(layer, still);
    let (s_lo, s_hi) = (
        b.neighbour(layer, -1, "s(j − 1)"),
        b.neighbour(layer, 1, "s(j + 1)"),
    );
    let (u_lo, u_hi) = (
        b.neighbour(u, -1, "u(j − 1)"),
        b.neighbour(u, 1, "u(j + 1)"),
    );
    // The layer markers and the neighbours read are the lattice's bookkeeping: no cards.
    for n in [layer, s_lo, s_hi] {
        b.hush(n);
    }
    b.hush(u_lo);
    b.hush(u_hi);
    let below = b.named(u_lo - b.mul(u, one - s_lo), BELOW);
    let above = b.named(u_hi - b.mul(u, one - s_hi), ABOVE);
    let nu = b.named(spreading(&b, b.scaled(eta, &[milli]), rho), NU);
    // How far the layer is below its neighbours' mean, the laplacian's own, dragged by ν.
    let drag = b.named(b.mul(nu, laplacian_on(&b, u, &[below, above], dy)), DRAG);
    // The pressure's fall along the channel, G a metre: its gradient (the gradient's own) is the
    // push on each cubic metre.
    let along = b.axis::<Metre>(0);
    let fall = b.named(b.mul(g, along), FALL);
    b.hush(fall);
    let [slope] = gradient_in(&b, fall, [along]).xs;
    let slope = b.named(slope, SLOPE);
    let push = b.named(slope / rho, PUSH);
    let rate = b.named(push + drag, RATE);
    b.feed(u, rate);
    let x = b.integral_as(X);
    b.feed(x, u);
    b.root(u);
    b.finish()
}

/// The numbers of the run, in SI: the pressure drop a metre, the viscosity, the height.
fn numbers(run: &Run) -> (f64, f64, f64) {
    (
        run.q(G).value(),
        run.q(ETA_M).to::<PascalSecond>().value(),
        run.q(H_MM).to::<Metre>().value(),
    )
}

/// The time the slowest dying sine takes to fall by e: h²/(π²ν), s.
fn settle(run: &Run) -> f64 {
    let (_, eta, h) = numbers(run);
    h * h / (PI * PI * eta / DENSITY)
}

/// The closed form from rest, apart: u(y, t) = (G/2η)·y·(h − y) less, for each odd n,
/// (4Gh²/(ηπ³n³))·sin(nπy/h)·e^(−n²t/τ), τ = h²/(π²ν); m/s.
fn speed_at(g: f64, eta: f64, h: f64, y: f64, t: f64) -> f64 {
    let tau = h * h / (PI * PI * eta / DENSITY);
    let dying: f64 = (0..200)
        .map(|k| f64::from(2 * k + 1))
        .map(|n| {
            4. * g * h * h / (eta * PI.powi(3) * n.powi(3))
                * (n * PI * y / h).sin()
                * (-n * n * t / tau).exp()
        })
        .sum();
    g / (2. * eta) * y * (h - y) - dying
}

/// The flow a metre wide, apart: Gh³/(12η) less, for each odd n, (8Gh³/(ηπ⁴n⁴))·e^(−n²t/τ).
fn flow_at(g: f64, eta: f64, h: f64, t: f64) -> f64 {
    let tau = h * h / (PI * PI * eta / DENSITY);
    let dying: f64 = (0..200)
        .map(|k| f64::from(2 * k + 1))
        .map(|n| 8. * g * h.powi(3) / (eta * PI.powi(4) * n.powi(4)) * (-n * n * t / tau).exp())
        .sum();
    g * h.powi(3) / (12. * eta) - dying
}

/// The drag of the liquid on a plate, the closed form's, apart: η·∂u/∂y at y = 0, the settled
/// G·h/2 less, for each odd n, (4Gh/(π²n²))·e^(−n²t/τ); Pa.
fn plate_drag_at(g: f64, eta: f64, h: f64, t: f64) -> f64 {
    let tau = h * h / (PI * PI * eta / DENSITY);
    let dying: f64 = (0..200)
        .map(|k| f64::from(2 * k + 1))
        .map(|n| 4. * g * h / (PI * PI * n * n) * (-n * n * t / tau).exp())
        .sum();
    g * h / 2. - dying
}

/// The layers' speeds as one profile across the channel, m/s at `y` from the floor (in layers'
/// thickness `dy`): straight between the layers' middles, and past the floor the liquid's
/// mirror (as the form has it).
fn profile(speeds: &[f64], dy: f64, y: f64) -> f64 {
    if y < 0. {
        return -profile(speeds, dy, -y);
    }
    let s = y / dy - 0.5;
    let j = s.floor();
    let at = |k: f64| {
        if k < 0. {
            -speeds.first().copied().unwrap_or(0.)
        } else {
            speeds.get(k as usize).copied().unwrap_or(0.)
        }
    };
    at(j) + (s - j) * (at(j + 1.) - at(j))
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = run.t();
    let (g, eta, h) = numbers(run);
    let speeds = run.form.named(U.name).map_or(Vec::new(), |i| run.along(i));
    let middle = speeds.get(LAYERS / 2).copied().unwrap_or(0.);
    let flow: f64 = speeds.iter().sum::<f64>() * h / LAYERS as f64;
    vec![
        Row::new(
            "speed in the middle",
            // The kernel's number, in metres a second (SI by construction).
            Q::<MetrePerSecond>::from_si(middle).to::<MillimetrePerSecond>(),
        )
        .against(Q::<MetrePerSecond>::from_si(speed_at(g, eta, h, h / 2., t)).to())
        .row(),
        Row::new(
            "flow a metre wide",
            // The kernel's number is in SI by construction.
            Q::<SquareMetrePerSecond>::from_si(flow),
        )
        .against(Q::from_si(flow_at(g, eta, h, t)))
        .row(),
        // The drag on the floor, η times the speed's slope across the channel there (the
        // partial derivative's own, along the share of the height, over the height), against
        // the closed form's.
        Row::new(
            "the liquid's drag on the floor",
            // The slope's number, in pascals (SI by construction).
            Q::<Pascal>::from_si(
                eta * slope_along(|p| profile(&speeds, 1. / LAYERS as f64, p[0]), [0.; 3], 0) / h,
            ),
        )
        .against(Q::from_si(plate_drag_at(g, eta, h, t)))
        .row(),
        // The kernel's number, in seconds (SI by construction).
        Row::new("time", Q::<Second>::from_si(t)).row(),
    ]
}

/// The profile sets in about three seconds of the viewer's time.
fn pace(run: &Run) -> f64 {
    settle(run)
}

/// Steps well under Δy²/(2ν); from rest again after 4.3 of the slowest sine's times.
fn after(run: &mut Run) {
    let (_, eta, h) = numbers(run);
    let dy = h / LAYERS as f64;
    run.steps.h = crate::Step::new(0.2 * dy * dy / (eta / DENSITY)).unwrap_or(run.steps.h);
    if run.t() > 4.3 * settle(run) {
        run.restart();
    }
}

/// The channel on the stage: its floor, the stage units a millimetre of its height, where the
/// dye is laid, the stage length a whole run's travel in the middle is drawn.
const FLOOR: f32 = 0.78;
const ACROSS: f32 = 0.05;
const START: f32 = 0.2;
const ALONG: f32 = 0.6;

fn draw(run: &Run, stage: &mut Stage) {
    // The plates; the liquid; a dye line laid across at the start, each layer of it carried as
    // far as the model's x; an arrow in every third layer as long as its speed against the
    // settled middle's; the settled parabola, gold, the law's.
    let (g, eta, h) = numbers(run);
    let top = FLOOR - ACROSS * (h * 1e3) as f32;
    kit::block(stage, [0.05, top], [0.95, FLOOR], ink::COOL, 0.);
    for y in [top, FLOOR] {
        stage.line([0.05, y], [0.95, y], kit::pen::BOLD, ink::WALL, 1., 0.);
    }
    let most = g * h * h / (8. * eta);
    let at = |j: usize| FLOOR - (FLOOR - top) * (j as f32 + 0.5) / LAYERS as f32;
    // The dye's travel drawn to a scale that keeps a whole run in the channel: the settled
    // middle's travel over 4.3 of the slowest sine's times is ALONG long.
    let reach = (most * 4.3 * settle(run)).max(1e-12);
    let xs = run.form.named(X.name).map_or(Vec::new(), |i| run.along(i));
    let dye: Vec<[f32; 2]> = xs
        .iter()
        .enumerate()
        .map(|(j, x)| [START + ALONG * (x / reach) as f32, at(j)])
        .collect();
    kit::glow_path(stage, &dye, 0.003, ink::VIOLET, 0.9);
    let speeds = run.form.named(U.name).map_or(Vec::new(), |i| run.along(i));
    for (j, v) in speeds.iter().enumerate().filter(|(j, _)| j % 3 == 1) {
        let len = 0.2 * (v / most.max(1e-12)) as f32;
        if len.abs() > 1e-3 {
            stage.arrow(
                [0.7, at(j)],
                [0.7 + len, at(j)],
                kit::pen::FINE,
                ink::HOT,
                0.9,
                0.2,
            );
        }
    }
    let law: Vec<[f32; 2]> = (0..=40)
        .map(|k| {
            let y = h * f64::from(k) / 40.;
            let v = g / (2. * eta) * y * (h - y);
            [
                0.7 + 0.2 * (v / most) as f32,
                FLOOR - (FLOOR - top) * (y / h) as f32,
            ]
        })
        .collect();
    stage.path(&law, kit::pen::HAIR, ink::GOLD, 0.8, 0.);
    stage.tag(
        [0.5, FLOOR + 0.07],
        "violet: dye laid across; red: each layer's speed; gold: the settled parabola",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (g, eta, h) = numbers(run);
    let t = run.t();
    let most = g * h * h / (8. * eta) * 1e3;
    let speeds = run.form.named(U.name).map_or(Vec::new(), |i| run.along(i));
    let points: Vec<(Q<Millimetre>, Q<MillimetrePerSecond>)> = speeds
        .iter()
        .enumerate()
        .map(|(j, v)| {
            let y = h * (j as f64 + 0.5) / LAYERS as f64;
            (
                // The kernel's number, in metres (SI by construction).
                Q::<Metre>::from_si(y).to(),
                Q::<MetrePerSecond>::from_si(*v).to(),
            )
        })
        .collect();
    Graph::<Millimetre, MillimetrePerSecond>::new(
        Axis::new("height across", 0., h * 1e3),
        Axis::new("speed", 0., most * 1.1),
    )
    .law(move |y| {
        // The kernel's number, in metres a second (SI by construction).
        Q::<MetrePerSecond>::from_si(speed_at(g, eta, h, y.to::<Metre>().value(), t)).to()
    })
    .law_named("settled", move |y| {
        let y = y.to::<Metre>().value();
        // The kernel's number, in metres a second (SI by construction).
        Q::<MetrePerSecond>::from_si(g / (2. * eta) * y * (h - y)).to()
    })
    .measured("layers", Trace::Dots, points, ink::HOT)
    .done()
}

pub static NAVIER_STOKES_SPEC: Spec = Spec {
    h: crate::step!(2e-5),
    pace,
    after: Some(after),
    ..Spec::new(navier_stokes_form, rows, draw, plot, algebra::unplaced)
};

pub const NAVIER_STOKES: crate::Lens = crate::Lens {
    scale: Some(-3),
    params: NAVIER_STOKES_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From rest"),
    ..crate::phys::spine::lens_of("navier-stokes", "4B", |_| {
        Box::new(Algebra::new(&NAVIER_STOKES_SPEC, NAVIER_STOKES_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run_for(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&NAVIER_STOKES_SPEC, NAVIER_STOKES_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn from_rest_the_layers_follow_the_dying_sines_into_the_parabola() {
        for (g, mpas, mm) in [(20., 10., 10.), (50., 1., 4.), (2., 50., 20.)] {
            // A second of the viewer's time is one slowest-sine time: after 50 frames the
            // profile is still growing, after 200 it has settled.
            for frames in [50, 200] {
                let m = run_for(&[g, mpas, mm], None, frames);
                let t = m.run.t();
                let (eta, h) = (mpas * 1e-3, mm * 1e-3);
                let speeds = m
                    .run
                    .form
                    .named(U.name)
                    .map_or(Vec::new(), |i| m.run.along(i));
                // Apart: the series from rest, and its settled middle G h²/(8η).
                let most = g * h * h / (8. * eta);
                for (j, v) in speeds.iter().enumerate() {
                    let y = h * (j as f64 + 0.5) / LAYERS as f64;
                    let law = speed_at(g, eta, h, y, t);
                    assert!(
                        (v - law).abs() < 1e-2 * most,
                        "{g} {mpas} {mm} {t} {j}: {v} {law}"
                    );
                }
            }
        }
        // Settled, the series is the parabola, and its flow is G h³/(12η).
        let (g, eta, h) = (20., 0.01, 0.01);
        assert!((speed_at(g, eta, h, h / 2., 1e3) - g * h * h / (8. * eta)).abs() < 1e-12);
        assert!((flow_at(g, eta, h, 1e3) / (g * h.powi(3) / (12. * eta)) - 1.).abs() < 1e-12);
        assert!(flow_at(g, eta, h, 0.).abs() < 1e-6 * g * h.powi(3) / eta);
    }

    #[test]
    fn taking_away_each_part_breaks_the_middle_speed() {
        // The parts in the form's order: the viscosity, the laplacian's drag, the gradient's push.
        for i in 0..3 {
            let m = run_for(&[20., 10., 10.], Some(i), 150);
            assert!(
                row(&m, "speed in the middle")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.5),
                "{i}"
            );
        }
    }
}
