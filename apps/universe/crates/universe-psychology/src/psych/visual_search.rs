use crate::math::share_below;
use crate::psych::signal_detection::Detection;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink, value,
};

// A serial observer stops at the first item called a target. The detector supplies
// balanced signal/noise trials; only a trial of the fixated item's class is used.
struct Search {
    reader: Detection,
    dice: Dice,
    n: usize,
    target: usize,
    at: usize,
    selected: Option<usize>,
    done: bool,
    on: bool,
    trials: usize,
    correct: usize,
    clock: crate::Carry,
}
const PARAMS: &[Param] = &[
    Param::new("display size", 2., 16., 8.)
        .word("items")
        .whole(),
    Param::new("criterion", 0., 2.5, 1.2).word("noise SD"),
];
const ROW: &str = "target located";
impl Search {
    fn begin(&mut self) {
        self.target = self.dice.below(self.n);
        self.at = 0;
        self.done = false;
        self.selected = None;
    }
    fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.trials = 0;
        self.correct = 0;
        self.begin();
    }
    fn once(&mut self) {
        if self.done {
            self.begin();
        }
        let present = self.at == self.target;
        self.reader.trial();
        let Some((signal, x)) = self.reader.last else {
            return;
        };
        if signal != present {
            return;
        }
        let yes = if self.on {
            x > self.reader.criterion
        } else {
            self.dice.chance(0.5)
        };
        if yes {
            self.selected = Some(self.at);
        }
        if yes || self.at + 1 >= self.n {
            self.done = true;
            self.trials += 1;
            self.correct += usize::from(yes && present);
        } else {
            self.at += 1;
        }
    }
    fn expected(&self, n: usize) -> f64 {
        let c = self.reader.criterion;
        share_below(self.reader.d - c) * (0..n).map(|k| share_below(c).powi(k as i32)).sum::<f64>()
            / n as f64
    }
    fn rate(&self) -> f64 {
        self.correct as f64 / self.trials.max(1) as f64
    }
    /// Where item `i` stands on the screen: scattered, as a search display is (a cell of a
    /// 6 by 4 field for each, chosen by a fixed stride, and a fixed offset in its cell).
    fn place(i: usize) -> [f32; 2] {
        let cell = (i * 7 + 3) % 24;
        let (col, row) = ((cell % 6) as f32, (cell / 6) as f32);
        let jx = ((i * 37 + 11) % 17) as f32 / 17. - 0.5;
        let jy = ((i * 53 + 5) % 13) as f32 / 13. - 0.5;
        [0.2 + 0.172 * col + 0.07 * jx, 0.22 + 0.17 * row + 0.06 * jy]
    }
}
/// The slider drawn under the picture.
const RAIL: crate::kit::Rail = crate::kit::Rail::new(0, [0.12, 1.48], 0.93, 0.85, (2., 16.));

