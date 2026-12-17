use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::power_of;
use crate::math::probability::{binomial, entropy_of, mean_so_far_of};
use crate::math::{Walk, Walkers};
use crate::phys::constants::GAS;
use crate::phys::thermal::ideal_pressure;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::{LN_2, PI};

/// A gas let into an empty half: its molecules wander, and it ends evenly spread, the
/// most ways there are to be.
#[derive(Clone)]
pub struct Spreading {
    /// The molecules, each wandering.
    pub walk: Walk,
    pub open: bool,
    pub history: crate::Tape<(Q<Second>, Q<JoulePerMoleKelvin>)>,
    pub time: Q<Second>,
    /// The share in the right half each step once spread, the last minute's.
    pub shares: crate::Tape<Q<Pure>>,
    /// Each tick's mean square distance the molecules went over it, a step's share of it,
    /// summed over the ticks, and how many ticks.
    pub squares: (Q<Pure>, u32),
    /// The gap the right half's share still has to ½, worked apart: diffusion's slowest way
    /// across the box, (4/π²) at the start, dying as it is stepped ([`Spreading::has_spread`]).
    pub gap: Q<Pure>,
}

/// The slider: how many molecules.
const MOLECULES: Slider<count::Molecules> =
    Slider::new(0, Range::new("molecules", 50., 600., 300.).whole().sym("N"));

pub const SPREAD_PARAMS: &[Param] = &[MOLECULES.param];
/// A molecule's step.
pub const STEP: f64 = 0.05;
/// Half the box's width and height, in steps of 0.05.
pub const HALF_WIDE: f64 = 1.;
pub const HALF_HIGH: f64 = 0.6;
/// The right half's gap to ½ when the gas is let go from the left half: 4/π².
const FIRST_GAP: Q<Pure> = Q::new(0.405_284_734_569_351_1);
/// How many of its shares are kept.
const KEPT: usize = 3600;
/// The gas taken as a mole at 20 °C in a box of 24 L (an atmosphere, spread evenly): its
/// amount (mol), temperature (K) and the box's volume (m³).
const AMOUNT: f64 = 1.;
const WARM: f64 = 293.15;
const BOX: f64 = 0.024;

