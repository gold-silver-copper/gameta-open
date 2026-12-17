//! Periodic trends: each electron is held by its nucleus's charge less the screen of the
//! electrons beside and beneath it, Z_eff = Z − shielding (Slater's shares of a screen), and
//! sits at a hydrogen level of that charge. Across a period Z grows faster than the screen:
//! the outer electrons are pulled closer and held harder; down a group they sit in a shell
//! further out. The first ionization energy is what the atom's electrons lose in all when one
//! leaves.

use crate::elements::first_ionization;
use crate::kit::{self, pen};
use crate::phys::atoms::{level_energy, level_of, lowest_n, subshell_holds};
use crate::phys::constants::{ELEMENTARY, PERMITTIVITY};
use crate::phys::electricity::push;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const ATOMIC_NUMBER: Slider<Pure> = Slider::new(
    0,
    Range::new("atomic number Z", 1., 20., 6.).whole().sym("Z"),
);

pub const TRENDS_PARAMS: &[Param] = &[ATOMIC_NUMBER.param];

/// The elements the slider reaches, hydrogen to calcium.
const MOST: u32 = 20;
const SYMBOLS: [&str; 20] = [
    "H", "He", "Li", "Be", "B", "C", "N", "O", "F", "Ne", "Na", "Mg", "Al", "Si", "P", "S", "Cl",
    "Ar", "K", "Ca",
];

const ONE: Q<Pure> = Q::new(1.);
/// The factor the model earns against the measured ionization energies: Slater's screen with
/// hydrogen's levels misses aluminium's by 1.8, the worst of the twenty.
const EARNED: f64 = 2.;
const EV: Q<ElectronVolt> = Q::new(1.);
/// A radian: how far the picture's electrons have turned.
const TURN: Q<Radian> = Q::new(1.);
const A0: Q<BohrRadius> = Q::new(1.);

/// One subshell of a configuration: its n, its l and how many electrons it holds.
type Sub = (u32, u32, u32);

/// The subshells in the order they fill (by n + l, then n), each one shell n has: the l whose
/// lowest level in hydrogen is n or below (hydrogen-atom's own law).
fn filling_order() -> Vec<(u32, u32)> {
    let ls: Vec<f64> = (0..4).map(|l| lowest_n(l).value()).collect();
    let mut subs: Vec<(u32, u32)> = (1..=4)
        .flat_map(|n| {
            ls.iter()
                .enumerate()
                .filter(move |(_, low)| **low <= f64::from(n) + 1e-9)
                .map(move |(l, _)| (n, l as u32))
        })
        .collect();
    subs.sort_by_key(|&(n, l)| (n + l, n));
    subs
}

/// `z` electrons placed from the bottom, each subshell taking as many as Pauli lets it hold
/// (exclusion's own law), or, with no exclusion, all of them in the first.
fn configuration(z: u32, order: &[(u32, u32)], excluded: bool) -> Vec<Sub> {
    let mut left = z;
    let mut out = Vec::new();
    for &(n, l) in order {
        if left == 0 {
            break;
        }
        let holds = if excluded {
            subshell_holds(l).value().round().max(0.) as u32
        } else {
            left
        };
        let k = left.min(holds);
        if k > 0 {
            out.push((n, l, k));
        }
        left -= k;
    }
    out
}

/// Slater's screen of an s or p electron of shell n (all an atom up to calcium has) by the
/// others of `config`: 0.35 from each other of its own shell's s and p (0.30 in 1s), 0.85 from
/// each of shell n − 1 and 1 from each deeper.
fn shielding(config: &[Sub], n: u32) -> f64 {
    let (mut same, mut below, mut deeper) = (0., 0., 0.);
    for &(nn, _, k) in config {
        let k = f64::from(k);
        if nn == n {
            same += k;
        } else if nn + 1 == n {
            below += k;
        } else if nn + 1 < n {
            deeper += k;
        }
    }
    let own = if n == 1 { 0.30 } else { 0.35 };
    (same - 1.).max(0.) * own + 0.85 * below + deeper
}

/// The screened charge an electron of subshell (n, l) feels.
fn screened(z: u32, config: &[Sub], n: u32) -> f64 {
    f64::from(z) - shielding(config, n)
}

/// The energy of all the electrons of `config`, each at the hydrogen level of its own screened
/// charge (Bohr's own law).
fn energy(z: u32, config: &[Sub]) -> Q<ElectronVolt> {
    config
        .iter()
        .map(|&(n, _, k)| level_energy(f64::from(n), screened(z, config, n)) * f64::from(k))
        .fold(EV * 0., |a, b| a + b)
}

