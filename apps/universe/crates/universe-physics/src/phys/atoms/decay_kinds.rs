//! Two nuclei of the measured table on the bench, one that decays by alpha (a helium-4 nucleus
//! out, Z − 2, A − 4) and one by beta: beta minus (a neutron becomes a proton: an electron and
//! an antineutrino out, Z + 1) or beta plus (a proton becomes a neutron: a positron and a
//! neutrino out, Z − 1). The energy each releases, Q, is what the binding energies gain: for
//! alpha B(daughter) + B(⁴He) − B(parent), for beta ± (B(daughter) − B(parent)) ± (m(n) −
//! m(¹H))c², less 2m(e)c² for beta plus. An alpha and its daughter fly apart with equal and
//! opposite momenta, so the alpha takes Q·m(d)/(m(d) + m(α)); it has less energy than the
//! daughter's Coulomb wall is high, and leaves by tunnelling, its half-life the alpha decay
//! model's. In beta decay three share the energy of the level fed: the lepton's kinetic energy
//! spreads as beta decay's law says (the Fermi function times the room the two leptons have),
//! and its half-life is Fermi's rule's.

use super::alpha_decay::{self, Found, find, half_life_of};
use super::beta_decay::{self, emitters, half_life, half_life_apart};
use super::binding_energy::{
    DALTON_ENERGY, binding, draw_named, draw_nucleus, name, nuclear_radius,
};
use super::kernel::uniform;
use crate::algebra::ensemble;
use crate::kit::{self, Graph};
use crate::math::functions::ln;
use crate::nuclides::{Nuclide, nuclide};
use crate::phys::constants::ELECTRON_MASS;
use crate::phys::relativity::energy_of_mass;
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink,
};

/// The kind of a decay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Alpha,
    BetaMinus,
    BetaPlus,
}

/// The alpha emitters of the list (parent Z, A); the beta emitters are beta decay's.
pub const ALPHAS: &[(u32, u32)] = &[(84, 210), (88, 226), (94, 239), (95, 243)];

/// The emitters on the bench: the one of each kind whose parent's A is nearest (the alpha's is the A
/// of the pinned alpha decay; the beta's is in no equation the lens pins).
const ALPHA_PARENT: Slider<count::Nucleons> = Slider::new(
    0,
    Range::new("the alpha emitter's nucleons", 210., 243., 226.)
        .whole()
        .sym("A"),
);
const BETA_PARENT: Slider<count::Nucleons> = Slider::new(
    1,
    Range::new("the beta emitter's nucleons", 3., 214., 60.).whole(),
);

pub const DECAY_KINDS_PARAMS: &[Param] = &[ALPHA_PARENT.param, BETA_PARENT.param];

/// How many decays of the beta emitter are sampled.
pub const DECAYS_SAMPLED: usize = 400;

/// The fastest product crosses its band in this many seconds, after a pause; then it is shown
/// flown a while.
const FLIGHT: Q<Second> = Q::new(1.4);
const PAUSE: Q<Second> = Q::new(0.3);
const SHOWN: Q<Second> = Q::new(0.8);

const MEV: Q<MegaelectronVolt> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const ELECTRON: Q<count::Electrons> = Q::new(1.);

/// The daughter of a decay of `kind` from (z, a).
pub fn daughter(kind: Kind, z: u32, a: u32) -> (u32, u32) {
    match kind {
        Kind::Alpha => (z.saturating_sub(2), a.saturating_sub(4)),
        Kind::BetaMinus => (z + 1, a),
        Kind::BetaPlus => (z.saturating_sub(1), a),
    }
}

/// A mass as energy, mc², by mass–energy's own law.
fn mev(m: Q<Dalton>) -> Q<MegaelectronVolt> {
    energy_of_mass(m.to()).to()
}

/// The electron's rest energy, by mass–energy's own law.
fn electron_rest() -> Q<MegaelectronVolt> {
    energy_of_mass(ELECTRON_MASS).to()
}

/// A decay on the bench: its kind, parent and daughter, from the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decay {
    pub kind: Kind,
    pub parent: Nuclide,
    pub daughter: Nuclide,
    pub helium: Nuclide,
}

