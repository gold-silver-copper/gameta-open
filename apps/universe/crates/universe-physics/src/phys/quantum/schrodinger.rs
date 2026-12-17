//! An electron's wave packet in a box, moved on by Schrödinger's equation iħ∂ψ/∂t =
//! −(ħ²/2m)∂²ψ/∂x², its real and imaginary parts at each of a row of places each turning the
//! other on (the i), the second difference of the neighbours the ∂²/∂x². The chance of
//! finding it somewhere stays one, its energy stays what it was, and its middle runs at ħk/m.

use super::kernel::{
    E_EV, HBAR, IM, K, M, RE, chances, elapsed, hbar, metres, packet_norm, wavenumber_of,
};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::mode_shape;
use crate::math::functions::exp_of;
use crate::math::number::{power_of, squared};
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::slope_along;
use crate::phys::constants::ELECTRON_MASS;
use crate::phys::energy::kept_of;
use crate::phys::quantum::chance;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The electron's energy.
const ENERGY: Slider<ElectronVolt> = Slider::new(0, Range::new("electron's energy", 4., 24., 12.));

pub const SCHRODINGER_PARAMS: &[Param] = &[ENERGY.param];

/// Places across the box, the box's width, the packet's start and width.
pub const SITES: usize = 240;
const WIDTH: f64 = 2e-9;
const START: f64 = 0.5e-9;
const SPREAD: f64 = 0.12e-9;
/// How long a run lasts, s: before the packet reaches the far wall.
const RUN: f64 = 0.3e-15;

fn dx() -> f64 {
    WIDTH / (SITES + 1) as f64
}

static LAW: Law = Law::new("schrodinger");

/// Schrödinger's equation, its own law, as a law called: in a pull `v` at the energy `e` (both
/// eV), Hψ = Eψ bends the wave as ψ″ = (V − E)·ψ/(ħ²/2m), `psi` there, ħ²/2m in eV·nm².
pub fn wave_curvature(v: f64, e: f64, psi: f64) -> f64 {
    LAW.gives((v - e) / super::matter_wave::HBAR2_2M * psi)
}

/// Schrödinger's equation's own law, as a law called: how fast a level of energy `e` turns its
/// phase, iħ∂ψ/∂t = Eψ, at E/ħ.
pub fn phase_rate(e: Q<Joule>) -> Q<RadianPerSecond> {
    LAW.gives((e / hbar()).to())
}

/// The size that makes the chances at all the places add to one.
fn norm() -> f64 {
    packet_norm(SITES, dx(), START, SPREAD)
}

const DX: Letter<Metre> = Letter::new("Δx");
const X: Letter<Metre> = Letter::new("x");
const A: Letter<Pure> = Letter::new("A");
const KIN: Letter<Joule> = Letter::new("ħ²/2mΔx²");
const LAP_RE: Letter<Pure> = Letter::new("δ²Re ψ");
const LAP_IM: Letter<Pure> = Letter::new("δ²Im ψ");
const RATE_RE: Letter<PerSecond> = Letter::new("∂Re ψ/∂t");
const RATE_IM: Letter<PerSecond> = Letter::new("∂Im ψ/∂t");

