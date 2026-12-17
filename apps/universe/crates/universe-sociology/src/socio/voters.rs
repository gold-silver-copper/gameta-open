use crate::Switch;
use crate::math::Coin;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
    value,
};

/// A town on a grid, each person of one of two views: again and again someone takes the
/// view of a neighbour. In the end all hold one view, and which is a fair game.
#[derive(Clone)]
pub struct Voters {
    /// Which neighbour is copied: a coin for the line, a coin for the side.
    pub pick: Coin,
    pub start: f64,
    pub copying: bool,
    pub views: Vec<bool>,
    /// Towns that settled on A, and towns settled.
    pub won: f64,
    pub settled: f64,
    /// Copies made in this town so far.
    pub copies: usize,
    /// Each town's share of A after its first [`ROUNDS`] rounds (its last share if it
    /// settled sooner): how many, their sum and their sum of squares.
    pub after: [f64; 3],
    pub dice: Dice,
    clock: crate::Carry,
}

pub const VOTER_PARAMS: &[Param] = &[Param::new("A's share at the start", 0.1, 0.9, 0.3)];
pub const SIDE: usize = 10;
/// Rounds (each person copying once, on average) after which a town's share is read.
pub const ROUNDS: usize = 5;

impl Voters {
    pub fn new(seed: u64) -> Self {
        let mut v = Self {
            pick: Coin::new(seed),
            start: 0.3,
            copying: true,
            views: Vec::new(),
            won: 0.,
            settled: 0.,
            copies: 0,
            after: [0.; 3],
            dice: Dice::new(seed ^ 21),
            clock: crate::Carry::default(),
        };
        v.fresh();
        v
    }
    /// A new town: exactly the starting share hold A, scattered.
    pub fn fresh(&mut self) {
        let n = SIDE * SIDE;
        let a = (self.start * n as f64).round() as usize;
        self.views = (0..n).map(|i| i < a).collect();
        for i in (1..n).rev() {
            let j = self.dice.below(i + 1);
            self.views.swap(i, j);
        }
        self.copies = 0;
    }
    /// The share of A a town starts with: exactly its starting count over its people.
    pub fn start_share(&self) -> f64 {
        let n = (SIDE * SIDE) as f64;
        (self.start * n).round() / n
    }
    /// Counts of towns and towns' shares start afresh.
    pub fn recount(&mut self) {
        (self.won, self.settled) = (0., 0.);
        self.clock = crate::Carry::default();
        self.after = [0.; 3];
    }
    fn note_after(&mut self, s: f64) {
        self.after[0] += 1.;
        self.after[1] += s;
        self.after[2] += s * s;
    }
    pub fn share(&self) -> f64 {
        self.views.iter().filter(|v| **v).count() as f64 / self.views.len().max(1) as f64
    }
    /// One person takes a neighbour's view (or, with copying off, a view by a coin).
    pub fn once(&mut self) {
        let i = self.dice.below(SIDE * SIDE);
        let (x, y) = (i % SIDE, i / SIDE);
        let (along, forward) = (self.pick.flip(), self.pick.flip());
        let step = if forward { 1 } else { SIDE - 1 };
        let j = if along {
            (x + step) % SIDE + y * SIDE
        } else {
            x + ((y + step) % SIDE) * SIDE
        };
        let view = if self.copying {
            self.views.get(j).copied().unwrap_or(false)
        } else {
            forward
        };
        if let Some(v) = self.views.get_mut(i) {
            *v = view;
        }
        self.copies += 1;
        let s = self.share();
        let done = s == 0. || s == 1.;
        // A settled town stays as it is, so its share after the rounds is its last.
        let rounds = self.copies == ROUNDS * SIDE * SIDE;
        if rounds || (done && self.copies < ROUNDS * SIDE * SIDE) {
            self.note_after(s);
        }
        // With copying off no town ever comes to one view: after its rounds a town is let go
        // and another begins.
        if rounds && !self.copying && !done {
            self.fresh();
        }
        if done {
            self.settled += 1.;
            self.won += s;
            self.fresh();
        }
    }
}