impl Decay {
    fn of(kind: Kind, z: u32, a: u32) -> Option<Self> {
        let (dz, da) = daughter(kind, z, a);
        Some(Self {
            kind,
            parent: nuclide(z, a)?,
            daughter: nuclide(dz, da)?,
            helium: nuclide(2, 4)?,
        })
    }
}

/// The alpha decay whose parent's A is nearest `a`, and the alpha decay model's emitter.
fn alpha_near(a: f64) -> Option<(Decay, alpha_decay::Emitter)> {
    let (z, pa) = ALPHAS.iter().copied().min_by(|x, y| {
        (f64::from(x.1) - a)
            .abs()
            .total_cmp(&(f64::from(y.1) - a).abs())
    })?;
    Some((
        Decay::of(Kind::Alpha, z, pa)?,
        alpha_decay::Emitter::of(z, pa)?,
    ))
}

/// The beta decay whose parent's A is nearest `a` (beta minus first where two share it), and
/// beta decay's emitter.
fn beta_near(a: f64) -> Option<(Decay, beta_decay::Emitter)> {
    let e = emitters().into_iter().min_by(|x, y| {
        let d =
            |e: &beta_decay::Emitter| ((f64::from(e.a) - a).abs(), e.kind() == Kind::BetaPlus, e.z);
        d(x).partial_cmp(&d(y)).unwrap_or(std::cmp::Ordering::Equal)
    })?;
    Some((Decay::of(e.kind(), e.z, e.a)?, e))
}

/// Q from the binding energies (`bound`), or with no binding at all.
pub fn q_from_binding(d: &Decay, bound: bool) -> Q<MegaelectronVolt> {
    let b = |n: &Nuclide| {
        if bound { binding(n) } else { Q::new(0.) }
    };
    let (h, n) = (nuclide(1, 1), nuclide(0, 1));
    let swap = match (h, n) {
        (Some(h), Some(n)) => mev(n.mass() - h.mass()),
        _ => Q::new(f64::NAN),
    };
    match d.kind {
        Kind::Alpha => b(&d.daughter) + b(&d.helium) - b(&d.parent),
        Kind::BetaMinus => b(&d.daughter) - b(&d.parent) + swap,
        Kind::BetaPlus => b(&d.daughter) - b(&d.parent) - swap - electron_rest() * 2.,
    }
}

/// The beta parent's own level above its ground state (aluminium-26's isomer's 228 keV): the
/// energy it releases beside the masses' (ground states').
fn isomer(e: &beta_decay::Emitter) -> Q<MegaelectronVolt> {
    e.main().map_or(Q::new(0.), |b| b.parent_level())
}

/// Q, apart: the atoms' masses as printed, 931.494 10242 MeV to the u, m(e) = 0.000 548 580 u.
pub fn q_law(d: &Decay) -> Q<MegaelectronVolt> {
    let m = |n: &Nuclide| n.mass().value();
    let lost = match d.kind {
        Kind::Alpha => m(&d.parent) - m(&d.daughter) - m(&d.helium),
        Kind::BetaMinus => m(&d.parent) - m(&d.daughter),
        Kind::BetaPlus => m(&d.parent) - m(&d.daughter) - 2. * 0.000_548_580,
    };
    DALTON_ENERGY * lost
}

/// The bins the leptons' energies are counted in.
const BINS: usize = 16;

pub struct DecayKinds {
    alpha: Option<(Decay, alpha_decay::Emitter)>,
    /// What the alpha decay model finds for the alpha emitter.
    found: Option<Found>,
    beta: Option<(Decay, beta_decay::Emitter)>,
    /// The beta's lepton's kinetic energy at the end of the spread of its main branch.
    top: Q<MegaelectronVolt>,
    /// The binding energies are held (binding-energy).
    bound: bool,
    /// The beta leptons' kinetic energies, each drawn from beta decay's spread, MeV.
    electrons: Vec<f64>,
    /// The decay being drawn, and how long since it.
    shown: usize,
    t: Q<Second>,
    /// The alpha tunnels through the wall (off: the wall is not met).
    tunnels: bool,
}

