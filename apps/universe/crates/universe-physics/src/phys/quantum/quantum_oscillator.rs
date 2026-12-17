//! An electron held by a spring's pull, V = ½mω²x². Its levels are found as the box's are:
//! the wave stepped out across the well at a guessed energy, the guesses halved until the wave
//! dies away on the far side. They come out evenly spaced, (n − ½)ħω, with ½ħω left at the
//! bottom: the oscillator never lies still.

use super::kernel::electronvolts;
use super::matter_wave::{HBAR2_2M, Schrodinger, Well};
use crate::kit::{self, Graph};
use crate::math::algebra::polynomial_value;
use crate::math::number::square_root_of;
use crate::math::probability::density;
use crate::phys::constants::PLANCK;
use crate::phys::oscillations::period_of;
use crate::units::*;
use crate::{Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink};

/// The oscillator's quantum, ħω.
const QUANTUM: Slider<ElectronVolt> =
    Slider::new(0, Range::new("its quantum ħω", 0.1, 1., 0.5).sym("ħω"));

pub const QUANTUM_OSCILLATOR_PARAMS: &[Param] = &[QUANTUM.param];

/// How many levels it looks for.
const LEVELS: usize = 5;

/// The oscillator's levels, by the wave's search.
pub struct QuantumOscillator {
    pub search: Schrodinger,
    /// How near the lowest level's wave is to a Gaussian, and the next's to the first Hermite
    /// polynomial times it, 1 at one (none without the spring).
    pub bell: Option<Q<Pure>>,
    pub next: Option<Q<Pure>>,
    pub quantum: Q<ElectronVolt>,
    /// Whether the search halves its guesses (off: each level is taken at its first guess).
    pub halving: bool,
    /// Whether the well is a spring's (off: as wide, with no pull, a box).
    pub spring: bool,
}

/// The well: a spring's pull of quantum `quantum`, or a box as wide with none.
fn well(quantum: Q<ElectronVolt>, spring: bool) -> Well {
    let harmonic = Well::Harmonic {
        quantum: quantum.value(),
    };
    if spring {
        harmonic
    } else {
        Well::Box {
            width: harmonic.reach(),
        }
    }
}

impl QuantumOscillator {
    pub(crate) fn new() -> Self {
        let quantum = QUANTUM.start();
        Self {
            search: Schrodinger::new(well(quantum, true), LEVELS),
            bell: Some(ground_as_bell(quantum)),
            next: Some(next_as_hermite(quantum)),
            quantum,
            halving: true,
            spring: true,
        }
    }
    fn again(&mut self) {
        self.search = Schrodinger::new(well(self.quantum, self.spring), LEVELS);
        self.bell = self.spring.then(|| ground_as_bell(self.quantum));
        self.next = self.spring.then(|| next_as_hermite(self.quantum));
        self.search.switch(0, self.halving);
    }
}

/// The law apart: (n − ½)ħω.
/// The lowest level's wave, found by the wave's search, set against the Gaussian's own law
/// of spread a = √(ħ/mω) about the middle (its peak there): one less its farthest miss.
fn ground_as_bell(quantum: Q<ElectronVolt>) -> Q<Pure> {
    let w = well(quantum, true);
    let mut s = Schrodinger::new(w, 1);
    s.solve(1);
    let wave = s.wave();
    let top = wave.iter().map(|p| p[1].abs()).fold(1e-300, f64::max);
    let (mid, a) = (
        w.reach() / 2.,
        square_root_of(2. * HBAR2_2M / quantum.value()),
    );
    // The Gaussian's peak height, 1/(a√(2π)), worked out apart.
    let peak = 1. / (a * square_root_of(std::f64::consts::TAU));
    let miss = wave
        .iter()
        .map(|p| (p[1] / top - density(p[0] - mid, 0., a) / peak).abs())
        .fold(0., f64::max);
    Q::<Pure>::new(1.) - Q::<Pure>::new(1.) * miss
}

/// The second level's wave, found by the wave's search, set against the first Hermite
/// polynomial 2u (by the polynomials' own law) times the Gaussian e^(−u²/2) (by its own law),
/// u = (x − middle)/a,
/// each at its largest 1 (2u·e^(−u²/2) is largest, 2/√e, at u = 1): one less the farthest miss.
fn next_as_hermite(quantum: Q<ElectronVolt>) -> Q<Pure> {
    let w = well(quantum, true);
    let mut s = Schrodinger::new(w, 2);
    s.solve(2);
    let wave = s.wave();
    let top = wave.iter().map(|p| p[1].abs()).fold(1e-300, f64::max);
    let (mid, a) = (
        w.reach() / 2.,
        square_root_of(2. * HBAR2_2M / quantum.value()),
    );
    let (most, bell_top) = (
        2. / square_root_of(std::f64::consts::E),
        square_root_of(std::f64::consts::TAU),
    );
    let miss = wave
        .iter()
        .map(|p| {
            let u = (p[0] - mid) / a;
            let shape = polynomial_value(&[0., 2.], u) * density(u, 0., 1.) * bell_top / most;
            (p[1].abs() / top - shape.abs()).abs()
        })
        .fold(0., f64::max);
    Q::<Pure>::new(1.) - Q::<Pure>::new(1.) * miss
}

/// One turn of a spring of this quantum, by simple harmonic motion's own law: 2π/ω, ω = ħω/ħ.
fn spring_period(quantum: Q<ElectronVolt>) -> Q<Second> {
    let omega = (quantum / super::kernel::hbar())
        .to::<RadianPerSecond>()
        .value();
    Q::<Second>::new(1.) * period_of(omega)
}