impl Spreading {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, 300, true, STEP, 0));
        walk.free = false;
        walk.limit = u64::MAX;
        walk.rate = crate::rate!(120.);
        let mut s = Self {
            walk,
            open: true,
            history: crate::Tape::new(900),
            time: Q::new(0.),
            shares: crate::Tape::new(KEPT),
            squares: (Q::new(0.), 0),
            gap: FIRST_GAP,
        };
        s.again();
        s
    }
    pub fn again(&mut self) {
        let n = self.walk.walkers.pos.len().max(1);
        for (i, p) in self.walk.walkers.pos.iter_mut().enumerate() {
            // All in the left half, scattered.
            let (fx, fy) = (
                ((i * 61) % n) as f64 / n as f64,
                ((i * 37 + 11) % n) as f64 / n as f64,
            );
            *p = [
                -HALF_WIDE + HALF_WIDE * fx,
                -HALF_HIGH + 2. * HALF_HIGH * fy,
            ];
        }
        self.history.clear();
        self.shares.clear();
        self.squares = (Q::new(0.), 0);
        self.gap = FIRST_GAP;
        self.time = Q::new(0.);
        // Put back, they owe nothing of the last run's step.
        self.walk.clock = crate::Carry::default();
    }
    /// The share of the molecules in the right half.
    pub fn right(&self) -> f64 {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        self.walk.walkers.pos.iter().filter(|p| p[0] > 0.).count() as f64 / n
    }
    /// The entropy of the molecules' sides, a mole of them: −R (p ln p + q ln q) (k a
    /// molecule, R a mole), the sides' chances' entropy by entropy's own law.
    pub fn entropy(p: f64) -> Q<JoulePerMoleKelvin> {
        GAS * entropy_of(&[p, 1. - p])
    }
    /// Whether the gas has spread: the gap its halves still have to even out by, worked apart,
    /// is under their chance spread ½/√n. Let go from the left half, the share on the right
    /// comes to ½ as diffusion's slowest way across the box dies, ½ − (4/π²) e^(−Dπ²t/W²),
    /// the walk's D = a²·(steps a second)/4 along the box (a step of a in any direction).
    pub fn has_spread(&self) -> bool {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        // gap < ½/√n, squared.
        self.gap.value() * self.gap.value() * n < 0.25
    }
    /// How fast diffusion's slowest way across the box dies, Dπ²/W² a second.
    fn slowest(&self) -> f64 {
        let d = STEP * STEP * self.walk.rate.per() / 4.;
        let wide = 2. * HALF_WIDE;
        d * PI * PI / (wide * wide)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let before: Vec<[f64; 2]> = self.walk.walkers.pos.clone();
        let steps = self.walk.walkers.steps;
        self.walk.advance(dt);
        let open = self.open;
        for (p, was) in self.walk.walkers.pos.iter_mut().zip(&before) {
            // The walls turn a molecule back; so does the wall between the halves, if shut.
            if p[0].abs() > HALF_WIDE {
                p[0] = p[0].signum() * (2. * HALF_WIDE - p[0].abs());
            }
            if p[1].abs() > HALF_HIGH {
                p[1] = p[1].signum() * (2. * HALF_HIGH - p[1].abs());
            }
            if !open && (p[0] > 0.) != (was[0] > 0.) {
                p[0] = -p[0];
            }
        }
        // The square distance each went over the tick, a step's share of it.
        let k = self.walk.walkers.steps.saturating_sub(steps);
        if k > 0 {
            let n = before.len().max(1) as f64;
            let sum: f64 = self
                .walk
                .walkers
                .pos
                .iter()
                .zip(&before)
                .map(|(p, was)| power_of(p[0] - was[0], 2) + power_of(p[1] - was[1], 2))
                .sum();
            let mean = Q::<Pure>::new(1.) * (sum / n / k as f64);
            self.squares = (self.squares.0 + mean, self.squares.1 + 1);
        }
        // The walk's time is in seconds.
        self.time = self.time + Q::<Second>::from_si(dt.s());
        self.gap = self.gap * (1. - self.slowest() * dt.s()).max(0.);
        // A frame with no step of the walk keeps nothing more.
        if k == 0 {
            return;
        }
        self.history.push((self.time, Self::entropy(self.right())));
        if self.has_spread() {
            // The share, a pure number (SI by construction).
            self.shares.push(Q::from_si(self.right()));
        }
    }
    /// Where molecule `i` is in the scene: across and up where its walk has it, its depth in
    /// the thin cell the picture's own (the same for it always).
    pub fn molecule_at(&self, i: usize, p: &[f64; 2]) -> [f64; 3] {
        let n = self.walk.walkers.pos.len().max(1);
        let z = ((i * 29) % n) as f64 / n as f64 * 2. - 1.;
        [p[0], p[1], z * (CELL_DEPTH - CELL_MOLECULE)]
    }
}

/// The chance exactly half of `n` coins land heads, C(n, n/2)/2ⁿ, worked apart through its
/// logarithm.
fn half_chance(n: u64) -> f64 {
    let k = n / 2;
    let ln_ways: f64 = (1..=k).map(|i| ((n - k + i) as f64 / i as f64).ln()).sum();
    (ln_ways - n as f64 * LN_2).exp()
}

