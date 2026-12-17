use crate::math::{Counts, Decays};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("days the news ran", 5., 365., 30.)
        .of::<Day>()
        .log(),
    Param::new("memory holds", 5., 400., 40.).of::<Day>().log(),
];
const ROW: &str = "judged share of the news cause";
const YEAR: f64 = 365.;
const EACH: f64 = 60.;
/// Clippings the memory board holds at most.
const BOARD: usize = 160;
// Two causes of the same number of cases each year: one reported only in the year's last
// days (a news run), one spread over the whole year. Each case heard of leaves a trace
// that fades by chance, across years; at each year's end the share of each cause is
// judged from the traces still kept. Older years scale both causes' kept traces by the
// same factor, so the judged share's law is that of one year.
struct Year {
    heard: [Counts; 2],
    traces: [Decays; 2],
    settings: [f64; 2],
    on: [bool; 2],
    day: f64,
    judged: Vec<f64>,
}
impl Year {
    fn new(seed: u64) -> Self {
        let mut m = Self {
            heard: [
                Counts::new(seed ^ 11, crate::rate!(EACH / 30.), crate::step!(1.), true),
                Counts::new(seed ^ 23, crate::rate!(EACH / YEAR), crate::step!(1.), true),
            ],
            traces: [
                Decays::new(seed ^ 37, 0, crate::rate!(1. / 40.)),
                Decays::new(seed ^ 41, 0, crate::rate!(1. / 40.)),
            ],
            settings: [30., 40.],
            on: [true; 2],
            day: 0.,
            judged: Vec::new(),
        };
        m.poke();
        m
    }
    // The expected traces kept of a cause heard at a steady rate over its last `w` days.
    fn kept_law(w: f64, hold: f64) -> f64 {
        EACH * hold / w * (1. - (-w / hold).exp())
    }
    fn law(&self) -> f64 {
        let [w, hold] = self.settings;
        let a = Self::kept_law(w, hold);
        a / (a + Self::kept_law(YEAR, hold))
    }
    /// The clippings on the memory board, as many of each cause as traces it keeps (at most
    /// `BOARD` in all, shared in proportion), each with its cause and place.
    fn clippings(&self, bx: f32, by: f32, bw: f32, bh: f32) -> Vec<(usize, [f32; 2])> {
        let kept = [self.traces[0].left(), self.traces[1].left()];
        let all = kept[0] + kept[1];
        let scale = if all > BOARD {
            BOARD as f64 / all as f64
        } else {
            1.
        };
        let shown = kept.map(|k| (k as f64 * scale).round() as usize);
        let (cols, rows) = (16usize, 10usize);
        (0..shown[0] + shown[1])
            .map(|k| {
                let cause = usize::from(k >= shown[0]);
                let slot = (k * 37) % (cols * rows);
                let (c, r) = ((slot % cols) as f32, (slot / cols) as f32);
                let jx = ((k * 13) % 5) as f32 * 0.003;
                let jy = ((k * 7) % 3) as f32 * 0.004;
                (
                    cause,
                    [
                        bx + 0.01 + c * (bw - 0.05) / cols as f32 + jx,
                        by + 0.01 + r * (bh - 0.04) / rows as f32 + jy,
                    ],
                )
            })
            .collect()
    }
    fn mean(&self) -> f64 {
        self.judged.iter().sum::<f64>() / self.judged.len().max(1) as f64
    }
    fn new_year(&mut self) {
        let [w, hold] = self.settings;
        self.heard[0].set_rate(crate::Rate::or_none(EACH / w));
        self.heard[1].set_rate(crate::rate!(EACH / YEAR));
        for (c, t) in self.heard.iter_mut().zip(self.traces.iter_mut()) {
            c.clear();
            let rate = crate::Rate::or_none(1. / hold);
            if t.rate != rate {
                t.rate = rate;
                t.restart(0);
            }
            // Ended traces are dropped so the list does not grow without end.
            t.compact(crate::Dt::ZERO);
        }
        self.day = 0.;
    }
    fn judge(&mut self) {
        let [a, b] = [self.traces[0].left(), self.traces[1].left()];
        if a + b > 0 {
            self.judged.push(a as f64 / (a + b) as f64);
        }
    }
    fn days(&mut self, mut left: crate::Dt) {
        while left.s() > 1e-9 {
            let h = left.at_most(0.5).at_most(YEAR - self.day);
            left -= h;
            let start = YEAR - self.settings[0];
            for (i, (c, t)) in self
                .heard
                .iter_mut()
                .zip(self.traces.iter_mut())
                .enumerate()
            {
                let open = i == 1 || self.day + h.s() > start;
                if open && self.on[0] {
                    c.step(h / 30.);
                }
                t.add(c.take_new());
                if self.on[1] {
                    t.advance(h);
                }
            }
            self.day += h.s();
            if self.day >= YEAR - 1e-9 {
                self.judge();
                self.new_year();
            }
        }
    }
}
impl Model for Year {
    fn set(&mut self, v: &[f64]) {
        let s = crate::kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.judged.clear();
        for t in &mut self.traces {
            t.restart(0);
        }
        self.new_year();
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
        self.days(dt.at_most(0.1) * 600.);
    }
    fn observables(&self) -> Vec<Observable> {
        let p = self.law();
        let n = self.judged.len();
        let row = Observable::new(ROW, self.mean()).word("share").against(p);
        // Each year's judgement is a share of about the traces kept; its spread over years.
        let kept = Self::kept_law(self.settings[0], self.settings[1])
            + Self::kept_law(YEAR, self.settings[1]);
        vec![
            if n > 0 {
                row.spread((p * (1. - p) / kept / n as f64).sqrt().max(1e-3))
            } else {
                // No year judged yet: no share measured.
                row.waiting()
            },
            Observable::new("true share of the news cause", 0.5).word("share"),
            Observable::new("years judged", n as f64).word("years"),
            Observable::new("day of the year", self.day).of::<Day>(),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("poisson", &self.heard[0]),
            ("poisson", &self.heard[1]),
            ("exponential", &self.traces[0]),
            ("exponential", &self.traces[1]),
        ]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![
            Some([0.3, 0.2]),
            Some([0.3, 0.42]),
            Some([0.95, 0.2]),
            Some([0.95, 0.42]),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The year as a calendar strip, twelve months, the news run's days shaded red at its
        // end and today marked; the cases each cause brings (the steady all year, the news only
        // in its run). Beside it, what memory holds now: a pinned clipping for every trace
        // still kept (in proportion, past a full board), red for the news cause, blue for the
        // steady one.
        let x = |d: f64| 0.1 + 0.62 * (d / YEAR) as f32;
        let start = YEAR - self.settings[0];
        s.tag([0.1, 0.1], "One year of cases", ink::MUTED, Anchor::Start);
        for m in 0..12 {
            let (a, b) = (x(m as f64 * YEAR / 12.), x((m + 1) as f64 * YEAR / 12.));
            s.rect(
                [a + 0.003, 0.15],
                [b - 0.003, 0.5],
                0.006,
                [0.88, 0.88, 0.85],
                0.9,
                0.,
            );
            s.rect(
                [a + 0.003, 0.15],
                [b - 0.003, 0.18],
                0.006,
                [0.55, 0.3, 0.3],
                0.9,
                0.,
            );
        }
        s.rect([x(start), 0.18], [x(YEAR), 0.5], 0.004, ink::HOT, 0.3, 0.);
        for (i, (label, color)) in [("News cause", ink::HOT), ("Steady cause", ink::COOL)]
            .into_iter()
            .enumerate()
        {
            let y = 0.27 + 0.14 * i as f32;
            let from = if i == 0 { start } else { 0. };
            s.line([x(from), y], [x(YEAR), y], 0.012, color, 0.8, 0.);
            s.tag([0.1 + 0.3 * i as f32, 0.57], label, color, Anchor::Start);
        }
        s.line(
            [x(self.day), 0.13],
            [x(self.day), 0.52],
            0.004,
            ink::INK,
            1.,
            0.3,
        );
        // The memory board.
        let (bx, by, bw, bh) = (0.8f32, 0.12f32, 0.66f32, 0.5f32);
        s.rect(
            [bx, by],
            [bx + bw, by + bh],
            0.01,
            [0.55, 0.4, 0.26],
            1.,
            0.,
        );
        s.tag([bx, 0.08], "Traces kept now", ink::MUTED, Anchor::Start);
        for (k, (cause, at)) in self.clippings(bx, by, bw, bh).into_iter().enumerate() {
            let col = if cause == 0 { ink::HOT } else { ink::COOL };
            let tilt = ((k * 37) % 7) as f32 * 0.002 - 0.006;
            s.rect(
                [at[0], at[1]],
                [at[0] + 0.034, at[1] + 0.026],
                0.002,
                [0.94, 0.93, 0.88],
                1.,
                0.,
            );
            s.line(
                [at[0] + 0.004, at[1] + 0.007 + tilt],
                [at[0] + 0.03, at[1] + 0.007 - tilt],
                0.003,
                col,
                1.,
                0.,
            );
            s.line(
                [at[0] + 0.004, at[1] + 0.016],
                [at[0] + 0.024, at[1] + 0.016],
                0.0015,
                [0.5, 0.5, 0.52],
                1.,
                0.,
            );
        }
        let base = 0.86;
        s.line([0.12, base], [1.42, base], 0.012, ink::WALL, 1., 0.);
        s.line(
            [0.12, base],
            [0.12 + 1.3 * self.mean() as f32, base],
            0.012,
            ink::HOT,
            1.,
            0.,
        );
        s.line(
            [0.77, base - 0.04],
            [0.77, base + 0.04],
            0.003,
            ink::INK,
            1.,
            0.,
        );
        s.tag(
            [0.12, base - 0.07],
            format!(
                "Judged share of the news cause {} (true 0.50)",
                crate::short(self.mean())
            ),
            ink::HOT,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let hold = self.settings[1];
        Plot {
            x: Axis::new("days the news ran", 5., 365.).of::<crate::units::Day>(),
            y: Axis::new(ROW, 0., 1.).word("share"),
            series: vec![
                Series::law("traces kept, by the exponential", 5., 365., 72, |w| {
                    let a = Self::kept_law(w, hold);
                    a / (a + Self::kept_law(YEAR, hold))
                }),
                Series::measured(
                    "judged",
                    Trace::Dots,
                    vec![[self.settings[0], self.mean()]],
                    ink::HOT,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["poisson", "exponential"],
    switches: &[
        Switch::part("cases heard by chance", "poisson", &[ROW]),
        Switch::part("traces fading", "exponential", &[ROW]),
    ],
    poke: Some("Judge again"),
    ..Lens::new(
        "availability",
        "Judging how common from what comes to mind",
        Level::Psychology,
        "6B",
        |seed| Box::new(Year::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_board_pins_a_clipping_for_each_trace_kept() {
        let mut m = Year::new(4);
        m.days(crate::dt!(300.));
        for _ in 0..30 {
            m.days(crate::dt!(3.));
            let pins = m.clippings(0., 0., 1., 1.);
            let kept = [m.traces[0].left(), m.traces[1].left()];
            if kept[0] + kept[1] <= BOARD {
                for (cause, &n) in kept.iter().enumerate() {
                    assert_eq!(pins.iter().filter(|p| p.0 == cause).count(), n);
                }
            }
            assert!(pins.len() <= BOARD + 1);
        }
    }
    fn years(m: &mut Year, n: usize) {
        for _ in 0..n {
            m.days(crate::dt!(YEAR));
        }
    }
    #[test]
    fn recent_news_inflates_judged_share_and_a_long_memory_or_a_year_long_run_removes_it() {
        let mut m = Year::new(3);
        // A year-long news run: both causes alike, judged at their true even share.
        m.set(&[365., 40.]);
        years(&mut m, 200);
        assert!((m.mean() - 0.5).abs() < 0.02, "{}", m.mean());
        // A long memory: the kept share follows the integral of fading over arrival days.
        m.set(&[30., 400.]);
        years(&mut m, 200);
        assert!(
            (m.mean() - m.law()).abs() < 0.03,
            "{} {}",
            m.mean(),
            m.law()
        );
        // A short memory and a month of news: the news cause far over its true half.
        m.set(&[30., 20.]);
        years(&mut m, 200);
        assert!(m.mean() > 0.85, "{}", m.mean());
    }
}