impl DecayKinds {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            alpha: None,
            found: None,
            beta: None,
            top: Q::new(0.),
            bound: true,
            electrons: Vec::new(),
            shown: 0,
            t: Q::new(0.),
            tunnels: true,
        };
        m.choose(
            alpha_near(ALPHA_PARENT.param.start()),
            beta_near(BETA_PARENT.param.start()),
        );
        m
    }

    fn choose(
        &mut self,
        alpha: Option<(Decay, alpha_decay::Emitter)>,
        beta: Option<(Decay, beta_decay::Emitter)>,
    ) {
        if alpha != self.alpha || self.found.is_none() {
            self.alpha = alpha;
            self.found = alpha.map(|(_, e)| find(&e));
        }
        if beta != self.beta || self.electrons.is_empty() {
            self.beta = beta;
            self.sample();
        }
    }

    /// The alpha's Q.
    pub fn alpha_q(&self) -> Q<MegaelectronVolt> {
        self.alpha
            .map_or(Q::new(0.), |(d, _)| q_from_binding(&d, self.bound))
    }

    /// The beta's Q, to the daughter's ground state.
    pub fn beta_q(&self) -> Q<MegaelectronVolt> {
        self.beta.map_or(Q::new(0.), |(d, e)| {
            q_from_binding(&d, self.bound) + isomer(&e)
        })
    }

    /// The alpha's and the daughter's kinetic energies: equal momenta, shared by mass.
    pub fn alpha_share(&self) -> (Q<MegaelectronVolt>, Q<MegaelectronVolt>) {
        let Some((d, _)) = self.alpha else {
            return (Q::new(0.), Q::new(0.));
        };
        let (ma, md) = (d.helium.mass().value(), d.daughter.mass().value());
        let q = self.alpha_q().max(Q::new(0.));
        (q * (md / (ma + md)), q * (ma / (ma + md)))
    }

    /// Each beta lepton's kinetic energy, drawn by rejection from beta decay's spread for its
    /// main branch.
    fn sample(&mut self) {
        let end = |e: beta_decay::Emitter| Some((e, e.endpoint(e.main()?)?.value()));
        (self.top, self.electrons) = match self.beta.and_then(|(_, e)| end(e)) {
            Some((e, w0)) if w0 > 1. => (
                MEV * ((w0 - 1.) * electron_rest().value()),
                beta_decay::sampled(&e, w0, true, 0, DECAYS_SAMPLED),
            ),
            _ => (Q::new(0.), Vec::new()),
        };
    }

    /// Gamow's exponent 2G, the alpha's chance through the wall at each knock being e^(−2G)
    /// (0 when the wall is not met).
    pub fn exponent(&self) -> Q<Pure> {
        match &self.found {
            Some(f) if self.tunnels => f.exponent,
            _ => Q::new(0.),
        }
    }

    /// The half-life the alpha decay model gives; with the wall not met, every knock gets out.
    pub fn half_life(&self) -> Q<Year> {
        match (&self.found, self.alpha) {
            (Some(_), Some((_, e))) if self.tunnels => half_life_of(&e).to(),
            (Some(f), _) => {
                ((SECOND * ln(2.)) / f.knocks.to::<PerSecond>().value().max(1e-300)).to()
            }
            _ => Q::new(0.),
        }
    }

    fn mean_electron(&self) -> Q<MegaelectronVolt> {
        let n = self.electrons.len().max(1) as f64;
        MEV * (self.electrons.iter().sum::<f64>() / n)
    }
}