impl Model for Spreading {
    fn set(&mut self, values: &[f64]) {
        let n = MOLECULES.read(values).value() as usize;
        if n != self.walk.walkers.pos.len() {
            self.walk.walkers.pos = vec![[0.; 2]; n];
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.open {
            self.open = on;
            self.again();
        }
        if index == 1 && on != (self.walk.walkers.step > 0.) {
            // Without the walk's random steps the molecules stay where they are.
            self.walk.walkers.step = if on { STEP } else { 0. };
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        let p = self.right();
        let half = Q::<Pure>::new(0.5);
        // Let into its half, the gas still spreads until it has ([`Spreading::has_spread`]):
        // until then its halves are not yet set against an even half.
        let crossing = |o: Observable| o.waiting_if(!self.has_spread());
        let mut out = vec![
            // A share of n independent molecules: its chance spread is ½/√n.
            crossing(
                Row::new("in the right half", Q::<Pure>::from_si(p))
                    .against(half)
                    .spread(half / n.sqrt())
                    .row(),
            ),
            crossing(
                Row::new("entropy of the sides, a mole", Self::entropy(p))
                    .against(GAS * LN_2)
                    .row(),
            ),
            // The chance exactly half are on the right, by the binomial's own law, against
            // C(N, N/2)/2^N worked apart.
            Row::new(
                "chance exactly half are on the right",
                // The law's chance, a pure number (SI by construction).
                Q::<Pure>::from_si(binomial(n as u64, n as u64 / 2, 0.5)),
            )
            .against(Q::<Pure>::from_si(half_chance(n as u64)))
            .row(),
        ];
        // The share on the right over the steps since it spread, the mean so far (large
        // numbers' own), against an even half.
        let shares: Vec<f64> = self.shares.iter().map(|q| q.value()).collect();
        let so_far = mean_so_far_of(&shares);
        if !self.shares.is_empty() {
            out.push(
                Row::new(
                    "in the right half, its mean so far",
                    // The law's mean, a pure number (SI by construction).
                    Q::<Pure>::from_si(so_far),
                )
                .against(half)
                .spread(half / n.sqrt())
                .row(),
            );
        }
        // The right half's pressure from the molecules in it, a mole's share in half the box
        // (the ideal gas law's own), against the whole box's evenly spread.
        let even = AMOUNT * GAS.value() * WARM / BOX;
        out.push(crossing(
            // The law's pressure, in pascals (SI by construction).
            Row::new(
                "pressure in the right half",
                Q::<Pascal>::from_si(ideal_pressure(AMOUNT * p, WARM, BOX / 2.)).to::<Kilopascal>(),
            )
            .against(Q::<Pascal>::from_si(even).to())
            .spread(Q::<Pascal>::from_si(even / n.sqrt()).to())
            .row(),
        ));
        // Each molecule's square distance over a tick, a step's share of it, its mean over
        // the ticks: a step of its own way each time, a² a step (the random walk's own law, n
        // steps n a²; one keeping its way would go (n a)²). The walls fold back a few in a
        // hundred of the steps, within a share's judging.
        if self.squares.1 > 0 {
            out.push(
                Row::new(
                    "square distance a step, its mean",
                    self.squares.0 / f64::from(self.squares.1),
                )
                .against(Q::<Pure>::from_si(STEP * STEP))
                .row(),
            );
        }
        out.push(Row::new("time", self.time).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A glass box in two halves; the wall between them standing in its slot, or lifted
        // out above the box once the halves are opened to each other (the model's wall is all
        // or nothing); every molecule where its walk has it, blue in the left half, orange in
        // the right; under the box, how they share out against an even half.
        let at = |p: &[f64; 2]| [0.8 + 0.6 * p[0] as f32, 0.5 - 0.6 * p[1] as f32];
        let (lo, hi) = (at(&[-HALF_WIDE, HALF_HIGH]), at(&[HALF_WIDE, -HALF_HIGH]));
        kit::wash(stage, lo, [0.8, hi[1]], ink::COOL, 0.12);
        kit::wash(stage, [0.8, lo[1]], hi, ink::WARM, 0.12);
        for p in &self.walk.walkers.pos {
            let c = if p[0] > 0. { ink::WARM } else { ink::COOL };
            kit::ball(stage, at(p), 0.009, c, 0.25);
        }
        kit::glass(
            stage,
            [lo[0] - 0.01, lo[1] - 0.01],
            [hi[0] + 0.01, hi[1] + 0.01],
        );
        // The wall's slot at the top and bottom; the wall in it or lifted out.
        for y in [lo[1] - 0.025, hi[1] + 0.005] {
            kit::block(stage, [0.785, y], [0.815, y + 0.02], ink::DIM, 0.);
        }
        let (w0, w1) = if self.open {
            (lo[1] - 0.24, lo[1] - 0.04)
        } else {
            (lo[1], hi[1])
        };
        kit::block(stage, [0.793, w0], [0.807, w1], ink::MUTED, 0.);
        // How they share out.
        let p = self.right() as f32;
        let (b0, b1, y) = (lo[0], hi[0], hi[1] + 0.09);
        stage.rect([b0, y - 0.014], [b1, y + 0.014], 0.006, ink::WALL, 1., 0.);
        let split = b0 + (b1 - b0) * (1. - p);
        stage.rect(
            [b0, y - 0.012],
            [split, y + 0.012],
            0.005,
            ink::COOL,
            0.85,
            0.2,
        );
        stage.rect(
            [split, y - 0.012],
            [b1, y + 0.012],
            0.005,
            ink::WARM,
            0.85,
            0.2,
        );
        stage.line(
            [0.8, y - 0.03],
            [0.8, y + 0.03],
            kit::pen::LINE,
            ink::GOLD,
            1.,
            0.3,
        );
        let n = self.walk.walkers.pos.len();
        let right = (p * n as f32).round() as usize;
        stage.tag(
            [b0, y + 0.05],
            format!("left {}", n - right),
            ink::COOL,
            Anchor::Start,
        );
        stage.tag(
            [b1, y + 0.05],
            format!("right {right}"),
            ink::WARM,
            Anchor::End,
        );
        stage.tag([0.8, y + 0.05], "half", ink::GOLD, Anchor::Middle);
        stage.tag(
            [0.06, 0.07],
            format!("{} % in the right half", crate::short(self.right() * 100.)),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let t0 = self.history.first().map_or(0., |p| p.0.value());
        let t1 = self.time.value().max(1.);
        Graph::<Second, JoulePerMoleKelvin>::new(
            Axis::new("time", t0, t1.max(t0 + 1.)),
            Axis::new("entropy of the sides, a mole", 0., 0.8 * GAS.value()),
        )
        .measured("the gas", Trace::Line, self.history.to_vec(), ink::COOL)
        .level("the most it can be", GAS * LN_2)
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
    /// The two halves in three dimensions: a thin glass cell, the wall between the halves in
    /// its slot or lifted out above, every molecule where its walk has it, blue in the left
    /// half and orange in the right, with the counts.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "chambers",
            View {
                at: [0., 0.15, 0.],
                distance: 3.3,
                yaw: 0.35,
                pitch: 0.28,
            },
        );
        let pos = &self.walk.walkers.pos;
        s.put(0, pos.len() as f32);
        s.put(1, HALF_WIDE as f32);
        s.put(2, HALF_HIGH as f32);
        s.put(3, CELL_DEPTH as f32);
        s.put(4, if self.open { 1. } else { 0. });
        s.put(5, CELL_MOLECULE as f32);
        for (i, p) in pos.iter().enumerate() {
            for (j, v) in self.molecule_at(i, p).iter().enumerate() {
                s.put(16 + 3 * i + j, *v as f32);
            }
        }
        let n = pos.len();
        let right = pos.iter().filter(|p| p[0] > 0.).count();
        let below = -(HALF_HIGH as f32) - 0.1;
        s.label([-0.5, below, 0.2], format!("{} left", n - right), ink::COOL);
        s.label([0.5, below, 0.2], format!("{right} right"), ink::WARM);
        kit::note(
            &mut s.flat,
            if self.open {
                "the wall lifted out: the molecules wander into both halves"
            } else {
                "the wall in its slot: each half keeps its own"
            },
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
}

/// The cell's scene: its half depth (the picture's), a molecule's radius.
pub const CELL_DEPTH: f64 = 0.12;
pub const CELL_MOLECULE: f64 = 0.022;

pub const SPREADING: Lens = Lens {
    scale: Some(-8),
    params: SPREAD_PARAMS,
    switches: &[
        Switch::term(
            "the opening between the halves",
            &["in the right half", "entropy of the sides, a mole"],
        ),
        Switch::part(
            "the molecules' random steps",
            "random-walk",
            &["in the right half", "entropy of the sides, a mole"],
        ),
    ],
    poke: Some("All to the left again"),
    ..crate::phys::spine::lens_of("spreading-gas", "5E", |seed| Box::new(Spreading::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Molecules put back in the left half owe nothing of the last run's step: 0.9 of a
    /// step, the push, then 0.15 of one: no step taken.
    #[test]
    fn molecules_put_back_owe_no_part_of_a_step() {
        let mut m = Spreading::new(1);
        let rate = m.walk.rate.per();
        m.step(crate::Dt::new(0.9 / rate).unwrap());
        m.poke();
        let steps = m.walk.walkers.steps;
        m.step(crate::Dt::new(0.15 / rate).unwrap());
        assert_eq!(m.walk.walkers.steps, steps);
    }
    #[test]
    fn the_cell_holds_every_molecule_where_its_walk_has_it() {
        let mut g = Spreading::new(5);
        for _ in 0..120 {
            g.step(crate::dt!(1. / 60.));
        }
        let s = g.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert_eq!(d(0) as usize, g.walk.walkers.pos.len());
        for (i, p) in g.walk.walkers.pos.iter().enumerate() {
            assert!((d(16 + 3 * i) - p[0]).abs() < 1e-5 && (d(17 + 3 * i) - p[1]).abs() < 1e-5);
            assert!(d(18 + 3 * i).abs() <= CELL_DEPTH);
        }
        assert_eq!(d(4), 1.);
    }

    #[test]
    fn the_pictures_read_what_their_models_hold() {
        let shows = |m: &dyn Model, text: String| {
            let mut stage = Stage::default();
            m.draw(&mut stage);
            stage.tags.iter().any(|t| t.text == text)
        };
        let mut g = Spreading::new(4);
        let mut d = crate::phys::Depth::new();
        let mut siren = crate::phys::Siren::new();
        for _ in 0..40 {
            g.step(crate::dt!(0.1));
            d.step(crate::dt!(0.1));
            siren.step(crate::dt!(0.1));
        }
        let n = g.walk.walkers.pos.len();
        let right = g.walk.walkers.pos.iter().filter(|p| p[0] > 0.).count();
        assert!(shows(&g, format!("right {right}")));
        assert!(shows(&g, format!("left {}", n - right)));
        assert!(shows(
            &d,
            format!("{} kPa", crate::short(d.s.first() / 1000.))
        ));
        for k in 0..2 {
            if let Some(f) = siren.heard(k) {
                assert!(shows(&siren, format!("hears {f} Hz", f = crate::short(f))));
            }
        }
    }
    #[test]
    fn a_gas_let_into_an_empty_half_ends_evenly_spread() {
        let mut s = Spreading::new(3);
        assert!(s.right() == 0.);
        for _ in 0..3600 {
            s.advance(crate::dt!(1. / 60.));
        }
        assert!((s.right() - 0.5).abs() < 0.1, "{}", s.right());
        assert!(Spreading::entropy(s.right()).value() / GAS.value() > 0.67);
        let mut shut = Spreading::new(3);
        shut.switch(0, false);
        for _ in 0..1200 {
            shut.advance(crate::dt!(1. / 60.));
        }
        assert!(shut.right() == 0.);
    }
}
