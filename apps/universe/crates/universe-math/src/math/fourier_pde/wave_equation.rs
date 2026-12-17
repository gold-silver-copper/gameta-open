//! A string of many small pieces, each pulled by its neighbours: the wave equation as one
//! piece's formulas and its coupling, run as a lattice of every piece. A pulse splits in two
//! halves that travel at one speed and turn over at the held ends (d'Alembert).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::math::differential::restoring;
use crate::math::functions::exp_of;
use crate::math::number::squared;
use crate::math::vector_calculus::slope_along;
use crate::math::{Method, pure};
use crate::units::{Pure, Q};
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, curve, ink,
};
use crate::{Range, Row, Slider, kit};

pub const PIECES: usize = 240;

/// A string of pieces between two fixed ends, its length 1.
#[derive(Clone)]
pub struct Field {
    u: Vec<f64>,
    old: Vec<f64>,
    /// Wave speed, lengths a second.
    pub c: f64,
    pub time: f64,
    /// How much of its motion a piece loses a second.
    pub damping: f64,
    /// The left end, when something moves it.
    driven: Option<Q<Pure>>,
    /// The right end free to move (it follows the piece beside it) instead of held.
    pub free_end: bool,
    /// Whether each piece is pulled by its neighbours (the wave equation's own term).
    pull: bool,
}

impl Field {
    pub fn new(c: f64) -> Self {
        Self {
            u: vec![0.; PIECES + 1],
            old: vec![0.; PIECES + 1],
            c,
            time: 0.,
            damping: 0.,
            driven: None,
            free_end: false,
            pull: true,
        }
    }
    /// The pieces' heights, from the left end to the right.
    pub fn heights(&self) -> &[f64] {
        &self.u
    }
    /// Move the left end to `at` (none: held).
    pub fn drive(&mut self, at: Option<Q<Pure>>) {
        self.driven = at;
    }
    pub fn dx(&self) -> f64 {
        1. / PIECES as f64
    }
    /// Set the string to a shape, at rest.
    pub fn shape(&mut self, f: impl Fn(f64) -> f64) {
        let dx = self.dx();
        for (i, (u, o)) in self.u.iter_mut().zip(self.old.iter_mut()).enumerate() {
            let x = i as f64 * dx;
            *u = if i == 0 || (i == PIECES && !self.free_end) {
                0.
            } else {
                f(x)
            };
            *o = *u;
        }
        self.time = 0.;
    }
    /// One step: each piece accelerated by how far it is from its neighbours' middle.
    pub fn tick(&mut self, h: crate::Dt) {
        let r = if self.pull {
            (self.c * h.s() / self.dx()).powi(2)
        } else {
            0.
        };
        let keep = 1. - self.damping * h.s();
        let mut next = vec![0.; self.u.len()];
        for (i, n) in next.iter_mut().enumerate().take(PIECES).skip(1) {
            let (Some(l), Some(m), Some(rr), Some(o)) = (
                self.u.get(i - 1),
                self.u.get(i),
                self.u.get(i + 1),
                self.old.get(i),
            ) else {
                continue;
            };
            *n = m + (m - o) * keep + r * (l + rr - 2. * m);
        }
        self.time += h.s();
        if let (Some(d), Some(first)) = (self.driven, next.first_mut()) {
            *first = d.value();
        }
        if self.free_end {
            let beside = next.get(PIECES - 1).copied().unwrap_or(0.);
            if let Some(last) = next.last_mut() {
                *last = beside;
            }
        }
        self.old = std::mem::replace(&mut self.u, next);
    }
    /// Run `dt` seconds in steps short enough to be stable.
    pub fn advance(&mut self, dt: crate::Dt, drive: impl Fn(f64) -> Option<f64>) {
        let h = 0.9 * self.dx() / self.c.max(1e-9);
        let n = (dt.s() / h).ceil() as usize;
        let h = if n > 0 {
            dt / n as f64
        } else {
            crate::Dt::ZERO
        };
        for _ in 0..n.min(20_000) {
            self.driven = drive(self.time).map(Q::new);
            self.tick(h);
        }
    }
    pub fn at(&self, x: f64) -> f64 {
        let i = (x / self.dx()).round().clamp(0., PIECES as f64) as usize;
        self.u.get(i).copied().unwrap_or(0.)
    }
    pub fn points(&self) -> Vec<[f64; 2]> {
        let dx = self.dx();
        self.u
            .iter()
            .enumerate()
            .map(|(i, u)| [i as f64 * dx, *u])
            .collect()
    }
    pub fn draw_string(&self, stage: &mut Stage, y: f32, k: f32, color: crate::Rgb) {
        let pts: Vec<[f32; 2]> = self
            .points()
            .iter()
            .map(|p| [0.1 + 1.4 * p[0] as f32, y - k * p[1] as f32])
            .collect();
        stage.path(&pts, 0.003, color, 1., 0.7);
        for x in [0.1, 1.5] {
            stage.disc([x, y], 0.008, ink::WALL, 1., 0.);
        }
    }
}

