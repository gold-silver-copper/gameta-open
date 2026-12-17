//! An electron's wave packet runs at a wall higher than its energy and thin. Schrödinger's
//! equation moves it on, place by place: most of it comes back, but inside the wall the wave
//! dies away as e^(−κx) rather than stopping dead, and what is left of it at the far side goes
//! on: the electron is found beyond the wall with a chance the plane waves' transmission
//! gives, averaged over the energies the packet is made of.

use super::kernel::{E_EV, E_J, HBAR, IM, K, M, RE, chances, hbar, packet_norm, wavenumber_of};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::functions::{exp, exp_of};
use crate::math::number::{less_than, power_of, size_of, square_root_of, squared};
use crate::math::trigonometry::{cosine, sine};
use crate::phys::constants::ELECTRON_MASS;
use crate::phys::quantum::dying_rate;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The electron's energy and the wall's thickness; the wall is 10 eV high.
const ENERGY: Slider<ElectronVolt> = Slider::new(0, Range::new("electron's energy", 3., 8., 6.));
const THICK: Slider<Nanometre> = Slider::new(1, Range::new("wall's thickness", 0.06, 0.25, 0.1));

pub const TUNNELLING_PARAMS: &[Param] = &[ENERGY.param, THICK.param];

/// The wall's height.
const HEIGHT: Q<ElectronVolt> = Q::new(10.);
/// Places along the line, the line's length, where the wall begins, the packet's start and
/// its width.
const SITES: usize = 400;
const LENGTH: f64 = 8e-9;
const WALL: f64 = 4e-9;
const START: f64 = 2.2e-9;
const SPREAD: f64 = 0.6e-9;

fn dx() -> f64 {
    LENGTH / (SITES + 1) as f64
}

/// The wave's number for an energy `e`, k = √(2mE)/ħ.
fn wavenumber(e: Q<ElectronVolt>) -> Q<PerMetre> {
    ((ELECTRON_MASS * e * 2.).sqrt() / hbar()).to()
}

/// How long a run lasts: long enough for the packet's middle to be well past the wall, at its
/// group speed ħk/m = √(2E/m).
fn run_time(e: Q<ElectronVolt>) -> f64 {
    let speed = square_root_of((e.to::<Joule>() * 2. / ELECTRON_MASS).value());
    (WALL - START + 1.6e-9) / speed
}

fn norm() -> f64 {
    packet_norm(SITES, dx(), START, SPREAD)
}

const L_NM: Letter<Nanometre> = Letter::new("L");
const L: Letter<Metre> = Letter::new("L (m)");
const X: Letter<Metre> = Letter::new("x");
const ENVELOPE: Letter<Pure> = Letter::new("A·e^(−u²/2)");
const V: Letter<Joule> = Letter::new("V");
const KIN: Letter<Joule> = Letter::new("ħ²/2mΔx²");
const RATE_RE: Letter<PerSecond> = Letter::new("∂Re ψ/∂t");
const RATE_IM: Letter<PerSecond> = Letter::new("∂Im ψ/∂t");

