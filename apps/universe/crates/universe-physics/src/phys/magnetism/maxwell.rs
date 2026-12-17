//! Maxwell's equations on a flat grid of cells Δ wide (and d deep), made of their formulas:
//! in each cell the fields Ex, Ey (across the page) and Hz (out of it), each turned by the
//! others' curl: μ₀·∂Hz/∂t = −(∂Ey/∂x − ∂Ex/∂y) (Faraday), ε₀·∂E/∂t = curl of Hz − J (Ampère
//! with Maxwell's displacement current). A current I₀ sin ωt runs up one cell in the middle;
//! the charge it carries piles up at its ends, and the field round that end tells it (Gauss),
//! while round every cell the field's circulation is the flux's change (Faraday).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::size_of;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::{circulation_from_curl, curl_z, divergence_2d, outward_flux};
use crate::phys::constants::{PERMEABILITY, PERMITTIVITY};
use crate::phys::electricity::charge_within;
use crate::phys::kinematics::measure::time;
use crate::phys::magnetism::{displacement_density, drive_of};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const PEAK: Slider<Ampere> = Slider::new(0, Range::new("source's peak current", 1., 10., 5.));
const FREQUENCY: Slider<Hertz> = Slider::new(1, Range::new("source's frequency", 1e9, 4e9, 2.2e9));

pub const MAXWELL_PARAMS: &[Param] = &[PEAK.param, FREQUENCY.param];

/// The grid: cells across and up, their width and depth.
const SIDE: usize = 31;
const CELL: Q<Centimetre> = Q::new(1.);
const DEPTH: Q<Centimetre> = Q::new(1.);
/// The source's cell (from 1), which is also the cell whose circulation is read.
const MIDDLE: usize = SIDE.div_ceil(2);
const LOOP: (usize, usize) = (MIDDLE, MIDDLE);

/// The letters of the form, each with the unit it is read in.
const I0: Letter<Ampere> = Letter::new("I₀");
const F: Letter<Hertz> = Letter::new("f");
const MU: Letter<HenryPerMetre> = Letter::new("μ₀");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const DX: Letter<Metre> = Letter::new("Δ");
const EX: Letter<VoltPerMetre> = Letter::new("Ex");
const EY: Letter<VoltPerMetre> = Letter::new("Ey");
const HZ: Letter<AmperePerMetre> = Letter::new("Hz");
const J: Letter<AmperePerSquareMetre> = Letter::new("J");
const EY_RIGHT: Letter<VoltPerMetre> = Letter::new("Ey(i + 1, j)");
const EX_UP: Letter<VoltPerMetre> = Letter::new("Ex(i, j + 1)");
/// The names E's curl and spreading are kept under (in V/m², a unit no lens reads).
const CURL: &str = "∇×E";
const DIV: &str = "∇·E";

/// Faraday's law in Maxwell's form: the magnetic field changes against the electric field's
/// curl, ∂B/∂t = −∇×E (or μ₀ times H's change).
fn turned_by_e<'b, D: Dimension>(curl_e: N<'b, D>) -> N<'b, D> {
    -curl_e
}

/// Ampère's law with Maxwell's displacement current in empty space: the electric field
/// changes as `k` times the magnetic field's curl (k = c² for B, 1/ε₀ for H).
fn turned_by_curl<'b, K: Times<D>, D>(k: N<'b, K>, curl: N<'b, D>) -> N<'b, <K as Times<D>>::Out> {
    k * curl
}

/// Maxwell's equations, as a part of another lens's form: how fast the magnetic field changes
/// where the electric field curls by `curl_e`, ∂B/∂t = −∇×E, marked there as this lens.
pub fn faraday_turn<'b, T: Unit, D: Dimension>(b: &'b Build<T>, curl_e: N<'b, D>) -> N<'b, D> {
    b.entry("maxwell", || {
        let r = turned_by_e(curl_e);
        b.mark(r, "E's curl turns B", 0., Some("maxwell"));
        r
    })
}

/// Maxwell's equations, as a part of another lens's form: how fast the electric field
/// changes where a magnetic field curls by `curl`, `k` times it (c² for B: ∂E/∂t = c²·∇×B),
/// marked there as this lens.
pub fn ampere_turn<'b, T: Unit, K: Times<D>, D>(
    b: &'b Build<T>,
    k: N<'b, K>,
    curl: N<'b, D>,
) -> N<'b, <K as Times<D>>::Out> {
    b.entry("maxwell", || {
        let r = turned_by_curl(k, curl);
        b.mark(r, "B's curl turns E", 0., Some("maxwell"));
        r
    })
}