/// The pieces of the string a lattice runs: every piece between the two held ends.
const MOVING: usize = PIECES - 1;

const WAVE_SPEED: Slider<Pure> = Slider::new(0, Range::new("wave speed", 0.1, 0.6, 0.25));
const WIDTH_OF_THE_BUMP: Slider<Pure> =
    Slider::new(1, Range::new("width of the bump", 0.02, 0.1, 0.04));
const WHERE_IT_IS_LET_GO: Slider<Pure> =
    Slider::new(2, Range::new("where it is let go", 0.2, 0.8, 0.35));

pub const PULSE_PARAMS: &[Param] = &[
    WAVE_SPEED.param,
    WIDTH_OF_THE_BUMP.param,
    WHERE_IT_IS_LET_GO.param,
];

const U: Letter<Pure> = Letter::new("u");
const V: Letter<Pure> = Letter::new("v");
const X: Letter<Pure> = Letter::new("x");
const J: Letter<Pure> = Letter::new("j");
const U0: Letter<Pure> = Letter::new("u₀");
const X0: Letter<Pure> = Letter::new("x₀");
const W: Letter<Pure> = Letter::new("w");
const C: Letter<Pure> = Letter::new("c");
const U_J_MINUS_1: Letter<Pure> = Letter::new("u(j − 1)");
const U_J_PLUS_1: Letter<Pure> = Letter::new("u(j + 1)");
const DELTA_2U: Letter<Pure> = Letter::new("δ²u");
const A: Letter<Pure> = Letter::new("a");
const DELTA_X: Letter<Pure> = Letter::new("Δx");

/// One piece of the string and its coupling, run as a lattice of every piece between the
/// ends: its height u = ∫v dt from the bump u₀ = exp(−((x − x₀)/w)²) at its place
/// x = j·Δx (the square the power's own law, e the exponential's), its speed v = ∫a dt, its pull
/// a = c²·δ²u/Δx², δ²u = u(j − 1) + u(j + 1) − 2·u read from its two neighbours (0 past the held
/// ends; the Laplacian's own law, the wave equation's own entry); beside it, the same pull as
/// the piece's own pull back to the middle, −(2c²/Δx²)·u (the oscillator's own law), and its
/// neighbours' push.
pub fn wave_form() -> Form {
    let b = Build::<Pure>::new();
    let c = b.slider(WAVE_SPEED, C);
    let w = b.slider(WIDTH_OF_THE_BUMP, W);
    let x0 = b.slider(WHERE_IT_IS_LET_GO, X0);
    b.lattice(MOVING);
    let j = b.site();
    let dx = b.constant_as(1. / PIECES as f64, DELTA_X);
    let x = b.named(j * dx, X);
    let sq = squared(&b, (x - x0) / w);
    let u0 = b.named(exp_of(&b, -sq), U0);
    let u = b.named(b.integral::<Pure>(Some(u0)), U);
    let v = b.named(b.integral::<Pure>(None), V);
    let left = b.neighbour(u, -1, "u(j − 1)");
    let right = b.neighbour(u, 1, "u(j + 1)");
    let c2 = c * c;
    b.named(left + right - b.number(2.) * u, DELTA_2U);
    let (bend, a) = pulled(&b, c2, u, &[left, right], dx);
    b.name::<Pure>(bend, "δ²u/Δx²");
    let a = b.named(a, A);
    let k = c2 / (dx * dx);
    let own = restoring(&b, b.number(2.) * k, u);
    b.hush(b.name::<Pure>(own, "its own pull back"));
    b.hush(b.name::<Pure>(
        own + k * (left + right),
        "own pull and the neighbours' push",
    ));
    b.feed(u, v);
    b.feed(v, a);
    b.root(u);
    b.finish()
}