/// k = √(2mE)/ħ; on each place x = j·Δx: the wall V = 10 eV over the share of the place's
/// width (x − Δx/2 to x + Δx/2) that lies between WALL and WALL + L, so the wall is as thick
/// as L, not a whole number of places; at the start ψ = A·e^(−u²/2)·e^(ikx), u = (x − x₀)/σ;
/// Hψ = −(ħ²/2mΔx²)·δ²ψ + V·ψ; ∂Re ψ/∂t = H Im ψ/ħ, ∂Im ψ/∂t = −H Re ψ/ħ.
pub fn tunnelling_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SITES));
    let (hbar, k) = wavenumber_of(&b, ENERGY);
    let two = b.number(2.);
    let lnm = b.slider(THICK, L_NM);
    let to_m = b.convert(1e-9);
    b.hush(to_m);
    let l = b.named(b.mul(lnm, to_m), L);
    b.hush(l);
    let dx = b.constant::<Metre>(dx(), "Δx");
    let j = b.site();
    let x = b.named(b.mul(j, dx), X);
    b.hush(x);
    let wall = b.constant::<Metre>(WALL, "wall");
    let height = b.constant::<Joule>(HEIGHT.to::<Joule>().value(), "V₀");
    // The share of the place's width inside the wall: its centre's distance from the wall's
    // middle (order's size); the place and the wall overlap by l/2 + Δx/2 less that, as a
    // share of Δx: none when the place is wholly past the wall, whole when the overlap is a
    // place or more (each by order's which-is-less).
    let half_of = |n| b.mul(b.number(0.5), n);
    let middle = wall + half_of(l);
    let from_middle = size_of(&b, x - middle);
    let reach = half_of(l) + half_of(dx);
    let overlap = (reach - from_middle) / dx;
    let touches = less_than(&b, from_middle, reach);
    let whole = less_than(&b, dx, reach - from_middle);
    let inside = b.mul(touches, overlap - b.mul(whole, overlap - b.number(1.)));
    // Order is one part, however many of its laws the wall takes: one switch.
    for n in [touches, whole] {
        b.join(n, from_middle);
    }
    let v = b.named(b.mul(height, inside), V);
    // A wall of finite height.
    let x0 = b.constant::<Metre>(START, "x₀");
    let sigma = b.constant::<Metre>(SPREAD, "σ");
    let a = b.constant::<Pure>(norm(), "A");
    let u = (x - x0) / sigma;
    let half = b.number(-0.5);
    // The packet's shape, an exponential.
    let u2 = squared(&b, u);
    let bell = exp_of(&b, b.mul(half, u2));
    let envelope = b.named(b.mul(a, bell), ENVELOPE);
    let phase = b.mul(k, x);
    let (cos, sin) = (cosine(&b, phase), sine(&b, phase));
    // The packet's and the wall's parts each one card of what they make: their own hushed.
    for n in [u2, bell, cos, sin] {
        b.hush(n);
    }
    b.hush(from_middle);
    for n in [touches, whole] {
        b.hush(n);
    }
    let re = b.integral::<Pure>(Some(b.mul(envelope, cos)));
    b.named(re, RE);
    let im = b.integral::<Pure>(Some(b.mul(envelope, sin)));
    b.named(im, IM);
    let lap = |of, l_name, r_name| {
        let left = b.neighbour(of, -1, l_name);
        let right = b.neighbour(of, 1, r_name);
        left + right - b.mul(two, of)
    };
    let lap_re = lap(re, "Re ψ(j − 1)", "Re ψ(j + 1)");
    let lap_im = lap(im, "Im ψ(j − 1)", "Im ψ(j + 1)");
    // ħ²/2mΔx², its squares by the power's own law.
    let kin = b.constant_as(
        power_of(super::kernel::hbar().value(), 2)
            / (2. * ELECTRON_MASS.value() * power_of(self::dx(), 2)),
        KIN,
    );
    let h_re = b.mul(v, re) - b.mul(kin, lap_re);
    let h_im = b.mul(v, im) - b.mul(kin, lap_im);
    let i_turn = b.number(1.);
    b.mark(i_turn, "the i: each part turns the other", 0., None);
    let rate_re = b.named(b.mul(i_turn, h_im) / hbar, RATE_RE);
    let rate_im = b.named(-(b.mul(i_turn, h_re) / hbar), RATE_IM);
    b.feed(re, rate_re);
    b.feed(im, rate_im);
    b.root(re);
    b.finish()
}

static LAW: Law = Law::new("tunnelling");

/// Tunnelling's own law, as a law called: the chance e^(−2G) of getting through a wall whose
/// exponent, κ added up across it (G = ∫κ dx), is `g`.
pub fn chance_through(g: f64) -> f64 {
    LAW.gives(exp(-2. * g))
}

