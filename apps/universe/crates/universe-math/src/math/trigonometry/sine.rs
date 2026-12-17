//! A vector turning at a steady rate: its height is the sine. Two turning
//! vectors added head to tail are a superposition: they beat. Many vectors
//! added head to tail are a vector sum, whatever each one is doing.

use super::{pure, to_radians};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::functions::one_output;
use crate::units::{Pure, Q, Radian};
use crate::{
    Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape, Trace, ink,
};
use std::f64::consts::TAU;

/// A turning vector.
#[derive(Clone)]
pub struct Rotor {
    pub amplitude: f64,
    /// Turns a second.
    pub frequency: f64,
    /// Where it started, radians.
    pub phase: f64,
    pub time: f64,
    pub trace: Tape,
    /// Whether it turns out its height (any of the sine's switches taken away: none).
    pub on: bool,
}

impl Rotor {
    pub fn new(amplitude: f64, frequency: f64, phase: f64) -> Self {
        Self {
            amplitude,
            frequency,
            phase,
            time: 0.,
            trace: Tape::new(400),
            on: true,
        }
    }
    pub fn angle(&self) -> f64 {
        TAU * self.frequency * self.time + self.phase
    }
    /// Its height at time `t`, by the sine's own law (none with the sine taken away).
    pub fn height_at(&self, t: f64) -> f64 {
        if self.on {
            self.amplitude * sin(TAU * self.frequency * t + self.phase)
        } else {
            0.
        }
    }
    /// Its tip, from its tail (at its tail with the sine taken away).
    pub fn tip(&self) -> [f64; 2] {
        if !self.on {
            return [0.; 2];
        }
        let a = self.angle();
        // Across, the sine a quarter turn on (its own law): the cosine is built on it.
        [
            self.amplitude * sin(a + std::f64::consts::FRAC_PI_2),
            self.amplitude * sin(a),
        ]
    }
    /// The law: the height of the tip is the sine of the angle.
    pub fn law(&self) -> f64 {
        self.amplitude * self.angle().sin()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // Turn by the angle, then read the height off the turned vector.
        self.time += dt.s();
        let h = self.tip()[1];
        self.trace.push_timed([self.time, h]);
    }
    pub fn reset(&mut self) {
        self.time = 0.;
        self.trace.clear();
    }
    pub fn trace(&self) -> Vec<[f64; 2]> {
        self.trace.to_vec()
    }
    /// The rotor at `centre`, `k` stage units a unit, with its height traced out to the right.
    pub fn draw_at(&self, stage: &mut Stage, centre: [f32; 2], k: f32, color: crate::Rgb) {
        let r = self.amplitude as f32 * k;
        stage.ring(centre, r, 0.002, ink::WALL, 0.9, 0.);
        let [x, y] = self.tip();
        let tip = [centre[0] + x as f32 * k, centre[1] - y as f32 * k];
        stage.arrow(centre, tip, 0.004, color, 1., 0.8);
        stage.line(tip, [centre[0] + r + 0.08, tip[1]], 0.0015, color, 0.4, 0.);
    }
}

const LENGTH: Slider<Pure> = Slider::new(0, Range::new("length", 0.2, 1., 0.8).sym("A"));
/// 0.37 turns a second, so the tip is never at 0 at the times the gate and the census look (0.5,
/// 5 and 20 s; at 0.4 it was, at 5 and 20 s, where no wrong height can be told from the right).
const TURNS: Slider<Pure> = Slider::new(1, Range::new("turns a second", 0.1, 1.5, 0.37).sym("f"));
/// Half a turn either way from 0 (from 0 to a whole turn its two ends were one angle).
const START: Slider<Radian> =
    Slider::new(2, Range::new("angle at the start", -3.1, 3.1, 0.).sym("φ"));

pub const SINE_PARAMS: &[Param] = &[LENGTH.param, TURNS.param, START.param];

const A: Letter<Pure> = Letter::new("A");
const F: Letter<Pure> = Letter::new("f");
const PHI: Letter<Radian> = Letter::new("φ");
const THETA: Letter<Radian> = Letter::new("θ");
const Y: Letter<Pure> = Letter::new("y");
const X: Letter<Pure> = Letter::new("x");
/// A whole turn.
const TURN: Q<Radian> = Q::new(TAU);

