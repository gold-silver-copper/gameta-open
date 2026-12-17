//! Walkers that take steps of one length in directions drawn at random: how
//! far they get grows as the square root of the steps (the random walk); the
//! places many of them reach pile into the normal distribution (the
//! Gaussian); balls that go left or right at each peg fill the binomial's bins.

use super::{mean_of, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::kit;
use crate::math::number::{negative_of, square_root_of, squared};
use crate::math::probability::ensemble::{again_at, columns_of};
use crate::math::pure;
use crate::math::trigonometry::{cos, sin};
use crate::units::One;
use crate::units::Pure;
use crate::units::count;
use crate::{Anchor, Axis, Dice, Model, Observable, Param, Plot, Series, Stage, Trace, ink};
use std::collections::VecDeque;
use std::f64::consts::TAU;

const WHICH_AXIS: Letter<Pure> = Letter::new("which axis");
const WHICH_WAY: Letter<Pure> = Letter::new("which way");
const ACROSS: Letter<Pure> = Letter::new("across");
const STEP_NODE: Letter<Pure> = Letter::new("step");
const U0: Letter<Pure> = Letter::new("U₀");
const V0: Letter<Pure> = Letter::new("V₀");
const N: Letter<Pure> = Letter::new("n");

/// Many walkers, on a line or in a plane.
#[derive(Clone)]
pub struct Walkers {
    pub plane: bool,
    pub step: f64,
    /// The chance a step on the line goes right.
    pub right: f64,
    pub pos: Vec<[f64; 2]>,
    /// The direction each last went (kept when turns are off).
    heading: Vec<f64>,
    pub steps: u64,
    /// Each step's direction drawn afresh (off: each walker keeps going its first way).
    pub turns: bool,
    /// Each walker draws its own (off: all take the same step).
    pub independent: bool,
    trails: Vec<VecDeque<[f64; 2]>>,
    pub trail: usize,
    pub dice: Dice,
    /// The mean square after each step, by step, as each next step began: where the last
    /// left them and any holder's walls put them (the last [`SQUARES_KEPT`]).
    squares: VecDeque<[f64; 2]>,
}

/// The steps whose mean square the walkers keep.
const SQUARES_KEPT: usize = 4000;

impl Walkers {
    pub fn new(seed: u64, count: usize, plane: bool, step: f64, trail: usize) -> Self {
        let mut dice = Dice::new(seed);
        let heading = (0..count).map(|_| dice.range(0., TAU)).collect();
        Self {
            plane,
            step,
            right: 0.5,
            pos: vec![[0.; 2]; count],
            heading,
            steps: 0,
            turns: true,
            independent: true,
            trails: vec![VecDeque::from([[0.; 2]]); if trail > 0 { count } else { 0 }],
            trail,
            dice,
            squares: VecDeque::new(),
        }
    }
    pub fn home(&mut self) {
        self.squares.clear();
        self.pos.iter_mut().for_each(|p| *p = [0.; 2]);
        self.trails
            .iter_mut()
            .for_each(|t| *t = VecDeque::from([[0.; 2]]));
        self.steps = 0;
        for h in &mut self.heading {
            *h = self.dice.range(0., TAU);
        }
    }
    pub fn draw_step(&mut self, i: usize) -> [f64; 2] {
        let a = self.step;
        if self.plane {
            let angle = if self.turns {
                self.dice.range(0., TAU)
            } else {
                self.heading.get(i).copied().unwrap_or(0.)
            };
            if let Some(h) = self.heading.get_mut(i) {
                *h = angle;
            }
            [a * cos(angle), a * sin(angle)]
        } else {
            let u = if self.turns {
                super::throw(&mut self.dice)
            } else {
                self.heading.get(i).copied().unwrap_or(0.) / TAU
            };
            [step(u, self.right, a), 0.]
        }
    }
    /// Every walker one step, the mean square where the last one left them kept first.
    pub fn step_all(&mut self) {
        if self.steps > 0 {
            if self.squares.len() >= SQUARES_KEPT {
                self.squares.pop_front();
            }
            self.squares
                .push_back([self.steps as f64, self.mean_square()]);
        }
        let shared = (!self.independent).then(|| self.draw_step(0));
        for i in 0..self.pos.len() {
            let d = match shared {
                Some(d) => d,
                None => self.draw_step(i),
            };
            self.move_by(i, d);
        }
        self.steps += 1;
    }
    /// One walker one step.
    pub fn step_one(&mut self, i: usize) {
        let d = self.draw_step(i);
        self.move_by(i, d);
    }
    pub fn move_by(&mut self, i: usize, d: [f64; 2]) {
        if let Some(p) = self.pos.get_mut(i) {
            p[0] += d[0];
            p[1] += d[1];
            if let Some(t) = self.trails.get_mut(i) {
                t.push_back(*p);
                if t.len() > self.trail {
                    t.pop_front();
                }
            }
        }
    }
    /// The mean of the squared distances from the start.
    pub fn mean_square(&self) -> f64 {
        let n = self.pos.len().max(1) as f64;
        self.pos
            .iter()
            .map(|p| p[0] * p[0] + p[1] * p[1])
            .sum::<f64>()
            / n
    }
    /// The law's mean square after the steps taken: steps times the step squared.
    pub fn law(&self) -> f64 {
        self.steps as f64 * self.step * self.step
    }
    /// The mean square after each step so far, by step, the last where they are now.
    pub fn squares(&self) -> Vec<[f64; 2]> {
        let now = (self.steps > 0).then(|| [self.steps as f64, self.mean_square()]);
        self.squares.iter().copied().chain(now).collect()
    }
}

/// Walkers stepping in time, their mean square measured at each step.
#[derive(Clone)]
pub struct Walk {
    pub walkers: Walkers,
    pub clock: crate::Carry,
    /// Steps a second of the viewer's time, and how many before all start again.
    pub rate: crate::Rate,
    pub limit: u64,
    /// Where the walkers were when they last started again.
    pub last: Vec<[f64; 2]>,
    /// Walking from where they started, nothing stopping them; off when a holder puts the
    /// walkers between walls of its own, where n a² is no longer the law.
    pub free: bool,
}

const STEP: Slider<Pure> = Slider::new(0, Range::new("step", 0.5, 2., 1.));
const WALKERS: Slider<count::Walkers> =
    Slider::new(1, Range::new("walkers", 4., 500., 400.).whole());

pub const WALK_PARAMS: &[Param] = &[STEP.param, WALKERS.param];
pub const WALK_RATE: f64 = 24.;
pub const WALK_STEPS: u64 = 400;

impl Walk {
    pub fn new(walkers: Walkers) -> Self {
        Self {
            walkers,
            clock: crate::Carry::default(),
            rate: crate::rate!(WALK_RATE),
            limit: WALK_STEPS,
            last: Vec::new(),
            free: true,
        }
    }
    /// Run for `dt` of the viewer's time; true when the walkers started again.
    pub fn advance(&mut self, dt: crate::Dt) -> bool {
        let mut again = false;
        for _ in 0..crate::kit::trials(&mut self.clock, dt, self.rate) {
            if self.walkers.steps >= self.limit {
                self.last = self.walkers.pos.clone();
                self.home();
                again = true;
            }
            self.walkers.step_all();
        }
        again
    }
    pub fn home(&mut self) {
        self.walkers.home();
    }
}

impl Model for Walk {
    fn set(&mut self, values: &[f64]) {
        let step = STEP.read(values).value();
        let n = WALKERS.read(values).value() as usize;
        if step != self.walkers.step || n != self.walkers.pos.len() {
            let turns = self.walkers.turns;
            self.walkers = Walkers::new(self.walkers.steps + 11, n, true, step, 240);
            self.walkers.turns = turns;
            // New walkers owe nothing of the last walk's step.
            self.clock = crate::Carry::default();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.walkers.turns {
            self.walkers.turns = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt);
    }
    /// Between a holder's walls its walkers are the holder's: its own sliders would replace them.
    fn settable(&self) -> bool {
        self.free
    }
    fn observables(&self) -> Vec<Observable> {
        let w = &self.walkers;
        let msd = Row::new("mean square distance", pure(w.mean_square()));
        vec![
            if self.free {
                msd.against(pure(w.law())).row()
            } else {
                msd.row()
            },
            Count::new("steps", w.steps, "steps").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let w = &self.walkers;
        if !self.free {
            // Held between a holder's walls or wrapped round its town: the walkers where they
            // are, around their middle and fitted to the stage (no n a² to draw).
            let n = w.pos.len().max(1) as f64;
            let mid = w
                .pos
                .iter()
                .fold([0., 0.], |m, p| [m[0] + p[0] / n, m[1] + p[1] / n]);
            let reach = w
                .pos
                .iter()
                .map(|p| (p[0] - mid[0]).abs().max((p[1] - mid[1]).abs()))
                .fold(w.step.max(1e-9), f64::max);
            let rows = w.pos.len().min(36);
            for (i, p) in w.pos.iter().enumerate() {
                let at = if w.plane {
                    [
                        (0.8 + (p[0] - mid[0]) / reach * 0.42) as f32,
                        (0.5 + (p[1] - mid[1]) / reach * 0.42) as f32,
                    ]
                } else if i < rows {
                    let y = 0.1 + 0.82 * i as f32 / rows.max(1) as f32;
                    stage.line([0.1, y], [1.5, y], 0.001, ink::WALL, 0.6, 0.);
                    [(0.8 + (p[0] - mid[0]) / reach * 0.68) as f32, y]
                } else {
                    continue;
                };
                stage.disc(at, 0.006, ink::VIOLET, 1., 0.8);
            }
            return;
        }
        if !w.plane {
            // On a line: the first walkers, one a row.
            let reach = (self.limit as f64).sqrt() * w.step * 2.5;
            let k = 0.7 / reach;
            let rows = w.pos.len().min(36);
            let rms = w.law().sqrt();
            for side in [-1., 1.] {
                let x = (0.8 + side * rms * k) as f32;
                stage.line([x, 0.08], [x, 0.94], 0.0015, ink::INK, 0.4, 0.);
            }
            for (i, p) in w.pos.iter().take(rows).enumerate() {
                let y = 0.1 + 0.82 * i as f32 / rows.max(1) as f32;
                stage.line([0.1, y], [1.5, y], 0.001, ink::WALL, 0.6, 0.);
                stage.disc([(0.8 + p[0] * k) as f32, y], 0.006, ink::VIOLET, 1., 0.8);
            }
            return;
        }
        let reach = (self.limit as f64).sqrt() * w.step * 1.6;
        let k = 0.45 / reach;
        let at = |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 + p[1] * k) as f32];
        let rms = w.law().sqrt();
        stage.ring([0.8, 0.5], (rms * k) as f32, 0.003, ink::INK, 0.5, 0.3);
        for (i, t) in w.trails.iter().enumerate() {
            let c = ink::mix(
                ink::VIOLET,
                ink::COOL,
                i as f32 / w.trails.len().max(1) as f32,
            );
            let pts: Vec<[f32; 2]> = t.iter().map(|p| at(*p)).collect();
            stage.path(&pts, 0.0018, c, 0.55, 0.2);
        }
        for (i, p) in w.pos.iter().enumerate() {
            let c = ink::mix(ink::VIOLET, ink::COOL, i as f32 / w.pos.len().max(1) as f32);
            stage.disc(at(*p), 0.008, c, 1., 1.);
        }
        stage.disc([0.8, 0.5], 0.005, ink::INK, 1., 0.5);
        stage.tag(
            [0.8 + (rms * k) as f32 * 0.72, 0.5 - (rms * k) as f32 * 0.72],
            "root of steps times step",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let a2 = self.walkers.step * self.walkers.step;
        let squares = self.walkers.squares();
        // A holder may walk them on past the start-again: the steps kept, from the first.
        let from = squares.first().map_or(0., |p| (p[0] - 1.).max(0.));
        let top = squares.last().map_or(0., |p| p[0]).max(self.limit as f64);
        let mut plot = square_plot(a2, top, squares, self.free);
        plot.x.min = from;
        plot
    }
    fn poke(&mut self) {
        // A walk started again by the student owes nothing of the last one's step.
        self.clock = crate::Carry::default();
        self.home();
    }
}

pub const RANDOM_WALK: crate::Lens = crate::Lens {
    params: WALK_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("random-walk", |seed| {
        Box::new(Algebra::seeded(&WALK_SPEC, WALK_PARAMS, seed))
    })
};

/// The walk's own law: a step of length `a` forward when the throw `u` (even in 0..1) falls
/// below the chance `p`, else back; `u` and `a` its two halves, the coin and the length.
fn stepped<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    u: N<'b, One>,
    p: N<'b, One>,
    a: N<'b, D>,
) -> N<'b, D> {
    let forward = b.less(u, p);
    let back = negative_of(b, a);
    b.hush(back);
    b.scaled(a, &[forward]) + b.scaled(back, &[b.number(1.) - forward])
}