/// A plane wave's chance of going through a wall of height V₀ and thickness L, the law:
/// T = 1/(1 + V₀² sinh²(κL)/(4E(V₀ − E))), κ = √(2m(V₀ − E))/ħ, below the top; above it κ
/// is imaginary and sinh²(κL)/(V₀ − E) is sin²(k′L)/(E − V₀), k′ = √(2m(E − V₀))/ħ.
pub fn through_plane(e: Q<ElectronVolt>, thick: Q<Nanometre>) -> Q<Pure> {
    let one = Q::<Pure>::new(1.);
    if e.value() <= 0. {
        return Q::new(0.);
    }
    let gap = HEIGHT - e;
    let kl: Q<Pure> = ((ELECTRON_MASS * gap.abs() * 2.).sqrt() / hbar() * thick).to();
    let (x, s) = (kl.value(), if gap.value() >= 0. { 1. } else { -1. });
    // sinh²(x)/x² (sin²(x)/x² above the top), 1 at x = 0: the wall's L² m/2ħ² times it.
    let ratio = if x < 1e-6 {
        1.
    } else if s > 0. {
        (x.sinh() / x).powi(2)
    } else {
        (x.sin() / x).powi(2)
    };
    let squeeze: Q<Pure> =
        (HEIGHT * HEIGHT * ELECTRON_MASS * thick * thick / (e * hbar() * hbar() * 2.)).to();
    (one / (one + squeeze * ratio)).to()
}

/// A plane wave's chance through the wall below its top, with κ the finite well's own law:
/// T = 1/(1 + V₀² sinh²(κL)/(4E(V₀ − E))).
fn plane_by_its_dying(e: Q<ElectronVolt>, thick: Q<Nanometre>) -> Q<Pure> {
    let kl = (dying_rate(HEIGHT, e) * thick.to::<Metre>())
        .to::<Pure>()
        .value();
    let squeeze = (HEIGHT * HEIGHT / (e * (HEIGHT - e) * 4.))
        .to::<Pure>()
        .value();
    Q::<Pure>::new(1.) / (1. + squeeze * kl.sinh().powi(2))
}

/// The packet's chance of going through, the law averaged over it: each plane wave's chance
/// weighed by how much of its wavenumber the packet holds, a Gaussian about k of spread 1/σ.
pub fn through_packet(e: Q<ElectronVolt>, thick: Q<Nanometre>) -> Q<Pure> {
    let k0 = wavenumber(e);
    let sk: Q<PerMetre> = (Q::<Pure>::new(1.) / Q::<Metre>::new(SPREAD)).to();
    let samples = 400;
    let (mut w, mut t) = (0., Q::<Pure>::new(0.));
    for i in 0..samples {
        let k = k0 + sk * (-5. + 10. * (i as f64 + 0.5) / samples as f64);
        if k.value() <= 0. {
            continue;
        }
        let u: Q<Pure> = ((k - k0) / sk).to();
        let weight = (-u.value().powi(2)).exp();
        // The energy of the wavenumber k, ħ²k²/2m.
        let energy: Q<ElectronVolt> = (hbar() * k * (hbar() * k) / (ELECTRON_MASS * 2.)).to();
        w += weight;
        t = t + through_plane(energy, thick) * weight;
    }
    t / w.max(1e-300)
}

/// The chance now of finding it past the wall's far side.
fn beyond(run: &Run) -> f64 {
    let far = WALL + run.q(L).value();
    chances(run)
        .iter()
        .enumerate()
        .filter(|(j, _)| (*j + 1) as f64 * dx() >= far)
        .map(|(_, p)| p)
        .sum()
}

fn pace(run: &Run) -> f64 {
    run_time(run.q(E_EV)) / 3.5
}

/// The log holds the runs through one wall: its first entry [L, −1] names the wall's
/// thickness, the rest are [chance through, energy]; a new thickness starts it afresh.
fn measured(run: &Run) -> impl Iterator<Item = [f64; 2]> + '_ {
    let l = run.q(L_NM).value();
    let same = run.log.first().is_some_and(|h| h[1] < 0. && h[0] == l);
    run.log.iter().skip(1).filter(move |_| same).copied()
}