/// [`faraday_turn`] and [`ampere_turn`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    faraday_turn(&b, b.constant::<Volt>(1., "curl E"));
    ampere_turn(&b, b.number(2.), b.constant::<Tesla>(1., "curl B"));
    b.finish()
}

/// Ex(i, j), Ey(i, j), Hz(i, j) on a Yee grid, each an integral:
/// Hz' = −((Ey(i + 1, j) − Ey) − (Ex(i, j + 1) − Ex))/(μ₀Δ),
/// Ex' = (Hz − Hz(i, j − 1))/(ε₀Δ), Ey' = (−(Hz − Hz(i − 1, j))/Δ − J)/ε₀,
/// J = I₀ sin 2πft/(Δd) in the middle cell, 0 elsewhere.
pub fn maxwell_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.grid(SIDE, SIDE));
    let i0 = b.slider(PEAK, I0);
    let f = b.slider(FREQUENCY, F);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    let dx = b.constant_as(CELL.to::<Metre>().value(), DX);
    let depth = b.constant::<Metre>(DEPTH.to::<Metre>().value(), "d");
    b.hush(depth);
    let (i, j) = (b.place(0), b.place(1));
    let middle = b.number(MIDDLE as f64);
    // The source's one cell, where both offsets from the middle are of size none (under a
    // quarter of a cell: a whole offset is none or one or more).
    let quarter = b.number(0.25);
    let off_i = size_of(&b, i - middle);
    let off_j = size_of(&b, j - middle);
    b.join(off_j, off_i);
    let here = b.mul(b.less(off_i, quarter), b.less(off_j, quarter));
    let swing = sine(&b, b.mul3(b.number(TAU), f, b.t()));
    let current = b.named(b.mul3(here, i0, swing) / b.mul(dx, depth), J);
    let ex = b.integral::<VoltPerMetre>(None);
    b.named(ex, EX);
    let ey = b.integral::<VoltPerMetre>(None);
    b.named(ey, EY);
    let hz = b.integral::<AmperePerMetre>(None);
    b.named(hz, HZ);
    let ey_right = b.beside(ey, 1, 0, EY_RIGHT.name);
    let ex_up = b.beside(ex, 0, 1, EX_UP.name);
    let hz_down = b.beside(hz, 0, -1, "Hz(i, j − 1)");
    let hz_left = b.beside(hz, -1, 0, "Hz(i − 1, j)");
    for n in [ey_right, ex_up] {
        b.hush(n);
    }
    for n in [hz_down, hz_left] {
        b.hush(n);
    }
    // E's curl (its own law on the grid) turns H: Faraday's law, μ₀·∂H/∂t = −∇×E.
    let curl_e = curl_z(&b, [ey_right, ey, ex_up, ex], dx);
    b.with(|f| f.name(curl_e.id, CURL));
    let turn_h = turned_by_e(curl_e) / mu;
    b.feed(hz, turn_h);
    // H's curl turns E: Ampère's law with Maxwell's displacement current, ε₀·∂E/∂t = ∇×H − J.
    let per_eps = b.number(1.) / eps;
    let along_x = turned_by_curl(per_eps, (hz - hz_down) / dx);
    let along_y = turned_by_curl(per_eps, -((hz - hz_left) / dx));
    // E spreading out of each node (the divergence's own law on the grid): where charge is.
    let ex_left = b.beside(ex, -1, 0, "Ex(i − 1, j)");
    let ey_down = b.beside(ey, 0, -1, "Ey(i, j − 1)");
    b.hush(ex_left);
    b.hush(ey_down);
    let div = divergence_2d(&b, [ex, ex_left, ey, ey_down], dx);
    b.with(|f| f.name(div.id, DIV));
    b.feed(ex, along_x);
    b.feed(ey, along_y - current / eps);
    b.root(hz);
    b.finish()
}

fn site(i: usize, j: usize) -> usize {
    (j - 1) * SIDE + (i - 1)
}

fn along(run: &Run, l: &str) -> Vec<f64> {
    run.form.named(l).map_or_else(Vec::new, |i| run.along(i))
}