/// The random walk's own law, as a part of another lens's form: a step of length `a`,
/// forward when the throw `u` (even in 0..1) falls below the chance `p`, else back; marked
/// there as this lens.
pub fn step_of<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    u: N<'b, One>,
    p: N<'b, One>,
    a: N<'b, D>,
) -> N<'b, D> {
    b.entry("random-walk", || {
        let s = stepped(b, u, p, a);
        b.mark(s, "a step forward or back", 0., Some("random-walk"));
        s
    })
}

static LAW: crate::law::Law = crate::law::Law::new("random-walk");

/// The random walk's own law, as a law called: a step of length `a` forward when the throw
/// `u` (even in 0..1) falls below the chance `p`, else back.
pub fn step(u: f64, p: f64, a: f64) -> f64 {
    LAW.gives(if u < p { a } else { -a })
}

/// The random walk's own law, as a law called: where a walk of the steps `steps` ends,
/// from where it began, each step added on head to tail.
pub fn walk_of(steps: &[[f64; 2]]) -> [f64; 2] {
    LAW.gives(
        steps
            .iter()
            .fold([0., 0.], |at, s| [at[0] + s[0], at[1] + s[1]]),
    )
}

/// [`step_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let u = b.draw(None, "u");
    step_of(&b, u, b.number(0.5), b.number(1.));
    b.finish()
}