/// k = √(2mE)/ħ; on each place j of the row: x = j·Δx; at the start ψ = A·e^(−((x − x₀)/σ)²/2)·e^(ikx); the
/// neighbours' second difference δ²ψ; ∂Re ψ/∂t = −(ħ²/2mΔx²)·δ²Im ψ/ħ, ∂Im ψ/∂t =
/// (ħ²/2mΔx²)·δ²Re ψ/ħ.
pub fn schrodinger_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SITES));
    let (hbar, k) = wavenumber_of(&b, ENERGY);
    let two = b.number(2.);
    let dx = b.constant_as(dx(), DX);
    let j = b.site();
    let x = b.named(b.mul(j, dx), X);
    let x0 = b.constant::<Metre>(START, "x₀");
    let sigma = b.constant::<Metre>(SPREAD, "σ");
    let a = b.constant_as(norm(), A);
    b.mark(a, "the chances add to one", 0., None);
    let u = (x - x0) / sigma;
    let half = b.number(-0.5);
    let u2 = squared(&b, u);
    let bell = exp_of(&b, b.mul(half, u2));
    let envelope = b.mul(a, bell);
    let phase = b.mul(k, x);
    let (cos, sin) = (cosine(&b, phase), sine(&b, phase));
    // The packet's parts each one card of the wave they make: their own hushed.
    for n in [u2, bell, cos, sin] {
        b.hush(n);
    }
    let re0 = b.mul(envelope, cos);
    let im0 = b.mul(envelope, sin);
    let re = b.integral::<Pure>(Some(re0));
    b.named(re, RE);
    let im = b.integral::<Pure>(Some(im0));
    b.named(im, IM);
    let lap = |of, name_l, name_r| {
        let l = b.neighbour(of, -1, name_l);
        let r = b.neighbour(of, 1, name_r);
        l + r - b.mul(two, of)
    };
    let lap_re = b.named(lap(re, "Re ψ(j − 1)", "Re ψ(j + 1)"), LAP_RE);
    let lap_im = b.named(lap(im, "Im ψ(j − 1)", "Im ψ(j + 1)"), LAP_IM);
    // The second difference of the neighbours, ∂²/∂x² on the places, of both parts.
    b.join(lap_re, lap_im);
    b.hush(lap_re);
    // ħ²/2mΔx², its squares by the power's own law.
    let kin = b.constant_as(
        power_of(super::kernel::hbar().value(), 2)
            / (2. * ELECTRON_MASS.value() * power_of(self::dx(), 2)),
        KIN,
    );
    b.hush(kin);
    let i_turn = b.number(1.);
    b.mark(i_turn, "the i: each part turns the other", 0., None);
    let rate_re = b.named(-(b.mul3(i_turn, kin, lap_im) / hbar), RATE_RE);
    let rate_im = b.named(b.mul3(i_turn, kin, lap_re) / hbar, RATE_IM);
    b.feed(re, rate_re);
    b.feed(im, rate_im);
    b.root(re);
    b.finish()
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.again();
    }
}

/// The energy, the sum over neighbouring places of (ħ²/2mΔx²)|ψ(j + 1) − ψ(j)|², the walls
/// holding ψ at nothing.
fn energy_of(re: &[f64], im: &[f64]) -> Q<ElectronVolt> {
    let dx = metres(dx());
    let kin = hbar() * hbar() / (ELECTRON_MASS * (dx * dx) * 2.);
    let at = |v: &[f64], j: i64| {
        if j < 0 {
            0.
        } else {
            v.get(j as usize).copied().unwrap_or(0.)
        }
    };
    let n = re.len() as i64;
    let e: f64 = (-1..n)
        .map(|j| {
            let (dr, di) = (at(re, j + 1) - at(re, j), at(im, j + 1) - at(im, j));
            dr * dr + di * di
        })
        .sum();
    (kin * e).to()
}

/// The wave's number at energy `e`, apart: √(2mE)/ħ, 1/m.
fn wavenumber(e: Q<ElectronVolt>) -> f64 {
    ((ELECTRON_MASS * e * 2.).sqrt() / hbar())
        .to::<PerMetre>()
        .value()
}

/// The packet's middle apart: from x₀ at the group speed ħk/m.
fn middle_law(e: Q<ElectronVolt>, t: Q<Second>) -> Q<Nanometre> {
    let k = Q::<PerMetre>::new(1.) * wavenumber(e);
    let speed = hbar() * k / ELECTRON_MASS;
    (Q::<Metre>::new(START) + (speed * t).to()).to()
}

/// The packet at the start, apart from the form, on the same places.
fn start_packet(e: Q<ElectronVolt>) -> (Vec<f64>, Vec<f64>) {
    let k = wavenumber(e);
    let a = norm();
    (1..=SITES)
        .map(|j| {
            let x = j as f64 * dx();
            let u = (x - START) / SPREAD;
            let env = a * (-0.5 * u * u).exp();
            (env * (k * x).cos(), env * (k * x).sin())
        })
        .unzip()
}

/// Where the packet's middle is now: the places weighed by the chance at each.
fn middle(run: &Run) -> Q<Nanometre> {
    let p = chances(run);
    let total: f64 = p.iter().sum();
    let mean = p
        .iter()
        .enumerate()
        .map(|(j, c)| c * (j + 1) as f64 * dx())
        .sum::<f64>()
        / total.max(1e-12);
    metres(mean).to()
}