/// E's flux out of the node at the source's upper end, (Ex(i, j) − Ex(i − 1, j) + Ey(i, j) −
/// Ey(i, j − 1))·Δ·d.
fn gauss_flux(run: &Run) -> Q<VoltMetre> {
    let ex = crate::phys::electricity::along_of(run, EX);
    let ey = crate::phys::electricity::along_of(run, EY);
    let at = |v: &[Q<VoltPerMetre>], i: usize, j: usize| {
        v.get(site(i, j)).copied().unwrap_or(Q::new(0.))
    };
    let (i, j) = (MIDDLE, MIDDLE + 1);
    let out = at(&ex, i, j) - at(&ex, i - 1, j) + at(&ey, i, j) - at(&ey, i, j - 1);
    (out * CELL.to::<Metre>() * DEPTH.to::<Metre>()).to()
}

/// The law's charge carried up so far: ∫ I₀ sin ωt dt = I₀(1 − cos ωt)/ω.
fn law_charge(values: &[f64], t: Q<Second>) -> Q<Nanocoulomb> {
    let w = angular(FREQUENCY.read(values));
    let phase: Q<Radian> = (w * t).to();
    (PEAK.read(values) * (1. - phase.cos()) / w).to()
}

/// A volt: the unit the circulation and the flux's change are taken in.
const VOLT: Q<Volt> = Q::new(1.);

/// The read cell's circulation of E and its flux's change over the last two steps (of equal
/// length as the frames mostly are): (the circulation's mean by Simpson's rule, −ΔΦ/Δt).
fn faraday_pair(run: &Run) -> Option<(Q<Volt>, Q<Volt>)> {
    let names = [EX.name, EY.name, EY_RIGHT.name, EX_UP.name, HZ.name];
    let h: Vec<Vec<[f64; 2]>> = names
        .iter()
        .map(|n| run.form.named(n).map_or(Vec::new(), |i| run.history(i)))
        .collect();
    let three = |v: &Vec<[f64; 2]>| -> Option<[[f64; 2]; 3]> {
        let n = v.len();
        Some([*v.get(n.checked_sub(3)?)?, *v.get(n - 2)?, *v.last()?])
    };
    let kept: Vec<[[f64; 2]; 3]> = h.iter().map(three).collect::<Option<_>>()?;
    let [ex, ey, ey_r, ex_u, hz] = [0, 1, 2, 3, 4].map(|k| kept.get(k).copied());
    let (ex, ey, ey_r, ex_u, hz) = (ex?, ey?, ey_r?, ex_u?, hz?);
    let (d1, d2) = (hz[1][0] - hz[0][0], hz[2][0] - hz[1][0]);
    if d1 <= 0. || d2 <= 0. {
        return None;
    }
    let dx = CELL.to::<Metre>().value();
    let at = |a: &[[f64; 2]; 3], k: usize| a.get(k).map_or(0., |p| p[1]);
    let round = |k: usize| (at(&ex, k) + at(&ey_r, k) - at(&ex_u, k) - at(&ey, k)) * dx;
    let flux = |k: usize| PERMEABILITY.value() * at(&hz, k) * dx * dx;
    // Steps of unequal length: the last one alone, by the trapezoid.
    let (mean, dphi) = if (d2 / d1 - 1.).abs() < 1e-6 {
        (
            (round(0) + 4. * round(1) + round(2)) / 6.,
            (flux(2) - flux(0)) / (d1 + d2),
        )
    } else {
        ((round(1) + round(2)) / 2., (flux(2) - flux(1)) / d2)
    };
    // Faraday: the drive the flux's change makes round the cell.
    let drive = drive_of(WEBER * dphi, SECOND, 1.);
    Some((VOLT * mean, drive))
}