const A: Letter<Pure> = Letter::new("a");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const R2: Letter<Pure> = Letter::new("r²");
const MSD: Letter<Pure> = Letter::new("mean r²");

/// One walker's formulas, run as an ensemble of walkers: at every step two coins, U for
/// across or up and V for forward or back, a fresh turn drawn on top of the throws U₀, V₀ it
/// started with; its place moved a step of length a that way, x ← x + [U < ½]·s,
/// y ← y + [U ≥ ½]·s with s = ±a; and over all walkers the mean of r² = x² + y².
pub fn walk_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(STEP, A);
    b.many(400, crate::step!(1. / WALK_RATE));
    let half = b.number(0.5);
    let one = b.number(1.);
    // The throws each walker started with, kept; a fresh turn moves them at every step.
    let kept = |name: &'static str| {
        let first = thrown(&b, None, "");
        let k = b.hold::<Pure>(Some(first), name);
        b.next(k, k);
        b.hush(k);
        (first, k)
    };
    let ((first_u, u0), (first_v, v0)) = (kept(U0.name), kept(V0.name));
    let u_now = thrown(&b, None, "U");
    b.hush(u_now);
    let turn_u = u_now - u0;
    b.term(turn_u, "random turns");
    let v_now = thrown(&b, None, "V");
    b.hush(v_now);
    // One coin, however often it is thrown: every throw is taken away with the one that sets
    // which way each step goes.
    for t in [first_u, first_v, u_now] {
        b.join(t, v_now);
    }
    let turn_v = v_now - v0;
    b.join(turn_v, turn_u);
    let u = b.named(u0 + turn_u, WHICH_AXIS);
    b.hush(u);
    let v = b.named(v0 + turn_v, WHICH_WAY);
    b.hush(v);
    let across = b.named(b.less(u, half), ACROSS);
    let s = b.named(stepped(&b, v, half, a), STEP_NODE);
    let x = b.hold::<Pure>(None, X.name);
    let y = b.hold::<Pure>(None, Y.name);
    b.next(x, x + across * s);
    b.next(y, y + (one - across) * s);
    let n = b.hold::<Pure>(None, N.name);
    b.next(n, n + one);
    let x2 = squared(&b, x);
    let y2 = squared(&b, y);
    b.join(y2, x2);
    let r2 = b.named(x2 + y2, R2);
    let msd = b.named(mean_of(&b, r2, MSD.name), MSD);
    b.root(msd);
    b.finish()
}

