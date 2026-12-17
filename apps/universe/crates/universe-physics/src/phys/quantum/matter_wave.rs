//! A wave of matter in a well: ψ'' = (V − E) ψ / (ħ²/2m), stepped along x in small
//! steps from one wall. Only at some energies does the wave come down to nothing
//! at the far side; those energies are found by halving the gap between a too-low
//! and a too-high guess (counting the wave's nodes), one guess a frame.

use super::kernel::electronvolts;
use super::schrodinger::wave_curvature;
use crate::kit::{self, Graph};
use crate::math::fourier_pde::{mode_shape, sine_coefficient};
use crate::math::number::squared;
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace,
    ink,
};

/// ħ²/2m for an electron, eV nm².
pub const HBAR2_2M: f64 = 0.038_099_821;
/// e²/4πε₀, eV nm.
pub const KE2: f64 = 1.439_964_5;
const STEPS: usize = 6000;
const ONE: Q<Pure> = Q::new(1.);

/// What the electron is held in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Well {
    /// Hard walls `width` nm apart.
    Box { width: f64 },
    /// A proton's pull (the radial equation with no turning), out to `reach` nm.
    Coulomb { reach: f64 },
    /// A proton's pull on an electron turning with angular momentum quantum number `l`: the
    /// radial equation with the turning's l(l + 1)ħ²/2mr², out to `reach` nm.
    Hydrogen { reach: f64, l: f64 },
    /// A spring's pull, V = ½mω²(x − middle)², its quantum ħω `quantum` eV, between walls far
    /// enough out (twelve of its lengths √(ħ/mω) apart) that they do not matter.
    Harmonic { quantum: f64 },
}

impl Well {
    pub fn reach(self) -> f64 {
        match self {
            Well::Box { width } => width,
            Well::Coulomb { reach } | Well::Hydrogen { reach, .. } => reach,
            Well::Harmonic { quantum } => 12. * (2. * HBAR2_2M / quantum.max(1e-9)).sqrt(),
        }
    }
    pub fn potential(self, x: f64) -> f64 {
        match self {
            Well::Box { .. } => 0.,
            Well::Coulomb { .. } => -KE2 / x.max(1e-6),
            Well::Hydrogen { l, .. } => {
                let x = x.max(1e-6);
                -KE2 / x + l * (l + 1.) * HBAR2_2M / (x * x)
            }
            Well::Harmonic { quantum } => {
                // ½mω² = (ħω)²/(4·ħ²/2m), eV/nm².
                let u = x - self.reach() / 2.;
                quantum * quantum / (4. * HBAR2_2M) * u * u
            }
        }
    }
}

/// The search for one level: the wave stepped out at a guessed energy, the guesses halved.
#[derive(Clone)]
pub struct Schrodinger {
    pub s: Stepper,
    pub well: Well,
    /// Which level (1 is the lowest) and the bracket the energy lies in, eV.
    pub n: usize,
    pub lo: Q<ElectronVolt>,
    pub hi: Q<ElectronVolt>,
    pub tries: u32,
    /// Levels found so far, (n, eV).
    found: Vec<(usize, f64)>,
    /// How many levels to find before starting over (or, when `cycle` is off, stopping).
    pub levels: usize,
    pub cycle: bool,
    /// How long a found level has been shown.
    pub rest: Q<Second>,
    /// The last wave stepped out, every so many steps, (x, ψ).
    wave: Vec<[f64; 2]>,
    /// Whether the guesses are halved toward each level (off: each level is taken at its
    /// first guess, the middle of its bracket, held a while).
    searching: bool,
    /// The part of a guess owed: guesses are made at [`GUESSES_A_SECOND`] of the time run.
    owed: crate::Carry,
}

/// The search's pace: two guesses a frame at sixty frames a second.
const GUESSES_A_SECOND: f64 = 120.;

