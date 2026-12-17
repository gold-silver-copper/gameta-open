//! The hydrogen atom from Schrödinger's equation: the electron's radial wave in the proton's
//! pull, with the turning's l(l + 1)ħ²/2mr² held from the angular momentum's quanta. Its
//! levels are found as the box's are, the wave stepped out at a guessed energy and the
//! guesses halved; for each l they come out at Bohr's −13.6 eV/n², n = l + 1, l + 2, …: the
//! energy does not depend on l.

use crate::kit::{self, Graph};
use crate::math::fourier_pde::{harmonic_of, laguerre_of};
use crate::math::functions::exp;
use crate::math::number::{power_of, square_root_of};
use crate::phys::level_energy;
use crate::phys::quantum::kernel::electronvolts;
use crate::phys::{HBAR2_2M, KE2, Schrodinger, Well, held_l_squared};
use crate::units::*;
use crate::{Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink};

/// The angular momentum's quantum number.
const ELL: Slider<Pure> = Slider::new(0, Range::new("quantum number l", 0., 2., 1.).whole());

pub const HYDROGEN_ATOM_PARAMS: &[Param] = &[ELL.param];

/// How many levels it looks for, for each l.
const LEVELS: usize = 3;

/// How far out the wave is stepped for the highest level sought, nm: about four times n²a₀.
fn reach(l: Q<Pure>) -> f64 {
    let n = l.value() + LEVELS as f64;
    4. * 0.052_917_7 * n * n
}

const ONE: Q<Pure> = Q::new(1.);
/// The Rydberg energy, the depth of hydrogen's lowest level (CODATA 2018).
const RYDBERG: Q<ElectronVolt> = Q::new(13.605_693);

/// The hydrogen atom's levels for one l, by the wave's search.
pub struct HydrogenAtom {
    pub search: Schrodinger,
    /// The angular momentum's lens, set to this l: the turning's term is its l(l + 1).
    pub turning: Box<dyn Model>,
    pub l: Q<Pure>,
    /// Whether the search halves its guesses, and whether the turning's term is in the pull.
    pub halving: bool,
    pub turns: bool,
}

impl HydrogenAtom {
    pub(crate) fn new() -> Self {
        let mut a = Self {
            search: Schrodinger::new(Well::Box { width: 1. }, LEVELS),
            turning: (crate::phys::QUANTUM_ANGULAR_MOMENTUM.make)(0),
            l: ELL.start(),
            halving: true,
            turns: true,
        };
        a.again();
        a
    }
    /// The radial wave's well: the proton's pull and the turning's l(l + 1)ħ²/2mr², its
    /// l(l + 1) read from the angular momentum held, and l from it, the root of l² + l = l(l + 1).
    fn well(&self) -> Well {
        let ll = if self.turns {
            held_l_squared(self.turning.as_ref()).map_or(0., Q::value)
        } else {
            0.
        };
        Well::Hydrogen {
            reach: reach(self.l),
            l: (square_root_of(1. + 4. * ll) - 1.) / 2.,
        }
    }
    fn again(&mut self) {
        // The angular momentum at the atom's own l (0 too), then each level kept once found,
        // the search stopping after the last.
        self.turning.set(&[self.l.value(), 0.]);
        self.turning.step(crate::dt!(0.));
        self.build();
    }
    /// The search afresh in the well the turning held now makes, halving or not.
    fn build(&mut self) {
        self.search = Schrodinger::new(self.well(), LEVELS);
        self.search.cycle = false;
        self.search.switch(0, self.halving);
    }
    /// The principal number of the `k`-th level found for this l.
    fn principal(&self, k: usize) -> Q<Pure> {
        ONE * k as f64 + self.l
    }
}

static LAW: crate::law::Law = crate::law::Law::new("hydrogen-atom");