/// The walkers' middle on the stage and how far a unit of distance goes.
fn walk_scale(run: &Run) -> ([f32; 2], f32) {
    let reach = square_root_of(WALK_STEPS as f64) * run.get_param(0).max(1e-9) * 1.6;
    ([0.8, 0.5], (0.45 / reach) as f32)
}

fn walk_at(run: &Run, x: f64, y: f64) -> [f32; 2] {
    let (o, k) = walk_scale(run);
    [o[0] + x as f32 * k, o[1] + y as f32 * k]
}

/// Each walker's place on the stage, in order.
fn walkers_at(run: &Run) -> Vec<[f32; 2]> {
    let [xs, ys] = columns_of(run, [X.name, Y.name]);
    xs.iter()
        .zip(&ys)
        .map(|(x, y)| walk_at(run, *x, *y))
        .collect()
}

/// The walkers sized to the slider, started again after WALK_STEPS steps, each place kept.
fn walk_after(run: &mut Run) {
    run.resize(run.get_param(1).round() as usize);
    again_at(run, N.name, WALK_STEPS as f64);
    if run.get(N.name) < 0.5 {
        run.log.clear();
    }
    let n = run.get(N.name);
    if run.log.last().is_none_or(|p| p[0] < n) {
        let m = run.get(MSD.name);
        run.log.push([n, m]);
    }
    run.spots = walkers_at(run);
}

