//! Two liquids mixing: the molecules of A fill the left of a lattice, B the rest, and any two
//! neighbours trade places at random, every arrangement as likely as any other (no energy:
//! ideal mixing). The arrangement now is counted by how many of A are still in A's old place:
//! W = C(N_A, n)·C(N_B, N_A − n) ways (choosing's own law), and its entropy is S = k ln W
//! (the logarithm's own law, then Boltzmann's). Mixed, W comes to all but a sliver of the
//! C(N, N_A) ways the lattice has: ΔS = k ln(W_f/W_i), a mole −R Σ x ln x.

use crate::math::algebra::ways;
use crate::math::functions::ln;
use crate::phys::constants::GAS;
use crate::phys::thermal::{boltzmann_entropy, ln_choose};
use crate::units::count::Molecules;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch,
    Tape, Trace, ink,
};

/// The lattice: sites across and down.
const WIDE: usize = 20;
const HIGH: usize = 20;
const SITES: usize = WIDE * HIGH;
/// Trades tried a site a second.
const TRIES: f64 = 60.;

const A_MOLECULES: Slider<Molecules> =
    Slider::new(0, Range::new("molecules of A", 40., 360., 200.).whole());
const PARAMS: &[Param] = &[A_MOLECULES.param];

const PURE: Q<Pure> = Q::new(1.);
const MOLECULE: Q<Molecules> = Q::new(1.);
const HOME: &str = "A in its old place";
/// When the lattice has mixed: its slowest way of mixing, across its width, decays as
/// e^(−t/τ) with τ about W²/(π² D), D some 30 sites² a second at these trades: about 1.4 s;
/// four of them.
const MIXED: Q<Second> = Q::new(6.);
const SECOND: Q<Second> = Q::new(1.);
const ONE: Q<MoleculeCount> = Q::new(1.);
const LN_W: &str = "ln W";
const MOLAR: &str = "ΔS a mole";
const A_INK: crate::Rgb = ink::COOL;
const B_INK: crate::Rgb = ink::GOLD;

/// A lattice of two kinds of molecule trading places.
pub struct Mixing {
    /// Each site, row by row: A (true) or B.
    sites: Vec<bool>,
    a: usize,
    dice: Dice,
    clock: crate::Carry,
    time: Q<Second>,
    /// Whether neighbours trade places.
    trading: bool,
    /// Whether the ways are counted (taken away: one way, whatever the arrangement).
    counting: bool,
    trace: Tape,
}

/// Whether site `i` (row by row) is in A's old place: the first `a` sites, column by column
/// from the left.
fn in_a_place(i: usize, a: usize) -> bool {
    let (x, y) = (i % WIDE, i / WIDE);
    x * HIGH + y < a
}

/// ln C(m, k) as choosing counts it: the k places picked one after another, each one of the
/// places left (choosing's own law, for one), over the k! orders the same choice comes in;
/// summed in logarithms (the logarithm's own law), so no count overflows.
fn ln_ways(m: u64, k: u64) -> f64 {
    let k = k.min(m);
    (1..=k)
        .map(|i| ln(ways(m - k + i, 1).max(1e-300)) - ln(i as f64))
        .sum()
}

impl Mixing {
    pub fn new(seed: u64) -> Self {
        let a = A_MOLECULES.start().value() as usize;
        let mut m = Self {
            sites: Vec::new(),
            a,
            dice: Dice::new(seed),
            clock: crate::Carry::default(),
            time: SECOND * 0.,
            trading: true,
            counting: true,
            trace: Tape::new(600),
        };
        m.unmix();
        m
    }

    /// A back in its place, B in the rest.
    fn unmix(&mut self) {
        self.sites = (0..SITES).map(|i| in_a_place(i, self.a)).collect();
        self.clock = crate::Carry::default();
        self.time = SECOND * 0.;
        self.trace.clear();
    }

    fn b(&self) -> usize {
        SITES - self.a
    }

    /// How many of A are still in A's old place.
    pub fn home(&self) -> usize {
        self.sites
            .iter()
            .enumerate()
            .filter(|(i, s)| **s && in_a_place(*i, self.a))
            .count()
    }

    /// One trade tried: a site and a neighbour, their molecules swapped.
    fn trade(&mut self) {
        let i = self.dice.below(SITES);
        let (x, y) = (i % WIDE, i / WIDE);
        let j = match self.dice.below(4) {
            0 if x + 1 < WIDE => i + 1,
            1 if x > 0 => i - 1,
            2 if y + 1 < HIGH => i + WIDE,
            3 if y > 0 => i - WIDE,
            _ => return,
        };
        self.sites.swap(i, j);
    }