/// Hydrogen's own levels, as a law called: the number n of the lowest level the electron has
/// turning with angular momentum `l`, found by the wave's search and read off Bohr's levels.
pub fn lowest_n(l: u32) -> Q<Pure> {
    let l = ONE * f64::from(l);
    let mut search = Schrodinger::new(
        Well::Hydrogen {
            reach: reach(l),
            l: l.value(),
        },
        1,
    );
    let e = electronvolts(search.solve(1));
    LAW.gives(ONE * bohrs_n(e).value().round())
}

/// Hydrogen's own levels, as a law called: level `n` of the electron turning with `l` (n > l),
/// found by the wave's search in the proton's pull and the turning's: its energy, and its
/// radial wave u(r) stepped out at that energy, (r nm, u), out to 4(n + 1)² Bohr radii.
pub fn level_of(n: u32, l: u32) -> (Q<ElectronVolt>, Vec<[f64; 2]>) {
    let k = n.saturating_sub(l).max(1) as usize;
    let reach = 4. * bohr_radius() * f64::from((n + 1) * (n + 1));
    let mut search = Schrodinger::new(
        Well::Hydrogen {
            reach,
            l: f64::from(l),
        },
        k,
    );
    let e = electronvolts(search.solve(k));
    LAW.gives((e, search.wave()))
}

/// Hydrogen's levels, as a part of another lens's form: how many values of l shell `n` has,
/// those of l = 0 … `most` − 1 whose lowest level ([`lowest_n`]) is n or below, marked there
/// as this lens.
pub fn ls_in_shell<'b, T: Unit>(
    b: &'b crate::algebra::Build<T>,
    n: crate::algebra::N<'b, One>,
    most: u32,
) -> crate::algebra::N<'b, One> {
    b.part("hydrogen-atom", "the l a shell has", 0., || {
        let half = b.number(0.5);
        let reached: Vec<_> = (0..most)
            .map(|l| b.less(b.number(lowest_n(l).value()) - half, n))
            .collect();
        b.sum(&reached)
    })
}

/// [`ls_in_shell`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<Second>::new();
    ls_in_shell(&b, b.number(2.), 2);
    b.finish()
}

/// Bohr's law apart: −13.605 693 eV/n².
pub fn hydrogen_level(n: Q<Pure>) -> Q<ElectronVolt> {
    -(RYDBERG / (n * n)).to::<ElectronVolt>()
}

/// Bohr's radius, nm, from the same constants as the pull: 2·(ħ²/2m)/(e²/4πε₀).
fn bohr_radius() -> f64 {
    2. * HBAR2_2M / KE2
}

/// How alike the stepped radial wave `wave` (r in nm, u) is to level `n`'s by Laguerre's own
/// law, u(r) = r^(l + 1)·e^(−r/na)·L_(n−l−1)^(2l+1)(2r/na), out to 2r/na = 24: their overlap
/// over the stepped wave's size and the law's, ∫ u² dr = (na/2)^(2l+3)·(n + l)!/(n − l − 1)!·2n
/// worked out apart; one when they are one wave.
pub fn laguerre_overlap(wave: &[[f64; 2]], n: usize, l: usize) -> f64 {
    let Some(k) = n.checked_sub(l + 1) else {
        return 0.;
    };
    let na = n as f64 * bohr_radius();
    let law = |r: f64| {
        power_of(r, l as u32 + 1) * exp(-r / na) * laguerre_of(k, (2 * l + 1) as f64, 2. * r / na)
    };
    let dr = match wave {
        [a, b, ..] => b[0] - a[0],
        _ => return 0.,
    };
    let (along, size) = wave
        .iter()
        .filter(|p| p[0] <= 12. * na)
        .fold((0., 0.), |(a, s), p| {
            (a + p[1] * law(p[0]) * dr, s + p[1] * p[1] * dr)
        });
    let factorial = |m: usize| (1..=m).fold(1., |f, i| f * i as f64);
    let law_size =
        (na / 2.).powi(2 * l as i32 + 3) * factorial(n + l) / factorial(k) * 2. * n as f64;
    (along / square_root_of(size * law_size)).abs()
}

