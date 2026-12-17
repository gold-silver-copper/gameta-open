use crate::kit;
use crate::math::{Method, Rotor, Stepper};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("circadian swing of the thresholds", 0.1, 0.2, 0.12).word("pressure"),
    Param::new("pressure rise time while awake", 15., 21., 18.2).of::<Hour>(),
];
const ROW: &str = "sleep-wake cycle";
const FALL: f64 = 4.2;
const UPPER: f64 = 0.6;
const LOWER: f64 = 0.17;
// Sleep pressure rises toward 1 while awake and falls toward 0 asleep (small steps); sleep
// starts when it reaches an upper threshold and ends at a lower one. The circadian clock
// (a sine of one cycle a day) moves both thresholds together.
struct Sleeper {
    clock: Rotor,
    pressure: Stepper,
    awake: bool,
    settings: [f64; 2],
    on: bool,
    hours: f64,
    onsets: crate::Tape<f64>,
    wakes: u32,
    tape: crate::Tape<[f64; 3]>,
}
impl Sleeper {
    fn new(_seed: u64) -> Self {
        let mut m = Self {
            clock: Rotor::new(0.12, 1., 0.),
            pressure: Stepper::new(vec![0.3], crate::step!(0.02), Method::Euler),
            awake: true,
            settings: [0.12, 18.2],
            on: true,
            hours: 0.,
            onsets: crate::Tape::new(8),
            wakes: 0,
            tape: crate::Tape::new(290),
        };
        m.poke();
        m
    }
    fn swing(&self) -> f64 {
        if self.on { self.clock.tip()[1] } else { 0. }
    }
    // With no clock the cycle is two exponential legs between fixed thresholds.
    fn free_period(&self) -> f64 {
        let rise = self.settings[1];
        rise * ((1. - LOWER) / (1. - UPPER)).ln() + FALL * (UPPER / LOWER).ln()
    }
    fn cycle(&self) -> f64 {
        // The first wakings settle from the start; the last eight are timed.
        match (self.onsets.first(), self.onsets.last()) {
            (Some(a), Some(b)) if self.onsets.len() > 1 => (b - a) / (self.onsets.len() - 1) as f64,
            _ => 0.,
        }
    }
    fn hours(&mut self, mut left: f64) {
        let rise = self.settings[1];
        while left > 1e-9 {
            let h = self.pressure.h.s();
            left -= h;
            self.hours += h;
            self.clock
                .advance(crate::Dt::new(h / 24.).unwrap_or_default());
            let awake = self.awake;
            self.pressure.once(&|_, y, d| {
                if let (Some(d), Some(s)) = (d.first_mut(), y.first()) {
                    *d = if awake { (1. - s) / rise } else { -s / FALL };
                }
            });
            let (s, c) = (self.pressure.first(), self.swing());
            if self.awake && s >= UPPER + c {
                self.awake = false;
            } else if !self.awake && s <= LOWER + c {
                self.awake = true;
                self.wakes += 1;
                if self.wakes > 3 {
                    self.onsets.push(self.hours);
                }
            }
            if self.tape.last().is_none_or(|p| self.hours - p[0] >= 0.25) {
                self.tape.push([self.hours, s, c]);
            }
        }
    }
}
impl Sleeper {
    /// The sleeper now: in bed asleep or up beside it; the circadian clock as a dial a day
    /// round; the pressure in a gauge between its two thresholds, which the clock moves.
    fn draw_room(&self, s: &mut Stage) {
        let wood = [0.55, 0.38, 0.25];
        // The bed.
        s.rect(
            [0.08, 0.3],
            [0.52, 0.36],
            0.01,
            kit::shade(wood, 0.3),
            1.,
            0.,
        );
        s.rect(
            [0.08, 0.22],
            [0.11, 0.42],
            0.01,
            kit::shade(wood, 0.4),
            1.,
            0.,
        );
        s.rect(
            [0.49, 0.26],
            [0.52, 0.42],
            0.01,
            kit::shade(wood, 0.4),
            1.,
            0.,
        );
        s.rect([0.11, 0.27], [0.49, 0.31], 0.012, [0.85, 0.85, 0.9], 1., 0.);
        s.rect([0.12, 0.25], [0.2, 0.29], 0.015, [0.95, 0.95, 0.97], 1., 0.);
        let skin = [0.85, 0.68, 0.55];
        if self.awake {
            kit::Figure::new([0.62, 0.42], 0.3, ink::GOLD).draw(s);
            s.rect(
                [0.2, 0.26],
                [0.49, 0.29],
                0.012,
                kit::shade(ink::COOL, 0.3),
                1.,
                0.,
            );
        } else {
            // Lying under the blanket, head on the pillow.
            s.disc([0.17, 0.245], 0.03, skin, 1., 0.);
            s.rect(
                [0.19, 0.22],
                [0.48, 0.29],
                0.03,
                kit::shade(ink::COOL, 0.25),
                1.,
                0.,
            );
            s.rect(
                [0.2, 0.225],
                [0.47, 0.25],
                0.02,
                kit::light(ink::COOL, 0.1),
                0.5,
                0.,
            );
        }
        s.tag(
            [0.3, 0.47],
            if self.awake { "awake" } else { "asleep" },
            if self.awake { ink::GOLD } else { ink::VIOLET },
            Anchor::Middle,
        );
        // The clock: a dial a day round, its hand at the clock's angle.
        let (c, r) = ([0.9f32, 0.27f32], 0.15f32);
        s.disc(c, r, kit::shade(ink::WALL, 0.2), 1., 0.);
        s.ring(c, r, 0.004, ink::MUTED, 1., 0.);
        for k in 0..24 {
            let a = std::f32::consts::TAU * k as f32 / 24.;
            let (inner, w) = if k % 6 == 0 {
                (0.8, 0.003)
            } else {
                (0.88, 0.0015)
            };
            s.line(
                [c[0] + r * inner * a.cos(), c[1] - r * inner * a.sin()],
                [c[0] + r * 0.96 * a.cos(), c[1] - r * 0.96 * a.sin()],
                w,
                ink::INK,
                0.8,
                0.,
            );
        }
        let a = self.clock.angle() as f32;
        let tip = [c[0] + r * 0.85 * a.cos(), c[1] - r * 0.85 * a.sin()];
        s.line(c, tip, 0.005, ink::GOLD, 1., 0.5);
        s.disc(c, 0.012, ink::GOLD, 1., 0.);
        s.tag(
            [c[0], c[1] + r + 0.05],
            "circadian clock",
            ink::MUTED,
            Anchor::Middle,
        );
        // The pressure gauge with the two thresholds where the clock has moved them.
        let (gx, g0, g1) = (1.3f32, 0.44f32, 0.1f32);
        let y = |v: f64| g0 - (g0 - g1) * v.clamp(0., 1.) as f32;
        let p = self.pressure.first();
        let cl = self.swing();
        s.rect([gx - 0.05, g1], [gx + 0.05, g0], 0.02, ink::WALL, 0.7, 0.);
        s.rect(
            [gx - 0.045, y(p)],
            [gx + 0.045, g0 - 0.004],
            0.018,
            ink::GOLD,
            0.9,
            0.4,
        );
        for (v, col, name) in [
            (UPPER + cl, ink::HOT, "sleep"),
            (LOWER + cl, ink::COOL, "wake"),
        ] {
            s.line([gx - 0.08, y(v)], [gx + 0.08, y(v)], 0.003, col, 1., 0.3);
            s.tag([gx + 0.1, y(v)], name, col, Anchor::Start);
        }
        s.tag(
            [gx, 0.06],
            format!("pressure {p}", p = crate::short(p)),
            ink::GOLD,
            Anchor::Middle,
        );
    }
}