/// The law n·a² and its chance spread for this many walkers: the mean of r² over N walkers
/// spreads by a²·√((n² − n)/N) (the fourth moment of a walk of unit steps in a plane).
fn walk_law(run: &Run) -> (f64, f64) {
    let (a2, n, m) = (
        run.get_param(0).powi(2),
        run.get(N.name),
        run.members() as f64,
    );
    (n * a2, a2 * ((n * n - n).max(0.) / m).sqrt())
}

fn walk_rows(run: &Run) -> Vec<Observable> {
    let (law, sd) = walk_law(run);
    vec![
        Row::new("mean square distance", run.q(MSD))
            .against(pure(law))
            .spread(pure(sd))
            .row(),
        Count::new("steps", run.get(N.name).round().max(0.) as u64, "steps").row(),
    ]
}

fn walk_draw(run: &Run, stage: &mut Stage) {
    let (o, k) = walk_scale(run);
    let (law, _) = walk_law(run);
    stage.ring(o, law.sqrt() as f32 * k, 0.0025, ink::INK, 0.5, 0.2);
    let m = run.get(MSD.name).max(0.).sqrt() as f32 * k;
    stage.ring(o, m, 0.002, ink::VIOLET, 0.8, 0.3);
    // The watched walker's way so far, from its kept places.
    let n = run.get(N.name) as usize;
    let pts: Vec<[f32; 2]> = run
        .paired_history(X, Y)
        .iter()
        .rev()
        .take(n + 1)
        .map(|p| walk_at(run, p[0], p[1]))
        .collect();
    stage.path(&pts, 0.0018, ink::GOLD, 0.6, 0.2);
    let watched = run.watched();
    let count = run.spots.len().max(1);
    for (i, p) in run.spots.iter().enumerate() {
        let c = ink::mix(ink::VIOLET, ink::COOL, i as f32 / count as f32);
        if i == watched {
            kit::ball(stage, *p, 0.012, ink::GOLD, 0.6);
        } else {
            stage.disc(*p, 0.008, c, 1., 0.8);
        }
    }
    stage.disc(o, 0.005, ink::INK, 1., 0.5);
    kit::note(
        stage,
        format!("{} walkers, {} steps", run.members(), run.get(N.name)),
    );
}

fn walk_plot(run: &Run) -> Plot {
    square_plot(
        run.get_param(0).powi(2),
        WALK_STEPS as f64,
        run.log.clone(),
        true,
    )
}

/// The walkers' mean square distance, `squares` by step, over `top` steps of length² `a2`;
/// with the law n·a² when `law` (walkers nothing stops).
fn square_plot(a2: f64, top: f64, squares: Vec<[f64; 2]>, law: bool) -> Plot {
    let peak = squares.iter().map(|p| p[1]).fold(top * a2 * 1.3, f64::max);
    let mut series = vec![Series::measured(
        "walkers",
        Trace::Line,
        squares,
        ink::VIOLET,
    )];
    if law {
        series.push(Series::law("the law", 0., top, 2, |n| n * a2));
    }
    Plot {
        x: Axis::new("steps", 0., top),
        y: Axis::new("mean square distance", 0., peak),
        series,
    }
}

/// The watched walker's formulas at it, the gathered mean on its ring.
fn walk_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.8, 0.5]);
    let (o, k) = walk_scale(run);
    let ring = run.get(MSD.name).max(0.).sqrt() as f32 * k;
    algebra::places(
        run,
        &[
            X.at(me),
            Y.at(me),
            WHICH_AXIS.at(me),
            WHICH_WAY.at(me),
            ACROSS.at(me),
            STEP_NODE.at(me),
            U0.at(me),
            V0.at(me),
            R2.at(me),
            A.at(me),
            MSD.at([o[0] + ring * 0.71, o[1] - ring * 0.71]),
            N.at([0.1, 0.07]),
        ],
    )
}