/// A piece's bend (Σ neighbours − k·u)/step² (the Laplacian's own law) and its acceleration
/// c² times it, its neighbours' pull: the wave equation's lens and its entry both compute
/// through it.
#[allow(clippy::type_complexity)]
fn pulled<'b, T: crate::units::Unit, C, D, L>(
    b: &'b Build<T>,
    c2: crate::algebra::N<'b, C>,
    u: crate::algebra::N<'b, D>,
    neighbours: &[crate::algebra::N<'b, D>],
    step: crate::algebra::N<'b, L>,
) -> (
    crate::algebra::N<'b, crate::math::vector_calculus::Bend<D, L>>,
    crate::algebra::N<
        'b,
        <C as crate::units::Times<crate::math::vector_calculus::Bend<D, L>>>::Out,
    >,
)
where
    D: crate::units::Dimension + crate::units::Per<<L as crate::units::Times<L>>::Out>,
    L: crate::units::Times<L>,
    C: crate::units::Times<crate::math::vector_calculus::Bend<D, L>>,
    crate::units::One: crate::units::Times<D, Out = D>,
{
    let bend = crate::math::vector_calculus::laplacian_on(b, u, neighbours, step);
    (bend, c2 * bend)
}

/// At the right half's front, half a width ahead of its top: the piece's speed by the
/// lattice, and by d'Alembert's law's slope in time (the partial derivative's own law).
fn front_speed(run: &Run) -> Option<(f64, f64)> {
    let x = right_peak(run)? + run.get_param(1) / 2.;
    let site = (x * PIECES as f64).round() as usize;
    let v = run.form.named("v").map(|i| run.along(i))?;
    let lattice = *v.get(site.checked_sub(1)?)?;
    let p = |i| run.get_param(i);
    let law = slope_along(
        |q| dalembert(p(0), p(1), p(2), q[0], site as f64 / PIECES as f64),
        [run.t(), 0., 0.],
        0,
    );
    Some((lattice, law))
}

/// The string on the stage: its ends' x, its rest height and how far a unit height lifts it.
const STRING: (f32, f32, f32, f32) = (0.1, 1.5, 0.4, 0.26);
/// The enlarged view of the watched piece and its neighbours: its middle, the gap between
/// pieces, how many pieces each side.
const LOUPE: ([f32; 2], f32, i32) = ([0.8, 0.8], 0.1, 2);

fn on_string(x: f64, u: f64) -> [f32; 2] {
    let (x0, x1, y, k) = STRING;
    [x0 + (x1 - x0) * x as f32, y - k * u as f32]
}

/// Every piece's height, the held ends included, by place.
fn heights(run: &Run) -> Vec<[f64; 2]> {
    let u = run.along(run.form.root);
    let dx = 1. / PIECES as f64;
    std::iter::once([0., 0.])
        .chain(u.iter().enumerate().map(|(s, u)| [(s + 1) as f64 * dx, *u]))
        .chain(std::iter::once([1., 0.]))
        .collect()
}