pub fn oscillator_level(n: usize, quantum: Q<ElectronVolt>) -> Q<ElectronVolt> {
    quantum * (n as f64 - 0.5)
}

impl Model for QuantumOscillator {
    fn set(&mut self, values: &[f64]) {
        let q = QUANTUM.read(values);
        if q != self.quantum {
            self.quantum = q;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.halving => {
                self.halving = on;
                self.again();
            }
            1 if on != self.spring => {
                self.spring = on;
                self.again();
            }
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.search.advance(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        // The level sought is named in the picture: an ordinal, not a count.
        let mut out = vec![Row::new("guess now", self.search.guessed()).row()];
        if let Some((n, e)) = self.search.found().last() {
            out.insert(
                0,
                Row::new("last level found", electronvolts(*e))
                    .against(oscillator_level(*n, self.quantum))
                    .row(),
            );
        }
        if let Some(next) = self.next {
            out.push(
                Row::new("the next wave, as the first Hermite polynomial's", next)
                    .against(Q::new(1.))
                    .row(),
            );
        }
        // The spring the electron is held by swings a turn in h/ħω, its quanta's rate.
        out.push(
            Row::new(
                "the spring's swing, a turn",
                spring_period(self.quantum).to::<Femtosecond>(),
            )
            .against((PLANCK / self.quantum).to())
            .row(),
        );
        if let Some(bell) = self.bell {
            out.push(
                Row::new("the lowest wave, as a Gaussian", bell)
                    .against(Q::new(1.))
                    .row(),
            );
        }
        if let Some((_, e)) = self.search.found().first() {
            out.insert(
                1,
                Row::new("lowest level, ½ħω", electronvolts(*e))
                    .against(oscillator_level(1, self.quantum))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The parabola of the spring's pull, its levels found as lines across it at their
        // energies, the wave stepped out at the guess now drawn on the guess's line.
        let reach = self.search.well.reach();
        let top = self.quantum.value() * (LEVELS as f64 + 0.5);
        let paper = kit::Frame::in_box([0.15, 0.13], [1.35, 0.88], (0., reach), (0., top));
        let to = |x: f64, e: f64| paper.at([x, e]);
        let well = self.search.well;
        let curve: Vec<[f32; 2]> = (0..=200)
            .map(|i| {
                let x = reach * f64::from(i) / 200.;
                to(x, well.potential(x).min(top * 1.1))
            })
            .collect();
        stage.path(&curve, kit::pen::LINE, ink::INK, 0.9, 0.);
        let width = |e: f64| {
            // Where the parabola reaches energy e, either side of the middle; a box's walls.
            if !self.spring {
                return (0., reach);
            }
            let half = (e * 4. * HBAR2_2M).sqrt() / self.quantum.value().max(1e-9);
            (reach / 2. - half, reach / 2. + half)
        };
        for (_, e) in self.search.found() {
            let (a, b) = width(*e);
            stage.line(to(a, *e), to(b, *e), kit::pen::LINE, ink::COOL, 0.9, 0.5);
        }
        let g = self.search.energy();
        let wave = self.search.wave();
        let big = wave.iter().map(|p| p[1].abs()).fold(1e-12, f64::max);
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
                "looking for level {}: guess {} eV",
                self.search.n,
                crate::short(g)
            ),
        );
    }
    fn plot(&self) -> Plot {
        let q = self.quantum;
        Graph::<Pure, ElectronVolt>::new(
            Axis::new("level n", 0.5, LEVELS as f64 + 0.5),
            Axis::new("energy", 0., q.value() * (LEVELS as f64 + 0.5)),
        )
        .law(|n| q * (n.value() - 0.5))
        .measured(
            "found",
            Trace::Dots,
            self.search
                .found()
                .iter()
                .map(|(n, e)| (Q::<Pure>::new(1.) * *n as f64, electronvolts(*e))),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("matter-wave", &self.search)]
    }
    crate::inside!(search);
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.75, 0.5])]
    }
}

pub const QUANTUM_OSCILLATOR: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: QUANTUM_OSCILLATOR_PARAMS,
    switches: &[
        Switch::part(
            "the wave's search for each level",
            "matter-wave",
            &["last level found", "lowest level, ½ħω"],
        ),
        Switch::term(
            "a spring's pull, ½mω²x²",
            &["last level found", "lowest level, ½ħω"],
        ),
    ],
    poke: Some("Look again"),
    ..crate::phys::spine::lens_of("quantum-oscillator", "4E", |_| {
        Box::new(QuantumOscillator::new())
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_are_evenly_spaced_from_half_a_quantum() {
        for q in [0.1, 0.5, 1.] {
            let mut s = Schrodinger::new(Well::Harmonic { quantum: q }, LEVELS);
            for n in 1..=LEVELS {
                // Closed form apart: (n − ½)ħω.
                let e = s.solve(n);
                let law = (n as f64 - 0.5) * q;
                assert!((e / law - 1.).abs() < 2e-3, "{q} {n}: {e} {law}");
            }
        }
    }

    #[test]
    fn without_the_search_or_the_spring_the_levels_are_wrong() {
        for part in 0..2 {
            let mut m = QuantumOscillator::new();
            m.switch(part, false);
            for _ in 0..300 {
                m.step(crate::dt!(1. / 60.));
            }
            let off = m.observables().first().and_then(|o| o.off()).unwrap_or(0.);
            assert!(off > 0.05, "part {part}: {off}");
        }
    }
}
