use crate::Switch;
use crate::math::Coin;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
    value,
};

/// People who all start with the same, and again and again two of them stake a little on
/// a coin. No one is favoured, and yet a few end with much and many with little.
#[derive(Clone)]
pub struct Inequality {
    /// Who wins each exchange.
    pub toss: Coin,
    pub stake: f64,
    pub trading: bool,
    pub wealth: Vec<f64>,
    pub exchanges: u64,
    pub dice: Dice,
    clock: crate::Carry,
}

pub const INEQ_PARAMS: &[Param] =
    &[Param::new("stake, of what each began with", 1., 10., 2.).of::<Percent>()];
pub const TOWNSFOLK: usize = 500;
pub const PURSE: f64 = 100.;

impl Inequality {
    pub fn new(seed: u64) -> Self {
        Self {
            toss: Coin::new(seed),
            stake: 2.,
            trading: true,
            wealth: vec![PURSE; TOWNSFOLK],
            exchanges: 0,
            dice: Dice::new(seed ^ 29),
            clock: crate::Carry::default(),
        }
    }
    pub fn again(&mut self) {
        self.wealth = vec![PURSE; TOWNSFOLK];
        self.exchanges = 0;
        self.clock = crate::Carry::default();
        self.toss.clear();
    }
    /// Two people stake on the coin; a loser with nothing left loses nothing.
    pub fn exchange(&mut self) {
        if !self.trading {
            return;
        }
        let (i, j) = (self.dice.below(TOWNSFOLK), self.dice.below(TOWNSFOLK));
        if i == j {
            return;
        }
        let (winner, loser) = if self.toss.flip() { (i, j) } else { (j, i) };
        let amount = self
            .stake
            .min(self.wealth.get(loser).copied().unwrap_or(0.));
        if let Some(w) = self.wealth.get_mut(loser) {
            *w -= amount;
        }
        if let Some(w) = self.wealth.get_mut(winner) {
            *w += amount;
        }
        self.exchanges += 1;
    }
    pub fn sorted(&self) -> Vec<f64> {
        let mut w = self.wealth.clone();
        w.sort_by(f64::total_cmp);
        w
    }
    /// The Gini index: 0 when all have the same, 1 when one has it all.
    pub fn gini(&self) -> f64 {
        let w = self.sorted();
        let n = w.len() as f64;
        let total: f64 = w.iter().sum();
        let weighted: f64 = w.iter().enumerate().map(|(i, v)| (i as f64 + 1.) * v).sum();
        (2. * weighted / (n * total.max(1e-12)) - (n + 1.) / n).max(0.)
    }
    /// The share of everything held by the poorest `part` of the people.
    pub fn held_by(&self, part: f64) -> f64 {
        let w = self.sorted();
        let k = (part * w.len() as f64).round() as usize;
        w.iter().take(k).sum::<f64>() / w.iter().sum::<f64>().max(1e-12)
    }
    /// The law, where the exchanges lead: wealth spread as e^(−w / mean), whose poorest
    /// part p holds p + (1 − p) ln(1 − p).
    pub fn law_held(part: f64) -> f64 {
        part + (1. - part) * (1. - part).ln()
    }
    /// Whether the wealth has had time to spread as the law's: each exchange moves a
    /// person's purse a stake up or down, so after s exchanges each its spread is
    /// stake·√s, and the law's is the purse itself; three times the exchanges that take.
    pub fn mixed(&self) -> bool {
        let each = self.exchanges as f64 * 2. / TOWNSFOLK as f64;
        each >= 3. * (PURSE / self.stake.max(1e-9)).powi(2)
    }
}

