use crate::math::share_below;
use crate::psych::{forgetting::Forgetting, signal_detection::Detection};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("days before the test", 0., 10., 3.).of::<Day>(),
    Param::new("memory holds", 0.5, 5., 1.5).of::<Day>(),
    Param::new("d′ of a kept trace", 0.5, 3., 2.),
    Param::new("criterion", 0., 2., 1.).word("noise SD"),
];
const ROW: &str = "old items called old";
const OLD: usize = 240;
const NEW: usize = 240;
/// Items of each kind drawn on the test sheets.
const SHOWN: usize = 48;
// A studied list fades item by item (the forgetting part, without reviews). At the test,
// old and new items are shown; an old item whose trace is kept gives the listener's
// signal response, an old item that is lost and every new item give its noise response.
struct Test {
    memory: Forgetting,
    sense: Detection,
    settings: [f64; 4],
    on: [bool; 2],
    said_old: [u64; 2],
    shown: [u64; 2],
    kept: u64,
    clock: crate::Carry,
    /// The latest session's first `SHOWN` old and new items: whether each old one's trace was
    /// kept, and whether each was called old.
    latest: Vec<(bool, bool)>,
}
impl Test {
    fn new(seed: u64) -> Self {
        let mut memory = Forgetting::new(seed);
        memory.reviews = false;
        let mut m = Self {
            memory,
            sense: Detection::new(seed ^ 0x51),
            settings: [3., 1.5, 2., 1.],
            on: [true; 2],
            said_old: [0; 2],
            shown: [0; 2],
            kept: 0,
            clock: crate::Carry::default(),
            latest: Vec::new(),
        };
        m.poke();
        m
    }
    fn rate(&self, i: usize) -> f64 {
        self.said_old.get(i).copied().unwrap_or(0) as f64
            / self.shown.get(i).copied().unwrap_or(0).max(1) as f64
    }
    fn recalled(&self) -> f64 {
        self.kept as f64 / self.shown[0].max(1) as f64
    }
    fn kept_law(&self) -> f64 {
        let [t, s, _, _] = self.settings;
        (-t / s).exp()
    }
    fn hit_law(&self, t: f64) -> f64 {
        let [_, s, d, c] = self.settings;
        let r = (-t / s).exp();
        r * share_below(d - c) + (1. - r) * share_below(-c)
    }
    // One response of the listener to a trace that is there or not.
    fn answer(&mut self, trace: bool) -> Option<bool> {
        if !self.on[1] {
            return None;
        }
        for _ in 0..64 {
            self.sense.trial();
            if let Some((present, x)) = self.sense.last
                && present == trace
            {
                return Some(x > self.sense.criterion);
            }
        }
        None
    }
    fn session(&mut self) {
        self.latest.clear();
        self.memory.again();
        if self.on[0] {
            self.memory
                .advance(crate::Dt::new(self.settings[0]).unwrap_or_default());
        }
        for i in 0..OLD {
            let trace = self.memory.items.is_left(i);
            self.kept += u64::from(trace);
            let yes = self.answer(trace) == Some(true);
            if i < SHOWN {
                self.latest.push((trace, yes));
            }
            self.said_old[0] += u64::from(yes);
            self.shown[0] += 1;
        }
        for j in 0..NEW {
            let yes = self.answer(false) == Some(true);
            if j < SHOWN {
                self.latest.push((false, yes));
            }
            self.said_old[1] += u64::from(yes);
            self.shown[1] += 1;
        }
    }
}
impl Model for Test {
    fn set(&mut self, v: &[f64]) {
        let s = crate::kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        let [_, s, d, c] = self.settings;
        self.memory.strength = s;
        self.memory.again();
        self.sense.d = d;
        self.sense.criterion = c;
        self.sense.clear();
        self.said_old = [0; 2];
        self.shown = [0; 2];
        self.kept = 0;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if let Some(s) = self.on.get_mut(i)
            && *s != on
        {
            *s = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(3.)) {
            self.session();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let p = self.hit_law(self.settings[0]);
        let n = self.shown[0].max(1) as f64;
        // None of a kind among the items of its kind shown yet, within chance: none measured.
        let shown = |i: usize| self.shown.get(i).copied().unwrap_or(0) as f64;
        let said = |i: usize| self.said_old.get(i).copied().unwrap_or(0) as f64;
        let alarm = share_below(-self.settings[3]);
        let (kept, law) = (self.kept as f64, self.kept_law());
        vec![
            Observable::new(ROW, self.rate(0))
                .word("share")
                .against(p)
                .spread((p * (1. - p) / n).sqrt().max(1e-3))
                .waiting_if(crate::none_yet(said(0), p, shown(0))),
            Observable::share("new items called old", "share", said(1), shown(1), alarm),
            Observable::share("old items still recalled", "share", kept, shown(0), law),
            Observable::new("old items shown", self.shown[0] as f64).word("items"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("forgetting", &self.memory),
            ("signal-detection", &self.sense),
        ]
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        match at {
            0 => Some(&mut self.memory),
            1 => Some(&mut self.sense),
            _ => None,
        }
    }
    /// The parts' ingredients only: their sliders are this lens's.
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < 2).then_some(crate::Hand::Switch)
    }
    fn changed_inside(&mut self, _: usize, _: &[usize], _: crate::Change<'_>) {
        self.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.35]), Some([1.15, 0.45])]
    }
    fn draw(&self, s: &mut Stage) {
        s.tag(
            [0.1, 0.08],
            format!("Studied items, {} days on", crate::short(self.settings[0])),
            ink::COOL,
            Anchor::Start,
        );
        // The latest test's sheets: studied items and new ones, a card each. A studied card
        // still written on where its trace is kept, blank where it is lost; a gold stamp on each
        // card the listener called old.
        for (k, label) in ["studied", "new"].into_iter().enumerate() {
            let x0 = 0.08 + 0.38 * k as f32;
            s.rect(
                [x0, 0.15],
                [x0 + 0.35, 0.68],
                0.01,
                [0.2, 0.2, 0.25],
                1.,
                0.,
            );
            s.tag([x0 + 0.175, 0.73], label, ink::MUTED, Anchor::Middle);
            for (i, &(trace, yes)) in self.latest.iter().skip(k * SHOWN).take(SHOWN).enumerate() {
                let (col, row) = ((i % 6) as f32, (i / 6) as f32);
                let at = [x0 + 0.03 + 0.055 * col, 0.18 + 0.061 * row];
                s.rect(
                    [at[0], at[1]],
                    [at[0] + 0.045, at[1] + 0.05],
                    0.004,
                    [0.93, 0.93, 0.89],
                    1.,
                    0.,
                );
                if k == 0 && trace {
                    for l in 0..2 {
                        let y = at[1] + 0.016 + 0.014 * l as f32;
                        s.line(
                            [at[0] + 0.007, y],
                            [at[0] + 0.038, y],
                            0.002,
                            ink::PINK,
                            1.,
                            0.,
                        );
                    }
                }
                if yes {
                    s.ring(
                        [at[0] + 0.033, at[1] + 0.037],
                        0.011,
                        0.003,
                        ink::GOLD,
                        1.,
                        0.3,
                    );
                }
            }
        }
        let base = 0.7;
        for (k, (label, v, color)) in [
            ("Old: said old", self.rate(0), ink::GOLD),
            ("Old: recalled", self.recalled(), ink::PINK),
            ("New: said old", self.rate(1), ink::COOL),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 0.98 + 0.22 * k as f32;
            crate::kit::gauge(s, x, 0.05, [base - 0.5, base], v as f32, color);
            s.tag([x, base + 0.05], crate::short(v), color, Anchor::Middle);
            s.tag([x, base + 0.11], label, ink::MUTED, Anchor::Middle);
        }
        s.tag([0.08, 0.8], "written: trace kept", ink::PINK, Anchor::Start);
        s.tag([0.46, 0.8], "gold: called old", ink::GOLD, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let [_, s, _, _] = self.settings;
        let me = |t: f64| self.hit_law(t);
        Plot {
            x: Axis::new("days before the test", 0., 10.).of::<crate::units::Day>(),
            y: Axis::new("share", 0., 1.).word("share"),
            series: vec![
                Series::law("called old: kept or a noise yes", 0., 10., 100, me),
                Series::law("recalled: kept traces", 0., 10., 100, |t| (-t / s).exp())
                    .tinted(ink::PINK),
                Series::measured(
                    "old items called old",
                    Trace::Dots,
                    vec![[self.settings[0], self.rate(0)]],
                    ink::GOLD,
                ),
                Series::measured(
                    "recalled",
                    Trace::Dots,
                    vec![[self.settings[0], self.recalled()]],
                    ink::PINK,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["forgetting", "signal-detection"],
    switches: &[
        Switch::part("traces fading", "forgetting", &[ROW]),
        Switch::part("noisy old-new judgement", "signal-detection", &[ROW]),
    ],
    poke: Some("Test again"),
    ..Lens::new(
        "recognition",
        "Recognising old items after a delay",
        Level::Psychology,
        "6B",
        |seed| Box::new(Test::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    /// Its forgetting and its listener each take an ingredient away inside it, the very parts
    /// it runs.
    #[test]
    fn every_part_is_reached_inside_it() {
        let mut t = Test::new(3);
        let off = |index| crate::Change::Switch { index, on: false };
        assert!(crate::change_inside(&mut t, &[0], off(1)));
        assert!(crate::change_inside(&mut t, &[1], off(0)));
        assert!(!t.memory.fading && !t.sense.noisy);
    }
    #[test]
    fn the_sheets_stamp_every_item_called_old_and_write_every_kept_trace() {
        let mut m = Test::new(6);
        sessions(&mut m, 2);
        assert_eq!(m.latest.len(), 2 * SHOWN);
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let stamps = stage
            .sprites
            .iter()
            .filter(|p| p.shape == crate::Shape::Ring && p.color == ink::GOLD)
            .count();
        assert_eq!(stamps, m.latest.iter().filter(|a| a.1).count());
        let lines = stage
            .sprites
            .iter()
            .filter(|p| p.shape == crate::Shape::Line && p.color == ink::PINK)
            .count();
        let kept = m.latest.iter().take(SHOWN).filter(|a| a.0).count();
        assert_eq!(lines, 2 * kept);
        for (i, &(trace, _)) in m.latest.iter().take(SHOWN).enumerate() {
            assert_eq!(trace, m.memory.items.is_left(i));
        }
    }
    fn sessions(m: &mut Test, n: usize) {
        for _ in 0..n {
            m.session();
        }
    }
    #[test]
    fn recognition_falls_from_the_sense_alone_to_chance_and_stays_above_recall() {
        let mut m = Test::new(13);
        // No delay: every trace kept, so old items are called old at the sense's hit rate.
        m.set(&[0., 1.5, 2., 1.]);
        sessions(&mut m, 40);
        assert!((m.rate(0) - share_below(1.)).abs() < 0.015, "{}", m.rate(0));
        // Long delay: nothing kept, old items are called old as often as new ones.
        m.set(&[10., 0.5, 2., 1.]);
        sessions(&mut m, 40);
        assert!((m.rate(0) - m.rate(1)).abs() < 0.015);
        // In between, recognition exceeds recall by the noise yeses on lost items.
        m.set(&[2., 1.5, 2., 1.]);
        sessions(&mut m, 40);
        assert!(m.rate(0) > m.recalled() + 0.05);
    }
}