impl Model for Sleeper {
    fn set(&mut self, v: &[f64]) {
        let s = kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock.amplitude = self.settings[0];
        self.clock.reset();
        self.pressure.restart(vec![0.3]);
        self.awake = true;
        self.hours = 0.;
        self.onsets.clear();
        self.wakes = 0;
        self.tape.clear();
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.hours((dt.at_most(0.1) * 60.).s());
    }
    fn observables(&self) -> Vec<Observable> {
        let cycle = Observable::new(ROW, self.cycle()).of::<Hour>().against(24.);
        vec![
            // Not yet woken twice: no cycle timed.
            cycle.waiting_if(self.onsets.len() < 2),
            Observable::new("cycle with no clock", self.free_period()).of::<Hour>(),
            Observable::new("sleep pressure", self.pressure.first()),
            Observable::new("hours run", self.hours).of::<Hour>(),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("sine", &self.clock), ("small-step", &self.pressure)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.3, 0.25]), Some([0.7, 0.45])]
    }
    fn draw(&self, s: &mut Stage) {
        self.draw_room(s);
        // The last three days, pressure 0 to 1.
        let t0 = self.tape.first().map_or(0., |p| p[0]);
        let f = kit::Frame::in_box([0.12, 0.56], [1.45, 0.86], (t0, t0 + 72.), (0., 1.));
        // Night bands: hours asleep, read from the pressure falling.
        for (a, b) in self.tape.iter().zip(self.tape.iter().skip(1)) {
            if b[1] < a[1] {
                f.width_band(s, a[0], b[0], ink::VIOLET, 0.12);
            }
        }
        let path = |k: usize, add: f64| -> Vec<[f64; 2]> {
            let at = |p: &[f64; 3]| [p[0], p.get(k).copied().unwrap_or(0.) + add];
            self.tape.iter().map(at).collect()
        };
        f.curve(s, &path(2, UPPER), 0.003, ink::HOT, 0.8);
        f.curve(s, &path(2, LOWER), 0.003, ink::COOL, 0.8);
        f.curve(s, &path(1, 0.), 0.005, ink::GOLD, 1.);
        s.tag(
            [0.12, 0.52],
            "Sleep pressure, last three days",
            ink::GOLD,
            Anchor::Start,
        );
        s.tag([0.62, 0.52], "Upper threshold", ink::HOT, Anchor::Start);
        s.tag([0.92, 0.52], "Lower threshold", ink::COOL, Anchor::Start);
        s.tag([1.22, 0.52], "Asleep", ink::VIOLET, Anchor::Start);
        s.tag(
            [0.12, 0.93],
            format!(
                "{} now; cycle {} h",
                if self.awake { "Awake" } else { "Asleep" },
                crate::short(self.cycle())
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let rise = |r: f64| r * ((1. - LOWER) / (1. - UPPER)).ln() + FALL * (UPPER / LOWER).ln();
        Plot {
            x: Axis::new("pressure rise time while awake", 15., 21.).of::<crate::units::Hour>(),
            y: Axis::new(ROW, 12., 28.).of::<crate::units::Hour>(),
            series: vec![
                Series::law("no clock: two exponential legs", 15., 21., 60, rise).tinted(ink::COOL),
                Series::theory("one day", Trace::Line, vec![[15., 24.], [21., 24.]]),
                Series::measured(
                    "timed cycles",
                    Trace::Dots,
                    vec![[self.settings[1], self.cycle()]],
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["sine", "small-step"],
    switches: &[Switch::part("circadian clock", "sine", &[ROW])],
    poke: Some("Start again"),
    ..Lens::new(
        "sleep-pressure",
        "Sleep pressure and the daily clock",
        Level::Psychology,
        "6B",
        |seed| Box::new(Sleeper::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_shows_the_sleeper_as_the_model_has_it_and_the_gauge_its_pressure() {
        let mut m = Sleeper::new(0);
        for _ in 0..300 {
            m.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let word = if m.awake { "awake" } else { "asleep" };
            assert!(stage.tags.iter().any(|t| t.text == word));
            let p = m.pressure.first();
            assert!(
                stage
                    .tags
                    .iter()
                    .any(|t| t.text == format!("pressure {p}", p = crate::short(p)))
            );
        }
    }
    #[test]
    fn the_clock_holds_the_cycle_to_a_day_and_without_it_the_cycle_is_two_exponential_legs() {
        let mut m = Sleeper::new(1);
        for s in [[0.1, 15.], [0.12, 18.2], [0.2, 21.], [0.1, 21.], [0.2, 15.]] {
            m.set(&s);
            m.hours(24. * 30.);
            assert!((m.cycle() - 24.).abs() < 0.1, "{s:?} {}", m.cycle());
        }
        m.switch(0, false);
        m.hours(24. * 30.);
        assert!((m.cycle() - m.free_period()).abs() < 0.1, "{}", m.cycle());
    }
}