/// The number n of the level at energy `e`, read off Bohr's own levels: −Ry/n² = e.
fn bohrs_n(e: Q<ElectronVolt>) -> Q<Pure> {
    let share: Q<Pure> = (level_energy(1., 1.) / e).to();
    let share = share.value();
    ONE * if share.is_finite() {
        share.max(0.).sqrt()
    } else {
        0.
    }
}

impl Model for HydrogenAtom {
    fn set(&mut self, values: &[f64]) {
        let l = ELL.read(values);
        if l != self.l {
            self.l = l;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.halving => {
                self.halving = on;
                self.again();
            }
            1 if on != self.turns => {
                self.turns = on;
                self.again();
            }
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.turning.step(dt);
        // The atom follows the angular momentum held: its well read again as it runs.
        if self.well() != self.search.well {
            self.build();
        }
        self.search.advance(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        // The n sought is named in the picture: a quantum number, not a count.
        let guess = self.search.guessed();
        let mut out = vec![
            Row::new("guess now", guess).row(),
            // Where the guess sits among Bohr's levels: a level's own n when it is one.
            Row::new("the guess's n, on Bohr's levels", bohrs_n(guess.to())).row(),
        ];
        if let Some((k, e)) = self.search.found().last() {
            out.insert(
                0,
                Row::new("last level found", electronvolts(*e))
                    .against(hydrogen_level(self.principal(*k)))
                    .row(),
            );
        }
        if let Some((k, e)) = self.search.found().first() {
            out.insert(
                1,
                Row::new("lowest level for this l", electronvolts(*e))
                    .against(hydrogen_level(self.principal(*k)))
                    .row(),
            );
            out.insert(
                2,
                Row::new("its n, read off Bohr's levels", bohrs_n(electronvolts(*e)))
                    .against(self.principal(*k))
                    .row(),
            );
        }
        let l = self.l.value().round().max(0.) as usize;
        if self.search.settled() {
            // The wave the search settled on, and Laguerre's for its n and l.
            let n = self.principal(self.search.n).value().round().max(1.) as usize;
            out.push(
                Row::new(
                    "the wave, as Laguerre's",
                    ONE * laguerre_overlap(&self.search.wave(), n, l),
                )
                .against(ONE)
                .row(),
            );
        }
        // Its orbital (m = 0) about the axis, |Y_l0|² straight up, against (2l + 1)/4π.
        out.push(
            Row::new(
                "its orbital's chance straight up, a steradian",
                ONE * power_of(harmonic_of(l, 0, 0.), 2),
            )
            .against(ONE * ((2 * l + 1) as f64 / (4. * std::f64::consts::PI)))
            .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The pull the radial wave feels, the proton's and the turning's, from the proton at
        // the left; the levels found as lines at their energies; the wave stepped out at the
        // guess now, on the guess's line.
        let well = self.search.well;
        let r = well.reach();
        let low = hydrogen_level(ONE).value() * 1.1;
        let paper = kit::Frame::in_box([0.15, 0.12], [1.4, 0.88], (0., r), (low, 0.));
        let to = |x: f64, e: f64| paper.at([x, e.clamp(low, -0.1 * low)]);
        let curve: Vec<[f32; 2]> = (1..=300)
            .map(|i| {
                let x = r * f64::from(i) / 300.;
                to(x, well.potential(x).clamp(low, -low * 0.1))
            })
            .collect();
        stage.path(&curve, kit::pen::LINE, ink::INK, 0.9, 0.);
        kit::ball(stage, to(0., low), 0.014, ink::WARM, 0.8);
        let zero = to(0., 0.)[1];
        stage.line([0.15, zero], [1.4, zero], kit::pen::HAIR, ink::DIM, 0.7, 0.);
        for (_, e) in self.search.found() {
            let y = to(0., *e)[1];
            stage.line([0.15, y], [1.4, y], kit::pen::LINE, ink::COOL, 0.8, 0.3);
        }
        let g = self.search.energy();
        let wave = self.search.wave();
        let big = wave.iter().map(|p| p[1].abs()).fold(1e-30, f64::max);
        let pts: Vec<[f32; 2]> = wave
            .iter()
            .map(|p| {
                let [x, y] = to(p[0], g);
                [x, y - 0.06 * (p[1] / big) as f32]
            })
            .collect();
        stage.path(&pts, kit::pen::FINE, ink::GOLD, 0.8, 0.3);
        kit::note(
            stage,
            format!(
                "l = {}: looking for n = {}, guess {} eV",
                self.l.value(),
                self.principal(self.search.n).value(),
                crate::short(g)
            ),
        );
    }
    fn plot(&self) -> Plot {
        Graph::<Pure, ElectronVolt>::new(Axis::new("n", 1., 5.), Axis::new("energy", -15., 0.))
            .law(hydrogen_level)
            .measured(
                "found",
                Trace::Dots,
                self.search
                    .found()
                    .iter()
                    .map(|(k, e)| (self.principal(*k), electronvolts(*e))),
                ink::COOL,
            )
            .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("matter-wave", &self.search),
            ("quantum-angular-momentum", self.turning.as_ref()),
        ]
    }
    crate::inside!(search, turning);
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.7, 0.5]), Some([0.2, 0.3])]
    }
}

