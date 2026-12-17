//! Nuclei that join (fusion) or split (fission) weigh less after than before: the energy a
//! reaction releases, Q, is the mass lost times c², or, as the protons and neutrons are kept,
//! what the binding energies gain: Q = ΣB(after) − ΣB(before). Two products from nuclei at rest
//! fly apart with equal and opposite momenta, so each takes Q in the other's share of the mass.
//! The nuclei are taken from the measured table; a reaction is listed when all its nuclei are.

use super::binding_energy::{
    DALTON_ENERGY, NUCLEON_RADIUS, binding, draw_balance, draw_named, name,
};
use super::kernel::uniform;
use crate::kit::{self, Graph};
use crate::math::number::ratio;
use crate::nuclides::{Nuclide, nuclide};
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink,
};

/// A reaction: the nuclei (Z, A) before and after, and whether nuclei join (fusion) or one
/// splits (fission).
pub struct Reaction {
    pub before: &'static [(u32, u32)],
    pub after: &'static [(u32, u32)],
    pub fusion: bool,
}

const fn fusion(before: &'static [(u32, u32)], after: &'static [(u32, u32)]) -> Reaction {
    Reaction {
        before,
        after,
        fusion: true,
    }
}

const fn fission(before: &'static [(u32, u32)], after: &'static [(u32, u32)]) -> Reaction {
    Reaction {
        before,
        after,
        fusion: false,
    }
}

/// The reactions of the list: fusion first, then fission.
pub const REACTIONS: &[Reaction] = &[
    fusion(&[(1, 2), (1, 3)], &[(2, 4), (0, 1)]),
    fusion(&[(1, 2), (1, 2)], &[(1, 3), (1, 1)]),
    fusion(&[(2, 3), (2, 3)], &[(2, 4), (1, 1), (1, 1)]),
    fusion(&[(6, 12), (6, 12)], &[(11, 23), (1, 1)]),
    fission(&[(0, 1), (92, 235)], &[(36, 92), (56, 142), (0, 1), (0, 1)]),
    fission(
        &[(0, 1), (92, 238)],
        &[(38, 96), (54, 140), (0, 1), (0, 1), (0, 1)],
    ),
    fission(&[(92, 238)], &[(38, 95), (54, 140), (0, 1), (0, 1), (0, 1)]),
];

/// A reaction of the list, its nuclei from the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Weighed {
    pub before: Vec<Nuclide>,
    pub after: Vec<Nuclide>,
    pub fusion: bool,
}

impl Weighed {
    fn of(r: &Reaction) -> Option<Self> {
        let find = |list: &[(u32, u32)]| -> Option<Vec<Nuclide>> {
            list.iter().map(|&(z, a)| nuclide(z, a)).collect()
        };
        Some(Self {
            before: find(r.before)?,
            after: find(r.after)?,
            fusion: r.fusion,
        })
    }

    /// The mass lost: the atoms before less the atoms after (the electrons cancel).
    pub fn mass_lost(&self) -> Q<Dalton> {
        let sum = |l: &[Nuclide]| l.iter().fold(Q::new(0.), |s, n| s + n.mass());
        sum(&self.before) - sum(&self.after)
    }

    /// Q from the binding energies gained, or with no binding at all.
    pub fn q(&self, bound: bool) -> Q<MegaelectronVolt> {
        if !bound {
            return Q::new(0.);
        }
        let sum = |l: &[Nuclide]| l.iter().fold(Q::new(0.), |s, n| s + binding(n));
        sum(&self.after) - sum(&self.before)
    }

    /// The nucleons going in.
    pub fn nucleons(&self) -> f64 {
        self.before.iter().map(|n| f64::from(n.a)).sum()
    }

    /// The heaviest nucleus of the reaction.
    fn heaviest(&self) -> Option<Nuclide> {
        self.before
            .iter()
            .chain(&self.after)
            .max_by_key(|n| n.a)
            .copied()
    }
}

/// Every reaction of the list whose nuclei the table has, in order.
pub fn weighable() -> Vec<Weighed> {
    REACTIONS.iter().filter_map(Weighed::of).collect()
}

/// The reaction of the slider: its place in the list of those that can be weighed.
const REACTION: Slider<Pure> = Slider::new(
    0,
    Range::new("reaction", 1., REACTIONS.len() as f64, 1.).whole(),
);

pub const FISSION_FUSION_PARAMS: &[Param] = &[REACTION.param];