static LAW: crate::law::Law = crate::law::Law::new("wave-equation");

/// The wave equation's own law, as a law called: a string of length 1 held at its ends, let go
/// at rest from the shape `shape` (0 at its ends), at `x` and `t`: half the shape running each
/// way at the speed `c`, turned over at each end (d'Alembert's law).
pub fn split_halves(shape: impl Fn(f64) -> f64, c: f64, t: f64, x: f64) -> f64 {
    let odd = |y: f64| {
        let y = y.rem_euclid(2.);
        if y <= 1. { shape(y) } else { -shape(2. - y) }
    };
    LAW.gives(0.5 * (odd(x - c * t) + odd(x + c * t)))
}

/// d'Alembert's law: half the bump each way, turned over at a held end (odd images,
/// period 2).
pub fn dalembert(c: f64, w: f64, at: f64, t: f64, x: f64) -> f64 {
    let f = |y: f64| (-((y - at) / w).powi(2)).exp();
    let odd = |y: f64| {
        let y = y.rem_euclid(2.);
        if y <= 1. { f(y) } else { -f(2. - y) }
    };
    0.5 * (odd(x - c * t) + odd(x + c * t))
}

fn law_now(run: &Run, x: f64) -> f64 {
    let p = |i| run.get_param(i);
    dalembert(p(0), p(1), p(2), run.t(), x)
}

/// Where the right-going half's top is, while it has left the left half and not yet
/// reached the end.
fn right_peak(run: &Run) -> Option<f64> {
    let (c, w, at) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let ct = c * run.t();
    if at + ct > 0.95 || ct < 3. * w {
        return None;
    }
    heights(run)
        .into_iter()
        .filter(|p| p[0] > at + ct / 2.)
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .map(|p| p[0])
}

/// The step short enough for the string to stay whole (a wave crosses less than a piece a
/// step), speeds first; let go again once the waves have crossed four times. The piece
/// watched is the highest of the right-going half (of the whole string once it has turned).
fn pulse_after(run: &mut Run) {
    let c = run.get_param(0).max(1e-3);
    run.steps.method = Method::Symplectic;
    run.steps.h = crate::Step::new(0.9 / PIECES as f64 / c).unwrap_or(run.steps.h);
    run.steps.what = ("height", crate::units::Measure::PURE);
    if c * run.t() > 4. {
        run.restart();
    }
    let top = right_peak(run).or_else(|| {
        heights(run)
            .into_iter()
            .max_by(|a, b| a[1].abs().total_cmp(&b[1].abs()))
            .map(|p| p[0])
    });
    let site = (top.unwrap_or(0.5) * PIECES as f64)
        .round()
        .clamp(1., MOVING as f64) as usize
        - 1;
    run.watch(site);
}

fn pulse_rows(run: &Run) -> Vec<Observable> {
    let (c, w, at) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let ct = c * run.t();
    let mut out = vec![
        Row::new(
            "a, its own pull back and its neighbours' push",
            pure(run.get("own pull and the neighbours' push")),
        )
        .against(pure(run.get("a")))
        .row(),
        Row::new("time", pure(run.t())).row(),
    ];
    if let Some(x) = right_peak(run) {
        out.insert(
            0,
            Row::new("right half's top at", pure(x))
                .against(pure(at + ct))
                .row(),
        );
    }
    if let Some((lattice, law)) = front_speed(run) {
        out.push(
            Row::new("speed at the front, by the law's slope in time", pure(law))
                .against(pure(lattice))
                .row(),
        );
    }
    if ct > 3. * w && at + ct < 0.95 {
        let top = heights(run).iter().map(|p| p[1]).fold(0., f64::max);
        out.push(
            Row::new("height of a half", pure(top))
                .against(pure(0.5))
                .row(),
        );
    }
    out
}