/// The configuration with one electron gone from its outermost subshell.
fn ionised(config: &[Sub]) -> Vec<Sub> {
    let mut out = config.to_vec();
    if let Some(i) = (0..out.len()).max_by_key(|&i| out.get(i).map(|s| (s.0, s.1)))
        && let Some(s) = out.get_mut(i)
    {
        s.2 = s.2.saturating_sub(1);
    }
    out.retain(|s| s.2 > 0);
    out
}

/// The outermost subshell of a configuration.
fn outermost(config: &[Sub]) -> Option<Sub> {
    config.iter().copied().max_by_key(|s| (s.0, s.1))
}

/// Where the wave of hydrogen's level (n, n − 1) is largest, Bohr radii: the electron's most
/// likely distance in a nucleus of one charge (hydrogen-atom's own search).
fn most_likely(n: u32) -> Q<BohrRadius> {
    let (_, wave) = level_of(n, n.saturating_sub(1));
    let top = wave
        .iter()
        .max_by(|a, b| (a[1] * a[1]).total_cmp(&(b[1] * b[1])))
        .map_or(0., |p| p[0]);
    (crate::units::Q::<Nanometre>::new(1.) * top).to::<BohrRadius>()
}

/// One element as the model finds it.
#[derive(Clone, Debug)]
pub struct Element {
    pub z: u32,
    pub config: Vec<Sub>,
    /// The outer electron's screened charge and screen.
    pub z_eff: Q<Pure>,
    pub shield: Q<Pure>,
    /// The outer electron's most likely distance, Bohr radii.
    pub radius: Q<BohrRadius>,
    pub ionization: Q<ElectronVolt>,
}

/// The law worked apart: Slater's screened charges and Bohr's levels, Ry·Z_eff²/n² each, the
/// outer distance n²a₀/Z_eff; `z` electrons filled 2, 2, 6, 2, 6, 2 into 1s, 2s, 2p, 3s, 3p, 4s.
fn by_hand(z: u32) -> (f64, f64, f64) {
    const RY: f64 = 13.605_693;
    let fill = [
        (1, 0, 2),
        (2, 0, 2),
        (2, 1, 6),
        (3, 0, 2),
        (3, 1, 6),
        (4, 0, 2),
    ];
    let mut left = z;
    let mut atom: Vec<Sub> = Vec::new();
    for (n, l, holds) in fill {
        let k = left.min(holds);
        if k > 0 {
            atom.push((n, l, k));
        }
        left -= k;
    }
    let total = |c: &[Sub]| -> f64 {
        c.iter()
            .map(|&(n, _, k)| {
                let q = screened(z, c, n);
                -RY * q * q / f64::from(n * n) * f64::from(k)
            })
            .sum()
    };
    let ion = ionised(&atom);
    let (n, _, _) = outermost(&atom).unwrap_or((1, 0, 1));
    let q = screened(z, &atom, n);
    (total(&ion) - total(&atom), f64::from(n * n) / q, q)
}

