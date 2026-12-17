//! Herd immunity: the epidemic in a town run again and again, each time with more of the
//! town immune at the start. How many ever fall sick follows the final-size law, and past
//! 1 − 1/R0 immune the sickness can no longer spread; take the immunity away and it always can.

use crate::Switch;
use crate::socio::epidemic::Epidemic;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value};

pub struct Herd {
    pub town: Epidemic,
    pub r0: f64,
    /// The immune share this run is meant to have (the town's own is 0 when immunity is
    /// taken away), the run's index, and what each run ended with.
    pub meant: f64,
    pub step: usize,
    pub protecting: bool,
    /// Whether a meeting passes the sickness on (the town's epidemic itself).
    pub passing: bool,
    pub runs: Vec<[f64; 2]>,
    /// The share ever sick in the latest run with [`share_at`]`(`[`JUDGED`]`)` immune.
    pub judged: Option<f64>,
}

pub const HERD_PARAMS: &[Param] = &[Param::new("R0", 1.2, 5., 2.5)];
const STEPS: usize = 10;
/// The run whose end is judged against the final-size law: 30 % immune.
pub const JUDGED: usize = 3;
/// The days an outbreak in the town is let run before it starts again (the epidemic lens's).
const RUN_DAYS: f64 = 250.;
/// Day a second of the viewer's time.
pub(crate) const PACE: f64 = 40.;

pub fn share_at(i: usize) -> f64 {
    0.9 * i as f64 / (STEPS - 1) as f64
}

impl Herd {
    pub fn new(seed: u64) -> Self {
        let mut h = Self {
            town: Epidemic::new(seed),
            r0: 2.5,
            meant: 0.,
            step: 0,
            protecting: true,
            passing: true,
            runs: Vec::new(),
            judged: None,
        };
        h.start();
        h
    }
    pub fn start(&mut self) {
        self.meant = share_at(self.step);
        let imm = if self.protecting { self.meant } else { 0. };
        let days = self.town.days;
        self.town.set(&[self.r0, days, imm]);
        self.town.poke();
        if !self.passing {
            self.town.m.e.set_rate(0, 0.);
        }
    }
    /// The chance spread of the share ever sick at `immune`, once the sickness has died out.
    pub fn spread(&self, immune: f64) -> f64 {
        self.town.final_spread(self.r0, immune)
    }
    /// Runs, counts and the judged run start afresh, from no one immune.
    fn restart(&mut self) {
        self.runs.clear();
        self.judged = None;
        self.step = 0;
        self.start();
    }
    /// The law: the share ever sick after the outbreak, from the final-size equation, with
    /// `immune` of the town immune at the start.
    pub fn law(&self, immune: f64) -> f64 {
        self.town.final_size(self.r0, immune)
    }
    /// Where the sickness can no longer spread: 1 − 1/R0 immune.
    pub fn threshold(&self) -> f64 {
        (1. - 1. / self.r0).max(0.)
    }
    pub fn advance(&mut self, days: crate::Dt) {
        self.town.advance(days);
        if self.town.m.count(1) == 0 {
            let ever = self.town.ever();
            let m = self.meant;
            self.runs.retain(|r| (r[0] - m).abs() > 1e-9);
            self.runs.push([m, ever]);
            if self.step == JUDGED {
                self.judged = Some(ever);
            }
            self.step = (self.step + 1) % STEPS;
            if self.step == 0 {
                self.runs.clear();
            }
            self.start();
        }
    }
}