/// The watched piece and its neighbours enlarged: each a bead, their heights from the
/// watched one's multiplied by `gain`, joined by springs; the pull a drawn from the piece
/// to its neighbours' middle, where it pulls it. The beads' places on the stage.
fn loupe(run: &Run) -> (Vec<[f32; 2]>, f32) {
    let (mid, gap, side) = LOUPE;
    let u = run.along(run.form.root);
    let s = run.watched() as i32;
    let at = |d: i32| {
        usize::try_from(s + d)
            .ok()
            .and_then(|k| u.get(k).copied())
            .unwrap_or(0.)
    };
    let here = at(0);
    let spread = (-side..=side)
        .map(|d| (at(d) - here).abs())
        .fold(1e-6, f64::max);
    let gain = (0.06 / spread).clamp(1., 1e5) as f32;
    let beads = (-side..=side)
        .map(|d| {
            [
                mid[0] + gap * d as f32,
                mid[1] - gain * (at(d) - here) as f32,
            ]
        })
        .collect();
    (beads, gain)
}

fn pulse_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, y, _) = STRING;
    let law: Vec<[f32; 2]> = curve(0., 1., 240, |x| law_now(run, x))
        .iter()
        .map(|p| on_string(p[0], p[1]))
        .collect();
    stage.path(&law, 0.0015, ink::INK, 0.5, 0.);
    let pts: Vec<[f32; 2]> = heights(run).iter().map(|p| on_string(p[0], p[1])).collect();
    kit::glow_path(stage, &pts, 0.003, ink::VIOLET, 1.);
    for x in [x0, x1] {
        stage.disc([x, y], 0.009, ink::WALL, 1., 0.);
    }
    // The watched piece on the string, and the loupe drawn from it.
    let s = run.watched();
    let dx = 1. / PIECES as f64;
    let piece = on_string((s + 1) as f64 * dx, run.get("u"));
    let (beads, gain) = loupe(run);
    let (mid, gap, side) = LOUPE;
    let r = gap * (side as f32 + 0.7);
    stage.ring(mid, r, kit::pen::FINE, ink::DIM, 0.8, 0.);
    stage.line(
        piece,
        [mid[0], mid[1] - r],
        kit::pen::HAIR,
        ink::DIM,
        0.7,
        0.,
    );
    stage.disc(piece, 0.009, ink::GOLD, 1., 0.5);
    for w in beads.windows(2) {
        if let [a, b] = w {
            kit::Spring {
                from: *a,
                to: *b,
                coils: 4,
                radius: 0.012,
            }
            .draw(stage);
        }
    }
    for (k, b) in beads.iter().enumerate() {
        let watched = k == side as usize;
        let c = if watched { ink::GOLD } else { ink::VIOLET };
        kit::ball(stage, *b, if watched { 0.014 } else { 0.01 }, c, 0.3);
    }
    let (Some(l), Some(m), Some(rr)) = (
        beads.get(side as usize - 1),
        beads.get(side as usize),
        beads.get(side as usize + 1),
    ) else {
        return;
    };
    // The pull: from the piece toward its neighbours' middle, as δ²u has it.
    let pull = [m[0], m[1] - gain * (run.get("δ²u") / 2.) as f32];
    stage.line(*l, *rr, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    if run.form.named("δ²u").is_some_and(|i| run.present(i)) && (pull[1] - m[1]).abs() > 0.004 {
        stage.arrow(*m, pull, kit::pen::LINE, ink::HOT, 0.95, 0.5);
    }
    stage.tag(
        [mid[0], mid[1] + r + 0.035],
        format!(
            "piece {} and its neighbours, heights ×{gain}",
            s + 1,
            gain = crate::short(gain)
        ),
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [x0, 0.08],
        format!("{MOVING} pieces, each pulled by its two neighbours"),
        ink::MUTED,
        Anchor::Start,
    );
}

