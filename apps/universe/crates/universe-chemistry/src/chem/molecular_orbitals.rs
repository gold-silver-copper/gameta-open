//! Molecular orbitals: two atoms' 1s waves, added, make a bonding orbital σ below the atoms'
//! level; one taken from the other makes an antibonding σ* above it. The levels are the one
//! shared electron's (the shared-electron lens's two curves, the protons' push in). Electrons
//! fill them from the bottom, two to an orbital (spin's two states); the bond order is half
//! the bonding electrons less the antibonding ones, and σ* rises more than σ falls.

use crate::chem::shared_electron::{HARTREE, SharedElectron, lcao_level};
use crate::kit::{self, pen};
use crate::phys::spin_states;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const ELECTRONS: Slider<count::Electrons> =
    Slider::new(0, Range::new("electrons shared", 1., 4., 3.).whole());
const APART: Slider<BohrRadius> = Slider::new(1, Range::new("nuclei apart", 1., 6., 2.5));

pub const MO_PARAMS: &[Param] = &[ELECTRONS.param, APART.param];

/// An electron volt, an electron, a bond order's unit: the rows' units.
const EV: Q<ElectronVolt> = Q::new(1.);
const ELECTRON: Q<count::Electrons> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
/// The size the levels swing within near where they cross the atoms' level: a bond's depth.
const BOND: Q<ElectronVolt> = Q::new(2.);

/// Two hydrogen-like atoms sharing their electrons in the pair's two orbitals.
#[derive(Clone)]
pub struct MolecularOrbitals {
    /// The one shared electron's levels, bonding and antibonding, at every distance.
    pub pair: SharedElectron,
    pub electrons: Q<count::Electrons>,
    pub apart: Q<BohrRadius>,
    /// Whether each orbital holds spin's two states; without, one electron each.
    pub spins: bool,
    /// Whether the atoms share their electron's waves; without, each keeps its own 1s level.
    pub shared: bool,
}

impl MolecularOrbitals {
    pub fn new(seed: u64) -> Self {
        Self {
            pair: SharedElectron::new(seed),
            electrons: ELECTRONS.start(),
            apart: APART.start(),
            spins: true,
            shared: true,
        }
    }
    /// How many electrons one orbital holds: spin's own law of the electron's states, or one.
    fn holds(&self) -> usize {
        if self.spins {
            spin_states(0.5).round().max(1.) as usize
        } else {
            1
        }
    }
    /// The electrons in σ and in σ*: from the bottom, as many to an orbital as it holds.
    pub fn filled(&self) -> (usize, usize) {
        let k = self.electrons.value().round().max(0.) as usize;
        let per = self.holds();
        let bonding = k.min(per);
        (bonding, (k - bonding).min(per))
    }
    /// The bonding (`sum`) or antibonding level at the distance apart, against an atom and a
    /// bare nucleus apart, eV: the shared electron's own.
    pub fn level(&self, sum: bool) -> Q<ElectronVolt> {
        if !self.shared {
            return EV * 0.;
        }
        let r = self.apart.value();
        EV * ((self.pair.level(r, sum) - self.pair.atom_au()) * HARTREE)
    }
    /// The one-electron levels the electrons sit at, summed, against the atoms apart: each
    /// electron at the shared electron's own level (the protons' push counted for each), the
    /// electrons' push on one another left out.
    pub fn energy(&self) -> Q<ElectronVolt> {
        let (b, a) = self.filled();
        self.level(true) * b as f64 + self.level(false) * a as f64
    }
    /// The bond order: half the bonding electrons less the antibonding ones.
    pub fn order(&self) -> Q<Pure> {
        let (b, a) = self.filled();
        ONE * ((b as f64 - a as f64) / 2.)
    }
    /// The molecule each count of electrons makes of two hydrogen-like atoms.
    fn name(&self) -> &'static str {
        match self.electrons.value().round() as i64 {
            1 => "like H₂⁺",
            2 => "like H₂",
            3 => "like He₂⁺",
            _ => "like He₂",
        }
    }
}