pub const HYDROGEN_ATOM: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("hydrogen-energy"),
    params: HYDROGEN_ATOM_PARAMS,
    switches: &[
        Switch::part(
            "the wave's search for each level",
            "matter-wave",
            &["last level found", "lowest level for this l"],
        ),
        Switch::part(
            "the turning's pull, l(l + 1)ħ²/2mr²",
            "quantum-angular-momentum",
            &["lowest level for this l"],
        ),
    ],
    poke: Some("Look again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("hydrogen-atom", "4E", |_| Box::new(HydrogenAtom::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_each_l_the_levels_are_bohrs_from_n_equal_l_plus_one() {
        // The constants' Rydberg energy, apart: (e²/4πε₀)²/(4·ħ²/2m) = 13.6057 eV.
        assert!(((KE2 * KE2) / (4. * HBAR2_2M) / 13.605_693 - 1.).abs() < 1e-4);
        for l in [0., 1., 2.] {
            let mut s = Schrodinger::new(
                Well::Hydrogen {
                    reach: reach(Q::new(l)),
                    l,
                },
                LEVELS,
            );
            for k in 1..=LEVELS {
                let e = s.solve(k);
                let law = hydrogen_level(Q::new(k as f64 + l)).value();
                assert!((e / law - 1.).abs() < 5e-3, "l {l} k {k}: {e} {law}");
            }
        }
    }

    #[test]
    fn each_ls_lowest_level_is_at_n_equal_l_plus_one() {
        for l in 0..5 {
            assert_eq!(lowest_n(l).value(), f64::from(l + 1), "l {l}");
        }
    }

    #[test]
    fn each_settled_wave_is_laguerres() {
        for l in [0, 1, 2] {
            let mut s = Schrodinger::new(
                Well::Hydrogen {
                    reach: reach(Q::new(l as f64)),
                    l: l as f64,
                },
                LEVELS,
            );
            for k in 1..=LEVELS {
                s.solve(k);
                let o = laguerre_overlap(&s.wave(), k + l, l);
                assert!((o - 1.).abs() < 0.02, "l {l} k {k}: {o}");
            }
        }
    }

    #[test]
    fn the_held_turning_is_at_the_atoms_own_l_even_at_l_zero() {
        // At l = 0 the electron does not turn: |L| = √(0·1)ħ = 0. The angular momentum the
        // atom holds must say so (neon: it was held at l = 1, |L| = √2 ħ = 1.414 ħ).
        let mut a = HydrogenAtom::new();
        a.set(&[0.]);
        a.step(crate::dt!(1. / 60.));
        let size = a
            .turning
            .observables()
            .iter()
            .find(|o| o.name() == "|L|, in ħ")
            .map(|o| o.value());
        assert_eq!(size, Some(0.));
    }

    #[test]
    fn without_the_turning_or_the_search_the_levels_are_wrong() {
        for part in 0..2 {
            let mut m = HydrogenAtom::new();
            m.switch(part, false);
            for _ in 0..600 {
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
