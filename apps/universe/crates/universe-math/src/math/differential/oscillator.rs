use super::*;
use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::math::pure;
use crate::{Axis, Model, Observable, Param, Plot, Stage, ink, kit};

/// A pull back to the middle as strong as the distance: x'' = -ω² x.
#[derive(Clone)]
pub struct Oscillator {
    pub s: Stepper,
    /// The law's solution, a turning vector.
    pub rotor: Rotor,
    pub omega: f64,
    pub amplitude: f64,
    /// Pushed from outside by a holder: its place no longer follows the free law.
    pub driven: bool,
}

use super::Rotor;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::math::calculus::slope_of_sin;
use crate::math::differential::euler_step;
use crate::math::number::squared;
use crate::math::trigonometry::sin;
use crate::units::Pure;

const TURNS_A_SECOND: Slider<Pure> =
    Slider::new(0, Range::new("turns a second", 0.1, 1., 0.3).sym("f"));
const STEP: Slider<Pure> = Slider::new(1, Range::new("step", 0.005, 0.2, 0.05).log().sym("h"));

pub const OSC_PARAMS: &[Param] = &[TURNS_A_SECOND.param, STEP.param];

const OMEGA: Letter<Pure> = Letter::new("ω");
const A: Letter<Pure> = Letter::new("a");
const V: Letter<Pure> = Letter::new("v");
const V_PRIME: Letter<Pure> = Letter::new("v′");
const X: Letter<Pure> = Letter::new("x");

impl Oscillator {
    pub fn new(amplitude: f64, frequency: f64, h: crate::Step) -> Self {
        let omega = std::f64::consts::TAU * frequency;
        let mut s = Stepper::new(vec![amplitude, 0.], h, Method::Symplectic);
        s.what = ("place", crate::units::Measure::PURE);
        Self {
            s,
            rotor: Rotor::new(amplitude, frequency, std::f64::consts::FRAC_PI_2),
            omega,
            amplitude,
            driven: false,
        }
    }
    /// As [`Oscillator::advance`], with a drag `damping` times the speed and a push
    /// `force(t)` (both a unit of mass) from the model that holds it.
    pub fn advance_driven(&mut self, dt: crate::Dt, damping: f64, force: &dyn Fn(f64) -> f64) {
        let w2 = self.omega * self.omega;
        self.driven = true;
        self.s.advance(dt, &|t, y, d| {
            if let ([x, v], [dx, dv]) = (y, d) {
                *dx = *v;
                *dv = -w2 * x - damping * v + force(t);
            }
        });
        self.rotor.time = self.s.t;
        self.rotor.advance(crate::dt!(0.));
    }
    pub fn restart(&mut self, amplitude: f64) {
        self.amplitude = amplitude;
        self.s.restart(vec![amplitude, 0.]);
        self.rotor.amplitude = amplitude;
        self.rotor.reset();
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let w2 = self.omega * self.omega;
        self.s.advance(dt, &|_, y, d| {
            if let ([x, v], [dx, dv]) = (y, d) {
                *dx = *v;
                *dv = -w2 * x;
            }
        });
        self.rotor.time = self.s.t;
        self.rotor.advance(crate::dt!(0.));
        let law = self.rotor.law();
        self.s.exact(law);
    }
    pub fn place(&self) -> f64 {
        self.s.first()
    }
    pub fn speed(&self) -> f64 {
        self.s.y.get(1).copied().unwrap_or(0.)
    }
    /// Energy a unit of mass, against its start.
    pub fn energy_ratio(&self) -> f64 {
        let (x, v) = (self.place(), self.speed());
        let e = 0.5 * v * v + 0.5 * self.omega.powi(2) * x * x;
        let e0 = 0.5 * self.omega.powi(2) * self.amplitude * self.amplitude;
        if e0 > 0. { e / e0 } else { 1. }
    }
}