impl Model for Herd {
    fn set(&mut self, values: &[f64]) {
        let r0 = value(values, HERD_PARAMS, 0);
        if r0 != self.r0 {
            self.r0 = r0;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.protecting,
            1 => &mut self.passing,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.restart();
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Observable::new("immune at the start", self.meant).word("share"),
            Observable::new("sick now", self.town.m.count(1) as f64 / self.town.n as f64)
                .word("share"),
        ];
        // A run still going past the days an outbreak in the town is let run (the epidemic
        // lens's own 250) has not died out: none found.
        let over = self.town.m.e.time > RUN_DAYS;
        let (last, judged) = (self.runs.last(), share_at(JUDGED));
        // The last run's share immune and share ever sick; the judged run's spread.
        let (at, ever) = (last.map_or(self.meant, |r| r[0]), last.map(|r| r[1]));
        let sd = self.judged.map(|_| self.spread(judged));
        for (name, seen, immune, sd) in [
            ("ever sick, last run", ever, at, None),
            ("ever sick, 30 % immune", self.judged, judged, sd),
        ] {
            let row = Observable::new(name, seen.unwrap_or(0.)).word("share");
            let row = row.against(self.law(immune));
            match (seen, sd) {
                (Some(_), Some(sd)) => out.push(row.spread(sd)),
                (Some(_), None) => out.push(row),
                (None, _) if over => out.push(row.found_none()),
                (None, _) => {}
            }
        }
        out.push(Observable::new("no spread past, immune", self.threshold()).word("share"));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.town.draw(stage);
        stage.tag(
            [1.54, 0.07],
            format!(
                "run {} of {STEPS}: {} % immune",
                self.step + 1,
                crate::short(self.meant * 100.)
            ),
            ink::INK,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("immune at the start", 0., 0.95).word("share"),
            y: Axis::new("ever sick", 0., 1.).word("share"),
            series: vec![
                Series::measured("runs", Trace::Dots, self.runs.clone(), ink::GOLD),
                Series::law("final size", 0., 0.9, 60, |x| self.law(x)),
                Series::theory("the threshold", Trace::Rule, vec![[self.threshold(), 0.]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("epidemic", &self.town)]
    }
    /// The town this run is in: the immune green at their doors from the start.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.town.solid()?;
        s.flat.tag(
            [1.54, 0.07],
            format!(
                "run {} of {STEPS}: {} % immune",
                self.step + 1,
                crate::short(self.meant * 100.)
            ),
            ink::INK,
            Anchor::End,
        );
        Some(s)
    }
    crate::inside!(town);
}

pub const HERD: Lens = Lens {
    scale: Some(4),
    built_from: &["epidemic"],
    params: HERD_PARAMS,
    switches: &[
        Switch {
            after: 40.,
            ..Switch::term("immunity", &["ever sick, 30 % immune"])
        },
        Switch {
            after: 40.,
            ..Switch::part(
                "the sickness passing at meetings",
                "epidemic",
                &["ever sick, 30 % immune"],
            )
        },
    ],
    poke: Some("From no one immune"),
    ..Lens::new(
        "herd-immunity",
        "Herd immunity",
        crate::Level::Sociology,
        "9B",
        |seed| Box::new(Herd::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outbreaks_shrink_to_nothing_past_one_minus_one_over_r0() {
        let mut h = Herd::new(3);
        let mut ends = Vec::new();
        while ends.len() < STEPS {
            let before = h.runs.len();
            h.advance(crate::dt!(1.));
            if h.runs.len() > before {
                ends.extend(h.runs.last().copied());
            }
        }
        for e in &ends {
            let law = h.law(e[0]);
            assert!((e[1] - law).abs() < 0.08, "{e:?} {law}");
        }
        // Past the threshold, only a few fall sick.
        assert!(
            ends.iter()
                .filter(|e| e[0] > h.threshold() + 0.05)
                .all(|e| e[1] < 0.05)
        );
        let mut open = Herd::new(3);
        open.switch(0, false);
        open.step = 8;
        open.start();
        while open.runs.is_empty() {
            open.advance(crate::dt!(1.));
        }
        assert!(
            open.runs.last().is_some_and(|r| r[1] > 0.6),
            "{:?}",
            open.runs
        );
    }
    #[test]
    fn the_judged_run_scatters_about_the_final_size_by_its_stated_spread() {
        let judged = |seed: u64, passing: bool| {
            let mut h = Herd::new(seed);
            h.switch(1, passing);
            while h.judged.is_none() {
                h.advance(crate::dt!(1.));
            }
            h.judged.unwrap_or(0.)
        };
        let ends: Vec<f64> = (0..60).map(|seed| judged(200 + seed, true)).collect();
        let n = ends.len() as f64;
        let mean = ends.iter().sum::<f64>() / n;
        let sd = (ends.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
        let h = Herd::new(0);
        let (law, want) = (h.law(share_at(JUDGED)), h.spread(share_at(JUDGED)));
        assert!((mean - law).abs() < 3. * sd / n.sqrt(), "{mean} {law} {sd}");
        assert!((sd / want - 1.).abs() < 0.3, "{sd} against {want}");
        // Without meetings passing it on, only the first sick were ever sick.
        assert!(judged(3, false) < 0.01);
    }
}