impl Schrodinger {
    /// The levels found so far, (n, eV).
    pub fn found(&self) -> &[(usize, f64)] {
        &self.found
    }
    /// Levels 1 to `upto` each solved outright (no search shown), kept as found.
    pub fn solve_all(&mut self, upto: usize) {
        self.found = (1..=upto).map(|n| (n, self.solve(n))).collect();
    }
    pub fn new(well: Well, levels: usize) -> Self {
        let h = crate::Step::new(well.reach() / STEPS as f64).unwrap_or(crate::Step::ONE);
        let mut s = Self {
            s: Stepper::new(vec![0., 1.], h, Method::Symplectic),
            well,
            n: 1,
            lo: Q::new(0.),
            hi: Q::new(0.),
            tries: 0,
            found: Vec::new(),
            levels,
            cycle: true,
            rest: Q::new(0.),
            wave: Vec::new(),
            searching: true,
            owed: crate::Carry::default(),
        };
        s.s.what = ("ψ", crate::units::Measure::PURE);
        s.bracket();
        s.shoot(s.energy());
        s
    }
    pub fn bracket(&mut self) {
        let (lo, hi) = match self.well {
            Well::Box { width } => (0., HBAR2_2M * (12. * std::f64::consts::PI / width).powi(2)),
            Well::Coulomb { .. } | Well::Hydrogen { .. } => (-20., -0.01),
            Well::Harmonic { quantum } => (0., 12. * quantum),
        };
        self.lo = electronvolts(self.found.last().map_or(lo, |f| f.1.max(lo)));
        self.hi = electronvolts(hi);
        self.tries = 0;
    }
    /// The wave at energy `e`, stepped across the well; how many times it crosses zero.
    pub fn shoot(&mut self, e: f64) -> usize {
        let well = self.well;
        // From the regular wave r^(l + 1) a few steps out, where the turning's pull is
        // gentle enough to step (none for the other wells: from the wall, rising).
        let (start, first) = match well {
            Well::Hydrogen { l, .. } if l > 0. => {
                let x0 = (l + 1.) * well.reach() / STEPS as f64;
                (x0, vec![x0.powf(l + 1.), (l + 1.) * x0.powf(l)])
            }
            _ => {
                let x0 = well.reach() / STEPS as f64 * 1e-3;
                (x0, vec![x0, 1.])
            }
        };
        self.s.restart(first);
        let mut nodes = 0;
        let mut last = start;
        self.wave.clear();
        for k in 0..STEPS {
            self.s.once(&|x, y, d| {
                if let ([u, du], [a, b]) = (y, d) {
                    *a = *du;
                    *b = wave_curvature(well.potential(x + start), e, *u);
                }
            });
            let u = self.s.first();
            if k % 20 == 0 {
                self.wave.push([self.s.t + start, u]);
            }
            if u * last < 0. {
                nodes += 1;
            }
            if u != 0. {
                last = u;
            }
        }
        nodes
    }
    /// One halving of the bracket: too many nodes, the energy was too high.
    pub fn guess(&mut self) {
        let e = self.guessed();
        let nodes = self.shoot(e.value());
        if nodes >= self.n {
            self.hi = e;
        } else {
            self.lo = e;
        }
        self.tries += 1;
    }
    /// The guess now, the middle of the bracket.
    pub fn guessed(&self) -> Q<ElectronVolt> {
        (self.lo + self.hi) * 0.5
    }
    /// The guess now, in eV.
    pub fn energy(&self) -> f64 {
        self.guessed().value()
    }
    pub fn settled(&self) -> bool {
        (self.hi - self.lo).value() < 1e-9 * self.energy().abs().max(1.)
    }
    /// Find level `n` all at once.
    pub fn solve(&mut self, n: usize) -> f64 {
        self.n = n;
        self.bracket();
        self.lo = match self.well {
            Well::Box { .. } | Well::Harmonic { .. } => Q::new(0.),
            Well::Coulomb { .. } | Well::Hydrogen { .. } => Q::new(-20.),
        };
        while !self.settled() && self.tries < 200 {
            self.guess();
        }
        let e = self.energy();
        self.shoot(e);
        e
    }
    /// The law's level for the well, eV.
    pub fn law(&self, n: usize) -> f64 {
        level_law(self.well, n as f64)
    }
    /// A few guesses this frame; when a level is found, keep it and go on to the next.
    pub fn advance(&mut self, dt: crate::Dt) {
        if !self.searching {
            // No search: each level kept at its first guess, the middle of its bracket.
            self.rest = self.rest + Q::new(1.) * dt.s();
            if self.rest > SHOWN && self.found.len() < self.levels {
                self.rest = Q::new(0.);
                let e = self.energy();
                self.found.push((self.n, e));
                self.n += 1;
                self.bracket();
                self.shoot(self.energy());
            }
            return;
        }
        if self.settled() {
            self.rest = self.rest + Q::new(1.) * dt.s();
            if self.rest > SHOWN {
                self.rest = Q::new(0.);
                let e = self.energy();
                let done = self.found.iter().any(|f| f.0 == self.n);
                if !done {
                    self.found.push((self.n, e));
                }
                if self.n < self.levels {
                    self.n += 1;
                    self.bracket();
                } else if self.cycle {
                    self.found.clear();
                    self.n = 1;
                    self.bracket();
                }
            }
        } else {
            for _ in 0..kit::trials(&mut self.owed, dt, crate::rate!(GUESSES_A_SECOND)) {
                self.guess();
            }
        }
    }
    /// The last wave stepped out, as (place, height).
    pub fn wave(&self) -> Vec<[f64; 2]> {
        self.wave.clone()
    }
}