impl Model for Oscillator {
    fn set(&mut self, values: &[f64]) {
        let (f, h) = (
            TURNS_A_SECOND.read(values).value(),
            STEP.read(values).value(),
        );
        let omega = std::f64::consts::TAU * f;
        let h = crate::Step::new(h).unwrap_or(self.s.h);
        if omega != self.omega || h != self.s.h {
            self.omega = omega;
            self.rotor.frequency = f;
            self.s.h = h;
            self.restart(self.amplitude);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.s.method = if on {
                Method::Symplectic
            } else {
                Method::Euler
            };
            self.restart(self.amplitude);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        if self.driven {
            return vec![
                Row::new("place", pure(self.place())).row(),
                Row::new("speed", pure(self.speed())).row(),
            ];
        }
        vec![
            Row::new("place", pure(self.place()))
                .against(pure(self.rotor.law()))
                .row(),
            Row::new("energy over its start", pure(self.energy_ratio()))
                .against(pure(1.))
                .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let k = 0.3 / self.amplitude.max(1e-9) as f32;
        let y = 0.5;
        let x = 0.8 + self.place() as f32 * k * 0.9;
        kit::SpringMass {
            wall_x: 0.15,
            at: [x, y],
            size: 0.14,
            color: ink::VIOLET,
            glow: 0.5,
        }
        .draw(stage);
        if self.driven {
            return;
        }
        // Where the turning vector says it should be.
        let lx = 0.8 + self.rotor.law() as f32 * k * 0.9;
        stage.ring([lx, y + 0.12], 0.012, 0.003, ink::INK, 0.9, 0.3);
        stage.line([0.8, y - 0.1], [0.8, y + 0.16], 0.0015, ink::DIM, 0.8, 0.);
        self.rotor.draw_at(
            stage,
            [0.8, 0.82],
            0.12 / self.amplitude.max(1e-9) as f32,
            ink::DIM,
        );
    }
    fn plot(&self) -> Plot {
        let mut p = self.s.plot_first();
        p.y = Axis::new("place", -self.amplitude * 1.6, self.amplitude * 1.6);
        p
    }
    fn poke(&mut self) {
        self.restart(self.amplitude);
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.52, 0.5]), Some([0.79, 0.8])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s), ("sine", &self.rotor)]
    }
}

/// The pull back −ω²·x on `x`: the oscillator's lens and its entry both compute through it.
fn pull<'b, K: crate::units::Times<D>, D>(
    w2: crate::algebra::N<'b, K>,
    x: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, <K as crate::units::Times<D>>::Out> {
    -(w2 * x)
}

/// The oscillator as a form: a = −ω²·x pulls back (ω² by the power's own law), the speed
/// v = ∫a dt, and the place moves by the speed after the step, v′ = v + h·a (the speed first
/// in each step), x = ∫v′ dt.
pub fn oscillator_form() -> Form {
    let b = Build::<Pure>::new();
    let fr = b.slider(TURNS_A_SECOND, Letter::new("f"));
    let h = b.slider(STEP, Letter::new("h"));
    let tau = b.constant::<Pure>(std::f64::consts::TAU, "2π");
    let w = b.named(tau * fr, OMEGA);
    let x = b.named(b.integral::<Pure>(Some(b.number(1.))), X);
    let v = b.named(b.integral::<Pure>(None), V);
    let w2 = squared(&b, w);
    let a = b.named(pull(w2, x), A);
    let ha = h * a;
    b.term(ha, "speed first in each step");
    let ahead = b.named(v + ha, V_PRIME);
    b.feed(v, a);
    b.feed(x, ahead);
    b.root(x);
    b.finish()
}

/// The place one step on from the form's place and speed now: the speed first, v′ = v + h·a,
/// then the place, x + h·v′, each by Euler's own law.
fn next_place(run: &Run) -> f64 {
    let (x, v, a, h) = (run.get("x"), run.get("v"), run.get("a"), run.get_param(1));
    euler_step(x, euler_step(v, a, h), h)
}

/// The place the turning vector gives now, its height started a quarter turn on,
/// sin(ω·t + π/2), by the sine's own law.
fn turning_place(run: &Run) -> f64 {
    sin(run.get("ω") * run.steps.t + std::f64::consts::FRAC_PI_2)
}

/// The place after the steps of `h` taken by time `t`, the speed first in each (v′ = v + h·a,
/// x + h·v′, a = −ω²·x), from 1 at rest: the steps the form takes, worked apart from the run
/// and every law.
fn stepped_apart(w: f64, h: f64, t: f64) -> f64 {
    let n = (t / h).round().max(0.) as usize;
    let (mut x, mut v) = (1., 0.);
    for _ in 0..n {
        v -= h * w * w * x;
        x += h * v;
    }
    x
}