/// Ampère–Maxwell at the read cell, across its last two steps (of equal length): ε₀ ∂Ex/∂t,
/// from Ex's change over both, against H's curl there, (Hz − Hz(i, j − 1))/Δ, its mean over
/// them by Simpson's rule (Ex carries no current: J runs along y).
fn ampere_pair(run: &Run) -> Option<(Q<AmperePerSquareMetre>, Q<AmperePerSquareMetre>)> {
    let names = [EX.name, HZ.name, "Hz(i, j − 1)"];
    let h: Vec<Vec<[f64; 2]>> = names
        .iter()
        .map(|n| run.form.named(n).map_or(Vec::new(), |i| run.history(i)))
        .collect();
    let three = |v: &Vec<[f64; 2]>| -> Option<[[f64; 2]; 3]> {
        let n = v.len();
        Some([*v.get(n.checked_sub(3)?)?, *v.get(n - 2)?, *v.last()?])
    };
    let kept: Vec<[[f64; 2]; 3]> = h.iter().map(three).collect::<Option<_>>()?;
    let [ex, hz, hz_down] = [0, 1, 2].map(|k| kept.get(k).copied());
    let (ex, hz, hz_down) = (ex?, hz?, hz_down?);
    let (d1, d2) = (ex[1][0] - ex[0][0], ex[2][0] - ex[1][0]);
    if d1 <= 0. || (d2 / d1 - 1.).abs() > 1e-6 {
        return None;
    }
    let per = SECOND * (d1 + d2);
    let change = displacement_density(VOLT_PER_METRE * (ex[2][1] - ex[0][1]), per);
    let c = [
        hz[0][1] - hz_down[0][1],
        hz[1][1] - hz_down[1][1],
        hz[2][1] - hz_down[2][1],
    ];
    let mean = (c[0] + 4. * c[1] + c[2]) / 6.;
    let curl = (AMPERE_PER_METRE * mean / CELL.to::<Metre>()).to();
    Some((change, curl))
}

/// A second, a volt and an ampere a metre: the units the grid's steps and fields are kept in.
const SECOND: Q<Second> = Q::new(1.);
const VOLT_PER_METRE: Q<VoltPerMetre> = Q::new(1.);
const AMPERE_PER_METRE: Q<AmperePerMetre> = Q::new(1.);
const WEBER: Q<Weber> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);

/// The read cell watched.
fn after(run: &mut Run) {
    run.watch(site(LOOP.0, LOOP.1));
}

/// The value of the grid's node named `name` in cell (`i`, `j`).
fn cell(run: &Run, name: &str, i: usize, j: usize) -> f64 {
    along(run, name).get(site(i, j)).copied().unwrap_or(0.)
}

/// What the divergence theorem finds round the source's top: ∭∇·E dV over a ball of the
/// node's room (Δ²d), the node's divergence even through it.
fn divergence_theorem(run: &Run) -> Option<Q<VoltMetre>> {
    let div = cell(run, DIV, MIDDLE, MIDDLE + 1);
    let room = (CELL.to::<Metre>() * CELL.to::<Metre>() * DEPTH.to::<Metre>()).value();
    let radius = (room * 3. / (4. * std::f64::consts::PI)).cbrt();
    outward_flux(|_| div, [0.; 3], radius, 8).map(|v| VOLT_METRE * v)
}

/// What Stokes's theorem finds round the read cell: ∬(∇×E)·dA over a disc of the cell's face
/// (Δ²), the cell's curl even across it.
fn stokes(run: &Run) -> Option<Q<Volt>> {
    let curl = cell(run, CURL, LOOP.0, LOOP.1);
    let face = CELL.to::<Metre>().value();
    let radius = face / std::f64::consts::PI.sqrt();
    circulation_from_curl(|_| curl, [0.; 3], [0., 0., 1.], radius, 8).map(|v| VOLT * v)
}

/// A volt a metre: the unit E's flux through a node is read in.
const VOLT_METRE: Q<VoltMetre> = Q::new(1.);

