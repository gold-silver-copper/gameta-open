//! A chain of conjugated double bonds: its π electrons run the whole chain, waves of matter in
//! a box as long as the chain, whose levels are found one by one (the wave's own search), two
//! electrons to a level from the lowest up. Light is taken when its photon carries the gap
//! from the highest level filled to the lowest empty one (line spectra's own law of the gap):
//! the longer the chain, the longer that light. How much of it a solution takes is
//! Beer–Lambert's, the solution held.

use super::beer_lambert::Cuvette;
use crate::kit::{self, Beam, Vessel};
use crate::math::number::real_power;
use crate::phys::atoms::line_of_gap;
use crate::phys::constants::{ELECTRON_MASS, LIGHT, PLANCK};
use crate::phys::{Schrodinger, Well, wavelength_color};
use crate::units::*;
use crate::{
    Anchor, Axis, Inside, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage,
    Trace, ink,
};

const BONDS: Slider<Pure> =
    Slider::new(0, Range::new("conjugated double bonds", 2., 6., 3.).whole());
const CONC: Slider<Millimolar> =
    Slider::new(1, Range::new("concentration", 0.05, 2., 0.4).sym("c"));
const EPS: Slider<PerMillimolarCentimetre> = Slider::new(
    2,
    Range::new("absorptivity at the band's peak", 0.1, 1.5, 1.).sym("ε"),
);
const PARAMS: &[Param] = &[BONDS.param, CONC.param, EPS.param];
/// The light's path through the cell.
const PATH: Q<Centimetre> = Q::new(1.);
/// What each carbon of the chain adds to the box: a bond's length (the box runs half a bond
/// past each end carbon, so 2k carbons make a box 2k bonds long).
const PER_CARBON: Q<Picometre> = Q::new(140.);
const LAMBDA: &str = "longest light taken, λmax";
const ABSORBANCE: &str = "absorbance";
const EV: Q<ElectronVolt> = Q::new(1.);

struct UvVis {
    chain: Schrodinger,
    bonds: usize,
    conc: Q<Millimolar>,
    cell: Cuvette,
}

/// The box a chain of `bonds` conjugated double bonds makes for its π electrons.
fn box_of(bonds: usize) -> Q<Nanometre> {
    (PER_CARBON * (2 * bonds) as f64).to()
}

/// The search for the chain's levels up to the lowest empty one.
fn search(bonds: usize) -> Schrodinger {
    let mut s = Schrodinger::new(
        Well::Box {
            width: box_of(bonds).value(),
        },
        bonds + 1,
    );
    s.cycle = false;
    s
}

/// The longest light the chain takes, by the law, apart: λ = 8mcL²/(h(N + 1)), N = 2k π
/// electrons in a box L long.
fn lambda_law(bonds: usize) -> Q<Nanometre> {
    let l = box_of(bonds).to::<Metre>();
    let electrons = (2 * bonds) as f64;
    (ELECTRON_MASS * LIGHT * l * l * 8. / (PLANCK * (electrons + 1.))).to()
}

impl UvVis {
    fn new(seed: u64) -> Self {
        let bonds = BONDS.start().value() as usize;
        let mut m = Self {
            chain: search(bonds),
            bonds,
            conc: CONC.start(),
            cell: Cuvette::new(seed),
        };
        m.cell
            .set(&[CONC.start().value(), PATH.value(), EPS.start().value()]);
        m
    }

    /// Level `n`'s energy, once found.
    fn level(&self, n: usize) -> Option<Q<ElectronVolt>> {
        self.chain
            .found()
            .iter()
            .find(|f| f.0 == n)
            .map(|f| EV * f.1)
    }

    /// The light the chain takes, once the highest filled level and the lowest empty one are
    /// found: line spectra's own law of the gap between them.
    fn lambda(&self) -> Option<Q<Nanometre>> {
        let gap = self.level(self.bonds + 1)? - self.level(self.bonds)?;
        (gap.value() > 0.).then(|| line_of_gap(gap.to()))
    }