/// The law's place, cos(ω·t), worked out apart from the oscillator's and every law.
fn osc_law(run: &Run, t: f64) -> f64 {
    (omega_apart(run) * t).cos()
}

/// ω = 2π·f from the slider, apart from the form.
fn omega_apart(run: &Run) -> f64 {
    std::f64::consts::TAU * run.get_param(0)
}

/// Plain steps as the slider sets them (the speed first is the form's own part); the law
/// kept beside the steps.
fn osc_after(run: &mut Run) {
    run.steps.method = Method::Euler;
    run.steps.h = crate::Step::new(run.get_param(1).max(1e-4)).unwrap_or(run.steps.h);
    run.steps.what = ("place", crate::units::Measure::PURE);
}

/// The pull −ω²·cos(ω·t) now, the slope of the speed −ω·sin(ω·t): −ω times the sine's slope
/// (the trigonometric derivatives' own law).
fn pull_by_slope(run: &Run) -> f64 {
    let w = run.get("ω");
    -w * slope_of_sin(w, run.steps.t)
}

fn osc_rows(run: &Run) -> Vec<Observable> {
    let (x, v, w) = (run.get("x"), run.get("v"), run.get("ω"));
    let (h, wl) = (run.steps.h.s(), omega_apart(run));
    let energy = (0.5 * v * v + 0.5 * w * w * x * x) / (0.5 * w * w).max(1e-12);
    vec![
        // The law's pull and place by the sine's code, against the law worked apart; the steps'
        // place against the same steps worked apart (they miss the law by about ω·h/2).
        Row::new("the pull, by the sine's slope", pure(pull_by_slope(run)))
            .against(pure(-wl * wl * osc_law(run, run.steps.t)))
            .row(),
        Row::new("place", pure(x))
            .against(pure(stepped_apart(wl, h, run.steps.t)))
            .row(),
        Row::new("energy over its start", pure(energy))
            .against(pure(1.))
            .row(),
        Row::new("the next place, by Euler's law", pure(next_place(run)))
            .against(pure(stepped_apart(wl, h, run.steps.t + h)))
            .row(),
        Row::new("place by the turning vector", pure(turning_place(run)))
            .against(pure(osc_law(run, run.steps.t)))
            .row(),
    ]
}

/// The block's line, the wall, the middle and stage units a unit of place.
const OSC_Y: f32 = 0.5;
const OSC_MID: f32 = 0.8;
const OSC_K: f32 = 0.27;

fn osc_draw(run: &Run, stage: &mut Stage) {
    let x = OSC_MID + run.get("x") as f32 * OSC_K;
    kit::SpringMass {
        wall_x: 0.15,
        at: [x, OSC_Y],
        size: 0.14,
        color: ink::VIOLET,
        glow: 0.5,
    }
    .draw(stage);
    // Where the turning vector says it should be.
    let lx = OSC_MID + osc_law(run, run.steps.t) as f32 * OSC_K;
    stage.ring([lx, OSC_Y + 0.12], 0.012, 0.003, ink::INK, 0.9, 0.3);
    stage.line(
        [OSC_MID, OSC_Y - 0.1],
        [OSC_MID, OSC_Y + 0.16],
        0.0015,
        ink::DIM,
        0.8,
        0.,
    );
    // The law's turning vector below, its tip's reach across the place.
    let (c, r) = ([OSC_MID, 0.82], 0.12);
    let th = run.get("ω") * run.steps.t + std::f64::consts::FRAC_PI_2;
    let tip = [c[0] + r * th.sin() as f32, c[1] - r * th.cos() as f32];
    stage.ring(c, r, 0.002, ink::WALL, 0.9, 0.);
    stage.arrow(c, tip, 0.003, ink::DIM, 1., 0.3);
}

fn osc_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("place", -1.6, 1.6);
    let law = run.steps.trace().into_iter();
    let law = law.map(|[t, _]| [t, osc_law(run, t)]).collect();
    p.series
        .push(crate::Series::theory("law", crate::Trace::Line, law));
    p
}

/// The pull at the block, the speeds beside it, the place on the floor, ω at the wall.
fn osc_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = OSC_MID + run.get("x") as f32 * OSC_K;
    algebra::places(
        run,
        &[
            OMEGA.at([0.2, OSC_Y]),
            A.at([x - 0.05, OSC_Y]),
            V.at([x + 0.05, OSC_Y - 0.03]),
            V_PRIME.at([x + 0.05, OSC_Y + 0.03]),
            X.at([x, OSC_Y + 0.08]),
        ],
    )
}