impl Model for Rotor {
    fn set(&mut self, values: &[f64]) {
        self.amplitude = LENGTH.read(values).value();
        self.frequency = TURNS.read(values).value();
        let phase = START.read(values).value();
        if phase != self.phase {
            self.phase = phase;
            self.reset();
        }
    }
    fn switch(&mut self, _: usize, on: bool) {
        self.on = on;
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("height of the tip", pure(self.tip()[1]))
                .against(pure(self.law()))
                .row(),
            Row::new("angle within the turn", TURN * (self.angle() / TAU).fract()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let (c, k) = ([0.32, 0.5], 0.36);
        self.draw_at(stage, c, k, ink::VIOLET);
        // The height against time, the newest at the rotor.
        let start = [c[0] + 0.4, c[1]];
        let pts = traced(&self.trace(), self.time, start, 0.25, k);
        stage.path(&pts, 0.003, ink::VIOLET, 0.9, 0.5);
        stage.line(start, [1.55, c[1]], 0.0015, ink::DIM, 0.8, 0.);
    }
    fn plot(&self) -> Plot {
        let wave = [self.amplitude, self.frequency, self.phase];
        sine_plot_of(self.time, self.trace(), wave)
    }
    fn poke(&mut self) {
        self.reset();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        let (dx, dy) = (at[0] - 0.32, at[1] - 0.5);
        let r = (dx * dx + dy * dy).sqrt() / 0.36;
        (r < 1.3).then_some((0, f64::from(r)))
    }
}

/// A turning vector as a form: θ = f·t turns (360° each, in radians by the radians lens's own
/// law) + φ, its tip (A·sin(θ + π/2), A·sin θ), the sine's own law both ways (across, the
/// sine a quarter turn on); the root is the tip's height.
pub fn sine_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(LENGTH, A);
    let fr = b.slider(TURNS, F);
    let ph = b.slider(START, PHI);
    let turned = to_radians(&b, b.mul3(b.number(360.), fr, b.t()));
    let th = b.named(turned + ph, THETA);
    b.named(a * b.sin(th + b.number(TAU / 4.)), X);
    let y = b.named(a * b.sin(th), Y);
    b.root(y);
    b.finish()
}

/// Where the vector turns, and its scale.
const AT: ([f32; 2], f32) = ([0.32, 0.5], 0.36);

/// The tip's height against A·sin(2π·f·t + φ); the angle within the turn.
fn sine_rows(run: &Run) -> Vec<Observable> {
    let (a, f, ph) = (run.slider(LENGTH), run.slider(TURNS), run.slider(START));
    let angle = TURN * (f.value() * run.t()) + ph;
    let theta = run.q(THETA);
    // The function's own code on the run's samples: each angle turned so far with its
    // height, the one output at the angle now, against A·sin θ worked out apart.
    let values = |h: Vec<[f64; 2]>| -> Vec<f64> { h.iter().map(|p| p[1]).collect() };
    let (thetas, heights) = (values(run.history_of(THETA)), values(run.history_of(Y)));
    let one = match one_output(&thetas, &heights, theta.value()) {
        Some(h) => Row::new("the height at θ, its one output", pure(h))
            .against(pure(a.value() * theta.value().sin()))
            .sized(pure(a.value()))
            .checks("function")
            .row(),
        None => Row::new("no one height at θ", pure(0.)).row(),
    };
    vec![
        one,
        // The tip swings within A: judged as a share of it, so its crossing of 0 is no miss.
        Row::new("height of the tip", run.q(Y))
            .against(a * angle.sin())
            .sized(a)
            .row(),
        Row::new(
            "angle within the turn",
            TURN * (theta / TURN).to::<Pure>().value().rem_euclid(1.),
        )
        .row(),
    ]
}

fn sine_tip(run: &Run) -> [f32; 2] {
    let (c, k) = AT;
    [
        c[0] + run.get("x") as f32 * k,
        c[1] - run.get("y") as f32 * k,
    ]
}

