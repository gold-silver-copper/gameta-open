//! Small steps: a quantity moved on by its rate of change times a short
//! time. That is the derivative read backwards, and every changing thing in
//! this world is moved on that way. The steps' sum is the integral; steps of
//! a pull back toward the middle are the oscillator; steps of growth slowed
//! by crowding are the logistic curve.

use crate::{Anchor, Axis, Model, Observable, Plot, Series, Stage, Tape, Trace, ink};

/// The rates of a state: `rates(t, y, dy)` writes the rate of each of `y` at `t` into `dy`.
pub type Rates<'a> = &'a dyn Fn(f64, &[f64], &mut [f64]);

/// How a step uses the rates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Everything moved on by its rate at the start of the step.
    Euler,
    /// In pairs (place, speed): the speed first, then the place by the new speed.
    Symplectic,
    /// Four slopes in each step (at its start, twice at its middle, at its end), averaged.
    Rk4,
}

/// A state moved on in small steps of its rates.
#[derive(Clone)]
pub struct Stepper {
    pub y: Vec<f64>,
    pub t: f64,
    /// The step, in the model's time.
    pub h: crate::Step,
    pub method: Method,
    /// The first quantity at each step, and the slope the step used.
    pub trace: Tape,
    pub slopes: Tape,
    /// The law's value of the first quantity, when the holder knows it.
    pub exact: Tape,
    pub owed: f64,
    pub what: (&'static str, crate::units::Measure),
}

impl Stepper {
    pub fn new(y: Vec<f64>, h: crate::Step, method: Method) -> Self {
        let mut s = Self {
            y,
            t: 0.,
            h,
            method,
            trace: Tape::new(600),
            slopes: Tape::new(600),
            exact: Tape::new(600),
            owed: 0.,
            what: ("quantity", crate::units::Measure::PURE),
        };
        s.trace.push([0., s.first()]);
        s
    }
    pub fn first(&self) -> f64 {
        self.y.first().copied().unwrap_or(0.)
    }
    pub fn restart(&mut self, y: Vec<f64>) {
        self.y = y;
        self.t = 0.;
        self.owed = 0.;
        self.trace.clear();
        self.slopes.clear();
        self.exact.clear();
        self.trace.push([0., self.first()]);
    }
    /// One step of `rates` (`rates(t, y, dy)` writes the rates of `y` at `t`).
    pub fn once(&mut self, rates: Rates<'_>) {
        let mut dy = vec![0.; self.y.len()];
        let h = self.h.s();
        match self.method {
            Method::Euler => {
                rates(self.t, &self.y, &mut dy);
                for (y, d) in self.y.iter_mut().zip(&dy) {
                    *y += d * h;
                }
            }
            Method::Symplectic => {
                rates(self.t, &self.y, &mut dy);
                // Speeds first (the odd places), then places by the new speeds.
                for i in (1..self.y.len()).step_by(2) {
                    if let (Some(y), Some(d)) = (self.y.get_mut(i), dy.get(i)) {
                        *y += d * h;
                    }
                }
                for i in (0..self.y.len()).step_by(2) {
                    let v = self.y.get(i + 1).copied().unwrap_or(0.);
                    let rate = if self.y.len() > i + 1 {
                        v
                    } else {
                        dy.get(i).copied().unwrap_or(0.)
                    };
                    if let Some(y) = self.y.get_mut(i) {
                        *y += rate * h;
                    }
                }
            }
            Method::Rk4 => {
                let at = |k: &[f64], c: f64| -> Vec<f64> {
                    self.y.iter().zip(k).map(|(y, d)| y + d * c).collect()
                };
                let n = self.y.len();
                let (mut k2, mut k3, mut k4) = (vec![0.; n], vec![0.; n], vec![0.; n]);
                rates(self.t, &self.y, &mut dy);
                rates(self.t + h / 2., &at(&dy, h / 2.), &mut k2);
                rates(self.t + h / 2., &at(&k2, h / 2.), &mut k3);
                rates(self.t + h, &at(&k3, h), &mut k4);
                let slopes = dy.iter().zip(&k2).zip(&k3).zip(&k4);
                for (y, (((a, b), c), d)) in self.y.iter_mut().zip(slopes) {
                    *y += h / 6. * (a + 2. * b + 2. * c + d);
                }
            }
        }
        self.slopes
            .push([self.t, dy.first().copied().unwrap_or(0.)]);
        self.t += h;
        self.trace.push([self.t, self.first()]);
    }
    /// As many whole steps as fit in `dt` of the model's time (the rest is owed).
    pub fn advance(&mut self, dt: crate::Dt, rates: Rates<'_>) -> usize {
        self.owed += dt.s();
        let mut n = 0;
        while self.owed >= self.h.s() && n < 100_000 {
            self.owed -= self.h.s();
            self.once(rates);
            n += 1;
        }
        n
    }
    /// The law's value of the first quantity now, from the model that holds it.
    pub fn exact(&mut self, value: f64) {
        self.exact.push_timed([self.t, value]);
    }
    pub fn trace(&self) -> Vec<[f64; 2]> {
        self.trace.to_vec()
    }
    pub fn window(&self) -> (f64, f64) {
        let t0 = self.trace.first().map_or(0., |p| p[0]);
        let t1 = self.t.max(t0 + self.h.s() * 4.);
        (t0, t1)
    }
    pub fn plot_first(&self) -> Plot {
        let (t0, t1) = self.window();
        let pts = self.trace();
        let exact = self.exact.to_vec();
        let mut series = vec![Series::measured(
            "steps",
            Trace::Dots,
            pts.clone(),
            ink::VIOLET,
        )];
        series.push(Series::measured(
            "steps",
            Trace::Line,
            pts.clone(),
            ink::VIOLET,
        ));
        if !exact.is_empty() {
            series.push(Series::theory("law", Trace::Line, exact.clone()));
        }
        Plot {
            x: Axis::new("time", t0, t1),
            y: Axis::around(self.what.0, pts.iter().chain(&exact).map(|p| p[1])).unit(self.what.1),
            series,
        }
    }
    /// The steps as straight pieces along their slopes, newest at the right.
    pub fn draw_steps(&self, stage: &mut Stage) {
        let (t0, t1) = self.window();
        let pts = self.trace();
        let exact = self.exact.to_vec();
        let ax = Axis::around("", pts.iter().chain(&exact).map(|p| p[1]));
        let to = |p: [f64; 2]| {
            [
                (0.1 + 1.4 * (p[0] - t0) / (t1 - t0).max(1e-12)) as f32,
                (0.9 - 0.8 * (p[1] - ax.min) / (ax.max - ax.min).max(1e-12)) as f32,
            ]
        };
        let e: Vec<[f32; 2]> = exact.iter().map(|p| to(*p)).collect();
        stage.path(&e, 0.002, ink::INK, 0.6, 0.1);
        for pair in pts.windows(2) {
            if let [a, b] = pair {
                stage.line(to(*a), to(*b), 0.003, ink::VIOLET, 1., 0.5);
            }
        }
        if pts.len() < 120 {
            for p in &pts {
                stage.disc(to(*p), 0.006, ink::VIOLET, 1., 0.8);
            }
        }
        // The slope of the newest step, drawn on past it a little.
        if let (Some(p), Some(s)) = (pts.last(), self.slopes.last()) {
            let ahead = [p[0] + self.h.s() * 2., p[1] + s[1] * self.h.s() * 2.];
            stage.line(to(*p), to(ahead), 0.0015, ink::GOLD, 0.8, 0.3);
        }
        stage.tag(
            [0.1, 0.07],
            format!("step {}", crate::draw::short(self.h.s())),
            ink::MUTED,
            Anchor::Start,
        );
    }
}

/// The stepper seen by itself, when another model holds it.
impl Model for Stepper {
    fn set(&mut self, _: &[f64]) {}
    /// Its step and state are its holder's: held, it takes no sliders.
    fn settable(&self) -> bool {
        false
    }
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Observable::bare(self.what.0, self.first()).handed(self.what.1)];
        if let (Some(o), Some(e)) = (out.first_mut(), self.exact.last()) {
            // The exact solution, a number of the stepper in the unit its holder handed it.
            *o = o.scored(e[1]);
        }
        out.push(
            crate::Count::new(
                "steps taken",
                (self.t / self.h.s()).round().max(0.) as u64,
                "steps",
            )
            .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.draw_steps(stage);
    }
    fn plot(&self) -> Plot {
        self.plot_first()
    }
}