pub static OSCILLATOR_SPEC: Spec = Spec {
    h: crate::step!(0.05),
    after: Some(osc_after),
    ..Spec::new(oscillator_form, osc_rows, osc_draw, osc_plot, osc_places)
};

pub const OSCILLATOR: crate::Lens = crate::Lens {
    formula: Some("spring-period"),
    params: OSC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    offer: Some(offered),
    ..crate::math::spine::lens_of("oscillator", |_| {
        Box::new(Algebra::new(&OSCILLATOR_SPEC, OSC_PARAMS))
    })
};

/// The oscillator's own law, as a part of another lens's form: let go at rest from `x0`, the
/// place x₀·cos(ω·t) at the form's time (the cosine's own law), marked there as this lens.
pub fn swing<'b, T: crate::units::Unit, D, W>(
    b: &'b Build<T>,
    x0: crate::algebra::N<'b, D>,
    omega: crate::algebra::N<'b, W>,
) -> crate::algebra::N<'b, D>
where
    D: crate::units::Dimension + crate::units::Times<crate::units::One, Out = D>,
    W: crate::units::Times<T::D, Out = crate::units::One>,
{
    b.part("oscillator", "the swing", 0., || {
        x0 * crate::math::trigonometry::cosine(b, omega * b.t())
    })
}

/// The oscillator's own pull, as a part of another lens's form: the pull back to the middle,
/// −ω²·x, marked there as this lens.
pub fn restoring<'b, T: crate::units::Unit, K, D>(
    b: &'b Build<T>,
    w2: crate::algebra::N<'b, K>,
    x: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, <K as crate::units::Times<D>>::Out>
where
    K: crate::units::Times<D>,
{
    b.part("oscillator", "the pull back to the middle", 0., || {
        pull(w2, x)
    })
}

/// [`swing`] and [`restoring`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    swing(&b, k(1.), k(2.));
    restoring(&b, k(4.), k(0.5));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("oscillator");

/// The oscillator's own law, as a law called: let go at rest from `x0`, the place x₀·cos(ω·t)
/// at `t` (the cosine's own law).
pub fn swing_at(x0: f64, omega: f64, t: f64) -> f64 {
    LAW.gives(x0 * crate::math::trigonometry::cos(omega * t))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_oscillator_keeps_its_energy_and_follows_the_turning_vector() {
        let mut o = Oscillator::new(1., 0.5, crate::step!(0.002));
        for _ in 0..2000 {
            o.advance(crate::dt!(0.005));
        }
        assert!((o.energy_ratio() - 1.).abs() < 0.01, "{}", o.energy_ratio());
        assert!((o.place() - o.rotor.law()).abs() < 0.02);
        // Plain steps gain energy every turn.
        let mut e = Oscillator::new(1., 0.5, crate::step!(0.002));
        e.switch(0, false);
        for _ in 0..2000 {
            e.advance(crate::dt!(0.005));
        }
        assert!(e.energy_ratio() > 1.1, "{}", e.energy_ratio());
    }

    #[test]
    fn the_oscillator_s_predictions_are_worked_apart_from_its_own_law() {
        let predictions = || {
            let mut m = (OSCILLATOR.make)(0);
            m.step(crate::dt!(0.5));
            let rows = m.observables();
            rows.iter().map(Observable::predicted).collect::<Vec<_>>()
        };
        assert_eq!(predictions(), crate::law::wrong("oscillator", predictions));
    }

    #[test]
    fn the_formed_oscillator_keeps_its_energy_until_the_speed_no_longer_comes_first() {
        let energy = |on: bool| {
            let mut m = (OSCILLATOR.make)(0);
            m.set(&[0.5, 0.002]);
            // Switch 1: the speed first in each step (switch 0 is ω², the power's).
            m.switch(1, on);
            for _ in 0..400 {
                m.step(crate::dt!(0.05));
            }
            let rows = m.observables();
            rows.get(1).map_or(0., |o| o.value())
        };
        let kept = energy(true);
        assert!((kept - 1.).abs() < 0.01, "{kept}");
        let lost = energy(false);
        assert!(lost > 1.1, "{lost}");
    }
}