/// The packet's momentum, ħ∫(Re ψ·∂Im ψ/∂x − Im ψ·∂Re ψ/∂x) dx, ψ's slopes along the places
/// by the partial derivative's own law (in the middle of each pair of places, ψ running
/// straight between them), over ħk: one if it moves as fast as its waves say.
fn momentum_share(re: &[f64], im: &[f64], k: f64) -> f64 {
    let at = |v: &[f64], x: f64| {
        let j = x.floor().max(0.) as usize;
        let (a, b) = (
            v.get(j).copied().unwrap_or(0.),
            v.get(j + 1).copied().unwrap_or(0.),
        );
        a + (b - a) * (x - j as f64)
    };
    let sum: f64 = (0..re.len().saturating_sub(1))
        .map(|j| {
            let mid = [j as f64 + 0.5, 0., 0.];
            let (r, i) = (at(re, mid[0]), at(im, mid[0]));
            r * slope_along(|p| at(im, p[0]), mid, 0) - i * slope_along(|p| at(re, p[0]), mid, 0)
        })
        .sum();
    sum / (k * dx())
}

/// The wave's share in the box's level `n` (separation's shape of the mode, sin(nπx/L), on the
/// places), of its chance anywhere: |∑ψ·sin(nπx/L)|² over the mode's own size, (sites + 1)/2.
fn mode_share(re: &[f64], im: &[f64], n: f64, shape: impl Fn(f64, f64) -> f64) -> f64 {
    let along = |v: &[f64]| -> f64 {
        v.iter()
            .enumerate()
            .map(|(j, p)| p * shape(n, (j + 1) as f64 * dx()))
            .sum()
    };
    let total: f64 = re.iter().zip(im).map(|(a, b)| chance(*a, *b)).sum();
    chance(along(re), along(im)) * 2. / (SITES + 1) as f64 / total.max(1e-300)
}

fn rows(run: &Run) -> Vec<Observable> {
    let total: f64 = chances(run).iter().sum();
    let (re, im) = match (run.form.named(RE.name), run.form.named(IM.name)) {
        (Some(r), Some(i)) => (run.along(r), run.along(i)),
        _ => (Vec::new(), Vec::new()),
    };
    let e = run.q(E_EV);
    let (re0, im0) = start_packet(e);
    // Apart: the middle runs at ħk/m (the packet's group speed) from x₀.
    let law = middle_law(e, elapsed(run));
    let moving = momentum_share(&re, &im, wavenumber(e));
    // The box's level nearest the packet's waves: its share of the wave only turns its phase.
    let n = (wavenumber(e) * WIDTH / std::f64::consts::PI)
        .round()
        .max(1.);
    let share = mode_share(&re, &im, n, |n, x| mode_shape(n, WIDTH, x));
    let share_law = mode_share(&re0, &im0, n, |n, x| {
        (n * std::f64::consts::PI * x / WIDTH).sin()
    });
    vec![
        Row::new(
            "chance of finding it anywhere",
            (Q::<Pure>::new(1.) * total).to::<Percent>(),
        )
        .against(Q::<Pure>::new(1.).to())
        .row(),
        Row::new("its middle", middle(run)).against(law).row(),
        // Its momentum from how ψ turns along the places, a share of ħk.
        Row::new(
            "its momentum, by ψ's slopes, of ħk",
            Q::<Pure>::new(1.) * moving,
        )
        .against(Q::new(1.))
        .row(),
        Row::new(
            "its share in the box's level nearest",
            (Q::<Pure>::new(1.) * share).to::<Percent>(),
        )
        .against((Q::<Pure>::new(1.) * share_law).to())
        .row(),
        Row::new("its energy", energy_of(&re, &im))
            .against(energy_of(&re0, &im0))
            .row(),
        // Energy conserved: what the start's energy leaves for now, nothing else taking any.
        Row::new(
            "its energy, the start's kept",
            kept_of(&[energy_of(&re0, &im0).to()], &[]).to::<ElectronVolt>(),
        )
        .against(energy_of(&re, &im))
        .row(),
    ]
}

/// The box on the stage: its walls' x and the line ψ is drawn about.
const LEFT: f32 = 0.15;
const RIGHT: f32 = 1.35;
const LINE: f32 = 0.6;