fn pulse_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("along the string", 0., 1.).word("lengths"),
        y: Axis::new("height", -1.1, 1.1),
        series: vec![
            Series::measured("string", Trace::Line, heights(run), ink::VIOLET),
            Series::law("d'Alembert", 0., 1., 240, |x| law_now(run, x)),
        ],
    }
}

/// The piece's height and speed at it on the string, its place below it, the bump where it
/// was let go, its neighbours and pull in the loupe, the speed at the right half's top.
fn pulse_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let dx = 1. / PIECES as f64;
    let x = (run.watched() + 1) as f64 * dx;
    let piece = on_string(x, run.get("u"));
    let (beads, gain) = loupe(run);
    let (mid, _, side) = LOUPE;
    let bead = |d: i32| beads.get((side + d) as usize).copied().unwrap_or(mid);
    let m = bead(0);
    let pull = [m[0], m[1] - gain * (run.get("δ²u") / 2.) as f32];
    let at = run.get_param(2);
    let top = right_peak(run).unwrap_or(at + run.get_param(0) * run.t());
    algebra::places(
        run,
        &[
            U.at(piece),
            V.at([piece[0], piece[1] - 0.03]),
            X.at(on_string(x, 0.)),
            J.at(on_string(x, 0.)),
            U0.at(on_string(at, 1.)),
            X0.at(on_string(at, 0.)),
            W.at(on_string(at + run.get_param(1), 0.)),
            C.at(on_string(top.min(1.), 0.5)),
            U_J_MINUS_1.at(bead(-1)),
            U_J_PLUS_1.at(bead(1)),
            DELTA_2U.at(pull),
            A.at(pull),
            DELTA_X.at([(m[0] + bead(1)[0]) / 2., mid[1] + 0.03]),
        ],
    )
}

fn pulse_spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let (beads, _) = loupe(run);
    vec![beads.get(LOUPE.2 as usize).copied()]
}

pub static PULSE_SPEC: Spec = Spec {
    after: Some(pulse_after),
    spots: pulse_spots,
    ..Spec::new(wave_form, pulse_rows, pulse_draw, pulse_plot, pulse_places)
};

/// The rows are judged while the halves run apart, before the right one reaches its end.
static PULSE_PARTS: &[Switch] = &[Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(1.5)];

pub const WAVE_EQUATION: crate::Lens = crate::Lens {
    params: PULSE_PARAMS,
    switches: PULSE_PARTS,
    offer: Some(offered),
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("wave-equation", |_| {
        Box::new(Algebra::new(&PULSE_SPEC, PULSE_PARAMS))
    })
};

/// The string seen by itself, when another model holds it.
impl Model for Field {
    fn set(&mut self, _: &[f64]) {}
    /// Its medium is its holder's: held, it takes only the neighbours' pull's switch.
    fn settable(&self) -> bool {
        false
    }
    /// The neighbours' pull, the wave equation's own term, taken away inside a holder.
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.pull = on;
        }
    }
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("height in the middle", pure(self.at(0.5))).row(),
            Row::new("wave speed", pure(self.c)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.draw_string(stage, 0.5, 0.3, ink::VIOLET);
        stage.tag(
            [0.1, 0.12],
            format!("{PIECES} pieces, each pulled by its two neighbours"),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("along the string", 0., 1.).word("lengths"),
            y: Axis::around("height", self.u.iter().copied().chain([-0.1, 0.1])),
            series: vec![Series::measured(
                "string",
                Trace::Line,
                self.points(),
                ink::VIOLET,
            )],
        }
    }
}