/// The fastest nucleus crosses its reach in this many seconds; they meet in `MEET`.
const FLIGHT: Q<Second> = Q::new(1.4);
const MEET: Q<Second> = Q::new(0.8);
/// How long the products are shown flown before the reaction is drawn again.
const SHOWN: Q<Second> = Q::new(0.8);
const DALTON: Q<Dalton> = Q::new(1.);

/// The mass lost, apart: the printed masses summed by hand.
pub fn lost_law(w: &Weighed) -> Q<Dalton> {
    let sum = |l: &[Nuclide]| l.iter().map(|n| n.mass().value()).sum::<f64>();
    DALTON * (sum(&w.before) - sum(&w.after))
}

/// Q, apart: the mass lost in u times 931.494 10242 MeV for each u.
pub fn released_law(w: &Weighed) -> Q<MegaelectronVolt> {
    DALTON_ENERGY * lost_law(w).value()
}

pub struct FissionFusion {
    reaction: Option<Weighed>,
    /// The binding energies are held (binding-energy).
    bound: bool,
    /// How long since the nuclei set off.
    t: Q<Second>,
    /// How many times the reaction has been drawn: each flight in a direction of its own.
    runs: u64,
}

impl FissionFusion {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            reaction: None,
            bound: true,
            t: Q::new(0.),
            runs: 0,
        };
        m.choose(REACTION.param.start());
        m
    }

    fn choose(&mut self, at: f64) {
        let all = weighable();
        let last = all.len().saturating_sub(1);
        let k = ((at.round() as usize).saturating_sub(1)).min(last);
        let w = all.into_iter().nth(k);
        if w != self.reaction {
            self.reaction = w;
            self.t = Q::new(0.);
        }
    }

    pub fn q(&self) -> Q<MegaelectronVolt> {
        self.reaction
            .as_ref()
            .map_or(Q::new(0.), |w| w.q(self.bound))
    }

    /// Two products: each one's kinetic energy, Q in the other's share of the mass.
    pub fn shares(&self) -> Option<[(Nuclide, Q<MegaelectronVolt>); 2]> {
        let w = self.reaction.as_ref()?;
        let [a, b] = w.after.as_slice() else {
            return None;
        };
        let (ma, mb) = (a.mass().value(), b.mass().value());
        let q = self.q().max(Q::new(0.));
        Some([(*a, q * ratio(mb, ma + mb)), (*b, q * ratio(ma, ma + mb))])
    }
}

const CENTRE: [f32; 2] = [0.45, 0.52];