/// The height of the stepped wave `wave` at `x`, between the two places it was kept at either
/// side (0 past its ends).
fn height_at(wave: &[[f64; 2]], x: f64) -> f64 {
    let i = wave.partition_point(|p| p[0] < x);
    match (i.checked_sub(1).and_then(|j| wave.get(j)), wave.get(i)) {
        (Some(a), Some(b)) if b[0] > a[0] => a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]),
        (_, Some(b)) => b[1] * (x / b[0].max(1e-300)).clamp(0., 1.),
        _ => 0.,
    }
}

impl Model for Schrodinger {
    fn set(&mut self, values: &[f64]) {
        if let Well::Box { width } = self.well {
            let w = WIDTH.read(values).value();
            if w != width {
                let searching = self.searching;
                *self = Self::new(Well::Box { width: w }, self.levels);
                self.searching = searching;
            }
        }
    }
    /// Only a box takes its width slider; another well is its holder's.
    fn settable(&self) -> bool {
        matches!(self.well, Well::Box { .. })
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.searching {
            let cycle = self.cycle;
            *self = Self::new(self.well, self.levels);
            (self.cycle, self.searching) = (cycle, on);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        // The level sought is named in the picture ("looking for level n"): an ordinal, not
        // a count.
        let mut out = vec![
            Row::new("energy now", self.guessed()).row(),
            Count::new("guesses", u64::from(self.tries), "guesses").row(),
        ];
        if let Some((n, e)) = self.found.last() {
            out.insert(
                0,
                Row::new("last level found", electronvolts(*e))
                    .against(electronvolts(self.law(*n)))
                    .row(),
            );
        }
        if let (Well::Box { width }, true) = (self.well, self.settled()) {
            // In the box the level's wave is a sine, n half-waves across: its farthest from
            // sin(nπx/L) (separation's shape of the mode), each at its own height, off one.
            let top = self.wave.iter().map(|p| p[1].abs()).fold(1e-300, f64::max);
            let miss = self
                .wave
                .iter()
                .map(|p| (p[1] / top - mode_shape(self.n as f64, width, p[0])).abs())
                .fold(0., f64::max);
            out.push(
                Row::new("the wave, as sin(nπx/L)", ONE * (1. - miss))
                    .against(ONE)
                    .row(),
            );
            // Its part along sin(nπx/L), Fourier's, at its own height.
            let along = sine_coefficient(|u| height_at(&self.wave, u * width) / top, self.n as u32);
            out.push(
                Row::new("its part along sin(nπx/L), Fourier's", ONE * along)
                    .against(ONE)
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let reach = self.well.reach();
        let pts = self.wave();
        let top = pts.iter().map(|p| p[1].abs()).fold(1e-12, f64::max);
        let paper = kit::Frame::in_box([0.12, 0.2], [1.07, 0.8], (0., reach), (-top, top));
        // The walls (or the proton at the left), the axis, the wave; under it the chance of
        // finding the particle along the box, ψ² of the same wave, as a glowing band.
        if !matches!(self.well, Well::Coulomb { .. } | Well::Hydrogen { .. }) {
            kit::support(stage, [0.12, 0.12], [0.12, 0.88], -1.);
            kit::support(stage, [1.07, 0.12], [1.07, 0.88], 1.);
        } else {
            stage.line([0.12, 0.12], [0.12, 0.88], 0.004, ink::WALL, 1., 0.);
            kit::ball(stage, [0.12, 0.5], 0.014, ink::HOT, 1.);
        }
        let band = |x: f32| {
            let u = f64::from((x - 0.12) / 0.95) * reach;
            let i = pts.partition_point(|p| p[0] < u);
            let psi = pts
                .get(i.min(pts.len().saturating_sub(1)))
                .map_or(0., |p| p[1]);
            (psi / top).powi(2) as f32
        };
        kit::Field {
            min: [0.12, 0.84],
            max: [1.07, 0.9],
            cell: [0.004, 0.06],
            color: ink::COOL,
            low: None,
        }
        .draw(stage, |p| 0.9 * band(p[0]));
        stage.tag(
            [0.12, 0.95],
            "where it is found: ψ²",
            ink::COOL,
            Anchor::Start,
        );
        stage.line([0.12, 0.5], [1.07, 0.5], 0.0012, ink::DIM, 0.8, 0.);
        let wave: Vec<[f32; 2]> = pts.iter().map(|p| paper.at(*p)).collect();
        let lit = if self.settled() { 1. } else { 0.5 };
        stage.path(&wave, 0.003, ink::COOL, lit, 0.6 * lit);
        // The ladder: levels found, and the guess now.
        let (lo, hi) = self.ladder();
        let y = |e: f64| (0.9 - 0.8 * (e - lo) / (hi - lo)) as f32;
        stage.line([1.2, 0.1], [1.2, 0.9], 0.0015, ink::DIM, 0.8, 0.);
        for n in 1..=self.levels {
            let ly = y(self.law(n));
            stage.line([1.2, ly], [1.5, ly], 0.0012, ink::INK, 0.35, 0.);
        }
        for (_, e) in &self.found {
            let fy = y(*e);
            stage.line([1.22, fy], [1.48, fy], 0.003, ink::COOL, 1., 0.8);
        }
        let gy = y(self.energy()).clamp(0.08, 0.92);
        stage.disc([1.35, gy], 0.008, ink::GOLD, 1., 1.);
        stage.tag([1.2, 0.07], "levels", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.12, 0.07],
            format!("looking for level {}: guess {}", self.n, self.tries),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The law's levels as a line through n (E ∝ n² in the box, ∝ −1/n² about a proton).
        let well = self.well;
        let law = move |n: Q<Pure>| electronvolts(level_law(well, n.value()));
        let levels = (1..=self.levels).map(|n| level_law(well, n as f64));
        Graph::<Pure, ElectronVolt>::new(
            Axis::new("level n", 0.5, self.levels as f64 + 0.5),
            Axis::around("energy", levels.chain([0.])),
        )
        .law(law)
        .measured(
            "found",
            Trace::Dots,
            self.found
                .iter()
                .map(|(n, e)| (Q::<Pure>::new(1.) * *n as f64, electronvolts(*e))),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        *self = Self::new(self.well, self.levels);
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// How long a level found is shown before the search goes on.
const SHOWN: Q<Second> = Q::new(1.2);

/// The box's width.
const WIDTH: Slider<Nanometre> =
    Slider::new(0, Range::new("width of the box", 0.3, 2., 1.).sym("L"));

pub const BOX_PARAMS: &[Param] = &[WIDTH.param];

/// A wave of matter in a box, its own law, as a part of another lens's form: the lowest level
/// of a box `width` wide for a particle of mass `m`, (πħ/L)²/2m (the square the power's own
/// law), marked there as this lens.
pub fn box_lowest_of<'b, T: Unit>(
    b: &'b crate::algebra::Build<T>,
    hbar: crate::algebra::N<'b, <JouleSecond as Unit>::D>,
    width: crate::algebra::N<'b, <Metre as Unit>::D>,
    m: crate::algebra::N<'b, <Kilogram as Unit>::D>,
) -> crate::algebra::N<'b, <Joule as Unit>::D> {
    b.entry("matter-wave", || {
        let pi = b.number(std::f64::consts::PI);
        let e = squared(b, b.mul(pi, hbar) / width) / b.mul(b.number(2.), m);
        b.mark(e, "the box's lowest level", 0., Some("matter-wave"));
        e
    })
}

/// [`box_lowest_of`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<Second>::new();
    let hbar = b.constant::<JouleSecond>(1., "ħ");
    let (width, m) = (
        b.constant::<Metre>(1., "L"),
        b.constant::<Kilogram>(1., "m"),
    );
    box_lowest_of(&b, hbar, width, m);
    b.finish()
}

/// The law's level `n` (a real number, so a plot can draw it as a line) for the well, eV,
/// apart: the box's (ħ²/2m)(nπ/L)², the proton's Bohr level −(ke²)²/(4·ħ²/2m)/n².
pub fn level_law(well: Well, n: f64) -> f64 {
    match well {
        Well::Box { width } => HBAR2_2M * (n * std::f64::consts::PI / width).powi(2),
        Well::Coulomb { .. } => -(KE2 * KE2) / (4. * HBAR2_2M) / (n * n),
        // Level n of a given l has n − l − 1 nodes: the k-th found is n = k + l.
        Well::Hydrogen { l, .. } => -(KE2 * KE2) / (4. * HBAR2_2M) / ((n + l) * (n + l)),
        // The oscillator's (n − ½)ħω, level n having n − 1 nodes.
        Well::Harmonic { quantum } => (n - 0.5) * quantum,
    }
}

impl Schrodinger {
    /// The energies the ladder of levels spans.
    pub fn ladder(&self) -> (f64, f64) {
        match self.well {
            Well::Box { .. } | Well::Harmonic { .. } => (0., self.law(self.levels) * 1.15),
            Well::Coulomb { .. } | Well::Hydrogen { .. } => (self.law(1) * 1.1, 0.),
        }
    }
}

/// The well's scene: its length, the wave's greatest height, how many points of the wave
/// and values of ψ² are given, and the ladder's foot and height.
pub const WAVEBOX_LENGTH: f64 = 3.;
pub const WAVEBOX_HEIGHT: f64 = 0.6;
pub const WAVEBOX_POINTS: usize = 96;
pub const WAVEBOX_CLOUD: usize = 64;
pub const WAVEBOX_FOOT: f64 = -1.4;
pub const WAVEBOX_RISE: f64 = 2.5;

impl Schrodinger {
    /// Where the ladder puts an energy, scene units up.
    pub fn rung(&self, e: f64) -> f64 {
        let (lo, hi) = self.ladder();
        WAVEBOX_FOOT + WAVEBOX_RISE * ((e - lo) / (hi - lo)).clamp(0., 1.)
    }
    /// The well in three dimensions: its walls (or the proton), the wave stepped out at the
    /// guess now, under it a cloud as dense as ψ² of the same wave at each place; a ladder
    /// of the levels, lit as each is found, and the guess as a gold bead.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let len = WAVEBOX_LENGTH;
        let mut s = Solid::new(
            "wavebox",
            View {
                at: [1.8, -0.3, 0.],
                distance: 5.0,
                yaw: 0.2,
                pitch: 0.15,
            },
        );
        let reach = self.well.reach();
        let pts = self.wave();
        let top = pts.iter().map(|p| p[1].abs()).fold(1e-12, f64::max);
        s.put(0, len as f32);
        let walled = matches!(self.well, Well::Box { .. });
        s.put(1, if walled { 1. } else { 0. });
        let last = pts.len().saturating_sub(1);
        let shown: Vec<[f64; 2]> = (0..WAVEBOX_POINTS)
            .filter_map(|i| pts.get(i * last / (WAVEBOX_POINTS - 1)))
            .map(|p| [p[0] / reach * len, p[1] / top * WAVEBOX_HEIGHT])
            .collect();
        s.put(2, shown.len() as f32);
        for (i, p) in shown.iter().enumerate() {
            s.put(16 + 2 * i, p[0] as f32);
            s.put(17 + 2 * i, p[1] as f32);
        }
        s.put(5, if self.settled() { 1. } else { 0. });
        s.put(6, WAVEBOX_CLOUD as f32);
        for i in 0..WAVEBOX_CLOUD {
            let u = reach * i as f64 / (WAVEBOX_CLOUD - 1) as f64;
            let k = pts.partition_point(|p| p[0] < u);
            let psi = pts.get(k.min(last)).map_or(0., |p| p[1]);
            s.put(220 + i, ((psi / top).powi(2)) as f32);
        }
        let levels = self.levels.min(8);
        s.put(3, levels as f32);
        for n in 1..=levels {
            s.put(299 + n, self.rung(self.law(n)) as f32);
            let found = self.found.iter().any(|(m, _)| *m == n);
            s.put(319 + n, if found { 1. } else { 0. });
        }
        s.put(4, self.rung(self.energy()) as f32);
        let lx = (len + 0.7) as f32;
        s.label([lx, 1.25, 0.], "levels", ink::MUTED);
        s.label(
            [lx + 0.3, self.rung(self.energy()) as f32, 0.],
            format!("{} eV", crate::short(self.energy())),
            ink::GOLD,
        );
        s.label(
            [(len * 0.5) as f32, -1.3, 0.3],
            "where it is found: ψ²",
            ink::COOL,
        );
        kit::note(
            &mut s.flat,
            format!("looking for level {}: guess {}", self.n, self.tries),
        );
        s.spots = vec![Some([(len * 0.5) as f32, 0., 0.])];
        s
    }
}

pub const MATTER_WAVE: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("particle-in-box"),
    params: BOX_PARAMS,
    switches: &[Switch::term("the search for each level", &["last level found"]).after(20.)],
    offer: Some(offered),
    poke: Some("Look again"),
    ..crate::phys::spine::lens_of("matter-wave", "4E", |_| {
        Box::new(Schrodinger::new(Well::Box { width: 1. }, 4))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    /// With no search, the wave drawn is the one at the guess shown: moving on to the next
    /// level shoots its first guess, not only brackets it.
    #[test]
    fn with_no_search_the_wave_is_the_guess_shown() {
        let mut m = Schrodinger::new(Well::Box { width: 1. }, 4);
        m.searching = false;
        m.advance(crate::dt!(2.));
        let shown = m.wave.clone();
        m.shoot(m.energy());
        assert_eq!(shown, m.wave);
    }

    /// The search guesses as its time runs: a step of no time makes no guess (W7).
    #[test]
    fn a_step_of_no_time_makes_no_guess() {
        let mut m = Schrodinger::new(Well::Box { width: 1. }, 4);
        m.step(crate::dt!(1. / 60.));
        assert_eq!(m.tries, 2);
        for _ in 0..5 {
            m.step(crate::dt!(0.));
        }
        assert_eq!(m.tries, 2);
    }

    #[test]
    fn the_well_scene_holds_the_wave_its_cloud_and_the_ladder() {
        let mut m = Schrodinger::new(Well::Box { width: 1. }, 4);
        for _ in 0..90 {
            m.step(crate::dt!(1. / 60.));
        }
        let s = m.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let pts = m.wave();
        let top = pts.iter().map(|p| p[1].abs()).fold(1e-12, f64::max);
        // Every point of the wave drawn is the model's, along the well in order.
        let n = d(2) as usize;
        let last = pts.len().saturating_sub(1);
        for i in 0..n {
            let p = pts
                .get(i * last / (WAVEBOX_POINTS - 1))
                .copied()
                .unwrap_or([0.; 2]);
            assert!((d(17 + 2 * i) - p[1] / top * WAVEBOX_HEIGHT).abs() < 1e-5);
            assert!(i == 0 || d(16 + 2 * i) > d(14 + 2 * i));
        }
        // The cloud is ψ² of the same wave, at most one.
        assert!((0..WAVEBOX_CLOUD).all(|i| (0. ..=1.0001).contains(&d(220 + i))));
        // A rung for every level, higher for higher levels, lit when found.
        for n in 1..=4 {
            assert!((d(299 + n) - m.rung(m.law(n))).abs() < 1e-5);
            let found = m.found.iter().any(|(k, _)| *k == n);
            assert_eq!(d(319 + n) == 1., found);
        }
        assert!(d(301) > d(300));
        assert!((d(4) - m.rung(m.energy())).abs() < 1e-5);
    }

    #[test]
    fn the_box_allows_only_n_squared_energies() {
        let mut s = Schrodinger::new(Well::Box { width: 1. }, 4);
        for n in 1..=4 {
            let e = s.solve(n);
            assert!((e / s.law(n) - 1.).abs() < 2e-3, "{n}: {e} {}", s.law(n));
        }
        // An electron in a 1 nm box: 0.376 eV at the bottom.
        assert!((s.law(1) - 0.376).abs() < 0.001);
    }

    #[test]
    fn the_protons_pull_allows_bohrs_levels() {
        let mut s = Schrodinger::new(Well::Coulomb { reach: 4. }, 3);
        for n in 1..=3 {
            let e = s.solve(n);
            assert!((e / s.law(n) - 1.).abs() < 0.01, "{n}: {e} {}", s.law(n));
        }
        assert!((s.law(1) + 13.6).abs() < 0.01, "{}", s.law(1));
    }
}