    /// ln W of the arrangement now: the ways to choose which of A's old places A still holds,
    /// times the ways to choose which of B's old places A has taken (choosing's law), its
    /// logarithm by the logarithm's law.
    pub fn ln_w(&self) -> f64 {
        if !self.counting {
            return 0.;
        }
        let n = self.home();
        ln_ways(self.a as u64, n as u64) + ln_ways(self.b() as u64, (self.a - n) as u64)
    }

    /// The entropy gained since A and B were apart (W was 1): Boltzmann's S = k ln W.
    pub fn gained(&self) -> Q<JoulePerKelvin> {
        boltzmann_entropy(self.ln_w())
    }

    /// The same, a mole of the molecules.
    pub fn molar(&self) -> Q<JoulePerMoleKelvin> {
        (self.gained() / (ONE * SITES as f64)).to()
    }

    /// The law, worked apart: ln of every way the lattice has, C(N, N_A), summed term by term.
    pub fn ln_w_law(&self) -> f64 {
        ln_choose(SITES, self.a)
    }

    /// The count still home, on average over every arrangement, worked apart (a prediction
    /// calls no law): the hypergeometric mean, N_A · N_A/N.
    pub fn home_law(&self) -> f64 {
        let a = self.a as f64;
        a * a / SITES as f64
    }

    /// How far one arrangement's count wanders from that, worked apart: the hypergeometric
    /// spread, √(N_A (N_A/N)(N_B/N)(N − N_A)/(N − 1)).
    fn home_spread(&self) -> f64 {
        let (a, b, n) = (self.a as f64, self.b() as f64, SITES as f64);
        (a * (a / n) * (b / n) * (n - a) / (n - 1.)).sqrt()
    }

    /// The law a mole, worked apart: −R (x ln x + (1 − x) ln(1 − x)).
    pub fn molar_law(&self) -> Q<JoulePerMoleKelvin> {
        let x = self.a as f64 / SITES as f64;
        GAS * -(x * x.ln() + (1. - x) * (1. - x).ln())
    }
}

impl Model for Mixing {
    fn set(&mut self, values: &[f64]) {
        let a = A_MOLECULES.read(values).value() as usize;
        if a != self.a {
            self.a = a.clamp(1, SITES - 1);
            self.unmix();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.trading => {
                self.trading = on;
                self.unmix();
            }
            1 if on != self.counting => {
                self.counting = on;
                self.unmix();
            }
            _ => {}
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.time = self.time + SECOND * dt.s();
        if self.trading {
            for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(TRIES * SITES as f64))
            {
                self.trade();
            }
        }
        self.trace.push_timed([self.time.value(), self.ln_w()]);
    }

    fn observables(&self) -> Vec<Observable> {
        // ln W and ΔS are the mixed lattice's: scored once it has had its time to mix.
        let still = self.time < MIXED;
        vec![
            Row::new(LN_W, PURE * self.ln_w())
                .against(PURE * self.ln_w_law())
                .row()
                .waiting_if(still),
            Row::new(MOLAR, self.molar())
                .against(self.molar_law())
                .row()
                .waiting_if(still),
            // Mixed, every arrangement as likely: the count still home is drawn as choosing's
            // law spreads it.
            Row::new(HOME, MOLECULE * self.home() as f64)
                .against(MOLECULE * self.home_law())
                .spread(MOLECULE * self.home_spread())
                .row()
                .waiting_if(self.time < MIXED),
            Row::new("ΔS", self.gained()).row(),
        ]
    }