/// The wave equation's own law on a lattice, as a part of another lens's form: a piece's
/// acceleration c²·(left + right − 2u)/step², its neighbours' pull (by the Laplacian's own
/// law), marked there as this lens.
pub fn wave_pull<'b, T: crate::units::Unit, C, D, L>(
    b: &'b Build<T>,
    c2: crate::algebra::N<'b, C>,
    u: crate::algebra::N<'b, D>,
    neighbours: &[crate::algebra::N<'b, D>],
    step: crate::algebra::N<'b, L>,
) -> crate::algebra::N<'b, <C as crate::units::Times<crate::math::vector_calculus::Bend<D, L>>>::Out>
where
    D: crate::units::Dimension + crate::units::Per<<L as crate::units::Times<L>>::Out>,
    L: crate::units::Times<L>,
    C: crate::units::Times<crate::math::vector_calculus::Bend<D, L>>,
    crate::units::One: crate::units::Times<D, Out = D>,
{
    b.part("wave-equation", "pulled by its neighbours", 0., || {
        pulled(b, c2, u, neighbours, step).1
    })
}

/// [`wave_pull`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    wave_pull(&b, k(2.), k(1.), &[k(0.5), k(2.)], k(0.5));
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    use std::f64::consts::PI;

    fn worst(run: &Run) -> f64 {
        heights(run)
            .iter()
            .map(|p| (p[1] - law_now(run, p[0])).abs())
            .fold(0., f64::max)
    }

    #[test]
    fn a_bump_splits_in_two_halves_at_the_wave_speed() {
        let mut m = Algebra::new(&PULSE_SPEC, PULSE_PARAMS);
        for _ in 0..72 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(worst(&m.run) < 0.04, "{}", worst(&m.run));
        // Past both ends and back: the halves come back turned over.
        for _ in 0..408 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(m.run.t() > 7.9, "{}", m.run.t());
        assert!(worst(&m.run) < 0.12, "{}", worst(&m.run));
        // Without the pull of the neighbours the bump stands where it was let go.
        let pull = crate::algebra::derived(&WAVE_EQUATION)
            .switches
            .iter()
            .position(|s| s.removes == crate::Removes::Part("laplacian"))
            .unwrap_or(0);
        m.switch(pull, false);
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        let u0 = heights(&m.run)
            .iter()
            .map(|p| (p[1] - (-((p[0] - 0.35) / 0.04f64).powi(2)).exp()).abs())
            .fold(0., f64::max);
        assert!(u0 < 1e-9, "{u0}");
    }

    #[test]
    fn the_lattice_swings_in_its_slowest_way_at_its_closed_form_rate() {
        // Every piece let go in the shape sin(π·j/(n + 1)) swings as that shape times
        // cos ω·t, ω = (2c/Δx)·sin(π/(2(n + 1))): the lattice's own normal mode.
        let mut f = wave_form();
        let n1 = (MOVING + 1) as f64;
        let j = f.named("j").unwrap_or(0);
        let k = f.constant(PI / n1, "k");
        let arg = f.product(&[k, j]);
        let s = f.sin(arg);
        if let Some(u) = f.named("u") {
            f.nodes[u].args[1] = s;
            f.root = u;
        }
        let c = 0.25;
        let dx = 1. / PIECES as f64;
        let mut run = Run::new(f, &[c, 0.04, 0.35], crate::step!(0.002));
        run.steps.method = Method::Rk4;
        let w = 2. * c / dx * (PI / (2. * n1)).sin();
        run.step(crate::dt!(1.7));
        let t = run.t();
        let u = run.along(run.form.root);
        let off = u
            .iter()
            .enumerate()
            .map(|(s, u)| (u - (PI * (s + 1) as f64 / n1).sin() * (w * t).cos()).abs())
            .fold(0., f64::max);
        assert!(off < 1e-6, "{off}");
        // Each piece reads its own neighbours: the middle one's δ²u is its closed form.
        run.watch(MOVING / 2);
        let mid = (MOVING / 2 + 1) as f64;
        let law = (w * t).cos()
            * ((PI * (mid - 1.) / n1).sin() + (PI * (mid + 1.) / n1).sin()
                - 2. * (PI * mid / n1).sin());
        assert!((run.get("δ²u") - law).abs() < 1e-9, "{}", run.get("δ²u"));
    }
}