/// The daughter's wall against the alpha as the alpha decay model finds it, from the touching
/// radius R out, and the alpha's energy Q across it: the stretch it tunnels, R to b, gold (dim
/// when the wall is not met); in the box from `a` to `b`.
fn draw_wall(stage: &mut Stage, f: &Found, tunnels: bool, (a, b): ([f32; 2], [f32; 2])) {
    let (inner, outer, top, q) = (f.inner.value(), f.outer.value(), f.top.value(), f.q.value());
    let far = f.wall.last().map_or(outer, |(r, _)| r.value());
    let paper = kit::Frame::in_box(a, b, (0., far), (0., top * 1.1));
    let to = |r: f64, v: f64| paper.at([r, v.clamp(0., top * 1.1)]);
    stage.line(to(0., 0.), to(far, 0.), kit::pen::HAIR, ink::DIM, 0.8, 0.);
    let curve: Vec<[f32; 2]> = f
        .wall
        .iter()
        .map(|(r, v)| to(r.value(), v.value()))
        .collect();
    stage.line(
        to(inner, 0.),
        to(inner, top),
        kit::pen::HAIR,
        ink::INK,
        0.9,
        0.,
    );
    stage.path(&curve, kit::pen::LINE, ink::INK, 0.9, 0.);
    stage.line(to(0., q), to(far, q), kit::pen::HAIR, ink::MUTED, 0.8, 0.);
    let (c, alpha) = if tunnels {
        (ink::GOLD, 0.9)
    } else {
        (ink::DIM, 0.5)
    };
    if outer > inner {
        stage.line(
            to(inner, q),
            to(outer.min(far), q),
            kit::pen::LINE,
            c,
            alpha,
            0.4,
        );
    }
    stage.tag(to(inner, 0.), "R", ink::MUTED, Anchor::Middle);
    stage.tag(
        [to(inner, top)[0] + 0.01, to(inner, top)[1]],
        format!("{top} MeV", top = crate::short(top)),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [to(far, q)[0], to(far, q)[1] - 0.025],
        format!("Q = {q} MeV", q = crate::short(q)),
        ink::MUTED,
        Anchor::End,
    );
    stage.tag(
        [(a[0] + b[0]) / 2., b[1] + 0.04],
        format!("{far} fm from the centre", far = crate::short(far)),
        ink::MUTED,
        Anchor::Middle,
    );
}
const FM: f32 = 0.012;
/// The alpha's band and the beta's: each nucleus's centre and its panel.
const ALPHA_AT: [f32; 2] = [0.45, 0.3];
const ALPHA_PANEL: ([f32; 2], [f32; 2]) = ([1.0, 0.14], [1.42, 0.4]);
const BETA_AT: [f32; 2] = [0.45, 0.74];
const BETA_PANEL: ([f32; 2], [f32; 2]) = ([1.0, 0.6], [1.42, 0.84]);

