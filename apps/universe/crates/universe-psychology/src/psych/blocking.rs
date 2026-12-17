use crate::kit;
use crate::psych::learning::Learning;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};

const PARAMS: &[Param] = &[Param::new("tone pretraining", 0., 20., 8.)
    .word("trials")
    .whole()];
const ROW: &str = "light alone";
const RAIL: kit::Rail = kit::Rail::new(0, [0.15, 1.45], 0.86, 0.76, (0., 20.));
const RATE: f64 = 0.18;

// One predictor learns the total expectation on the cues present. During compound
// training two equally salient cues split its increment; a light alone probes its share.
struct Blocking {
    total: Learning,
    pre: usize,
    paired: bool,
    trial: usize,
    light: f64,
    clock: crate::Carry,
    history: Vec<[f64; 2]>,
}
impl Blocking {
    fn reset(&mut self) {
        self.total.s.restart(vec![0.]);
        self.total.again();
        self.total.chance = 1.;
        self.light = 0.;
        self.trial = 0;
        self.clock = crate::Carry::default();
        self.history.clear();
    }
    fn once(&mut self) {
        let compound = self.trial >= self.pre;
        if self.trial == self.pre {
            self.total.again();
        }
        self.total.rate = if compound { 2. * RATE } else { RATE };
        self.total.rewarded = compound || self.paired;
        let before = self.total.s.first();
        self.total.trial();
        if compound {
            self.light += (self.total.s.first() - before) * 0.5;
        }
        self.trial += 1;
        self.history.push([self.trial as f64, self.light]);
    }
    fn expected(&self, n: usize) -> f64 {
        0.5 * (1. - RATE).powi(self.pre as i32)
            * (1. - (1. - 2. * RATE).powi(n.saturating_sub(self.pre) as i32))
    }
}
impl Model for Blocking {
    fn set(&mut self, v: &[f64]) {
        let n = value(v, PARAMS, 0) as usize;
        if self.pre != n {
            self.pre = n;
            self.reset();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.paired {
            self.paired = on;
            self.reset();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(4.)) {
            if self.trial >= self.pre + 28 {
                self.reset();
            }
            self.once();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new(ROW, self.light)
                .word("reward fraction")
                .against(self.expected(self.trial)),
            Observable::new("tone alone", self.total.s.first() - self.light)
                .word("reward fraction"),
            Observable::new("training", self.trial as f64).word("trials"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The rat in its chamber: each trial the tone sounds, and the light shines with it once
        // compound training begins; food comes when the trial is rewarded. The rat waits as near
        // the cup as the two cues together lead it to expect; beside it, what each cue has
        // earned on its own.
        let compound = self.trial > self.pre;
        let fresh = (1. - self.clock.part() / 0.5).max(0.) as f32;
        let mut room = kit::Chamber::new([0.04, 0.14], [0.98, 0.74]);
        room.tone = if self.trial > 0 { fresh } else { 0. };
        room.light = Some(if compound { fresh.max(0.15) } else { 0. });
        room.pellets =
            usize::from(self.trial > 0 && self.total.rewarded && self.clock.part() < 0.7);
        room.rat = self.total.s.first().clamp(0., 1.) as f32;
        room.draw(s);
        s.tag(
            [0.04, 0.08],
            if compound { "tone + light" } else { "tone" },
            ink::GOLD,
            Anchor::Start,
        );
        let tone = (self.total.s.first() - self.light).clamp(0., 1.) as f32;
        let light = self.light.clamp(0., 1.) as f32;
        let (g0, g1) = (0.7f32, 0.16f32);
        for (x, v, col, name) in [
            (1.16f32, tone, ink::VIOLET, "tone"),
            (1.36f32, light, ink::GOLD, "light"),
        ] {
            kit::gauge(s, x, 0.04, [g1, g0], v, col);
            s.tag([x, g0 + 0.04], name, col, Anchor::Middle);
            s.tag([x, g1 - 0.03], crate::short(v), ink::INK, Anchor::Middle);
        }
        s.tag([0.14, 0.8], "Tone pretraining", ink::COOL, Anchor::Start);
        RAIL.draw(s, self.pre as f64, 0.022, ink::COOL);
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(at).map(|(i, v)| (i, v.round()))
    }
    fn plot(&self) -> Plot {
        let end = self.pre + 28;
        Plot {
            x: Axis::new("training", 0., end as f64).word("trials"),
            y: Axis::new(ROW, 0., 0.52).word("reward fraction"),
            series: vec![
                Series::measured("probe", Trace::Dots, self.history.clone(), ink::GOLD),
                Series::theory(
                    "paired pretraining",
                    Trace::Line,
                    (0..=end).map(|n| [n as f64, self.expected(n)]).collect(),
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.reset();
    }
    /// A view only, with no hand inside (`part_mut`): each trial sets the learning's rate and
    /// its reward itself, so an ingredient taken away inside it would be undone at once.
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("learning", &self.total)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.32, 0.49])]
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    built_from: &["learning"],
    params: PARAMS,
    switches: &[Switch::part("learned tone expectation", "learning", &[ROW]).after(6.)],
    poke: Some("Restart training"),
    ..Lens::new(
        "blocking",
        "Blocking a second cue",
        Level::Psychology,
        "7C",
        |seed| {
            let mut m = Blocking {
                total: Learning::new(seed),
                pre: 8,
                paired: true,
                trial: 0,
                light: 0.,
                clock: crate::Carry::default(),
                history: vec![],
            };
            m.reset();
            Box::new(m)
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_shines_only_once_compound_training_begins_and_the_rat_follows_the_total() {
        let mut m = Blocking {
            total: Learning::new(2),
            pre: 8,
            paired: true,
            trial: 0,
            light: 0.,
            clock: crate::Carry::default(),
            history: vec![],
        };
        m.reset();
        for _ in 0..120 {
            m.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let word = if m.trial > m.pre {
                "tone + light"
            } else {
                "tone"
            };
            assert!(stage.tags.iter().any(|t| t.text == word));
            let tone = (m.total.s.first() - m.light).clamp(0., 1.);
            assert!(stage.tags.iter().any(|t| t.text == crate::short(tone)));
        }
    }
    #[test]
    fn equal_cues_share_reward_without_pretraining() {
        let mut m = LENS.start(2);
        m.set(&[0.]);
        for _ in 0..360 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.observables()[0].value() - 0.5).abs() < 0.001);
    }
}