    /// The lattice in a beaker: A's molecules blue, B's gold, where A was before marked by a
    /// dashed line; the entropy gained beside it.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{ball, glass};
        let (x0, y0, cell) = (0.12f32, 0.12f32, 0.04f32);
        glass(
            stage,
            [x0 - 0.02, y0 - 0.02],
            [
                x0 + cell * WIDE as f32 + 0.02,
                y0 + cell * HIGH as f32 + 0.02,
            ],
        );
        for (i, a) in self.sites.iter().enumerate() {
            let (x, y) = ((i % WIDE) as f32, (i / WIDE) as f32);
            let c = if *a { A_INK } else { B_INK };
            ball(
                stage,
                [x0 + cell * (x + 0.5), y0 + cell * (y + 0.5)],
                cell * 0.42,
                c,
                0.,
            );
        }
        // Where A's old place ends: down the column it ends in, and across.
        let (col, row) = (self.a / HIGH, self.a % HIGH);
        let at = |x: usize, y: usize| [x0 + cell * x as f32, y0 + cell * y as f32];
        let mut edge = vec![at(col + 1, 0), at(col + 1, row), at(col, row)];
        edge.push(at(col, HIGH));
        if row == 0 {
            edge = vec![at(col, 0), at(col, HIGH)];
        }
        for w in edge.windows(2) {
            if let [p, q] = w {
                crate::kit::dashed(stage, *p, *q, 8, 0.0015, ink::INK, 0.8);
            }
        }
        let tx = 1.02f32;
        stage.tag([tx, 0.2], "A", A_INK, Anchor::Start);
        stage.tag(
            [tx + 0.06, 0.2],
            format!("{}", self.a),
            A_INK,
            Anchor::Start,
        );
        stage.tag([tx, 0.26], "B", B_INK, Anchor::Start);
        stage.tag(
            [tx + 0.06, 0.26],
            format!("{}", self.b()),
            B_INK,
            Anchor::Start,
        );
        stage.tag(
            [tx, 0.4],
            format!(
                "ln W {} of {}",
                crate::short(self.ln_w()),
                crate::short(self.ln_w_law())
            ),
            ink::INK,
            Anchor::Start,
        );
        let (mantissa, power) = super::moles::sci(self.gained().value());
        stage.tag(
            [tx, 0.48],
            format!(
                "ΔS = k ln W = {mantissa} × 10{} J/K",
                super::moles::superscript(power),
                mantissa = crate::short(mantissa)
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [tx, 0.56],
            format!("a mole {} J/(mol·K)", crate::short(self.molar().value())),
            ink::GREEN,
            Anchor::Start,
        );
    }

    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        crate::kit::LawPlot::new(
            Axis::new("time", t0, self.time.value().max(t0 + 4.)).of::<Second>(),
            Axis::new("ln W", 0., self.ln_w_law() * 1.1),
        )
        .level("ln C(N, N_A)", self.ln_w_law())
        .measured("ln W", Trace::Line, pts, ink::VIOLET)
        .done()
    }

    fn poke(&mut self) {
        self.unmix();
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-9),
    formula: Some("entropy-microstates"),
    params: PARAMS,
    switches: &[
        Switch::term("neighbours trading places", &[LN_W, MOLAR]),
        Switch::part("the ways counted", "choosing", &[LN_W, MOLAR]),
    ],
    poke: Some("Unmix"),
    ..super::spine::lens_of("entropy-of-mixing", "5E", |seed| {
        Box::new(Mixing::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apart_there_is_one_way_and_mixed_nearly_all_of_them() {
        let mut m = Mixing::new(4);
        assert_eq!(m.home(), m.a);
        assert!(m.ln_w().abs() < 1e-12);
        for _ in 0..400 {
            m.step(crate::dt!(0.05));
        }
        let (w, law) = (m.ln_w(), m.ln_w_law());
        // Mixed: the arrangement now holds all but a few e-folds of C(N, N_A).
        assert!(w < law && law - w < 6., "{w} {law}");
        // A's share of its old place is its share of the lattice.
        let share = m.home() as f64 / m.a as f64;
        assert!((share - 0.5).abs() < 0.12, "{share}");
    }

    #[test]
    fn a_mole_gains_r_ln_2_at_half_and_less_toward_either_end() {
        let law = |a: f64| {
            let mut m = Mixing::new(1);
            m.set(&[a]);
            m.molar_law().value()
        };
        assert!((law(200.) - crate::GAS * 2f64.ln()).abs() < 1e-9);
        assert!(law(40.) < law(120.) && law(120.) < law(200.));
        assert!((law(40.) - law(360.)).abs() < 1e-9);
    }

    #[test]
    fn without_trading_or_counting_no_entropy_is_gained() {
        for k in 0..2 {
            let mut m = Mixing::new(2);
            m.switch(k, false);
            for _ in 0..100 {
                m.step(crate::dt!(0.05));
            }
            assert!(m.ln_w().abs() < 1e-12);
        }
    }

    /// Mixed, the count still home is choosing's: on average N_A²/N, and one arrangement's
    /// within a few of its spreads; choosing's law asked wrong moves the average it is set
    /// against.
    #[test]
    fn the_count_home_is_drawn_as_choosing_spreads_it() {
        let mut m = Mixing::new(2);
        assert!((m.home_law() - 100.).abs() < 1e-6, "{}", m.home_law());
        for _ in 0..100 {
            m.step(crate::dt!(0.1));
        }
        let z = (m.home() as f64 - m.home_law()) / m.home_spread();
        assert!(z.abs() < 4., "{z}");
        // A prediction is worked apart: choosing's law asked wrong does not move it.
        let wrong = crate::law::wrong("choosing", || m.home_law());
        assert!((wrong / 100. - 1.).abs() < 1e-12, "{wrong}");
    }
}