fn sine_draw(run: &Run, stage: &mut Stage) {
    let (c, k) = AT;
    let r = run.slider(LENGTH).value() as f32 * k;
    stage.ring(c, r, 0.002, ink::WALL, 0.9, 0.);
    let tip = sine_tip(run);
    stage.arrow(c, tip, 0.004, ink::VIOLET, 1., 0.8);
    stage.line(tip, [c[0] + r + 0.08, tip[1]], 0.0015, ink::VIOLET, 0.4, 0.);
    // The height against time, the newest at the rotor.
    let start = [c[0] + 0.4, c[1]];
    let pts = traced(&run.history(run.form.root), run.t(), start, 0.25, k);
    stage.path(&pts, 0.003, ink::VIOLET, 0.9, 0.5);
    stage.line(start, [1.55, c[1]], 0.0015, ink::DIM, 0.8, 0.);
}

fn sine_plot(run: &Run) -> Plot {
    let wave = [
        run.slider(LENGTH).value(),
        run.slider(TURNS).value(),
        run.slider(START).value(),
    ];
    sine_plot_of(run.t(), run.history(run.form.root), wave)
}

/// The heights `trace` (time, height) as they were drawn out to `now`, as points of the
/// stage: the newest at `start`, the older `per` stage units a second to the right (as far as
/// the stage's edge), `k` stage units a unit of height above or below it.
pub(crate) fn traced(
    trace: &[[f64; 2]],
    now: f64,
    start: [f32; 2],
    per: f64,
    k: f32,
) -> Vec<[f32; 2]> {
    trace
        .iter()
        .rev()
        .map(|p| {
            [
                start[0] + ((now - p[0]) * per) as f32,
                start[1] - p[1] as f32 * k,
            ]
        })
        .filter(|p| p[0] < 1.55)
        .collect()
}

/// The tip's height `measured` over the six seconds to `now`, against the law
/// A·sin(2π·f·t + φ) of `[A, f, φ]`.
fn sine_plot_of(now: f64, measured: Vec<[f64; 2]>, [a, f, ph]: [f64; 3]) -> Plot {
    let t0 = (now - 6.).max(0.);
    Plot {
        x: Axis::new("time", t0, t0 + 6.),
        y: Axis::new("height", -1.1, 1.1),
        series: vec![
            Series::measured("tip", Trace::Line, measured, ink::VIOLET),
            Series::law("the law", t0, t0 + 6., 120, |t| {
                a * (TAU * f * t + ph).sin()
            }),
        ],
    }
}

/// The angle at the centre, the reach across at the tip's foot, the height at the tip.
fn sine_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, _) = AT;
    let tip = sine_tip(run);
    algebra::places(
        run,
        &[
            THETA.at([c[0] + 0.03, c[1]]),
            X.at([tip[0], c[1]]),
            Y.at([tip[0], (tip[1] + c[1]) / 2.]),
        ],
    )
}

pub static SINE_SPEC: Spec = Spec::new(sine_form, sine_rows, sine_draw, sine_plot, sine_places);

pub const SINE: crate::Lens = crate::Lens {
    formula: Some("sine-function"),
    params: SINE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("sine", |_| Box::new(Algebra::new(&SINE_SPEC, SINE_PARAMS)))
};

/// The sine's own law: sin θ of an angle in radians, as a part of another lens's form, marked there as this lens.
pub fn sine<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("sine", "the sine", 0., || b.sin(x))
}

static LAW: crate::law::Law = crate::law::Law::new("sine");

/// The sine's own law: sin θ of an angle in radians, as a law called.
pub fn sin(x: f64) -> f64 {
    LAW.gives(x.sin())
}

/// [`sine`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    sine(&b, b.number(0.5));
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_of_a_turning_vector_rises_and_falls_as_the_sine() {
        let mut r = Rotor::new(0.7, 0.3, 0.4);
        for _ in 0..500 {
            r.advance(crate::dt!(0.013));
            assert!((r.tip()[1] - 0.7 * (TAU * 0.3 * r.time + 0.4).sin()).abs() < 1e-12);
            let [x, y] = r.tip();
            assert!(((x * x + y * y).sqrt() - 0.7).abs() < 1e-12);
        }
    }
}