fn rows(run: &Run) -> Vec<Observable> {
    let t = time(run);
    let law = law_charge(&run.params, t);
    let flux = gauss_flux(run);
    // The charge at the source's top: E's flux out of its node over 1/ε₀ (Gauss's law), and
    // E's spreading there times ε₀ and the node's room (the divergence).
    let room = CELL.to::<Metre>() * CELL.to::<Metre>() * DEPTH.to::<Metre>();
    let spread: Q<Nanocoulomb> =
        (PERMITTIVITY * (VOLT_PER_METRE * cell(run, DIV, MIDDLE, MIDDLE + 1) / METRE) * room).to();
    let mut out = vec![
        Row::new(
            "charge the field round the end tells",
            charge_within(flux).to::<Nanocoulomb>(),
        )
        .against(law)
        .row(),
        Row::new("charge, ε₀∇·E in its room", spread)
            .against(law)
            .row(),
    ];
    if let Some(found) = divergence_theorem(run) {
        out.push(
            Row::new("∭∇·E dV there, the divergence theorem's", found)
                .against(flux)
                .checks("divergence-theorem")
                .row(),
        );
    }
    if let Some((round, change)) = faraday_pair(run) {
        out.push(
            Row::new("−dΦ/dt through a cell, Faraday's", change)
                .against(round)
                .row(),
        );
        // E round the read cell now, its four sides.
        let (i, j) = LOOP;
        let now = (cell(run, EX.name, i, j) + cell(run, EY.name, i + 1, j)
            - cell(run, EX.name, i, j + 1)
            - cell(run, EY.name, i, j))
            * CELL.to::<Metre>().value();
        if let Some(found) = stokes(run) {
            out.push(
                Row::new("∬∇×E·dA over it, Stokes's", found)
                    .against(VOLT * now)
                    .checks("stokes")
                    .row(),
            );
        }
    }
    if let Some((change, curl)) = ampere_pair(run) {
        out.push(
            Row::new("ε₀ ∂Ex/∂t at the source, displacement", change)
                .against(curl)
                .row(),
        );
    }
    let t: Q<Second> = time(run);
    out.push(Row::new("time", t.to::<Picosecond>()).row());
    out
}

/// The grid on the stage: its top-left corner and side.
const CORNER: [f32; 2] = [0.45, 0.08];
const DRAWN: f32 = 0.82;

fn cell_at(i: usize, j: usize) -> ([f32; 2], [f32; 2]) {
    let w = DRAWN / SIDE as f32;
    let x = CORNER[0] + (i - 1) as f32 * w;
    let y = CORNER[1] + DRAWN - j as f32 * w;
    ([x, y], [x + w, y + w])
}