impl Model for Inequality {
    fn set(&mut self, values: &[f64]) {
        let s = value(values, INEQ_PARAMS, 0);
        if s != self.stake {
            self.stake = s;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.trading {
            self.trading = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(400_000.)) {
            self.exchange();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let gini = Observable::new("Gini index", self.gini())
            .against(0.5)
            .spread(0.012);
        // While they trade, the wealth is not yet spread as the law's until it has mixed.
        let spreading = |o: Observable| o.waiting_if(self.trading && !self.mixed());
        vec![
            spreading(gini),
            spreading(
                Observable::new("held by the poorer half", self.held_by(0.5))
                    .word("share")
                    .against(Self::law_held(0.5))
                    .spread(0.01),
            ),
            spreading(
                Observable::new("held by the richest tenth", 1. - self.held_by(0.9))
                    .word("share")
                    .against(1. - Self::law_held(0.9))
                    .spread(0.015),
            ),
            Observable::new(
                "exchanges, each person",
                self.exchanges as f64 * 2. / TOWNSFOLK as f64,
            ),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Everyone a bar, the poorest at the left; the rule is what each began with.
        let w = self.sorted();
        let f = crate::kit::Frame::in_box([0.15, 0.16], [1.45, 0.88], (0., 1.), (0., 6. * PURSE));
        let n = w.len() as f64;
        for (i, v) in w.iter().enumerate() {
            let top = f.at([i as f64 / n, v.min(f.y.1)]);
            stage.line([top[0], 0.88], top, 0.52 / n as f32, ink::GOLD, 0.9, 0.1);
        }
        let [a, b] = [0., 1.].map(|x| f.at([x, PURSE]));
        stage.line(a, b, 0.0015, ink::INK, 0.8, 0.);
        // The law's shape: −mean × ln(1 − rank).
        let law = crate::kit::sample(0., 0.99, 99, |p| -PURSE * (1. - p).ln());
        f.curve(stage, &law, 0.002, ink::INK, 0.7);
        stage.tag(
            [0.15, 0.08],
            "everyone's wealth, the poorest at the left; the rule: what each began with",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The Lorenz curve: the share held by the poorest part of the people.
        let w = self.sorted();
        let total: f64 = w.iter().sum::<f64>().max(1e-12);
        let mut sum = 0.;
        let pts: Vec<[f64; 2]> = w
            .iter()
            .enumerate()
            .map(|(i, v)| {
                sum += v;
                [(i as f64 + 1.) / w.len() as f64, sum / total]
            })
            .step_by(5)
            .collect();
        Plot {
            x: Axis::new("the poorest part of the people", 0., 1.).word("share"),
            y: Axis::new("holds this share of everything", 0., 1.),
            series: vec![
                Series::measured("the town", Trace::Line, pts, ink::GOLD),
                Series::law("the law", 0., 0.999, 100, Self::law_held),
                Series::theory("all the same", Trace::Line, vec![[0., 0.], [1., 1.]])
                    .tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.toss)]
    }
    /// Everyone's wealth as a stack of coins in three dimensions, the poorest in front.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let [cols, rows] = STACKS;
        let mut s = crate::math::coin_stacks(cols, rows, &self.stacks());
        let each = crate::short(PURSE / COIN);
        s.key(&[
            (
                format!("{TOWNSFOLK} people, each began with {each} coins"),
                ink::INK,
            ),
            (
                "the poorest in front, the richest at the back".into(),
                ink::MUTED,
            ),
        ]);
        s.flat.tag(
            [0.06, 0.93],
            format!(
                "the richest tenth holds {} %",
                crate::short(100. * (1. - self.held_by(0.9)))
            ),
            ink::GOLD,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.2, 0.])];
        Some(s)
    }
}

/// The town's people as stacks: columns by rows, and what one coin stands for.
pub const STACKS: [usize; 2] = [25, 20];
pub const COIN: f64 = 10.;

impl Inequality {
    /// Each person's wealth in coins (a coin for `COIN`), ranked from the poorest, laid out
    /// from the front row (the poorest) to the back (the richest).
    pub fn stacks(&self) -> Vec<u32> {
        let [cols, rows] = STACKS;
        let w = self.sorted();
        let mut out = vec![0; cols * rows];
        for (rank, v) in w.iter().enumerate() {
            let (row, col) = (rows - 1 - rank / cols, rank % cols);
            if let Some(slot) = out.get_mut(row * cols + col) {
                *slot = (v / COIN).round().max(0.) as u32;
            }
        }
        out
    }
}

pub const INEQUALITY: Lens = Lens {
    scale: Some(3),
    built_from: &["coin"],
    params: INEQ_PARAMS,
    switches: &[Switch::term(
        "the exchanges",
        &[
            "Gini index",
            "held by the poorer half",
            "held by the richest tenth",
        ],
    )],
    poke: Some("All equal again"),
    ..Lens::new(
        "inequality",
        "Fair exchanges, unequal ends",
        Level::Sociology,
        "10A",
        |seed| Box::new(Inequality::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A moment's exchanges are the same however many steps a screen draws it in: a step too
    /// short for a whole exchange keeps its part of one for the next.
    #[test]
    fn a_moments_exchanges_are_the_same_in_steps_of_any_length() {
        let run = |n: u32| {
            let mut t = Inequality::new(3);
            for _ in 0..n {
                t.step(crate::Dt::new(1. / 1024. / f64::from(n)).unwrap());
            }
            (t.exchanges, t.wealth)
        };
        for n in [128, 1024] {
            assert_eq!(run(n), run(1), "{n} steps");
        }
    }

    #[test]
    fn every_person_is_a_stack_as_tall_as_their_wealth() {
        let mut q = Inequality::new(2);
        for _ in 0..20 {
            q.step(crate::dt!(0.1));
            let s = q.solid().unwrap();
            let shown = &s.data[crate::math::COIN_SLOTS..crate::math::COIN_SLOTS + TOWNSFOLK];
            let mut want: Vec<f32> = q.wealth.iter().map(|w| (w / COIN).round() as f32).collect();
            let mut got = shown.to_vec();
            want.sort_by(f32::total_cmp);
            got.sort_by(f32::total_cmp);
            assert_eq!(want, got);
        }
    }
    #[test]
    fn fair_exchanges_end_with_a_gini_of_a_half() {
        let mut t = Inequality::new(7);
        assert!(t.gini() < 1e-9);
        for _ in 0..3_000_000 {
            t.exchange();
        }
        assert!((t.gini() - 0.5).abs() < 0.04, "{}", t.gini());
        assert!(
            (t.held_by(0.5) - Inequality::law_held(0.5)).abs() < 0.03,
            "{}",
            t.held_by(0.5)
        );
        assert!((Inequality::law_held(0.5) - 0.1534).abs() < 1e-3);
        let total: f64 = t.wealth.iter().sum();
        assert!((total - PURSE * TOWNSFOLK as f64).abs() < 1e-6);
    }
}
