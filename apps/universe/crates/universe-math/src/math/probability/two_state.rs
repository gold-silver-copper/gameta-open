//! Chance events among counted things: each kind of event happens at a rate
//! set by how many of what it needs are there, and the next is drawn as a
//! memoryless wait (the stochastic simulation algorithm). With things that
//! hop between two states, the share in each relaxes exponentially to the
//! ratio of the rates.

use super::{chance_given, chance_to_end, mean_of, thrown};
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec};
use crate::kit;
use crate::math::linear::row_times;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Pieces;
use crate::{
    Anchor, Axis, Dice, Model, Observable, Param, Plot, Rgb, Series, Stage, Tape, Trace, ink,
};

const S: Letter<Pure> = Letter::new("S");
const U: Letter<Pure> = Letter::new("U");
const HOPS_ON: Letter<Pure> = Letter::new("hops on");
const HOPS_BACK: Letter<Pure> = Letter::new("hops back");
const P_ON_OFF: Letter<Pure> = Letter::new("P(on | off)");
const P_OFF_ON: Letter<Pure> = Letter::new("P(off | on)");
const M: Letter<Pure> = Letter::new("m");
const SHARE_ON: Letter<Pure> = Letter::new("share on");
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");

/// One kind of event: what it uses up, what it makes, and its rate constant, a rate (none or
/// more), so no constant is set against another's.
#[derive(Clone, Debug)]
pub struct Reaction {
    pub uses: Vec<usize>,
    pub makes: Vec<usize>,
    pub k: crate::Rate,
}

impl Reaction {
    /// Its constant `k`: none where it is no rate.
    pub fn new(uses: &[usize], makes: &[usize], k: f64) -> Self {
        Self {
            uses: uses.to_vec(),
            makes: makes.to_vec(),
            k: crate::Rate::or_none(k),
        }
    }
    /// Its rate at the amounts `amount` of each kind: its constant times the ways to pick what
    /// it uses (a kind used twice is picked as a pair: n(n − 1)/2).
    pub fn rate_at(&self, amount: impl Fn(usize) -> f64) -> f64 {
        self.uses
            .iter()
            .enumerate()
            .fold(self.k.per(), |a, (i, s)| {
                let taken = self.uses.iter().take(i).filter(|x| *x == s).count() as f64;
                a * ((amount(*s) - taken).max(0.) / (taken + 1.))
            })
    }
}