fn draw(run: &Run, stage: &mut Stage) {
    let hz = along(run, HZ.name);
    // Each field's pattern to its own largest, dimmed as the source's current is below its most.
    let share = (PEAK.read(&run.params) / PEAK.max()).value();
    let top = hz.iter().fold(1e-30, |m: f64, v| m.max(v.abs())) / share.max(1e-9);
    // Hz in each cell: warm out of the page, cool into it, as strong as it is.
    for j in 1..=SIDE {
        for i in 1..=SIDE {
            let v = hz.get(site(i, j)).copied().unwrap_or(0.) / top;
            let c = ink::mix(
                ink::DIM,
                if v >= 0. { ink::HOT } else { ink::COOL },
                v.abs().sqrt() as f32,
            );
            let (a, z) = cell_at(i, j);
            stage.rect(a, z, 0., c, 0.9, 0.);
        }
    }
    // E as arrows on every third cell, from the form's Ex and Ey there.
    let (ex, ey) = (along(run, EX.name), along(run, EY.name));
    let e_top = ex.iter().chain(&ey).fold(1e-30, |m: f64, v| m.max(v.abs())) / share.max(1e-9);
    for j in (2..=SIDE).step_by(3) {
        for i in (2..=SIDE).step_by(3) {
            let (a, z) = cell_at(i, j);
            let c = [(a[0] + z[0]) / 2., (a[1] + z[1]) / 2.];
            let k = site(i, j);
            let (x, y) = (
                ex.get(k).copied().unwrap_or(0.) / e_top,
                ey.get(k).copied().unwrap_or(0.) / e_top,
            );
            let len = 0.035 * (x * x + y * y).sqrt().sqrt() as f32;
            let norm = (x * x + y * y).sqrt().max(1e-12);
            if len > 0.004 {
                let d = [(x / norm) as f32 * len, -(y / norm) as f32 * len];
                stage.arrow(
                    c,
                    [c[0] + d[0], c[1] + d[1]],
                    kit::pen::HAIR,
                    ink::GOLD,
                    0.8,
                    0.,
                );
            }
        }
    }
    // The source, and the cell read round.
    let (a, z) = cell_at(MIDDLE, MIDDLE);
    stage.line(
        [(a[0] + z[0]) / 2., z[1]],
        [(a[0] + z[0]) / 2., a[1]],
        kit::pen::LINE,
        ink::GOLD,
        1.,
        0.5,
    );
    let (a, z) = cell_at(LOOP.0, LOOP.1);
    kit::outline(stage, a, z, kit::pen::FINE, ink::GREEN, 1.);
    kit::note(
        stage,
        "a current up the middle cell; Hz warm out of the page, cool in; E gold",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let w = FREQUENCY.read(&values).value() * TAU;
    let span = 2. * TAU / w;
    let t0 = (run.t() - span).max(0.);
    let most = (PEAK.max() * 2. / angular(FREQUENCY.min()))
        .to::<Nanocoulomb>()
        .value();
    Graph::<Second, Nanocoulomb>::new(
        Axis::new("time", t0, t0 + span),
        Axis::new("charge at the source's end", 0., most),
    )
    .law(move |t| law_charge(&values, t))
    .measured(
        "the field tells",
        Trace::Dots,
        [(time(run), charge_within(gauss_flux(run)).to())],
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, z) = cell_at(LOOP.0, LOOP.1);
    let c = [(a[0] + z[0]) / 2., (a[1] + z[1]) / 2.];
    let (s, t) = cell_at(MIDDLE, MIDDLE);
    let src = [(s[0] + t[0]) / 2., (s[1] + t[1]) / 2.];
    algebra::places(
        run,
        &[
            HZ.at(c),
            EX.at([c[0], z[1]]),
            EY.at([a[0], c[1]]),
            EY_RIGHT.at([z[0], c[1]]),
            EX_UP.at([c[0], a[1]]),
            J.at(src),
            I0.at([src[0] - 0.03, src[1]]),
            F.at([src[0] + 0.03, src[1]]),
            MU.at([CORNER[0] - 0.04, 0.2]),
            EPS.at([CORNER[0] - 0.04, 0.3]),
            DX.at([CORNER[0] - 0.04, 0.4]),
        ],
    )
}

/// The small step, at the cell read round.
fn spots(_: &Run) -> Vec<Option<[f32; 2]>> {
    let (a, z) = cell_at(LOOP.0, LOOP.1);
    vec![Some([(a[0] + z[0]) / 2., (a[1] + z[1]) / 2.])]
}

pub static MAXWELL_SPEC: Spec = Spec {
    h: crate::step!(5e-12),
    // A fifth of a nanosecond of the fields' time a second of the viewer's.
    pace: |_| 2e-10,
    after: Some(after),
    spots,
    ..Spec::new(maxwell_form, rows, draw, plot, places)
};

pub const MAXWELL: crate::Lens = crate::Lens {
    scale: Some(-2),
    params: MAXWELL_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("maxwell", "4C", |_| {
        Box::new(Algebra::new(&MAXWELL_SPEC, MAXWELL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_field_tells_the_charge_carried_and_circulates_as_the_flux_changes() {
        let mut m = Algebra::new(&MAXWELL_SPEC, MAXWELL_PARAMS);
        m.set(&[5., 2e9]);
        for k in 0..240 {
            m.step(crate::dt!(1. / 60.));
            // Closed form: 5 A (1 − cos ωt)/ω at ω = 2π × 2 GHz, in nC.
            let t = m.run.t();
            let want = 5. * (1. - (TAU * 2e9 * t).cos()) / (TAU * 2e9) * 1e9;
            let got = charge_within(gauss_flux(&m.run))
                .to::<Nanocoulomb>()
                .value();
            assert!(
                (got - want).abs() < 1e-3 * 5. / (TAU * 2e9) * 1e9,
                "{k} {t}: {got} {want}"
            );
            // Ampère–Maxwell at the source: ε₀ ∂Ex/∂t is H's curl there.
            if let Some((change, curl)) = ampere_pair(&m.run).filter(|_| k > 90) {
                let scale = change.value().abs().max(curl.value().abs()).max(1e-6);
                assert!(
                    (change.value() - curl.value()).abs() < 0.02 * scale,
                    "{k}: {change:?} {curl:?}"
                );
            }
            // Round a cell, once the wave has come past it and swings smoothly.
            if let Some((round, change)) = faraday_pair(&m.run).filter(|_| k > 90) {
                let scale = change.value().abs().max(round.value().abs()).max(1e-6);
                assert!(
                    (round.value() - change.value()).abs() < 0.02 * scale + 1e-9,
                    "{k}: {round:?} {change:?}"
                );
            }
        }
        // Without E's curl nothing turns H (the parts: the source's cell by order, its sine,
        // the curl, the divergence).
        let mut m = Algebra::new(&MAXWELL_SPEC, MAXWELL_PARAMS);
        m.switch(2, false);
        for _ in 0..120 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(along(&m.run, HZ.name).iter().all(|v| v.abs() < 1e-12));
    }
}