fn at(x: f64) -> f32 {
    LEFT + (RIGHT - LEFT) * (x / WIDTH) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = chances(run);
    let (j, _) = p.iter().enumerate().fold(
        (0, 0.),
        |(bj, bv), (j, v)| if *v > bv { (j, *v) } else { (bj, bv) },
    );
    let peak = at((j + 1) as f64 * dx());
    algebra::places(
        run,
        &[
            // The wave's parts where the electron is likeliest; the rest spread along the box.
            RE.at([peak, LINE - 0.2]),
            IM.at([peak + 0.06, LINE - 0.2]),
            LAP_IM.at([0.25, 0.9]),
            RATE_RE.at([0.65, LINE + 0.12]),
            RATE_IM.at([0.85, LINE + 0.12]),
            X.at([1.05, LINE + 0.12]),
            DX.at([1.25, LINE + 0.12]),
            K.at([0.42, 0.9]),
            E_EV.at([0.59, 0.9]),
            A.at([0.93, 0.9]),
            HBAR.at([1.1, 0.9]),
            M.at([1.27, 0.9]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The box's walls; along it the chance of finding the electron at each place (|ψ|²,
    // glowing) and the wave's real part (thin), each place's values from the form.
    kit::support(stage, [LEFT, 0.2], [LEFT, 0.8], -1.);
    kit::support(stage, [RIGHT, 0.2], [RIGHT, 0.8], 1.);
    stage.line(
        [LEFT, LINE],
        [RIGHT, LINE],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    let p = chances(run);
    let top = norm() * norm();
    let pts: Vec<[f32; 2]> = p
        .iter()
        .enumerate()
        .map(|(j, c)| [at((j + 1) as f64 * dx()), LINE - 0.3 * (c / top) as f32])
        .collect();
    kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    if let Some(re) = run.form.named(RE.name) {
        let wave: Vec<[f32; 2]> = run
            .along(re)
            .iter()
            .enumerate()
            .map(|(j, v)| [at((j + 1) as f64 * dx()), LINE - 0.15 * (v / norm()) as f32])
            .collect();
        stage.path(&wave, kit::pen::HAIR, ink::VIOLET, 0.7, 0.);
    }
    stage.tag(
        [LEFT, 0.12],
        "blue: |ψ|²; violet: Re ψ",
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [LEFT, 0.95],
        format!("{} fs", crate::short(run.t() * 1e15)),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let e = run.q(E_EV);
    Graph::<Second, Nanometre>::new(Axis::new("time", 0., RUN), Axis::new("its middle", 0., 2.))
        .law(|t| middle_law(e, t))
        .now((elapsed(run), middle(run)), ink::COOL)
        .done()
}

pub static SCHRODINGER_SPEC: Spec = Spec {
    h: crate::step!(4e-19),
    pace: |_| RUN / 3.,
    after: Some(after),
    ..Spec::new(schrodinger_form, rows, draw, plot, places)
};

pub const SCHRODINGER: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("schrodinger"),
    params: SCHRODINGER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("schrodinger", "4E", |_| {
        Box::new(Algebra::new(&SCHRODINGER_SPEC, SCHRODINGER_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_chance_and_the_energy_are_kept_and_the_middle_runs_at_hbar_k_over_m() {
        for e in [4., 12., 24.] {
            let mut m = Algebra::new(&SCHRODINGER_SPEC, SCHRODINGER_PARAMS);
            m.set(&[e]);
            for _ in 0..90 {
                m.step(crate::dt!(1. / 60.));
            }
            for o in m.observables() {
                assert!(o.off().is_some_and(|off| off < 0.02), "{e}: {o:?}");
            }
            // Closed form apart: k = √(2mE)/ħ, 17.75/nm at 12 eV.
            let k = wavenumber(Q::new(e));
            assert!(
                (k / (17.747e9 * (e / 12f64).sqrt()) - 1.).abs() < 1e-3,
                "{k}"
            );
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..3 {
            let mut m = Algebra::new(&SCHRODINGER_SPEC, SCHRODINGER_PARAMS);
            m.switch(part, false);
            for _ in 0..90 {
                m.step(crate::dt!(1. / 60.));
            }
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
