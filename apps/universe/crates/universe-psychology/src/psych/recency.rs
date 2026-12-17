use crate::math::Decays;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("filled delay before recall", 0., 30., 2.).of::<Second>(),
    Param::new("trace half-life", 2., 12., 5.).of::<Second>(),
];
const ROW: &str = "last item over middle item";
const ITEMS: usize = 12;
const MIDDLE: usize = 6;
const GAP: f64 = 2.;
const PEOPLE: usize = 30;
// A list shown one item every two seconds to a group of learners. Each item's trace fades
// by chance from when it was shown; recall is tested after the last item and a filled
// delay. Nothing here rehearses early items, so the model holds no primacy.
struct List {
    traces: [Decays; ITEMS],
    recalled: [u64; ITEMS],
    lists: u64,
    settings: [f64; 2],
    on: bool,
    clock: crate::Carry,
}
impl List {
    fn new(seed: u64) -> Self {
        Self {
            traces: std::array::from_fn(|i| {
                Decays::new(
                    seed ^ (i as u64 * 7919 + 1),
                    PEOPLE,
                    crate::Rate::or_none(std::f64::consts::LN_2 / 5.),
                )
            }),
            recalled: [0; ITEMS],
            lists: 0,
            settings: [2., 5.],
            on: true,
            clock: crate::Carry::default(),
        }
    }
    fn rate(&self) -> f64 {
        std::f64::consts::LN_2 / self.settings[1]
    }
    fn age(&self, i: usize) -> f64 {
        (ITEMS - 1 - i) as f64 * GAP + self.settings[0]
    }
    fn share(&self, i: usize) -> f64 {
        self.recalled.get(i).copied().unwrap_or(0) as f64
            / (self.lists * PEOPLE as u64).max(1) as f64
    }
    fn advantage(&self) -> f64 {
        self.share(ITEMS - 1) - self.share(MIDDLE - 1)
    }
    // The fraction of traces that survive a given age, from the half-life alone.
    fn law(&self, age: f64) -> f64 {
        0.5f64.powf(age / self.settings[1])
    }
    fn trial(&mut self) {
        let rate = crate::Rate::or_none(self.rate());
        let ages: Vec<f64> = (0..ITEMS).map(|i| self.age(i)).collect();
        for ((t, n), age) in self.traces.iter_mut().zip(&mut self.recalled).zip(ages) {
            t.rate = rate;
            t.fresh();
            if self.on {
                t.advance(crate::Dt::new(age).unwrap_or_default());
            }
            *n += t.left() as u64;
        }
        self.lists += 1;
    }
}
impl Model for List {
    fn set(&mut self, v: &[f64]) {
        let s = crate::kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        self.recalled = [0; ITEMS];
        self.lists = 0;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(6.)) {
            self.trial();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let predicted = self.law(self.age(ITEMS - 1)) - self.law(self.age(MIDDLE - 1));
        let n = (self.lists * PEOPLE as u64).max(1) as f64;
        let var = |p: f64| p * (1. - p) / n;
        let (a, b) = (
            self.law(self.age(ITEMS - 1)),
            self.law(self.age(MIDDLE - 1)),
        );
        let row = Observable::new(ROW, self.advantage())
            .word("share")
            .against(predicted)
            .spread((var(a) + var(b)).sqrt().max(1e-3));
        // Neither item recalled yet, within chance: no gap measured.
        let recalled = self.recalled.get(ITEMS - 1).copied().unwrap_or(0)
            + self.recalled.get(MIDDLE - 1).copied().unwrap_or(0);
        let lists = (self.lists * PEOPLE as u64) as f64;
        vec![
            row.waiting_if(crate::none_yet(
                recalled as f64,
                1. - (1. - a) * (1. - b),
                lists,
            )),
            Observable::new("last item recalled", self.share(ITEMS - 1)).word("share"),
            Observable::new("first item recalled", self.share(0)).word("share"),
            Observable::new("lists tested", self.lists as f64).word("lists"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.traces
            .iter()
            .map(|t| ("exponential", t as &dyn Model))
            .collect()
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        (0..ITEMS)
            .map(|i| Some([0.2 + 0.105 * i as f32, 0.5]))
            .collect()
    }
    fn draw(&self, s: &mut Stage) {
        // The list on its time line: a card for each item where it was shown, one every two
        // seconds, then the filled delay, then the recall test. Above each card, the share of
        // learners who recalled it (gold, with the half-life's share as a white tick): the
        // nearer the test, the more recalled.
        s.tag(
            [0.12, 0.08],
            format!("Recall of each list position, {} learners", PEOPLE),
            ink::COOL,
            Anchor::Start,
        );
        let delay = self.settings[0];
        let span = (ITEMS - 1) as f64 * GAP + delay + 3.;
        let (x0, x1) = (0.14f32, 1.44f32);
        let at = |t: f64| x0 + (x1 - x0) * (t / span) as f32;
        let w = ((x1 - x0) * (GAP / span) as f32 * 0.42).min(0.045);
        let (line, top) = (0.74f32, 0.22f32);
        s.line([x0, line], [x1, line], 0.004, ink::WALL, 1., 0.);
        for i in 0..ITEMS {
            let x = at(i as f64 * GAP);
            let share = self.share(i) as f32;
            s.rect(
                [x - w, line - 0.13],
                [x + w, line - 0.01],
                0.006,
                [0.92, 0.92, 0.88],
                1.,
                0.,
            );
            s.tag(
                [x, line - 0.07],
                format!("{}", i + 1),
                [0.2, 0.2, 0.25],
                Anchor::Middle,
            );
            let base = line - 0.16;
            let h = (base - top) * share;
            s.rect(
                [x - w * 0.6, base - (base - top)],
                [x + w * 0.6, base],
                0.004,
                ink::WALL,
                0.5,
                0.,
            );
            s.rect(
                [x - w * 0.6, base - h],
                [x + w * 0.6, base],
                0.004,
                ink::GOLD,
                1.,
                0.2,
            );
            let law = base - (base - top) * self.law(self.age(i)) as f32;
            s.line(
                [x - w * 0.7, law],
                [x + w * 0.7, law],
                0.004,
                ink::INK,
                1.,
                0.,
            );
        }
        let last = at((ITEMS - 1) as f64 * GAP);
        let test = at((ITEMS - 1) as f64 * GAP + delay);
        s.line(
            [last, line + 0.05],
            [test, line + 0.05],
            0.003,
            ink::VIOLET,
            1.,
            0.,
        );
        s.tag(
            [(last + test) / 2., line + 0.1],
            format!("filled delay {delay} s", delay = crate::short(delay)),
            ink::VIOLET,
            Anchor::Middle,
        );
        s.disc([test, line], 0.022, ink::HOT, 1., 0.6);
        s.tag([test, line - 0.05], "recall", ink::HOT, Anchor::Middle);
        s.tag(
            [x0, line + 0.1],
            "shown every 2 s",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("position in list", 0.5, ITEMS as f64 + 0.5),
            y: Axis::new("recalled", 0., 1.).word("share"),
            series: vec![
                Series::theory(
                    "half-life from showing",
                    Trace::Line,
                    (0..ITEMS)
                        .map(|i| [(i + 1) as f64, self.law(self.age(i))])
                        .collect(),
                ),
                Series::measured(
                    "recalled",
                    Trace::Dots,
                    (0..ITEMS)
                        .map(|i| [(i + 1) as f64, self.share(i)])
                        .collect(),
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["exponential"],
    switches: &[Switch::part("traces fading", "exponential", &[ROW])],
    poke: Some("Test again"),
    ..Lens::new(
        "recency",
        "Recency in recalling a list",
        Level::Psychology,
        "6B",
        |seed| Box::new(List::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_cards_gold_bar_is_its_recalled_share() {
        let mut m = List::new(2);
        run(&mut m, 7);
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let bars: Vec<f32> = stage
            .sprites
            .iter()
            .filter(|p| p.shape == crate::Shape::Box && p.color == ink::GOLD)
            .map(|p| p.b[1] - p.a[1])
            .collect();
        assert_eq!(bars.len(), ITEMS);
        let full = 0.74 - 0.16 - 0.22;
        for (i, h) in bars.iter().enumerate() {
            assert!((h - full * m.share(i) as f32).abs() < 1e-5);
        }
    }
    fn run(m: &mut List, lists: usize) {
        for _ in 0..lists {
            m.trial();
        }
    }
    #[test]
    fn immediate_recall_favours_the_end_and_a_long_filled_delay_erases_it() {
        let mut m = List::new(5);
        m.set(&[0., 5.]);
        run(&mut m, 300);
        // At no delay the last item is tested the moment it is shown.
        assert!(m.share(ITEMS - 1) > 0.999);
        // Each item ages one gap more than the next: one half-life every 2.5 items.
        let ratio = m.share(ITEMS - 2) / m.share(ITEMS - 1);
        assert!((ratio - 0.5f64.powf(0.4)).abs() < 0.03, "{ratio}");
        // A delay of six half-lives leaves under 2% of any trace.
        m.set(&[30., 5.]);
        run(&mut m, 300);
        assert!(m.advantage().abs() < 0.03, "{}", m.advantage());
    }
}