/// The one-electron levels LCAO gives, summed over the electrons, worked apart: σ and σ* at
/// `r` Bohr radii against the atoms apart, eV; `k` electrons two to an orbital from the
/// bottom; the electrons' push on one another left out.
fn lcao_energy(k: f64, r: f64) -> f64 {
    let (b, a) = (k.min(2.), (k - 2.).clamp(0., 2.));
    (b * lcao_level(r, true) + a * lcao_level(r, false)) * HARTREE
}

impl Model for MolecularOrbitals {
    fn set(&mut self, values: &[f64]) {
        self.electrons = ELECTRONS.read(values);
        self.apart = APART.read(values);
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.spins = on,
            1 => self.shared = on,
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.pair.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let r = self.apart.value();
        vec![
            Row::new("σ, against the atoms apart", self.level(true))
                .against(EV * (lcao_level(r, true) * HARTREE))
                .sized(BOND)
                .row(),
            Row::new("σ*, against the atoms apart", self.level(false))
                .against(EV * (lcao_level(r, false) * HARTREE))
                .sized(BOND)
                .row(),
            Row::new(
                "electrons' one-electron levels summed, against the atoms apart",
                self.energy(),
            )
            .against(EV * lcao_energy(self.electrons.value(), r))
            .sized(BOND)
            .row(),
        ]
    }
    fn conditions(&self) -> Vec<Observable> {
        let (b, a) = self.filled();
        vec![
            Row::new("electrons in σ", ELECTRON * b as f64).row(),
            Row::new("electrons in σ*", ELECTRON * a as f64).row(),
            Row::new("bond order", self.order()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The diagram: each atom's 1s at its own side, σ and σ* between them at their
        // energies, the electrons as arrows up and down.
        let (s, x) = (self.level(true).value(), self.level(false).value());
        let (lo, hi) = (s.min(0.) - 1.5, x.max(0.) + 1.5);
        let y = |e: f64| (0.86 - 0.7 * (e - lo) / (hi - lo)) as f32;
        let (left, mid, right) = ([0.2f32, 0.42], [0.66f32, 0.94], [1.18f32, 1.4]);
        let level = |stage: &mut Stage, xs: [f32; 2], e: f64, c| {
            stage.line([xs[0], y(e)], [xs[1], y(e)], pen::BOLD, c, 1., 0.3);
        };
        level(stage, left, 0., ink::INK);
        level(stage, right, 0., ink::INK);
        level(stage, mid, s, ink::GREEN);
        level(stage, mid, x, ink::HOT);
        for (from, e) in [(left[1], s), (left[1], x)] {
            kit::dashed(
                stage,
                [from, y(0.)],
                [mid[0], y(e)],
                10,
                pen::HAIR,
                ink::DIM,
                0.8,
            );
        }
        for (to, e) in [(right[0], s), (right[0], x)] {
            kit::dashed(
                stage,
                [mid[1], y(e)],
                [to, y(0.)],
                10,
                pen::HAIR,
                ink::DIM,
                0.8,
            );
        }
        let (b, a) = self.filled();
        let cx = (mid[0] + mid[1]) / 2.;
        for (count, e) in [(b, s), (a, x)] {
            for i in 0..count {
                let (dx, up) = if i == 0 { (-0.02, true) } else { (0.02, false) };
                let (from, to) = if up {
                    ([cx + dx, y(e) + 0.04], [cx + dx, y(e) - 0.04])
                } else {
                    ([cx + dx, y(e) - 0.04], [cx + dx, y(e) + 0.04])
                };
                stage.arrow(from, to, pen::LINE, ink::GOLD, 1., 0.3);
            }
        }
        for (at, text) in [
            ([left[0], y(0.) - 0.03], "1s"),
            ([right[0], y(0.) - 0.03], "1s"),
        ] {
            stage.tag(at, text, ink::MUTED, Anchor::Start);
        }
        stage.tag([mid[1] + 0.02, y(s)], "σ", ink::GREEN, Anchor::Start);
        stage.tag([mid[1] + 0.02, y(x)], "σ*", ink::HOT, Anchor::Start);
        stage.tag(
            [cx, 0.96],
            format!("{}: bond order {}", self.name(), self.order().value()),
            ink::INK,
            Anchor::Middle,
        );
        // The two nuclei at the top, as far apart as the slider holds them.
        let half = (self.apart.value() * 0.04) as f32;
        for side in [-1f32, 1.] {
            kit::ball(stage, [cx + side * half, 0.08], 0.012, ink::HOT, 0.8);
        }
        kit::note(
            stage,
            format!("{} Bohr radii apart", crate::short(self.apart.value())),
        );
    }
    fn plot(&self) -> Plot {
        let curve = |sum: bool| {
            (0..=120)
                .map(|i| {
                    let r = 1. + 5. * f64::from(i) / 120.;
                    let e = self.pair.level(r, sum) - self.pair.atom_au();
                    [r, e * HARTREE]
                })
                .collect::<Vec<_>>()
        };
        let r = self.apart.value();
        Plot {
            x: Axis::new("nuclei apart", 1., 6.).of::<BohrRadius>(),
            y: Axis::new("level, against the atoms apart", -4., 12.).of::<ElectronVolt>(),
            series: vec![
                Series::law("σ, LCAO's", 1., 6., 120, |r| lcao_level(r, true) * HARTREE),
                Series::measured("σ", Trace::Line, curve(true), ink::GREEN),
                Series::measured("σ*", Trace::Line, curve(false), ink::HOT),
                Series::measured(
                    "now",
                    Trace::Dots,
                    vec![
                        [r, self.level(true).value()],
                        [r, self.level(false).value()],
                    ],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("shared-electron", &self.pair)]
    }
    crate::inside!(pair);
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("bond-order"),
    params: MO_PARAMS,
    switches: &[
        Switch::part(
            "two spins to an orbital",
            "spin",
            &["electrons' one-electron levels summed, against the atoms apart"],
        ),
        Switch::part(
            "the waves shared",
            "shared-electron",
            &["σ, against the atoms apart", "σ*, against the atoms apart"],
        ),
    ],
    ..super::spine::lens_of("molecular-orbitals", "5B", |seed| {
        Box::new(MolecularOrbitals::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bond_order_is_half_the_bonding_less_the_antibonding() {
        let mut m = MolecularOrbitals::new(1);
        // Chemistry 2e's bond orders: H₂ 1, He₂ 0; H₂⁺ and He₂⁺ a half.
        for (k, order) in [(1., 0.5), (2., 1.), (3., 0.5), (4., 0.)] {
            m.set(&[k, 2.5]);
            assert_eq!(m.order().value(), order, "{k}");
        }
        // Without the second spin, H₂'s two electrons are one in σ and one in σ*.
        m.set(&[2., 2.5]);
        m.switch(0, false);
        assert_eq!(m.filled(), (1, 1));
    }

    #[test]
    fn sigma_star_rises_more_than_sigma_falls_and_the_levels_are_lcaos() {
        let m = MolecularOrbitals::new(1);
        let (s, x) = (m.level(true).value(), m.level(false).value());
        assert!(s < 0. && x > -s, "{s} {x}");
        for r in [1., 1.5, 2.5, 4., 6.] {
            for sum in [true, false] {
                let got = (m.pair.level(r, sum) - m.pair.atom_au()) * HARTREE;
                let law = lcao_level(r, sum) * HARTREE;
                assert!(
                    (got - law).abs() < (0.03 * law.abs()).max(0.1),
                    "{r} {sum}: {got} {law}"
                );
            }
        }
        // Two electrons in σ and two in σ*: more raised than lowered, no bond (He₂).
        let mut he2 = m;
        he2.set(&[4., 2.5]);
        assert!(he2.energy().value() > 0.);
    }
}