    /// The share of the light through the cell, from the absorbance it has measured.
    fn through(&self) -> Option<f64> {
        self.cell
            .observables()
            .into_iter()
            .find(|o| o.name() == ABSORBANCE)
            .map(|o| real_power(10., -o.value()))
    }
}

impl Model for UvVis {
    fn set(&mut self, values: &[f64]) {
        let bonds = BONDS.read(values).value() as usize;
        if bonds != self.bonds {
            self.bonds = bonds;
            self.chain = search(bonds);
        }
        self.conc = CONC.read(values);
        self.cell
            .set(&[self.conc.value(), PATH.value(), EPS.read(values).value()]);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.chain.step(dt);
        self.cell.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out: Vec<Observable> = self
            .cell
            .observables()
            .into_iter()
            .filter(|o| o.name() == ABSORBANCE)
            .collect();
        if let Some(l) = self.lambda() {
            out.insert(0, Row::new(LAMBDA, l).against(lambda_law(self.bonds)).row());
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let k = self.bonds;
        // The chain: 2k carbons in a zigzag, every other bond double.
        let carbons = 2 * k;
        let (cx0, cx1) = (0.1f32, 0.74f32);
        let at = |i: usize| {
            let x = cx0 + (cx1 - cx0) * i as f32 / (carbons - 1).max(1) as f32;
            [x, if i.is_multiple_of(2) { 0.2 } else { 0.14 }]
        };
        for i in 1..carbons {
            let (a, b) = (at(i - 1), at(i));
            stage.line(a, b, 0.004, ink::INK, 0.9, 0.);
            if !i.is_multiple_of(2) {
                let off = [0., 0.018];
                stage.line(
                    [a[0], a[1] + off[1]],
                    [b[0], b[1] + off[1]],
                    0.003,
                    ink::INK,
                    0.7,
                    0.,
                );
            }
        }
        for i in 0..carbons {
            stage.disc(at(i), 0.014, ink::MUTED, 1., 0.2);
        }
        stage.tag(
            [cx0, 0.06],
            format!("{k} double bonds, {carbons} π electrons"),
            ink::INK,
            Anchor::Start,
        );
        // The box the chain makes, the levels found, two electrons to each from the lowest.
        let (bx0, bx1, by0, by1) = (0.1f32, 0.74f32, 0.32f32, 0.92f32);
        stage.line([bx0, by0], [bx0, by1], 0.005, ink::WALL, 1., 0.);
        stage.line([bx1, by0], [bx1, by1], 0.005, ink::WALL, 1., 0.);
        stage.line([bx0, by1], [bx1, by1], 0.005, ink::WALL, 1., 0.);
        let top = self.chain.law(k + 1) * 1.2;
        let y = |e: f64| by1 - (by1 - by0) * (e / top) as f32;
        for &(n, e) in self.chain.found() {
            let filled = n <= k;
            let colour = if filled { ink::COOL } else { ink::MUTED };
            stage.line(
                [bx0 + 0.02, y(e)],
                [bx1 - 0.02, y(e)],
                0.003,
                colour,
                1.,
                0.3,
            );
            if filled {
                for dx in [-0.015f32, 0.015] {
                    stage.disc([0.3 + dx, y(e) - 0.012], 0.008, ink::COOL, 1., 0.5);
                }
            }
        }
        let shown = self.lambda().map(|l| l.value());
        let colour = shown
            .filter(|l| (380. ..=750.).contains(l))
            .map_or(ink::VIOLET, wavelength_color);
        if let (Some(lo), Some(hi), Some(l)) = (self.level(k), self.level(k + 1), shown) {
            stage.arrow(
                [0.55, y(lo.value())],
                [0.55, y(hi.value())],
                0.004,
                colour,
                1.,
                1.,
            );
            stage.tag(
                [0.58, (y(lo.value()) + y(hi.value())) / 2.],
                format!("{l} nm", l = crate::short(l)),
                colour,
                Anchor::Start,
            );
        }
        // The spectrometer: light of that wavelength through the solution to the detector.
        let row = 0.55;
        stage.rect(
            [0.86, row - 0.07],
            [0.96, row + 0.07],
            0.01,
            ink::WALL,
            1.,
            0.,
        );
        stage.disc([0.91, row], 0.022, colour, 1., 1.);
        stage.tag([0.91, row + 0.12], "lamp", ink::MUTED, Anchor::Middle);
        let beam = |from, to, strength| Beam {
            from,
            to,
            width: 0.016,
            strength,
            color: colour,
        };
        beam([0.96, row], [1.08, row], 0.9).draw(stage);
        let mut cell = Vessel::new([1.08, 0.3], [1.34, 0.8]);
        cell.level = 0.9;
        cell.liquid = ink::mix(ink::GOLD, ink::WARM, 0.4);
        cell.strength = (CONC.param.fraction(self.conc.value()) as f32).max(0.1);
        cell.draw(stage);
        let through = self.through();
        if let Some(t) = through {
            beam([1.34, row], [1.46, row], 0.9 * t as f32).draw(stage);
            kit::readout(
                stage,
                [1.52, row - 0.12],
                format!("{} % through", crate::short(t * 100.)),
                ink::INK,
            );
        }
        stage.rect(
            [1.46, row - 0.07],
            [1.58, row + 0.07],
            0.01,
            ink::WALL,
            1.,
            0.,
        );
        stage.tag([1.52, row + 0.12], "detector", ink::MUTED, Anchor::Middle);
        stage.tag(
            [1.21, 0.9],
            match shown {
                Some(l) if l < 380. => "ultraviolet: colourless",
                Some(l) if l <= 750. => "visible: coloured",
                Some(_) => "infrared",
                None => "finding the levels",
            },
            ink::MUTED,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let found: Vec<[f64; 2]> = self
            .lambda()
            .map(|l| [self.bonds as f64, l.value()])
            .into_iter()
            .collect();
        Plot {
            x: Axis::new("conjugated double bonds", 1.5, 6.5),
            y: Axis::new("longest light taken", 0., 900.).of::<Nanometre>(),
            series: vec![
                Series::law("free electrons in a box", 1.5, 6.5, 120, |k| {
                    let l = (PER_CARBON * (2. * k)).to::<Metre>();
                    (ELECTRON_MASS * LIGHT * l * l * 8. / (PLANCK * (2. * k + 1.)))
                        .to::<Nanometre>()
                        .value()
                }),
                Series::measured("found", Trace::Dots, found, ink::COOL),
            ],
        }
    }
    fn poke(&mut self) {
        self.chain = search(self.bonds);
        self.cell.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.62]), Some([1.21, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("matter-wave", &self.chain), ("beer-lambert", &self.cell)]
    }
    crate::inside!(chain, cell);
}

pub const LENS: Lens = Lens {
    scale: Some(-9),
    formula: Some("molar-absorptivity"),
    params: PARAMS,
    inside: &[
        Inside::new("matter-wave", 0, &[LAMBDA]),
        Inside::new("beer-lambert", 0, &[ABSORBANCE]),
    ],
    poke: Some("Find the levels again"),
    ..super::spine::lens_of("uv-vis", "4D", |seed| Box::new(UvVis::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The box law's longest light, worked apart, for butadiene: 8mcL²/(5h), L = 560 pm, near
    /// 207 nm; and it grows with the chain.
    #[test]
    fn longer_chains_take_longer_light() {
        assert!(
            (lambda_law(2).value() - 207.).abs() < 1.,
            "{:?}",
            lambda_law(2)
        );
        for k in 2..6 {
            assert!(lambda_law(k + 1) > lambda_law(k));
        }
    }

    /// The light the levels found give is the box law's, apart.
    #[test]
    fn the_levels_found_give_the_box_laws_light() {
        for k in [2, 4] {
            let mut m = UvVis::new(1);
            m.set(&[k as f64, 0.4, 1.]);
            m.chain.solve_all(k + 1);
            let l = m.lambda().map_or(f64::NAN, |l| l.value());
            let law = lambda_law(k).value();
            assert!((l / law - 1.).abs() < 1e-3, "{k}: {l} {law}");
        }
    }
}