impl Model for FissionFusion {
    fn set(&mut self, values: &[f64]) {
        self.choose(REACTION.read(values).value());
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.bound = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t = self.t + Q::new(1.) * dt.at_most(0.1).s();
        if self.t > MEET + FLIGHT + SHOWN {
            self.t = Q::new(0.);
            self.runs += 1;
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let Some(w) = &self.reaction else {
            return Vec::new();
        };
        let law = released_law(w);
        let a = w.nucleons();
        let mut out = vec![
            Row::new("energy released, Q", self.q()).against(law).row(),
            Row::new("energy released per nucleon in", self.q() / a)
                .against(law / a)
                .row(),
            Row::new("mass lost", w.mass_lost())
                .against(lost_law(w))
                .row(),
        ];
        if let Some(pair) = self.shares() {
            // Apart: the lighter takes the heavier's share of the printed masses.
            let mut pair = pair.map(|(n, k)| (n.mass().value(), k));
            pair.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [(ml, kl), (mh, kh)] = pair;
            out.push(
                Row::new("the lighter product's kinetic energy", kl)
                    .against(law * (mh / (ml + mh)))
                    .row(),
            );
            out.push(
                Row::new("the heavier product's kinetic energy", kh)
                    .against(law * (ml / (ml + mh)))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let Some(w) = &self.reaction else {
            return;
        };
        // The scale: the heaviest nucleus a tenth of the stage across.
        let biggest = w.heaviest().map_or(1., |n| f64::from(n.a).cbrt()) as f32;
        let fm = 0.065 / (NUCLEON_RADIUS.value() as f32 * biggest);
        let radius = |n: &Nuclide| NUCLEON_RADIUS.value() as f32 * (n.a as f32).cbrt() * fm;
        let q = self.q().value().max(0.);
        // Before: the nuclei close in from either side, equal and opposite momenta, and meet.
        let share = |a: Q<Second>, b: Q<Second>| (a / b).to::<Pure>().value();
        let meet = share(self.t, MEET).min(1.) as f32;
        let flown = share((self.t - MEET).max(Q::new(0.)), FLIGHT).min(1.) as f32;
        let reach = 0.34;
        if meet < 1. {
            match w.before.as_slice() {
                [x, y] => {
                    let (mx, my) = (x.mass().value(), y.mass().value());
                    let gap = (1. - meet) * 0.3;
                    let (dx, dy) = (gap * (my / (mx + my)) as f32, gap * (mx / (mx + my)) as f32);
                    for (n, at) in [
                        (x, [CENTRE[0] - radius(x) - dx, CENTRE[1]]),
                        (y, [CENTRE[0] + radius(y) + dy, CENTRE[1]]),
                    ] {
                        draw_named(stage, at, n, radius(n), fm);
                    }
                }
                [x] => {
                    draw_named(stage, CENTRE, x, radius(x), fm);
                }
                _ => {}
            }
        } else {
            let flash = (1. - 3. * flown).max(0.);
            if q > 0. && flash > 0. {
                stage.disc(CENTRE, 0.12, ink::GOLD, 0.3 * flash, 3.);
            }
            if let Some([(x, kx), (y, ky)]) = self.shares() {
                // Two products: each at its own speed (√(2K/m)), opposite ways along a line
                // of this run's own; the faster crosses the reach in the flight.
                let turn = std::f32::consts::TAU * uniform(self.runs) as f32;
                let (vx, vy) = (
                    (2. * kx.value() / x.mass().value()).sqrt(),
                    (2. * ky.value() / y.mass().value()).sqrt(),
                );
                let top = vx.max(vy).max(1e-30);
                for (n, v, sign) in [(x, vx, 1f32), (y, vy, -1.)] {
                    let d = sign * (reach * flown * (v / top) as f32 + radius(&n) + 0.01);
                    let at = [CENTRE[0] + d * turn.cos(), CENTRE[1] + d * turn.sin()];
                    draw_named(stage, at, &n, radius(&n), fm);
                }
            } else {
                // More than two: their shares are not fixed by the momenta, so they are set
                // side by side where they formed.
                let mut x =
                    CENTRE[0] - w.after.iter().map(|n| radius(n) + 0.012).sum::<f32>() + 0.012;
                for n in &w.after {
                    let at = [x + radius(n), CENTRE[1]];
                    draw_named(stage, at, n, radius(n), fm);
                    x += 2. * radius(n) + 0.024;
                }
            }
        }
        // The scale: a whole number of femtometres near a tenth of the stage.
        let bar = [1., 2., 5., 10.]
            .into_iter()
            .rfind(|f| f * fm <= 0.16)
            .unwrap_or(1.);
        stage.line(
            [0.12, 0.9],
            [0.12 + bar * fm, 0.9],
            kit::pen::LINE,
            ink::MUTED,
            0.8,
            0.,
        );
        stage.tag([0.12, 0.94], format!("{bar} fm"), ink::MUTED, Anchor::Start);
        let side = |l: &[Nuclide]| l.iter().map(name).collect::<Vec<_>>().join(" + ");
        kit::note(
            stage,
            format!(
                "{} → {}: Q = {} MeV",
                side(&w.before),
                side(&w.after),
                crate::short(self.q().value())
            ),
        );
        stage.tag(
            [0.06, 0.13],
            if w.fusion { "fusion" } else { "fission" },
            ink::GOLD,
            Anchor::Start,
        );
        // The balance: the atoms before on the left pan, after on the right; the beam tips
        // toward the heavier, its tilt fifty times the share of mass lost.
        let sum = |l: &[Nuclide]| l.iter().map(|n| n.mass().value()).sum::<f64>();
        let (before, after) = (sum(&w.before), sum(&w.after));
        let tilt = (50. * (before - after) / before) as f32;
        let pivot = [1.12, 0.42];
        let masses = [before, after].map(|m| format!("{m} u", m = crate::short(m)));
        let arm = 0.2;
        draw_balance(stage, pivot, arm, tilt, masses);
        stage.tag([pivot[0] - arm, 0.3], "before", ink::HOT, Anchor::Middle);
        stage.tag([pivot[0] + arm, 0.3], "after", ink::COOL, Anchor::Middle);
        stage.tag([pivot[0], 0.68], "tilt ×50", ink::MUTED, Anchor::Middle);
        stage.tag(
            [pivot[0], 0.78],
            format!("{} u lost", crate::short(w.mass_lost().value())),
            ink::GOLD,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        // Q against the mass lost for every reaction of the list: the line Δm·c².
        let all = weighable();
        let dots: Vec<_> = all
            .iter()
            .map(|w| (w.mass_lost(), w.q(self.bound)))
            .collect();
        let top = all.iter().map(|w| lost_law(w).value()).fold(0., f64::max) * 1.15;
        let mut g = Graph::<Dalton, MegaelectronVolt>::new(
            Axis::new("mass lost", 0., top),
            Axis::new("energy released, Q", 0., top * DALTON_ENERGY.value()),
        )
        .law(|m| DALTON_ENERGY * m.value())
        .measured("the reactions of the list", Trace::Dots, dots, ink::DIM);
        if let Some(w) = &self.reaction {
            g = g.now((w.mass_lost(), self.q()), ink::GOLD);
        }
        g.done()
    }
    fn poke(&mut self) {
        self.t = Q::new(0.);
        self.runs += 1;
    }
}

pub const FISSION_FUSION: crate::Lens = crate::Lens {
    scale: Some(-15),
    params: FISSION_FUSION_PARAMS,
    switches: &[Switch::term(
        "the binding energies",
        &["energy released, Q"],
    )],
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("fission-fusion", "4E", |_| Box::new(FissionFusion::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    fn at(k: f64) -> FissionFusion {
        let mut m = FissionFusion::new();
        m.set(&[k]);
        m.step(crate::dt!(1. / 60.));
        m
    }

    #[test]
    fn each_fusion_releases_its_mass_lost_and_two_products_share_it_by_mass() {
        // Closed forms apart, by hand from the table's masses (931.494 MeV to the u):
        // H-2 + H-3 → He-4 + n: 2.014 102 + 3.016 050 − 4.002 603 − 1.008 665 = 0.018 884 u,
        // 17.590 MeV; the neutron takes 17.590·4.002 603/5.011 268 = 14.049 MeV.
        let dt = at(1.);
        let q = dt.q().value();
        assert!((q - 17.590).abs() < 0.002, "{q}");
        let shares = dt.shares().map(|s| s.map(|(n, k)| (n.a, k.value())));
        let Some([(4, alpha), (1, neutron)]) = shares else {
            panic!("{shares:?}");
        };
        assert!((neutron - 14.049).abs() < 0.003, "{neutron}");
        assert!((alpha + neutron - q).abs() < 1e-9);
        // H-2 + H-2 → H-3 + H-1: 4.028 204 − 3.016 050 − 1.007 825 = 0.004 329 u, 4.032 MeV;
        // He-3 + He-3 → He-4 + 2 H-1: 6.032 060 − 4.002 603 − 2.015 650 = 0.013 807 u,
        // 12.861 MeV; C-12 + C-12 → Na-23 + H-1: 24 − 22.989 767 − 1.007 825 = 0.002 408 u,
        // 2.243 MeV.
        for (k, law) in [(2., 4.032), (3., 12.861), (4., 2.243)] {
            let m = at(k);
            let q = m.q().value();
            assert!((q - law).abs() < 0.002, "{k}: {q} {law}");
            let lost = m.reaction.as_ref().map(|w| w.mass_lost().value());
            assert!(lost.is_some_and(|l| (l * 931.494 - q).abs() < 0.001), "{k}");
        }
        // Three products share Q in no one way: no shares are given.
        assert!(at(3.).shares().is_none());
        // Every reaction of the list that can be weighed gives off energy.
        let all = weighable();
        assert!(all.len() >= 4);
        assert!(all.iter().all(|w| w.q(true).value() > 0.));
    }

    #[test]
    fn each_fission_releases_its_mass_lost() {
        // By hand from the printed masses (931.494 MeV to the u):
        // n + U-235 → Kr-92 + Ba-142 + 2n: 235.043 924 − 91.926 269 − 141.916 361 − 1.008 665
        // = 0.192 629 u, 179.43 MeV; n + U-238 → Sr-96 + Xe-140 + 3n: 238.050 784 − 95.921 750
        // − 139.921 610 − 2·1.008 665 = 0.190 094 u, 177.07 MeV; U-238 → Sr-95 + Xe-140 + 3n:
        // 238.050 784 − 94.919 388 − 139.921 610 − 3·1.008 665 = 0.183 791 u, 171.20 MeV.
        for (k, law) in [(5., 179.433), (6., 177.071), (7., 171.200)] {
            let m = at(k);
            assert!(m.reaction.as_ref().is_some_and(|w| !w.fusion), "{k}");
            let q = m.q().value();
            assert!((q - law).abs() < 0.01, "{k}: {q} {law}");
        }
    }

    #[test]
    fn without_the_binding_energies_q_breaks() {
        for k in [1., 3., 4., 5.] {
            let mut m = at(k);
            m.switch(0, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "{k}");
        }
    }
}