impl Model for Search {
    fn set(&mut self, v: &[f64]) {
        let n = value(v, PARAMS, 0) as usize;
        let c = value(v, PARAMS, 1);
        if (self.n, self.reader.criterion) != (n, c) {
            self.n = n;
            self.reader.set(&[2., c]);
            self.clear();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(240.)) {
            self.once();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (correct, trials) = (self.correct as f64, self.trials as f64);
        vec![
            // No target located yet, within chance: none measured.
            Observable::share(ROW, "share", correct, trials, self.expected(self.n)),
            Observable::new("displays searched", self.trials as f64).word("displays"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The display on its screen, the bars scattered over it, one tilted; the observer's
        // gaze goes item by item in the order it searches, a fixation ring on the item it looks
        // at now (green once it has called that one the target); the displays so far beside.
        let (min, max) = ([0.1f32, 0.12f32], [1.16f32, 0.82f32]);
        s.rect(
            [min[0] - 0.02, min[1] - 0.02],
            [max[0] + 0.02, max[1] + 0.02],
            0.02,
            [0.2, 0.21, 0.24],
            1.,
            0.,
        );
        s.rect(min, max, 0.01, [0.86, 0.87, 0.85], 1., 0.);
        s.rect(
            [0.57, max[1] + 0.02],
            [0.69, max[1] + 0.07],
            0.004,
            [0.2, 0.21, 0.24],
            1.,
            0.,
        );
        s.tag(
            [min[0], 0.07],
            "Find the tilted bar",
            ink::COOL,
            Anchor::Start,
        );
        let ink_bar = [0.12, 0.14, 0.2];
        for i in 0..self.n {
            let [x, y] = Self::place(i);
            let dx = if i == self.target { 0.022 } else { 0. };
            s.line(
                [x - dx, y + 0.04],
                [x + dx, y - 0.04],
                0.007,
                ink_bar,
                1.,
                0.,
            );
        }
        let gaze: Vec<[f32; 2]> = (0..=self.at.min(self.n.saturating_sub(1)))
            .map(Self::place)
            .collect();
        if gaze.len() > 1 {
            s.path(&gaze, 0.003, ink::VIOLET, 0.8, 0.2);
        }
        for p in gaze.iter().take(gaze.len().saturating_sub(1)) {
            s.disc(*p, 0.012, ink::VIOLET, 0.8, 0.);
        }
        if let Some(&p) = gaze.last() {
            let found = self.selected == Some(self.at);
            s.ring(
                p,
                0.06,
                0.005,
                if found { ink::GREEN } else { ink::GOLD },
                1.,
                0.5,
            );
        }
        let x = 1.24;
        s.tag([x, 0.2], "displays", ink::MUTED, Anchor::Start);
        s.tag(
            [x, 0.27],
            format!("{}", self.trials),
            ink::INK,
            Anchor::Start,
        );
        s.tag([x, 0.38], "target found", ink::GREEN, Anchor::Start);
        s.tag(
            [x, 0.45],
            format!("{}", self.correct),
            ink::GREEN,
            Anchor::Start,
        );
        RAIL.draw(s, self.n as f64, 0.019, ink::COOL);
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(at).map(|(i, v)| (i, v.round()))
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("display size", 2., 16.).word("items"),
            y: Axis::new(ROW, 0., 1.).word("share"),
            series: vec![
                Series::theory(
                    "serial search",
                    Trace::Line,
                    (2..=16).map(|n| [n as f64, self.expected(n)]).collect(),
                ),
                Series::measured(
                    "displays",
                    Trace::Dots,
                    vec![[self.n as f64, self.rate()]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("signal-detection", &self.reader)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some(Self::place(self.at))]
    }
    fn poke(&mut self) {
        self.clear();
    }
}
pub const LENS: Lens = Lens {
    scale: Some(-1),
    built_from: &["signal-detection"],
    params: PARAMS,
    switches: &[Switch::part(
        "item discrimination",
        "signal-detection",
        &[ROW],
    )],
    poke: Some("Fresh displays"),
    ..Lens::new(
        "visual-search",
        "Serial search for a tilted bar",
        Level::Psychology,
        "6B",
        |seed| {
            Box::new(Search {
                reader: Detection::new(seed),
                dice: Dice::new(seed ^ 701),
                n: 2,
                target: 0,
                at: 0,
                selected: None,
                done: false,
                on: true,
                trials: 0,
                correct: 0,
                clock: crate::Carry::default(),
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Search {
            reader: Detection::new(1),
            dice: Dice::new(701),
            n: 2,
            target: 0,
            at: 0,
            selected: None,
            done: false,
            on: true,
            trials: 0,
            correct: 0,
            clock: crate::Carry::default(),
        };
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }
    #[test]
    fn the_gaze_has_visited_the_items_before_the_one_it_looks_at() {
        let mut m = Search {
            reader: Detection::new(4),
            dice: Dice::new(5),
            n: 2,
            target: 0,
            at: 0,
            selected: None,
            done: false,
            on: true,
            trials: 0,
            correct: 0,
            clock: crate::Carry::default(),
        };
        m.set(&[16., 1.2]);
        let places: Vec<[f32; 2]> = (0..16).map(Search::place).collect();
        for (i, a) in places.iter().enumerate() {
            for b in places.iter().skip(i + 1) {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 0.08);
            }
        }
        for _ in 0..120 {
            m.step(crate::dt!(1. / 240.));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let visited = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Disc && p.color == ink::VIOLET)
                .count();
            assert_eq!(visited, m.at);
            let ring = stage
                .sprites
                .iter()
                .find(|p| p.shape == crate::Shape::Ring)
                .map(|p| p.color);
            let found = m.selected == Some(m.at);
            assert_eq!(ring, Some(if found { ink::GREEN } else { ink::GOLD }));
        }
    }
    #[test]
    fn a_target_must_survive_every_preceding_false_alarm() {
        let mut m = LENS.start(37);
        m.set(&[16., 1.]);
        for _ in 0..12000 {
            m.step(crate::dt!(1. / 60.));
        }
        // Sum over the uniform rank of the target: each earlier item must be rejected.
        let reject = share_below(1.);
        let correct = share_below(1.) * (1. - reject.powi(16)) / (16. * (1. - reject));
        assert!((m.observables()[0].value() - correct).abs() < 0.025);
        m.switch(0, false);
        for _ in 0..12000 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.observables()[0].value() - 1. / 16.).abs() < 0.012);
    }
}