impl Element {
    fn of(z: u32, order: &[(u32, u32)], excluded: bool, radii: &[Q<BohrRadius>]) -> Self {
        let config = configuration(z, order, excluded);
        let (n, _, _) = outermost(&config).unwrap_or((1, 0, 1));
        let z_eff = ONE * screened(z, &config, n);
        let shield = ONE * shielding(&config, n);
        let one = radii.get(n as usize - 1).copied().unwrap_or(A0 * 0.);
        Self {
            z,
            ionization: energy(z, &ionised(&config)) - energy(z, &config),
            radius: one / z_eff.value().max(1e-9),
            config,
            z_eff,
            shield,
        }
    }
    /// The configuration as written: 1s² 2s² 2p⁶ …
    pub fn written(&self) -> String {
        const L: [&str; 4] = ["s", "p", "d", "f"];
        const SUP: [&str; 11] = ["⁰", "¹", "²", "³", "⁴", "⁵", "⁶", "⁷", "⁸", "⁹", "¹⁰"];
        self.config
            .iter()
            .map(|&(n, l, k)| {
                format!(
                    "{n}{}{}",
                    L.get(l as usize).copied().unwrap_or("?"),
                    SUP.get(k as usize).copied().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The elements from hydrogen to calcium, their electrons placed and screened.
pub struct PeriodicTrends {
    pub z: u32,
    /// Hydrogen's most likely distances for n = 1 … 4.
    pub radii: Vec<Q<BohrRadius>>,
    pub order: Vec<(u32, u32)>,
    /// Whether no two electrons share all four quantum numbers.
    pub excluded: bool,
    pub table: Vec<Element>,
    /// How far the electrons have turned, for the picture.
    pub turn: Q<Radian>,
}

impl PeriodicTrends {
    pub fn new() -> Self {
        let mut p = Self {
            z: ATOMIC_NUMBER.start().value() as u32,
            radii: (1..=4).map(most_likely).collect(),
            order: filling_order(),
            excluded: true,
            table: Vec::new(),
            turn: TURN * 0.,
        };
        p.fill();
        p
    }
    fn fill(&mut self) {
        self.table = (1..=MOST)
            .map(|z| Element::of(z, &self.order, self.excluded, &self.radii))
            .collect();
    }
    pub fn now(&self) -> Option<&Element> {
        self.table.get(self.z as usize - 1)
    }
}

impl Default for PeriodicTrends {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for PeriodicTrends {
    fn set(&mut self, values: &[f64]) {
        self.z = (ATOMIC_NUMBER.read(values).value().round() as u32).clamp(1, MOST);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.excluded {
            self.excluded = on;
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.turn = self.turn + TURN * (dt.at_most(0.1).s() * 0.6);
    }
    fn observables(&self) -> Vec<Observable> {
        let Some(e) = self.now() else {
            return Vec::new();
        };
        let (ie, r, q) = by_hand(self.z);
        // The pull on the outer electron at its distance, Coulomb's law of the screened charge.
        let at = e.radius.to::<Metre>();
        let pull = push(ELEMENTARY * e.z_eff.value(), ELEMENTARY, at);
        let law_at = (A0 * r).to::<Metre>();
        let law_pull: Q<Newton> = (ELEMENTARY * ELEMENTARY * q
            / (PERMITTIVITY * law_at * law_at * (4. * std::f64::consts::PI)))
            .to();
        let mut out = vec![
            Row::new("first ionization energy", e.ionization)
                .against(EV * ie)
                .row(),
            Row::new("the outer electron's distance", e.radius.to::<Picometre>())
                .against((A0 * r).to())
                .row(),
            Row::new("the nucleus's pull on it", pull)
                .against(law_pull)
                .row(),
        ];
        // Against nature: the measured energy, within the factor Slater's screen earns.
        if let Some(measured) = first_ionization(self.z) {
            out.push(
                Row::new(
                    "first ionization energy, against the measured",
                    e.ionization,
                )
                .against(measured)
                .within_factor(EARNED)
                .row(),
            );
        }
        out
    }
    fn conditions(&self) -> Vec<Observable> {
        let Some(e) = self.now() else {
            return Vec::new();
        };
        vec![
            Row::new("screened charge, Z_eff", e.z_eff).row(),
            Row::new("its screen", e.shield).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let Some(e) = self.now() else { return };
        // The atom: its shells as rings, n² over Z_eff apart as the model has them, each with
        // its electrons; the outermost warm; the nucleus with its charge.
        let origin = [0.62f32, 0.5];
        let outer = outermost(&e.config).map_or(1, |s| s.0);
        let far = e.radius.value().max(1e-9);
        let scale = 0.36 / far as f32;
        for n in 1..=outer {
            let in_shell: u32 = e.config.iter().filter(|s| s.0 == n).map(|s| s.2).sum();
            let q = screened(e.z, &e.config, n).max(1e-9);
            let rr = (self.radii.get(n as usize - 1).map_or(0., |r| r.value()) / q) as f32 * scale;
            let rr = rr.max(0.02);
            stage.ring(origin, rr, pen::HAIR, ink::DIM, 0.8, 0.);
            let color = if n == outer { ink::WARM } else { ink::COOL };
            for i in 0..in_shell {
                let a = self.turn.value() / f64::from(n)
                    + std::f64::consts::TAU * f64::from(i) / f64::from(in_shell.max(1));
                let p = [
                    origin[0] + rr * a.cos() as f32,
                    origin[1] + rr * a.sin() as f32,
                ];
                stage.disc(p, 0.009, color, 1., 0.5);
            }
        }
        kit::ball(stage, origin, 0.02, ink::HOT, 1.);
        stage.tag(
            [origin[0] + 0.03, origin[1] + 0.012],
            format!("+{}", e.z),
            ink::HOT,
            Anchor::Start,
        );
        let symbol = SYMBOLS.get(e.z as usize - 1).copied().unwrap_or("?");
        stage.tag(
            [0.06, 0.08],
            format!("{symbol}: {}", e.written()),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.06, 0.92],
            format!(
                "Z_eff = {} − {} = {}",
                e.z,
                crate::short(e.shield.value()),
                crate::short(e.z_eff.value())
            ),
            ink::WARM,
            Anchor::Start,
        );
        stage.tag(
            [1.5, 0.92],
            format!(
                "{} eV to free one, {} pm out",
                crate::short(e.ionization.value()),
                crate::short(e.radius.to::<Picometre>().value())
            ),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let model: Vec<[f64; 2]> = self
            .table
            .iter()
            .map(|e| [f64::from(e.z), e.ionization.value()])
            .collect();
        let law: Vec<[f64; 2]> = (1..=MOST).map(|z| [f64::from(z), by_hand(z).0]).collect();
        let now = self
            .now()
            .map(|e| vec![[f64::from(e.z), e.ionization.value()]])
            .unwrap_or_default();
        let measured: Vec<[f64; 2]> = (1..=MOST)
            .filter_map(|z| first_ionization(z).map(|e| [f64::from(z), e.value()]))
            .collect();
        Plot {
            x: Axis::new("atomic number Z", 0.5, f64::from(MOST) + 0.5),
            y: Axis::new("first ionization energy", 0., 28.).of::<ElectronVolt>(),
            series: vec![
                Series::theory("Slater's screen, worked apart", Trace::Dots, law),
                Series::measured("the model", Trace::Line, model, ink::COOL),
                Series::measured("measured", Trace::Dots, measured, ink::GOLD),
                Series::measured("now", Trace::Dots, now, ink::WARM),
            ],
        }
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    params: TRENDS_PARAMS,
    switches: &[Switch::part(
        "no two electrons alike",
        "exclusion",
        &["first ionization energy", "the outer electron's distance"],
    )],
    ..super::spine::lens_of("periodic-trends", "4E", |_| Box::new(PeriodicTrends::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configurations_are_the_books() {
        let p = PeriodicTrends::new();
        let written = |z: usize| p.table.get(z - 1).map(Element::written).unwrap_or_default();
        assert_eq!(written(1), "1s¹");
        assert_eq!(written(6), "1s² 2s² 2p²");
        assert_eq!(written(19), "1s² 2s² 2p⁶ 3s² 3p⁶ 4s¹");
    }

    #[test]
    fn across_a_period_held_harder_and_closer_down_a_group_further_and_looser() {
        let p = PeriodicTrends::new();
        let e = |z: usize| p.table.get(z - 1).cloned();
        let (Some(h), Some(li), Some(ne), Some(na), Some(k)) = (e(1), e(3), e(10), e(11), e(19))
        else {
            panic!("no table");
        };
        // Across period 2 and period 3, held harder and closer at every step.
        for z in (3..10).chain(11..18) {
            let (Some(a), Some(b)) = (e(z), e(z + 1)) else {
                panic!("no table");
            };
            assert!(b.radius < a.radius, "{z}");
        }
        assert!(ne.ionization > li.ionization && ne.radius < li.radius);
        // Down group 1 further out at every step; looser from H to Li and from Na to K (Slater's
        // screen of sodium's 3s, 0.85 from each of the eight in shell 2, is too thin: its 7.3 eV
        // is the model's miss of the measured 5.1).
        assert!(li.radius > h.radius && na.radius > li.radius && k.radius > na.radius);
        assert!(li.ionization < h.ionization && k.ionization < na.ionization);
        assert!(k.ionization < li.ionization);
        // Slater's screens worked apart: Z_eff of carbon's 2p is 3.25, of sodium's 3s 2.20.
        assert!((by_hand(6).2 - 3.25).abs() < 1e-9 && (by_hand(11).2 - 2.2).abs() < 1e-9);
        // Each element's energy to free one electron within the factor earned of the measured.
        for el in &p.table {
            let measured = first_ionization(el.z).map_or(0., |e| e.value());
            let ratio = el.ionization.value() / measured;
            assert!((1. / EARNED..=EARNED).contains(&ratio), "{}: {ratio}", el.z);
        }
        // Each element's energy to free one electron, against the law apart.
        for el in &p.table {
            let (ie, r, _) = by_hand(el.z);
            assert!((el.ionization.value() / ie - 1.).abs() < 0.01, "{}", el.z);
            assert!((el.radius.value() / r - 1.).abs() < 0.03, "{}", el.z);
        }
    }
}