impl Model for DecayKinds {
    fn set(&mut self, values: &[f64]) {
        let alpha = alpha_near(ALPHA_PARENT.read(values).value());
        let beta = beta_near(BETA_PARENT.read(values).value());
        if alpha != self.alpha || beta != self.beta {
            self.t = Q::new(0.);
            self.shown = 0;
            self.choose(alpha, beta);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.bound = on,
            1 => self.tunnels = on,
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t = self.t + SECOND * dt.at_most(0.1).s();
        if self.t > FLIGHT + SHOWN {
            self.t = Q::new(0.);
            self.shown = (self.shown + 1) % self.electrons.len().max(1);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let (Some((d, e)), Some(f)) = (self.alpha, &self.found) {
            let law = q_law(&d);
            let (md, ma) = (d.daughter.mass().value(), d.helium.mass().value());
            let (alpha, recoil) = self.alpha_share();
            // Gamow's closed form, worked apart, for the wall, the exponent and the half-life
            // the alpha decay model finds.
            let gamow = alpha_decay::apart(&e);
            out.extend([
                Row::new("the alpha's energy released, Q", self.alpha_q())
                    .against(law)
                    .row(),
                Row::new("the alpha's kinetic energy", alpha)
                    .against(law * (md / (md + ma)))
                    .row(),
                Row::new("the daughter's recoil", recoil)
                    .against(law * (ma / (md + ma)))
                    .row(),
                Row::new("the wall's top at the surface", f.top)
                    .against(gamow.top)
                    .row(),
                Row::new("Gamow's exponent, 2G", self.exponent())
                    .against(gamow.exponent)
                    .row(),
                Row::new("half-life it gives", self.half_life())
                    .against(gamow.half_life.to::<Year>())
                    .row(),
            ]);
        }
        if let Some((d, e)) = self.beta {
            out.push(
                Row::new("the beta's energy released, Q", self.beta_q())
                    .against(q_law(&d) + isomer(&e))
                    .row(),
            );
            // The leptons' mean against beta decay's spread worked apart, and the half-life
            // by Fermi's rule against it worked apart.
            if let Some(law) = beta_decay::apart(&e) {
                let n = (self.electrons.len().max(1) as f64).sqrt();
                out.push(
                    Row::new("leptons' mean kinetic energy", self.mean_electron())
                        .against(law.mean)
                        .spread(law.spread / n)
                        .row(),
                );
            }
            if let (Some(t), Some(law)) = (half_life(&e), half_life_apart(&e)) {
                out.push(
                    Row::new("the beta's half-life, by Fermi's rule", t.to::<Year>())
                        .against(law.to::<Year>())
                        .row(),
                );
            }
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let radius = |a: u32| nuclear_radius(a).value() as f32 * FM;
        let fly = ((self.t - PAUSE).max(Q::new(0.)) / FLIGHT)
            .to::<Pure>()
            .value() as f32;
        let reach = 0.4;
        if let (Some((d, _)), Some(f)) = (self.alpha, &self.found) {
            let gone = fly > 0. && self.alpha_q().value() > 0.;
            if gone {
                // Equal and opposite momenta: each moves at p/m; the alpha crosses in FLIGHT.
                let (alpha, _) = self.alpha_share();
                let (ma, md) = (mev(d.helium.mass()).value(), mev(d.daughter.mass()).value());
                let p = (2. * ma * alpha.value()).sqrt();
                let (va, vd) = (p / ma, p / md);
                let xa = reach * fly.min(1.);
                let xd = if va > 0. { -xa * (vd / va) as f32 } else { 0. };
                draw_named(
                    stage,
                    [ALPHA_AT[0] + xd, ALPHA_AT[1]],
                    &d.daughter,
                    radius(d.daughter.a),
                    FM,
                );
                let at = [ALPHA_AT[0] + xa, ALPHA_AT[1]];
                draw_nucleus(stage, at, 4, 2, radius(4), FM);
                stage.tag([at[0], at[1] + 0.05], "α", ink::GOLD, Anchor::Middle);
            } else {
                draw_named(stage, ALPHA_AT, &d.parent, radius(d.parent.a), FM);
            }
            draw_wall(stage, f, self.tunnels, ALPHA_PANEL);
            kit::note(
                stage,
                format!(
                    "{} → {} + α: Q = {} MeV",
                    name(&d.parent),
                    name(&d.daughter),
                    crate::short(self.alpha_q().value())
                ),
            );
        }
        if let Some((d, e)) = self.beta {
            if fly > 0.
                && let Some(t) = self.electrons.get(self.shown).copied()
            {
                // The shown decay's lepton at its speed, its (anti)neutrino at c the other way
                // along a direction of its own; the daughter's recoil is too small to see.
                let me = electron_rest().value();
                let beta = ((t + me).powi(2) - me * me).max(0.).sqrt() / (t + me);
                let turn = std::f32::consts::TAU * uniform(9_000 + self.shown as u64) as f32;
                let back = turn + 2.2 + 1.8 * uniform(19_000 + self.shown as u64) as f32;
                draw_named(stage, BETA_AT, &d.daughter, radius(d.daughter.a), FM);
                let l = reach * 0.75 * fly.min(1.);
                let at = [
                    BETA_AT[0] + l * beta as f32 * turn.cos(),
                    BETA_AT[1] + l * beta as f32 * turn.sin(),
                ];
                let (c, label, nu) = if d.kind == Kind::BetaPlus {
                    (ink::HOT, "e⁺", "ν")
                } else {
                    (ink::COOL, "e⁻", "anti-ν")
                };
                kit::ball(stage, at, 0.008, c, 0.6);
                stage.tag([at[0], at[1] - 0.035], label, c, Anchor::Middle);
                let at = [BETA_AT[0] + l * back.cos(), BETA_AT[1] + l * back.sin()];
                stage.ring(at, 0.008, kit::pen::HAIR, ink::MUTED, 0.8, 0.);
                stage.tag([at[0], at[1] - 0.035], nu, ink::MUTED, Anchor::Middle);
            } else {
                draw_named(stage, BETA_AT, &d.parent, radius(d.parent.a), FM);
            }
            // The leptons' kinetic energies so far, against beta decay's spread.
            let hi = self.top.value().max(1e-9);
            let me = electron_rest().value();
            let w0 = 1. + hi / me;
            let at = |t: f64| e.spread(w0, 1. + t / me, true);
            let seen = self.electrons.as_slice();
            let counts = ensemble::count(seen, 0., hi, BINS);
            let total: f64 = (0..400).map(|k| at(hi * (f64::from(k) + 0.5) / 400.)).sum();
            let law: Vec<f64> = (0..BINS)
                .map(|b| {
                    let part: f64 = (0..25)
                        .map(|k| at(hi * (b as f64 + (f64::from(k) + 0.5) / 25.) / BINS as f64))
                        .sum::<f64>()
                        * 400.
                        / 25.
                        / BINS as f64;
                    seen.len() as f64 * part / total.max(1e-30)
                })
                .collect();
            let (a, b) = BETA_PANEL;
            ensemble::bars(stage, a, b, &counts, &law, ink::COOL);
            stage.tag([a[0], b[1] + 0.04], "0", ink::MUTED, Anchor::Middle);
            stage.tag(
                [b[0], b[1] + 0.04],
                format!("{hi} MeV", hi = crate::short(hi)),
                ink::MUTED,
                Anchor::Middle,
            );
            stage.tag(
                [0.06, 0.54],
                format!(
                    "{} → {} + {}: Q = {} MeV to the ground state; its main branch up to {} MeV",
                    name(&d.parent),
                    name(&d.daughter),
                    if d.kind == Kind::BetaPlus {
                        "e⁺ + ν"
                    } else {
                        "e⁻ + anti-ν"
                    },
                    crate::short(self.beta_q().value()),
                    crate::short(hi)
                ),
                ink::MUTED,
                Anchor::Start,
            );
        }
    }
    fn plot(&self) -> Plot {
        // The beta's leptons counted in bins, against beta decay's spread for each.
        let Some((_, e)) = self.beta else {
            return Graph::<MegaelectronVolt, count::Electrons>::new(
                Axis::new("lepton's kinetic energy", 0., 1.),
                Axis::new("leptons in each bin", 0., 1.),
            )
            .done();
        };
        let me = electron_rest().value();
        let hi = self.top.value().max(1e-9);
        let w0 = 1. + hi / me;
        let w = hi / BINS as f64;
        let counts = ensemble::count(&self.electrons, 0., hi, BINS);
        let n = self.electrons.len() as f64;
        let area = (e.spread_area(w0, true) * me).max(1e-300);
        Graph::<MegaelectronVolt, count::Electrons>::new(
            Axis::new("lepton's kinetic energy", 0., hi),
            Axis::new("leptons in each bin", 0., n / 5.),
        )
        .law(move |t| ELECTRON * (n * w * e.spread(w0, 1. + t.value() / me, true) / area))
        .measured(
            "counted",
            Trace::Bars,
            counts
                .iter()
                .enumerate()
                .map(|(k, c)| (MEV * (w * (k as f64 + 0.5)), ELECTRON * *c)),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.t = Q::new(0.);
    }
}

pub const DECAY_KINDS: crate::Lens = crate::Lens {
    scale: Some(-15),
    formula: Some("alpha-decay"),
    params: DECAY_KINDS_PARAMS,
    switches: &[
        Switch::term(
            "the binding energies",
            &[
                "the alpha's energy released, Q",
                "the beta's energy released, Q",
            ],
        ),
        Switch::term(
            "the alpha tunnels through the wall",
            &["Gamow's exponent, 2G"],
        ),
    ],
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("decay-kinds", "4E", |_| Box::new(DecayKinds::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    fn at(alpha: f64, beta: f64) -> DecayKinds {
        let mut m = DecayKinds::new();
        m.set(&[alpha, beta]);
        m.step(crate::dt!(1. / 60.));
        m
    }

    #[test]
    fn each_decay_releases_its_mass_lost_and_the_alpha_takes_its_share() {
        // Closed forms apart, by hand from the table's masses (931.494 MeV to the u):
        // Ra-226 → Rn-222 + α: 226.025 403 − 222.017 571 − 4.002 603 = 0.005 229 u, 4.871 MeV,
        // the alpha 4.871·222/226 ≈ 4.785 MeV.
        let ra = at(226., 14.);
        let q = ra.alpha_q().value();
        assert!((q - 4.871).abs() < 0.002, "{q}");
        let (alpha, recoil) = ra.alpha_share();
        assert!((alpha.value() - 4.785).abs() < 0.003, "{}", alpha.value());
        assert!(((alpha + recoil).value() - q).abs() < 1e-9);
        // C-14 → N-14: 14.003 241 − 14.003 074 = 0.000 167 u, 0.156 MeV.
        let c = ra.beta_q().value();
        assert!((c - 0.156).abs() < 0.001, "{c}");
        // F-18 → O-18 + e⁺: 18.000 937 − 17.999 160 − 0.001 097 = 0.000 680 u, 0.633 MeV.
        let f = at(226., 18.).beta_q().value();
        assert!((f - 0.633).abs() < 0.002, "{f}");
        // Every decay on either bench gives off energy.
        for (_, a) in ALPHAS {
            assert!(at(f64::from(*a), 14.).alpha_q().value() > 0., "{a}");
        }
        for e in emitters() {
            assert!(at(226., f64::from(e.a)).beta_q().value() > 0., "{}", e.a);
        }
        // Aluminium-26's isomer (228 keV above its ground state) into magnesium-26's ground
        // state: the energy released is all its leptons' end, the isomer's level with it.
        let al = at(226., 26.);
        let (q, top) = (al.beta_q().value(), al.top.value());
        assert!(
            (q - top).abs() < 0.003 && (q - 2.982 - 0.228).abs() < 0.01,
            "{q} {top}"
        );
    }

    #[test]
    fn the_beta_leptons_spread_as_beta_decays_law_says() {
        // Cobalt-60 feeds nickel-60's level at 2.506 MeV: its electrons end at 0.318 MeV, not
        // at the ground state's 2.82.
        let m = at(226., 60.);
        let top = m.top.value();
        assert!((0.31..0.33).contains(&top), "{top}");
        assert_eq!(m.electrons.len(), DECAYS_SAMPLED);
        assert!(m.electrons.iter().all(|t| (0. ..=top).contains(t)));
        for o in m.observables() {
            assert!(o.off().is_none_or(|off| off <= 0.05), "{}", o.name());
        }
    }

    #[test]
    fn the_alphas_half_life_is_the_alpha_decay_models() {
        // Every alpha of the list: the exponent and the half-life are what the alpha decay
        // model finds for that emitter, and agree with Gamow's closed form apart.
        for (z, a) in ALPHAS {
            let m = at(f64::from(*a), 14.);
            let Some(e) = alpha_decay::Emitter::of(*z, *a) else {
                panic!("{a}")
            };
            let f = find(&e);
            assert_eq!(m.exponent(), f.exponent, "{a}");
            let t: Q<Year> = f.half_life.to();
            assert!((m.half_life().value() / t.value() - 1.).abs() < 1e-12);
            for o in m.observables() {
                assert!(
                    o.off().is_none_or(|off| off <= 0.05),
                    "{a} {}: {:?}",
                    o.name(),
                    o.off()
                );
            }
        }
        // By hand for Ra-226: R = 9.17 fm, b = 50.85 fm, μc² ≈ 3661 MeV, 2G ≈ 72.8.
        let ra = at(226., 14.).exponent().value();
        assert!((ra - 72.8).abs() < 0.4, "{ra}");
        // Po-210 lets its alpha out far more often than Ra-226 (its Q is larger).
        assert!(at(210., 14.).exponent().value() < ra - 5.);
    }

    #[test]
    fn without_the_binding_energies_q_breaks() {
        for part in [0, 1] {
            let mut m = at(226., 14.);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "{part}");
        }
    }
}