/// Counted things and the events among them.
#[derive(Clone)]
pub struct Events {
    pub names: Vec<(&'static str, Rgb)>,
    pub counts: Vec<u64>,
    pub reactions: Vec<Reaction>,
    /// How often each kind of event has happened.
    pub fired: Vec<u64>,
    pub time: f64,
    pub traces: Vec<Tape>,
    pub dice: Dice,
}

impl Events {
    pub fn new(
        seed: u64,
        names: &[(&'static str, Rgb)],
        counts: &[u64],
        reactions: Vec<Reaction>,
    ) -> Self {
        let mut e = Self {
            names: names.to_vec(),
            counts: counts.to_vec(),
            fired: vec![0; reactions.len()],
            reactions,
            time: 0.,
            traces: names.iter().map(|_| Tape::new(600)).collect(),
            dice: Dice::new(seed),
        };
        e.record();
        e
    }
    pub fn count(&self, i: usize) -> u64 {
        self.counts.get(i).copied().unwrap_or(0)
    }
    /// Event `i`'s rate constant set to `k`, none where it is no rate (no such event: nothing).
    pub fn set_rate(&mut self, i: usize, k: f64) {
        if let Some(r) = self.reactions.get_mut(i) {
            r.k = crate::Rate::or_none(k);
        }
    }
    /// Fill again with these counts, from time zero.
    pub fn refill(&mut self, counts: &[u64]) {
        self.counts = counts.to_vec();
        self.time = 0.;
        self.fired.iter_mut().for_each(|f| *f = 0);
        self.traces.iter_mut().for_each(Tape::clear);
        self.record();
    }
    /// The rate of one event: its constant times the ways to pick what it uses, at most the
    /// most a rate holds.
    pub fn propensity(&self, r: &Reaction) -> f64 {
        crate::Rate::saturating(r.rate_at(|s| self.count(s) as f64)).per()
    }
    pub fn record(&mut self) {
        for (i, t) in self.traces.iter_mut().enumerate() {
            t.push_timed([self.time, self.counts.get(i).copied().unwrap_or(0) as f64]);
        }
    }
    /// Events until `dt` more of the model's time has passed (at most `cap` of them, each
    /// waited for within the frame's own time, nothing drawn in a frame of none, the total rate
    /// at most the most a rate holds; an event whose makings a count cannot hold is refused and
    /// ends the frame's events).
    pub fn advance(&mut self, dt: crate::Dt, cap: usize) -> usize {
        let end = self.time + dt.s();
        let (mut left, mut n) = (dt.s(), 0);
        'events: while n < cap && left > 0. {
            let rates: Vec<f64> = self.reactions.iter().map(|r| self.propensity(r)).collect();
            let total: f64 = rates.iter().sum();
            let wait = self.dice.wait(crate::Rate::saturating(total));
            if wait >= left {
                break;
            }
            left -= wait;
            self.time += wait;
            let mut pick = self.dice.unit() * total;
            let mut which = rates.len().saturating_sub(1);
            for (i, r) in rates.iter().enumerate() {
                if pick < *r {
                    which = i;
                    break;
                }
                pick -= r;
            }
            if let Some(r) = self.reactions.get(which) {
                let mut counts = self.counts.clone();
                for s in &r.uses {
                    if let Some(c) = counts.get_mut(*s) {
                        *c = c.saturating_sub(1);
                    }
                }
                for s in &r.makes {
                    if let Some(c) = counts.get_mut(*s) {
                        let Some(more) = c.checked_add(1) else {
                            break 'events;
                        };
                        *c = more;
                    }
                }
                self.counts = counts;
            }
            if let Some(f) = self.fired.get_mut(which) {
                *f = f.saturating_add(1);
            }
            n += 1;
        }
        self.time = end;
        self.record();
        n
    }
    pub fn trace(&self, i: usize) -> Vec<[f64; 2]> {
        self.traces.get(i).map_or(Vec::new(), Tape::to_vec)
    }
    /// The things as dots, each kind in its colour, each thing at a place of its own.
    pub fn draw_things(&self, stage: &mut Stage, min: [f32; 2], max: [f32; 2]) {
        stage.rect(min, max, 0.02, ink::WALL, 0.25, 0.);
        let (w, h) = (max[0] - min[0], max[1] - min[1]);
        for (s, (_, color)) in self.names.iter().enumerate() {
            for i in 0..self.count(s).min(3000) {
                // A fixed scatter: the thing's number, hashed to a place.
                let mut z = (s as u64) << 32 ^ i;
                z = z.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z >> 29);
                z = z.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (z >> 32);
                let fx = (z & 0xffff) as f32 / 65535.;
                let fy = ((z >> 16) & 0xffff) as f32 / 65535.;
                let at = [
                    min[0] + 0.02 + (w - 0.04) * fx,
                    min[1] + 0.02 + (h - 0.04) * fy,
                ];
                stage.disc(at, 0.0055, *color, 0.95, 0.5);
            }
        }
        for (s, (name, color)) in self.names.iter().enumerate() {
            stage.tag(
                [min[0] + 0.25 * s as f32 * w / 1.4, min[1] - 0.025],
                format!("{name} {}", self.count(s)),
                *color,
                Anchor::Start,
            );
        }
    }
    pub fn counts_plot(&self) -> Plot {
        let t0 = self
            .traces
            .first()
            .and_then(Tape::first)
            .map_or(0., |p| p[0]);
        let series: Vec<Series> = self
            .names
            .iter()
            .enumerate()
            .map(|(i, (name, color))| Series::measured(name, Trace::Line, self.trace(i), *color))
            .collect();
        Plot {
            x: Axis::new("time", t0, self.time.max(t0 + 1e-6)),
            y: Axis::fit(
                "count",
                series.iter().flat_map(|s| s.points.iter().map(|p| p[1])),
            ),
            series,
        }
    }
}

impl Model for Events {
    fn set(&mut self, _: &[f64]) {}
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        let mut out: Vec<Observable> = self
            .names
            .iter()
            .enumerate()
            .map(|(i, (name, _))| Row::new(name, pure(self.count(i) as f64)).row())
            .collect();
        out.push(Row::new("events", pure(self.fired.iter().sum::<u64>() as f64)).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.draw_things(stage, [0.1, 0.12], [1.5, 0.92]);
    }
    fn plot(&self) -> Plot {
        self.counts_plot()
    }
}

/// Things hopping between two states.
#[derive(Clone)]
pub struct TwoState {
    pub e: Events,
    pub n: u64,
    /// Its rates set from outside as it runs (by a holder): measured against where they
    /// lead in the long run, not against the climb from all off.
    pub held: bool,
    /// The lens's parts as a holder takes them away inside: the hops on, the hops back.
    pub hops: [bool; 2],
}

impl TwoState {
    pub fn new(seed: u64) -> Self {
        let names = [("off", ink::DIM), ("on", ink::VIOLET)];
        let e = Events::new(
            seed,
            &names,
            &[600, 0],
            vec![
                Reaction::new(&[0], &[1], 0.6),
                Reaction::new(&[1], &[0], 0.3),
            ],
        );
        Self {
            e,
            n: 600,
            held: false,
            hops: [true; 2],
        }
    }
    pub fn rates(&self) -> (f64, f64) {
        let k = |i: usize| self.e.reactions.get(i).map_or(0., |r| r.k.per());
        (k(0), k(1))
    }
    /// The law: from all off, the share on rises to a over a + b with rate a + b.
    pub fn law(&self, t: f64) -> f64 {
        let (a, b) = self.rates();
        hop_law(a, b, t)
    }
    pub fn share_on(&self) -> f64 {
        self.e.count(1) as f64 / self.n.max(1) as f64
    }
}

impl Model for TwoState {
    fn set(&mut self, values: &[f64]) {
        let (a, b) = (
            HOPS_ON_A_SECOND.read(values).value(),
            HOPS_BACK_A_SECOND.read(values).value(),
        );
        let n = THINGS.read(values).value() as u64;
        if (a, b) != self.rates() || n != self.n {
            self.e.set_rate(0, a);
            self.e.set_rate(1, b);
            self.n = n;
            self.e.refill(&[n, 0]);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if let Some(h) = self.hops.get_mut(index) {
            *h = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A kind of hop taken away happens at no rate while it is away.
        let kept: Vec<crate::Rate> = self.e.reactions.iter().map(|r| r.k).collect();
        for (r, on) in self.e.reactions.iter_mut().zip(self.hops) {
            if !on {
                r.k = crate::Rate::NONE;
            }
        }
        self.e.advance(dt.at_most(0.1), 100_000);
        for (r, k) in self.e.reactions.iter_mut().zip(kept) {
            r.k = k;
        }
        let (a, b) = self.rates();
        if self.e.time > 8. / (a + b) {
            self.e.refill(&[self.n, 0]);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (a, b) = self.rates();
        vec![
            Row::new("share on", pure(self.share_on()))
                .against(pure(if self.held {
                    a / (a + b)
                } else {
                    self.law(self.e.time)
                }))
                .row(),
            Row::new("in the long run", pure(a / (a + b))).row(),
            Row::new("time", pure(self.e.time)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let (off, on) = (self.e.count(0) as usize, self.e.count(1) as usize);
        draw_wells(stage, off, on, self.rates());
    }
    fn plot(&self) -> Plot {
        let n = self.n.max(1) as f64;
        let share = self.e.trace(1).iter().map(|p| [p[0], p[1] / n]).collect();
        share_on_plot(self.rates(), share)
    }
    fn poke(&mut self) {
        self.e.refill(&[self.n, 0]);
    }
}

/// Two basins of one landscape, off on the left and on on the right: every thing a ball in
/// the basin of its state; the arrows over the ridge as thick as the hops a second each way
/// now (rate times the number that can hop).
pub fn draw_wells(stage: &mut Stage, off: usize, on: usize, (a, b): (f64, f64)) {
    // The landscape's height on the stage: wells at x 0.45 and 1.15, the ridge at 0.8.
    let ground_y = |x: f32| {
        let u = (x - 0.8) / 0.35;
        0.93 - 0.3 * ((u * u - 1.).powi(2)).min(1.8)
    };
    let ground: Vec<[f32; 2]> = (0..=120)
        .map(|i| {
            let x = 0.2 + 1.2 * i as f32 / 120.;
            [x, ground_y(x)]
        })
        .collect();
    // Each well's balls in rows from its floor up, as wide as the well at that height;
    // the balls shrink until both wells hold all of theirs below the ridge.
    let place = |left: bool, count: usize, gap: f32| -> Option<Vec<[f32; 2]>> {
        let mut out = Vec::with_capacity(count);
        let mut row = 0;
        while out.len() < count {
            let y = 0.925 - (row as f32 + 0.5) * gap;
            let s = (0.93 - y) / 0.3;
            if s >= 0.98 {
                return None;
            }
            let r = s.sqrt();
            let (inner, outer) = (0.35 * (1. - r).sqrt(), 0.35 * (1. + r).sqrt());
            let (x0, x1) = if left {
                (0.8 - outer, 0.8 - inner)
            } else {
                (0.8 + inner, 0.8 + outer)
            };
            let k = ((x1 - x0) / gap).floor() as usize;
            for j in 0..k {
                if out.len() < count {
                    out.push([x0 + (j as f32 + 0.5) * gap, y]);
                }
            }
            row += 1;
        }
        Some(out)
    };
    let mut gap = 0.014f32;
    let mut balls = (Vec::new(), Vec::new());
    while gap > 0.002 {
        if let (Some(l), Some(r)) = (place(true, off, gap), place(false, on, gap)) {
            balls = (l, r);
            break;
        }
        gap *= 0.92;
    }
    for at in &balls.0 {
        stage.disc(*at, gap * 0.4, ink::DIM, 0.95, 0.);
    }
    for at in &balls.1 {
        stage.disc(*at, gap * 0.4, ink::VIOLET, 0.95, 0.3);
    }
    kit::glow_path(stage, &ground, 0.002, ink::INK, 0.8);
    let flux_on = a * off as f64;
    let flux_back = b * on as f64;
    let most = flux_on.max(flux_back).max(1e-9);
    for (from, to, y, flux, rate) in [
        (0.62f32, 0.98f32, 0.3f32, flux_on, a),
        (0.98f32, 0.62f32, 0.4f32, flux_back, b),
    ] {
        let half = 0.001 + 0.006 * (flux / most) as f32;
        stage.arrow([from, y], [to, y], half, ink::GOLD, 0.9, 0.4);
        stage.tag(
            [0.8, y - 0.03],
            format!(
                "{} a second ({} /s each)",
                crate::short(flux),
                crate::short(rate)
            ),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    stage.tag(
        [0.45, 0.97],
        format!("off {off}"),
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag(
        [1.15, 0.97],
        format!("on {on}"),
        ink::VIOLET,
        Anchor::Middle,
    );
    stage.tag(
        [0.1, 0.07],
        format!("{on} of {} on", off + on),
        ink::INK,
        Anchor::Start,
    );
}

const HOPS_ON_A_SECOND: Slider<Pure> = Slider::new(
    0,
    Range::new("hops on, a second", 0.05, 2., 0.6)
        .log()
        .sym("a"),
);
const HOPS_BACK_A_SECOND: Slider<Pure> = Slider::new(
    1,
    Range::new("hops back, a second", 0.05, 2., 0.3)
        .log()
        .sym("b"),
);
const THINGS: Slider<Pieces> = Slider::new(2, Range::new("pieces", 50., 1500., 600.).whole());

pub const HOP_PARAMS: &[Param] = &[
    HOPS_ON_A_SECOND.param,
    HOPS_BACK_A_SECOND.param,
    THINGS.param,
];
/// The time between the things' throws, s.
const HOP_TICK: f64 = 0.02;

/// A thing in state `s` (1 on, 0 off) and a throw `u` even in 0..1: its hop on, if off, when
/// u < `p_on`, and its hop back, if on, when u < `p_off`.
fn hops<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    s: crate::algebra::N<'b, crate::units::One>,
    u: crate::algebra::N<'b, crate::units::One>,
    p_on: crate::algebra::N<'b, crate::units::One>,
    p_off: crate::algebra::N<'b, crate::units::One>,
) -> (
    crate::algebra::N<'b, crate::units::One>,
    crate::algebra::N<'b, crate::units::One>,
) {
    let off = b.number(1.) - s;
    (off * b.less(u, p_on), s * b.less(u, p_off))
}

/// The two states' own law, as a part of another lens's form: the next state of a thing in
/// state `s` (1 on, 0 off) after a throw `u`: on from off with chance `p_on`, off from on
/// with chance `p_off`, marked there as this lens.
pub fn hop_of<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    s: crate::algebra::N<'b, crate::units::One>,
    u: crate::algebra::N<'b, crate::units::One>,
    p_on: crate::algebra::N<'b, crate::units::One>,
    p_off: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.entry("two-state", || {
        let (on, off) = hops(b, s, u, p_on, p_off);
        let next = s + on - off;
        b.mark(next, "the next state", 0., Some("two-state"));
        next
    })
}

static LAW: crate::law::Law = crate::law::Law::new("two-state");

/// The two states' own law, as a law called: the next state of a thing in state `s` (1 on, 0
/// off) after a throw `u`: on from off when u < `p_on`, off from on when u < `p_off`.
pub fn hop(s: f64, u: f64, p_on: f64, p_off: f64) -> f64 {
    LAW.gives(if s < 0.5 {
        if u < p_on { 1. } else { 0. }
    } else if u < p_off {
        0.
    } else {
        1.
    })
}

/// [`hop_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let u = b.draw(None, "u");
    hop_of(&b, b.number(0.), u, b.number(0.3), b.number(0.2));
    b.finish()
}

/// One thing's formulas, run as an ensemble of things all off at the start: each tick, if
/// off it hops on with the chance P(on | off) = 1 − e^(−aτ), if on back with
/// P(off | on) = 1 − e^(−bτ), from one draw; beside it the share on carried by the hop
/// matrix, m ← (1 − m)·P(on | off) + m·(1 − P(off | on)); over all things the share on.
pub fn hop_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(HOPS_ON_A_SECOND, A);
    let back = b.slider(HOPS_BACK_A_SECOND, B);
    b.many(600, crate::step!(HOP_TICK));
    let tau = b.constant::<Pure>(HOP_TICK, "τ");
    let one = b.number(1.);
    let p_on = b.named(chance_to_end(&b, a, tau), P_ON_OFF);
    let p_off = chance_to_end(&b, back, tau);
    b.join(p_off, p_on);
    let p_off = b.named(p_off, P_OFF_ON);
    let who = b.site();
    b.hush(who);
    let u = thrown(&b, Some(who), U.name);
    b.hush(u);
    let s = b.hold::<Pure>(None, S.name);
    let off = one - s;
    let (hop_on, hop_off) = hops(&b, s, u, p_on, p_off);
    let hop_on = b.named(hop_on, HOPS_ON);
    b.term(hop_on, "a hop on, given off");
    let hop_off = b.named(hop_off, HOPS_BACK);
    b.term(hop_off, "a hop back, given on");
    b.next(s, s + hop_on - hop_off);
    b.name::<Pure>(chance_given(&b, hop_on, off), "hops on, of the off");
    let m = b.hold::<Pure>(None, M.name);
    let [carried_off, carried] =
        row_times(&b, [one - m, m], [[one - p_on, p_on], [p_off, one - p_off]]);
    // Read as a row: no card of its own.
    b.hush(b.name::<Pure>(carried_off, "share off by the hop matrix"));
    b.next(m, carried);
    let ticks = b.hold::<Pure>(None, "ticks");
    b.next(ticks, ticks + one);
    b.hush(ticks);
    let share = mean_of(&b, s, SHARE_ON.name);
    b.root(share);
    b.finish()
}

/// The law: from all off, the share on rises to a/(a + b) at the rate a + b.
pub fn hop_law(a: f64, b: f64, t: f64) -> f64 {
    a / (a + b) * (1. - (-(a + b) * t).exp())
}

/// The matrix's own closed form after n ticks: s(1 − λⁿ), λ = 1 − p − q its second
/// eigenvalue, s = p/(p + q) its resting share.
pub fn hop_matrix_law(a: f64, b: f64, n: f64) -> f64 {
    let (p, q) = (1. - (-a * HOP_TICK).exp(), 1. - (-b * HOP_TICK).exp());
    p / (p + q) * (1. - (1. - p - q).powf(n))
}

fn hop_after(run: &mut Run) {
    run.resize(run.get_param(2).round() as usize);
    let (a, b) = (run.get_param(0), run.get_param(1));
    if run.t() > 8. / (a + b).max(1e-6) {
        run.again();
    }
    let t = run.t();
    if t < 1e-9 {
        run.log.clear();
    }
    if run.log.last().is_none_or(|q| q[0] < t) {
        run.log.push([t, run.get(SHARE_ON.name)]);
    }
}

fn hop_rows(run: &Run) -> Vec<Observable> {
    let (a, b, t) = (run.get_param(0), run.get_param(1), run.t());
    let n = run.members() as f64;
    let law = hop_law(a, b, t);
    let p_on = 1. - (-a * HOP_TICK).exp();
    vec![
        Row::new("share on", run.q(SHARE_ON))
            .against(pure(law))
            .spread(pure((law * (1. - law) / n).sqrt()))
            .row(),
        Row::new("share by the hop matrix", run.q(M))
            .against(pure(hop_matrix_law(a, b, run.get("ticks"))))
            .row(),
        // The share the matrix carries off, a tick on from the shares now.
        Row::new(
            "share off by the hop matrix",
            run.q(Letter::<Pure>::new("share off by the hop matrix")),
        )
        .against(pure(1. - hop_matrix_law(a, b, run.get("ticks") + 1.)))
        .row(),
        Row::new(
            "hops on, of the off",
            run.q(Letter::<Pure>::new("hops on, of the off")),
        )
        .against(pure(p_on))
        .spread(pure((p_on * (1. - p_on) / run.get("all B").max(1.)).sqrt()))
        .row(),
        Row::new("in the long run", pure(a / (a + b))).row(),
        Row::new("time", pure(t)).row(),
    ]
}

fn hop_draw(run: &Run, stage: &mut Stage) {
    let n = run.members();
    let on = (run.get(SHARE_ON.name) * n as f64).round().max(0.) as usize;
    draw_wells(
        stage,
        n.saturating_sub(on),
        on.min(n),
        (run.get_param(0), run.get_param(1)),
    );
}

fn hop_plot(run: &Run) -> Plot {
    share_on_plot((run.get_param(0), run.get_param(1)), run.log.clone())
}

/// The share on, `share` by time, against the law at hop rates a and b, over eight of its
/// times to settle.
fn share_on_plot((a, b): (f64, f64), share: Vec<[f64; 2]>) -> Plot {
    let end = 8. / (a + b).max(1e-6);
    Plot {
        x: Axis::new("time", 0., end),
        y: Axis::new("share on", 0., 1.),
        series: vec![
            Series::measured("on", Trace::Line, share, ink::VIOLET),
            Series::law("a/(a + b)·(1 − e^(−(a + b)t))", 0., end, 100, |t| {
                hop_law(a, b, t)
            }),
        ],
    }
}

fn hop_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            S.at([1.15, 0.85]),
            U.at([0.45, 0.85]),
            HOPS_ON.at([0.8, 0.22]),
            HOPS_BACK.at([0.8, 0.47]),
            P_ON_OFF.at([0.62, 0.3]),
            P_OFF_ON.at([0.98, 0.4]),
            M.at([1.3, 0.6]),
            SHARE_ON.at([1.15, 0.7]),
            A.at([0.98, 0.3]),
            B.at([0.62, 0.4]),
        ],
    )
}

pub static HOP_SPEC: Spec = Spec {
    after: Some(hop_after),
    ..Spec::new(hop_form, hop_rows, hop_draw, hop_plot, hop_places)
};

pub const TWO_STATE: crate::Lens = crate::Lens {
    params: HOP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("All off"),
    ..crate::math::spine::lens_of("two-state", |seed| {
        Box::new(Algebra::seeded(&HOP_SPEC, HOP_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A1: a total of legal rates above the most a rate holds is the most, never none: two
    /// sources at the most rate fire.
    #[test]
    fn a_total_rate_above_the_most_still_fires() {
        let most = crate::Rate::MOST.per();
        let sources = vec![
            Reaction::new(&[], &[0], most),
            Reaction::new(&[], &[0], most),
        ];
        let mut e = Events::new(1, &[("a", ink::DIM)], &[0], sources);
        assert_eq!(e.advance(crate::dt!(1.), 1), 1);
    }

    /// A2: a count at the most a count holds takes no birth: the event that cannot fit is
    /// refused whole (nothing used up, nothing counted as fired).
    #[test]
    fn a_birth_a_count_cannot_hold_is_refused() {
        let birth = vec![Reaction::new(&[], &[0], 1.)];
        let mut e = Events::new(1, &[("a", ink::DIM)], &[u64::MAX], birth);
        assert_eq!(e.advance(crate::dt!(1000.), 1), 0);
        assert_eq!((e.count(0), e.fired.first().copied()), (u64::MAX, Some(0)));
    }

    /// A3: a paused frame fires no event, at any time the clock holds.
    #[test]
    fn a_paused_frame_fires_no_event_at_the_most_time() {
        let source = vec![Reaction::new(&[], &[0], crate::Rate::MOST.per())];
        let mut e = Events::new(1, &[("a", ink::DIM)], &[0], source);
        assert_eq!(e.advance(crate::Dt::MOST, 0), 0);
        assert_eq!(e.advance(crate::Dt::ZERO, 1), 0);
    }

    /// B3: a paused frame draws nothing: the run after it is the run without it.
    #[test]
    fn a_paused_frame_draws_nothing() {
        let make = || {
            let meet = vec![
                Reaction::new(&[0, 1], &[2], 0.01),
                Reaction::new(&[2], &[0, 1], 0.5),
            ];
            Events::new(
                3,
                &[("a", ink::DIM), ("b", ink::DIM), ("c", ink::DIM)],
                &[50, 40, 0],
                meet,
            )
        };
        let (mut paused, mut run) = (make(), make());
        assert_eq!(paused.advance(crate::Dt::ZERO, 1), 0);
        paused.advance(crate::dt!(1.), 1_000);
        run.advance(crate::dt!(1.), 1_000);
        assert_eq!((&paused.counts, &paused.fired), (&run.counts, &run.fired));
        assert_eq!(paused.dice.unit(), run.dice.unit());
    }

    /// B4: a rate the counts make past what a number holds is the most a rate holds, and a
    /// reaction of no rate never fires beside it.
    #[test]
    fn a_reaction_of_no_rate_never_fires_beside_one_past_the_most() {
        let reactions = vec![
            Reaction::new(&[0; 20], &[], 1.),
            Reaction::new(&[], &[2], 0.),
        ];
        let names = [("a", ink::DIM), ("b", ink::DIM), ("c", ink::DIM)];
        let mut e = Events::new(1, &names, &[u64::MAX, 100, 0], reactions);
        assert_eq!(e.advance(crate::dt!(1.), 1), 1);
        assert_eq!(e.fired, [1, 0]);
        assert_eq!(e.count(2), 0);
    }

    #[test]
    fn the_formed_share_on_rises_to_the_ratio_of_the_rates_as_the_matrix_carries_it() {
        for (k, &(a, b, n)) in [(0.6, 0.3, 600.), (2., 0.1, 1500.), (0.1, 1., 300.)]
            .iter()
            .enumerate()
        {
            let mut m = Algebra::seeded(&HOP_SPEC, HOP_PARAMS, 11 + k as u64);
            m.set(&[a, b, n]);
            for _ in 0..(1.5 / (a + b) / 0.05).round() as usize {
                m.step(crate::dt!(0.05));
            }
            let t = m.run.t();
            let law = hop_law(a, b, t);
            let got = m.run.get("share on");
            let sd = (law * (1. - law) / n).sqrt();
            assert!(
                (got - law).abs() < 4. * sd + 0.01,
                "{a} {b}: {got} vs {law}"
            );
            // The matrix's share, tick by tick, against its power's closed form, and both
            // close to the smooth law.
            let ticks = m.run.get("ticks");
            assert!((ticks * HOP_TICK - t).abs() <= HOP_TICK * 4., "{ticks} {t}");
            let mat = m.run.get("m");
            assert!((mat - hop_matrix_law(a, b, ticks)).abs() < 1e-9, "{mat}");
            assert!((mat - law).abs() < 0.02);
        }
    }

    #[test]
    fn every_thing_is_a_ball_in_the_well_of_its_state() {
        let mut t = TwoState::new(3);
        for _ in 0..20 {
            t.step(crate::dt!(0.2));
            let mut stage = Stage::default();
            t.draw(&mut stage);
            let balls = |c| {
                stage
                    .sprites
                    .iter()
                    .filter(|s| s.shape == crate::Shape::Disc && s.color == c)
                    .count() as u64
            };
            assert_eq!(balls(ink::DIM), t.e.count(0));
            assert_eq!(balls(ink::VIOLET), t.e.count(1));
        }
    }

    #[test]
    fn hops_relax_to_the_ratio_of_the_rates() {
        let mut m = TwoState::new(1);
        m.set(&[0.6, 0.3, 1500.]);
        let mut worst: f64 = 0.;
        for _ in 0..40 {
            m.e.advance(crate::dt!(0.1), 1_000_000);
            worst = worst.max((m.share_on() - m.law(m.e.time)).abs());
        }
        assert!(worst < 0.05, "{worst}");
        m.e.advance(crate::dt!(20.), 10_000_000);
        assert!((m.share_on() - 2. / 3.).abs() < 0.04);
    }

    #[test]
    fn pairs_are_counted_once_each() {
        let e = Events::new(
            2,
            &[("a", ink::DIM), ("b", ink::DIM)],
            &[10, 4],
            vec![
                Reaction::new(&[0, 0], &[1], 1.),
                Reaction::new(&[0, 1], &[1], 1.),
            ],
        );
        let r = e.reactions.clone();
        assert!((e.propensity(&r[0]) - 45.).abs() < 1e-12);
        assert!((e.propensity(&r[1]) - 40.).abs() < 1e-12);
    }

    /// Z1: an event clock advanced by the largest time stays a number, and the unit of time
    /// after it fires only what its rate gives.
    #[test]
    fn an_event_clock_of_the_largest_times_stays_finite() {
        let most = crate::math::probability::checked::largest(crate::Dt::new);
        let one = vec![Reaction::new(&[], &[0], 1.)];
        let mut e = Events::new(1, &[("a", ink::DIM)], &[0], one);
        e.advance(most, 5);
        assert!(
            e.advance(crate::dt!(1.), 5) < 5,
            "a full cap in a unit of time at rate 1"
        );
        e.advance(most, 5);
        assert!(e.time.is_finite(), "{}", e.time);
    }

    /// Z4: with no reactions no advance fires an event, the largest times too.
    #[test]
    fn no_reactions_fire_no_event() {
        let most = crate::math::probability::checked::largest(crate::Dt::new);
        let mut none = Events::new(1, &[], &[], Vec::new());
        for _ in 0..3 {
            assert_eq!(none.advance(most, 1), 0, "an event with no reactions");
        }
        assert!(none.time.is_finite(), "{}", none.time);
    }

    /// Z3: each reaction's rate is a rate (none or more), never a number set against another's:
    /// a constant below none is none, so it neither hides the reaction after it nor cancels one.
    #[test]
    fn a_reaction_rate_below_none_is_none() {
        let fired = |ks: &[f64]| {
            let made = ks.iter().map(|k| Reaction::new(&[], &[0], *k)).collect();
            let mut e = Events::new(1, &[("a", ink::DIM)], &[0], made);
            e.advance(crate::dt!(10.), 1000);
            e.fired
        };
        let f = fired(&[-1., 1., 1.]);
        assert!(f[0] == 0 && f[1] > 0 && f[2] > 0, "{f:?}");
        let f = fired(&[1., -1.]);
        assert!(f[0] > 0 && f[1] == 0, "{f:?}");
    }
}