pub static WALK_SPEC: Spec = Spec {
    after: Some(walk_after),
    ..Spec::new(walk_form, walk_rows, walk_draw, walk_plot, walk_places)
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Walkers a slider made anew owe nothing of the last walk's step: after six tenths of a
    /// step, a new step length, then half a step, none has stepped.
    #[test]
    fn walkers_a_slider_made_anew_owe_nothing_of_the_last_step() {
        let mut w = Walk::new(Walkers::new(1, 400, true, 1., 240));
        w.advance(crate::dt!(0.6 / WALK_RATE));
        w.set(&[2., 400.]);
        w.advance(crate::dt!(0.5 / WALK_RATE));
        assert_eq!(w.walkers.steps, 0);
        // The push likewise.
        let mut w = Walk::new(Walkers::new(1, 400, true, 1., 240));
        w.advance(crate::dt!(0.6 / WALK_RATE));
        w.poke();
        w.advance(crate::dt!(0.5 / WALK_RATE));
        assert_eq!(w.walkers.steps, 0);
    }

    #[test]
    fn the_mean_square_grows_as_the_steps_and_not_without_turns() {
        let mut w = Walkers::new(1, 3000, true, 1.5, 0);
        for _ in 0..100 {
            w.step_all();
        }
        assert!(
            (w.mean_square() / w.law() - 1.).abs() < 0.06,
            "{}",
            w.mean_square()
        );
        let mut straight = Walkers::new(1, 300, true, 1.5, 0);
        straight.turns = false;
        for _ in 0..100 {
            straight.step_all();
        }
        // Without turns: the square of the steps, a hundred times the law.
        assert!((straight.mean_square() / (straight.law() * 100.) - 1.).abs() < 1e-9);
    }

    /// A walk held by a holder that steps its walkers itself and puts them between its own
    /// walls (walking town wraps them round its town) plots every step it took, each where
    /// the walkers stood after it, walls and all, the last what its row reads now.
    #[test]
    fn a_held_walk_stepped_by_its_holder_plots_each_step_as_its_row_read_it() {
        let mut w = Walk::new(Walkers::new(3, 50, true, 0.03, 0));
        w.free = false;
        // A holder that never starts it again walks on past its own start-again.
        w.limit = 20;
        let mut read = Vec::new();
        for _ in 0..30 {
            w.walkers.step_all();
            for p in &mut w.walkers.pos {
                p[0] = p[0].rem_euclid(0.05);
                p[1] = p[1].rem_euclid(0.05);
            }
            read.push(w.observables().first().map_or(f64::NAN, Observable::value));
        }
        let plot = w.plot();
        let walked = plot.series.first().map(|s| s.points.clone());
        assert_eq!(
            walked
                .as_ref()
                .map(|p| p.iter().map(|q| q[1]).collect::<Vec<_>>()),
            Some(read),
            "{walked:?}"
        );
        assert!(walked.is_some_and(|p| p.iter().all(|q| q[0] >= plot.x.min && q[0] <= plot.x.max)));
    }

    #[test]
    fn the_formed_walkers_mean_square_is_the_steps_within_its_chance_spread() {
        let mut m = Algebra::seeded(&WALK_SPEC, WALK_PARAMS, 4);
        m.run.resize(2000);
        m.run.step(crate::dt!(100. / WALK_RATE + 1e-9));
        let (law, sd) = walk_law(&m.run);
        assert_eq!(m.run.get("n"), 100.);
        let got = m.run.get("mean r²");
        assert!((got - law).abs() < 3. * sd, "{got} vs {law} ± {sd}");
        // The same seed walks the same way; another seed does not.
        let mut again = Algebra::seeded(&WALK_SPEC, WALK_PARAMS, 4);
        again.run.resize(2000);
        again.run.step(crate::dt!(100. / WALK_RATE + 1e-9));
        assert_eq!(again.run.get("mean r²"), got);
        let mut other = Algebra::seeded(&WALK_SPEC, WALK_PARAMS, 5);
        other.run.resize(2000);
        other.run.step(crate::dt!(100. / WALK_RATE + 1e-9));
        assert_ne!(other.run.get("mean r²"), got);
    }
}