fn after(run: &mut Run) {
    if run.t() > run_time(run.q(E_EV)) {
        let (e, l) = (run.q(E_EV).value(), run.q(L_NM).value());
        if !run.log.first().is_some_and(|h| h[1] < 0. && h[0] == l) {
            run.log = vec![[l, -1.]];
        }
        run.log.retain(|q| q[1] != e);
        let through = beyond(run);
        run.log.push([through, e]);
        run.again();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (e, l) = (run.q(E_EV), run.q(L_NM));
    let share = Q::<Pure>::new(1.);
    let mut out = vec![
        Row::new(
            "found past the wall now",
            (share * beyond(run)).to::<Percent>(),
        )
        .row(),
        Row::new(
            "one plane wave's chance through",
            plane_by_its_dying(e, l).to::<Percent>(),
        )
        .against(through_plane(e, l).to())
        .row(),
    ];
    if let Some([through, _]) = measured(run).filter(|q| q[1] == e.value()).last() {
        out.insert(
            0,
            Row::new("came through the wall", (share * through).to::<Percent>())
                .against(through_packet(e, l).to())
                .row(),
        );
    }
    out
}

const LEFT: f32 = 0.08;
const RIGHT: f32 = 1.46;
const LINE: f32 = 0.7;

fn at(x: f64) -> f32 {
    LEFT + (RIGHT - LEFT) * (x / LENGTH) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let w = at(WALL);
    algebra::places(
        run,
        &[
            V.at([w, LINE - 0.45]),
            L.at([w, LINE + 0.06]),
            L_NM.at([w + 0.06, LINE + 0.06]),
            RE.at([0.3, LINE - 0.3]),
            IM.at([0.36, LINE - 0.3]),
            ENVELOPE.at([0.42, LINE - 0.3]),
            RATE_RE.at([0.3, LINE + 0.12]),
            RATE_IM.at([0.4, LINE + 0.12]),
            KIN.at([0.5, LINE + 0.12]),
            K.at([0.2, 0.92]),
            E_EV.at([0.26, 0.92]),
            E_J.at([0.32, 0.92]),
            HBAR.at([0.4, 0.92]),
            M.at([0.46, 0.92]),
            X.at([0.6, LINE + 0.06]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The wall, as high as it is against the electron's energy (a dashed line); the chance of
    // finding the electron at each place, |ψ|², from the form; how much is past the wall.
    let (w0, w1) = (at(WALL), at(WALL + run.q(L).value()));
    let top = 0.25;
    let level = LINE - (LINE - top) * (run.q(E_EV).value() / HEIGHT.value()) as f32;
    // The wall filled, as wide as it is (a line as thick as the wall).
    let half = ((w1 - w0) / 2.).max(0.002);
    stage.line(
        [w0 + half, top],
        [w0 + half, LINE],
        half,
        ink::MUTED,
        0.35,
        0.,
    );
    stage.rect(
        [w0, top],
        [w1.max(w0 + 0.003), LINE],
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    stage.line(
        [LEFT, level],
        [RIGHT, level],
        kit::pen::HAIR,
        ink::GOLD,
        0.5,
        0.,
    );
    stage.line(
        [LEFT, LINE],
        [RIGHT, LINE],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    let p = chances(run);
    let peak = norm() * norm();
    let pts: Vec<[f32; 2]> = p
        .iter()
        .enumerate()
        .map(|(j, c)| [at((j + 1) as f64 * dx()), LINE - 0.3 * (c / peak) as f32])
        .collect();
    kit::glow_path(stage, &pts, 0.002, ink::COOL, 0.9);
    // What is past the wall, drawn ten times taller so a small share shows.
    let far: Vec<[f32; 2]> = pts
        .iter()
        .zip(&p)
        .enumerate()
        .filter(|(j, _)| (*j + 1) as f64 * dx() >= WALL + run.q(L).value())
        .map(|(_, (q, c))| [q[0], LINE - 3. * (c / peak) as f32])
        .collect();
    stage.path(&far, kit::pen::HAIR, ink::GREEN, 0.8, 0.);
    stage.tag(
        [LEFT, 0.12],
        "blue: |ψ|²; green: past the wall, ten times taller; gold: the electron's energy",
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [w1 + 0.02, top],
        format!("{} eV", crate::short(HEIGHT.value())),
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let l = run.q(L_NM);
    Graph::<ElectronVolt, Percent>::new(
        Axis::new("electron's energy", 3., 8.),
        Axis::new("came through the wall", 0., 100.),
    )
    .law(|e| through_packet(e, l).to())
    .measured(
        "measured",
        Trace::Dots,
        measured(run).map(|q| {
            let (ev, share) = (Q::<ElectronVolt>::new(1.), Q::<Pure>::new(1.));
            (ev * q[1], (share * q[0]).to())
        }),
        ink::COOL,
    )
    .done()
}

pub static TUNNELLING_SPEC: Spec = Spec {
    h: crate::step!(1.5e-18),
    pace,
    after: Some(after),
    ..Spec::new(tunnelling_form, rows, draw, plot, places)
};

pub const TUNNELLING: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("tunnelling"),
    params: TUNNELLING_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("tunnelling", "4E", |_| {
        Box::new(Algebra::new(&TUNNELLING_SPEC, TUNNELLING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_packet_comes_through_as_the_plane_waves_say() {
        for (e, l) in [(6., 0.1), (4., 0.08), (7.5, 0.2)] {
            let mut m = Algebra::new(&TUNNELLING_SPEC, TUNNELLING_PARAMS);
            m.set(&[e, l]);
            for _ in 0..240 {
                m.step(crate::dt!(1. / 60.));
            }
            let got = measured(&m.run).last().map_or(f64::NAN, |q| q[0]);
            let law = through_packet(Q::new(e), Q::new(l)).value();
            assert!((got / law - 1.).abs() < 0.05, "{e} {l}: {got} {law}");
        }
        // The law by hand: at 6 eV, 10 eV high and 0.1 nm thick, κ = 10.246/nm,
        // T = 1/(1 + V₀²sinh²κL/(4E(V₀ − E))) = 0.3946; no wall, all of it goes through.
        let t = through_plane(Q::new(6.), Q::new(0.1)).value();
        assert!((t - 0.3946).abs() < 1e-3, "{t}");
        assert!((through_plane(Q::new(6.), Q::new(0.)).value() - 1.).abs() < 1e-12);
    }

    #[test]
    fn a_wall_a_little_thicker_lets_less_through() {
        // Neon: the wall covered whole places of Δx = 8 nm/401 = 0.01995 nm, from 4 nm (place
        // 200.5): walls 0.061 and 0.069 nm thick both covered places 201 to 203, so both let
        // the same share through. The smooth wall's law, κ = √(2m·4 eV)/ħ = 10.246/nm,
        // T = 1/(1 + V₀²sinh²κL/(4E(V₀ − E))) = 1/(1 + 1.0417 sinh²κL): 68.4% at 0.061 nm,
        // 62.0% at 0.069 nm. (Neon's 0.079 nm reached place 204 here.)
        let through = |l: f64| {
            let mut m = Algebra::new(&TUNNELLING_SPEC, TUNNELLING_PARAMS);
            m.set(&[6., l]);
            for _ in 0..240 {
                m.step(crate::dt!(1. / 60.));
            }
            measured(&m.run).last().map_or(f64::NAN, |q| q[0])
        };
        let (thin, thick) = (through(0.061), through(0.069));
        assert!(thin - thick > 0.04, "{thin} {thick}");
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..3 {
            let mut m = Algebra::new(&TUNNELLING_SPEC, TUNNELLING_PARAMS);
            m.switch(part, false);
            for _ in 0..240 {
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
