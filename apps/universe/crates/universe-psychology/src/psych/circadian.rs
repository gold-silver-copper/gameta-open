use crate::kit;
use crate::math::Rotor;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
use std::collections::VecDeque;
use std::f64::consts::TAU;
const ROW: &str = "activity onsets";
const P: &[Param] = &[Param::new("internal period", 22., 26., 25.).of::<Hour>()];
const RAIL: kit::Rail = kit::Rail::new(0, [0.14, 1.46], 0.93, 0.87, (22., 26.));
struct Actogram {
    pacer: Rotor,
    period: f64,
    on: bool,
    hours: f64,
    active: bool,
    onsets: u64,
    bars: VecDeque<(f64, f64)>,
    /// Hours run in all, which turns the wheel.
    ran: f64,
}
impl Actogram {
    fn restart(&mut self) {
        self.pacer.reset();
        self.hours = 0.;
        self.active = false;
        self.onsets = 0;
        self.bars.clear();
        self.ran = 0.;
    }
    fn sample(&mut self, h: f64) {
        self.hours += h;
        if self.on {
            self.pacer
                .advance(crate::Dt::new(h / 24.).unwrap_or_default());
        }
        let active = self.on && self.pacer.tip()[1] > 0.;
        if active && !self.active {
            self.onsets += 1;
            self.bars.push_back((self.hours, self.hours));
            if self.bars.len() > 12 {
                self.bars.pop_front();
            }
        }
        if active && let Some(bar) = self.bars.back_mut() {
            self.ran += self.hours - bar.1;
            bar.1 = self.hours;
        }
        self.active = active;
    }
}
impl Model for Actogram {
    fn set(&mut self, v: &[f64]) {
        let p = value(v, P, 0);
        if p != self.period {
            self.period = p;
            self.pacer.frequency = 24. / p;
            self.restart();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.sample((dt.at_most(0.1) * 12.).s());
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new(ROW, self.onsets as f64)
                .word("bouts")
                .against(((self.hours / self.period + 0.75 - 1e-9).floor()).max(0.)),
            Observable::new("elapsed time", self.hours).of::<Hour>(),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The animal on its running wheel, kept in the dark: the wheel turns only while the
        // animal is active, through as much as it has run. Beside it, its activity record:
        // a row a day, a bar while it ran, each day under the one before.
        let (c, r) = ([0.22f32, 0.5f32], 0.17f32);
        // Turned clockwise on the stage (its angles counter-clockwise).
        let turn = -self.ran * 1.7;
        s.disc(c, r, kit::shade(ink::WALL, 0.3), 1., 0.);
        s.ring(c, r, 0.006, ink::MUTED, 1., 0.);
        s.ring(c, r * 0.93, 0.002, ink::MUTED, 0.6, 0.);
        for k in 0..16 {
            let a = turn + TAU * f64::from(k) / 16.;
            let rung = [kit::at_angle(c, r * 0.93, a), kit::at_angle(c, r, a)];
            s.line(rung[0], rung[1], 0.002, ink::MUTED, 0.8, 0.);
        }
        kit::spokes(s, c, r, turn, 4, ink::DIM);
        s.line([c[0], c[1]], [c[0] - 0.08, 0.9], 0.006, ink::DIM, 1., 0.);
        s.line([c[0], c[1]], [c[0] + 0.08, 0.9], 0.006, ink::DIM, 1., 0.);
        s.disc(c, 0.012, ink::MUTED, 1., 0.);
        // In the wheel: running at its foot, or curled asleep.
        kit::Rat {
            at: [c[0] + 0.05, c[1] + r * 0.9],
            size: 0.06,
            rear: 0.,
            asleep: !self.active,
        }
        .draw(s);
        s.tag(
            [c[0], 0.17],
            if self.active { "running" } else { "resting" },
            if self.active { ink::GOLD } else { ink::MUTED },
            Anchor::Middle,
        );
        let last = (self.hours / 24.).floor() as usize;
        let first = last.saturating_sub(7);
        let (x0, x1) = (0.48f32, 1.5f32);
        s.tag([x0, 0.07], "Activity record", ink::COOL, Anchor::Start);
        for i in 0..8 {
            let day = (first + i) as f64 * 24.;
            let y = 0.17 + i as f32 * 0.082;
            s.line([x0, y], [x1, y], 0.002, ink::DIM, 0.75, 0.);
            for &(a, b) in &self.bars {
                let start = (a - day).max(0.);
                let end = (b - day).min(24.);
                if end >= start {
                    s.line(
                        [x0 + (x1 - x0) * start as f32 / 24., y],
                        [x0 + (x1 - x0) * end as f32 / 24., y],
                        0.021,
                        ink::GOLD,
                        1.,
                        0.,
                    );
                }
            }
        }
        s.tag([x0, 0.82], "0 h", ink::DIM, Anchor::Start);
        s.tag([x1, 0.82], "24 h", ink::DIM, Anchor::End);
        RAIL.draw(s, self.period, 0.021, ink::COOL);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("onset", 1., self.onsets.max(12) as f64).word("bout"),
            y: Axis::new("local time", 0., 24.).of::<crate::units::Hour>(),
            series: vec![
                Series::measured(
                    "activity onset",
                    Trace::Dots,
                    self.bars
                        .iter()
                        .enumerate()
                        .map(|(i, b)| {
                            [
                                (self.onsets as usize - self.bars.len() + i + 1) as f64,
                                b.0 % 24.,
                            ]
                        })
                        .collect(),
                    ink::GOLD,
                ),
                Series::theory(
                    "internal period",
                    Trace::Dots,
                    (self.onsets.max(12) - 11..=self.onsets.max(12))
                        .map(|n| [n as f64, ((n as f64 - 0.75) * self.period) % 24.])
                        .collect(),
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("sine", &self.pacer)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([
            0.14 + 1.32 * (self.hours % 24.) as f32 / 24.,
            0.17 + 0.082 * ((self.hours / 24.).floor() as usize).min(7) as f32,
        ])]
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    built_from: &["sine"],
    params: P,
    switches: &[Switch::part("internal pacemaker", "sine", &[ROW])],
    poke: Some("Start record"),
    ..Lens::new(
        "circadian",
        "Free-running activity rhythm",
        Level::Psychology,
        "6B",
        |_| {
            Box::new(Actogram {
                pacer: Rotor::new(1., 24. / 25., -TAU / 4.),
                period: 25.,
                on: true,
                hours: 0.,
                active: false,
                onsets: 0,
                bars: VecDeque::new(),
                ran: 0.,
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_long_internal_day_delays_each_activity_band() {
        let mut m = LENS.start(0);
        for _ in 0..1000 {
            m.step(crate::dt!(1. / 60.));
        }
        let p = m.plot();
        let v = &p.series[0].points;
        assert!(v.len() >= 7);
        for pair in v.windows(2) {
            assert!((pair[1][1] - pair[0][1] - 1.).abs() < 0.21);
        }
    }
    #[test]
    fn the_wheel_turns_only_while_the_animal_runs_and_the_room_says_which() {
        let mut m = Actogram {
            pacer: Rotor::new(1., 24. / 25., -TAU / 4.),
            period: 25.,
            on: true,
            hours: 0.,
            active: false,
            onsets: 0,
            bars: VecDeque::new(),
            ran: 0.,
        };
        for _ in 0..2000 {
            let before = m.ran;
            m.step(crate::dt!(1. / 60.));
            if m.active {
                assert!(m.ran >= before);
            } else {
                assert_eq!(m.ran, before);
            }
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let word = if m.active { "running" } else { "resting" };
            assert!(stage.tags.iter().any(|t| t.text == word));
        }
        assert!(m.ran > 0.);
    }
}