impl Model for Voters {
    fn set(&mut self, values: &[f64]) {
        let s = value(values, VOTER_PARAMS, 0);
        if s != self.start {
            self.start = s;
            self.recount();
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.copying {
            self.copying = on;
            self.recount();
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(6000.)) {
            self.once();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (won, settled) = (self.won, self.settled);
        let mut out = vec![
            // No town settled on A yet, within chance: none measured.
            Observable::share("towns that settled on A", "share", won, settled, self.start),
            Observable::new("towns settled", self.settled),
            Observable::new("A's share in this town", self.share()),
        ];
        // Copying keeps A's share a fair game round by round: on average over towns it stays
        // where it began; its spread is that of a mean of the towns' own shares.
        let [k, sum, squares] = self.after;
        if k >= 1. {
            let mean = sum / k;
            let mut row = Observable::new("A's share after 5 rounds", mean)
                .word("share")
                .against(self.start_share());
            // A spread from fewer than ten towns is itself unsure by more than a quarter
            // (1/√(2(k − 1))): until ten, the most a fair game's share can spread, a town's
            // p(1 − p) (all its people come to one view), over the towns.
            row = if k >= 10. {
                let var = ((squares - k * mean * mean) / (k - 1.)).max(0.);
                row.spread((var / k).sqrt())
            } else {
                let p = self.start_share();
                row.spread((p * (1. - p) / k).sqrt())
            };
            out.insert(1, row);
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let cell = 0.07f32;
        let (x0, y0) = (0.8 - cell * SIDE as f32 / 2., 0.16);
        for (i, v) in self.views.iter().enumerate() {
            let (x, y) = ((i % SIDE) as f32, (i / SIDE) as f32);
            stage.rect(
                [x0 + x * cell + 0.004, y0 + y * cell + 0.004],
                [x0 + (x + 1.) * cell - 0.004, y0 + (y + 1.) * cell - 0.004],
                0.012,
                if *v { ink::GOLD } else { ink::COOL },
                0.9,
                0.25,
            );
        }
        stage.tag(
            [0.1, 0.08],
            format!(
                "gold A, blue B; {} towns settled so far",
                crate::short(self.settled)
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let n = self.settled.max(1.);
        Plot {
            x: Axis::new("A's share at the start", 0., 1.),
            y: Axis::new("towns that settled on A", 0., 1.).word("share"),
            series: vec![
                Series::measured(
                    "counted",
                    Trace::Dots,
                    vec![[self.start, self.won / n]],
                    ink::GOLD,
                ),
                Series::theory("a fair game", Trace::Line, vec![[0., 0.], [1., 1.]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.recount();
        self.fresh();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.pick)]
    }
    /// The town in three dimensions: a household in each place of the grid, on streets
    /// (its neighbours the houses either side and those before and behind it), each with a
    /// sign on its lawn of the view it holds now: A gold, B blue.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = crate::socio::town::signs(SIDE, SIDE, &self.views);
        let a = self.views.iter().filter(|v| **v).count();
        let settled = crate::short(self.settled);
        s.key(&[
            (format!("{a} hold A"), ink::GOLD),
            (format!("{} hold B", self.views.len() - a), ink::COOL),
            (format!("{settled} towns settled so far"), ink::MUTED),
        ]);
        s.spots = vec![Some([0., 0.2, 0.])];
        Some(s)
    }
}

pub const VOTERS: Lens = Lens {
    scale: Some(2),
    built_from: &["coin"],
    params: VOTER_PARAMS,
    switches: &[Switch::term(
        "copying a neighbour",
        &["A's share after 5 rounds"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "voters",
        "Neighbours copy neighbours",
        Level::Sociology,
        "7B",
        |seed| Box::new(Voters::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A second's copies are the same however many steps a screen draws it in: a step too
    /// short for a whole copy keeps its part of one for the next.
    #[test]
    fn a_seconds_copies_are_the_same_in_steps_of_any_length() {
        let run = |n: u32, dt: f64| {
            let mut v = Voters::new(3);
            for _ in 0..n {
                v.step(crate::Dt::new(dt).unwrap());
            }
            (v.views, v.copies, v.won, v.settled)
        };
        for n in [64, 8192] {
            assert_eq!(run(n, 1. / f64::from(n)), run(10, 0.1), "{n} steps");
        }
    }

    #[test]
    fn each_person_holds_up_the_view_the_model_gives_it() {
        let mut v = Voters::new(2);
        for _ in 0..30 {
            v.step(crate::dt!(0.1));
            let s = v.solid().unwrap();
            let shown = crate::socio::town::shown(&s);
            assert_eq!(shown.len(), SIDE * SIDE);
            for (k, a) in shown.iter().zip(&v.views) {
                assert_eq!(*k, if *a { 3. } else { 2. });
            }
        }
    }
    #[test]
    fn a_view_wins_the_town_as_often_as_its_share_at_the_start() {
        let mut v = Voters::new(4);
        while v.settled < 300. {
            v.once();
        }
        let won = v.won / v.settled;
        assert!(
            (won - 0.3).abs() < 4. * (0.3 * 0.7 / 300f64).sqrt(),
            "{won}"
        );
    }
    #[test]
    fn copying_keeps_the_share_where_it_began_and_coins_carry_it_to_a_half() {
        let row = |v: &Voters| {
            v.observables()
                .into_iter()
                .find(|o| o.name() == "A's share after 5 rounds")
                .expect("the row")
        };
        let mut v = Voters::new(6);
        while v.after[0] < 200. {
            v.once();
        }
        let r = row(&v);
        let sd = r.sd().expect("a spread");
        assert!((r.value() - 0.3).abs() < 3. * sd, "{} {sd}", r.value());
        // The stated spread is the towns' own scatter over their number.
        assert!(sd > 0.005 && sd < 0.02, "{sd}");
        let mut off = Voters::new(6);
        off.switch(0, false);
        for _ in 0..ROUNDS * SIDE * SIDE {
            off.once();
        }
        assert!((row(&off).value() - 0.5).abs() < 0.2);
    }
}
