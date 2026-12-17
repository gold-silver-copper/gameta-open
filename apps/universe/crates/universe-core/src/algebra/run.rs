//! A form running: its integrals moved on in small steps, every node's recent values kept.

use super::{At, Chance, Form, Op, Stat};
use crate::Tape;
use crate::{Method, Stepper};

/// How many recent values of each node a run keeps (at one a frame, thirty seconds).
pub const KEPT: usize = 1800;
/// The most ticks one call of [`Run::step`] takes.
const MOST_TICKS: usize = 4000;

/// One whole swing of a quantity, read from its recent values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// The time between its last two upward crossings of its middle, s.
    pub period: f64,
    /// Halfway between its highest and lowest in that time.
    pub middle: f64,
    /// Half of highest less lowest.
    pub amplitude: f64,
}

/// A form running.
#[derive(Clone)]
pub struct Run {
    pub form: Form,
    pub params: Vec<f64>,
    /// Each node's weight: 1 present, 0 taken away.
    pub weight: Vec<f64>,
    /// The integrals' values, piece by piece, each piece's in the order of
    /// [`Form::integrals`], moved on in small steps: this is the run's small-step part.
    pub steps: Stepper,
    integrals: Vec<usize>,
    /// The held values' nodes, and their values member by member, each member's in the
    /// order of [`Form::holds`]: this is the ensemble's state, moved on once a tick.
    holds: Vec<usize>,
    pub held: Vec<f64>,
    /// The seed every draw is keyed by, with the round (how many times the run was let go
    /// again by itself): the same seed and round give the same run.
    pub seed: u64,
    pub round: u64,
    /// The ticks taken since the start, and the time since the last.
    pub tick: u64,
    clock: f64,
    /// Each gathered node's value now, by node.
    gathered: Vec<f64>,
    /// Each member's partner this tick.
    pairs: Vec<usize>,
    /// Where each member is in the picture, as the lens last drew it (a click there
    /// watches that member).
    pub spots: Vec<[f32; 2]>,
    /// The point fields are read at.
    pub here: [f64; 3],
    /// The piece of a lattice whose values the run shows and keeps, from 0.
    pub(super) watch: usize,
    /// Every node's value now (in the piece watched).
    values: Vec<f64>,
    /// Every node's recent values: (time, value), one a call of [`Run::step`].
    history: Vec<Tape>,
    /// Pairs a lens keeps as it runs (what it measured at each setting tried).
    pub log: Vec<[f64; 2]>,
}

impl Run {
    /// A form at `params`, its integrals stepped every `h` of its own time.
    pub fn new(mut form: Form, params: &[f64], h: crate::Step) -> Self {
        form.instance = super::Instance::fresh();
        let n = form.nodes.len();
        let integrals = form.integrals();
        let holds = form.holds();
        let held = vec![0.; holds.len() * form.pieces()];
        let mut steps = Stepper::new(vec![0.; integrals.len() * form.pieces()], h, Method::Rk4);
        if let Some(n) = integrals.first().and_then(|&i| form.nodes.get(i)) {
            steps.what = (n.name, n.unit);
        }
        let mut run = Self {
            form,
            params: params.to_vec(),
            weight: vec![1.; n],
            steps,
            integrals,
            held,
            holds,
            seed: 0,
            round: 0,
            tick: 0,
            clock: 0.,
            gathered: Vec::new(),
            pairs: Vec::new(),
            spots: Vec::new(),
            here: [0.; 3],
            watch: 0,
            values: vec![0.; n],
            history: vec![Tape::new(KEPT); n],
            log: Vec::new(),
        };
        run.restart();
        run
    }
    /// The form's time, in the unit it was built in (`Build::<T>`).
    pub fn t(&self) -> f64 {
        self.steps.t
    }
    /// Whether its form keeps a state that the run builds up as time passes (integrals, held
    /// values, a clock's ticks, chance draws): before its first step such a run has measured
    /// nothing.
    pub fn builds_up(&self) -> bool {
        !self.integrals.is_empty()
            || !self.holds.is_empty()
            || self.form.every.is_some()
            || self.form.nodes.iter().any(|n| n.op == Op::Draw)
    }
    fn state_of(&self, y: &[f64]) -> Vec<f64> {
        let (n, m) = (self.form.nodes.len(), self.integrals.len());
        let h = self.holds.len();
        let mut s = vec![0.; n * self.form.pieces()];
        for site in 0..self.form.pieces() {
            for (k, &i) in self.integrals.iter().enumerate() {
                if let (Some(slot), Some(v)) = (s.get_mut(site * n + i), y.get(site * m + k)) {
                    *slot = *v;
                }
            }
            for (k, &i) in self.holds.iter().enumerate() {
                if let (Some(slot), Some(v)) =
                    (s.get_mut(site * n + i), self.held.get(site * h + k))
                {
                    *slot = *v;
                }
            }
        }
        s
    }
    /// The seed the draws read this round.
    fn dice(&self) -> u64 {
        self.seed ^ self.round.wrapping_mul(0xA24B_AED4_963E_E407)
    }
    /// What an evaluation now reads of the ensemble.
    fn chance(&self) -> Chance<'_> {
        Chance {
            seed: self.dice(),
            tick: self.tick,
            gathered: &self.gathered,
            partner: &self.pairs,
        }
    }
    /// The inputs of an evaluation of member `site` now.
    fn at_site<'a>(&'a self, state: &'a [f64], site: usize) -> At<'a> {
        At {
            site,
            ..self.at_here(state, self.here)
        }
    }
    /// The inputs of an evaluation now, at `here`.
    pub fn at_here<'a>(&'a self, state: &'a [f64], here: [f64; 3]) -> At<'a> {
        At {
            t: self.steps.t,
            here,
            params: &self.params,
            state,
            site: self.watch,
            weight: &self.weight,
            chance: self.chance(),
        }
    }
    /// Back to the start: time 0, each integral at its start value.
    pub fn restart(&mut self) {
        let zero = vec![0.; self.form.nodes.len() * self.form.pieces()];
        let mut y = Vec::with_capacity(self.integrals.len() * self.form.pieces());
        let mut held = Vec::with_capacity(self.held.len());
        let start = |v: &[f64], i: usize| {
            self.form
                .nodes
                .get(i)
                .and_then(|n| n.args.get(1))
                .and_then(|&s| v.get(s).copied())
                .unwrap_or(0.)
        };
        for site in 0..self.form.pieces() {
            // The starts' draws are their own, apart from every tick's.
            let at = At {
                t: 0.,
                here: self.here,
                params: &self.params,
                state: &zero,
                site,
                weight: &self.weight,
                chance: Chance {
                    tick: u64::MAX,
                    ..Chance {
                        seed: self.dice(),
                        ..Chance::NONE
                    }
                },
            };
            let v = self.form.eval(&at);
            y.extend(self.integrals.iter().map(|&i| start(&v, i)));
            held.extend(self.holds.iter().map(|&i| start(&v, i)));
        }
        self.held = held;
        self.tick = 0;
        self.clock = 0.;
        self.steps.restart(y);
        self.meet();
        let state = self.state_of(&self.steps.y);
        self.gathered = self.gather(&state);
        for h in &mut self.history {
            h.clear();
        }
        self.refresh();
    }
    /// New parameters; true (and a restart) when they changed.
    pub fn set(&mut self, params: &[f64]) -> bool {
        if params == self.params.as_slice() {
            return false;
        }
        self.params = params.to_vec();
        self.restart();
        true
    }
    /// Part `k` (in the order of [`Form::parts`]) present or taken away, at `w` (0 to 1; a
    /// weight of no number is none).
    pub fn weigh(&mut self, k: usize, w: f64) {
        if let Some(&i) = self.form.parts().get(k) {
            // The part and every node joined to it.
            for (j, n) in self.form.nodes.iter().enumerate() {
                let joined = n.part.is_some_and(|p| p.with == Some(i));
                if (j == i || joined)
                    && let Some(slot) = self.weight.get_mut(j)
                {
                    *slot = if w.is_nan() { 0. } else { w.clamp(0., 1.) };
                }
            }
        }
        self.refresh();
    }
    /// Whether node `i` is present (its weight above one half).
    pub fn present(&self, i: usize) -> bool {
        self.weight.get(i).copied().unwrap_or(1.) > 0.5
    }
    /// Which of the form's parts are present, as one number (a part a binary digit, the first the highest): a key
    /// that changes exactly when a part is taken away or put back.
    pub fn parts_mask(&self) -> f64 {
        self.form
            .parts()
            .iter()
            .fold(0., |s, &i| 2. * s + f64::from(u8::from(self.present(i))))
    }
    /// The integrals' rates at time `t` with their values `y`.
    fn rates(&self, t: f64, y: &[f64], dy: &mut [f64]) {
        let state = self.state_of(y);
        let m = self.integrals.len();
        for site in 0..self.form.pieces() {
            let at = At {
                t,
                ..self.at_site(&state, site)
            };
            let v = self.form.eval(&at);
            for (k, &i) in self.integrals.iter().enumerate() {
                let n = self.form.nodes.get(i);
                let rate = n
                    .and_then(|n| n.args.first())
                    .and_then(|&r| v.get(r).copied())
                    .unwrap_or(0.);
                // A taken-away integral holds still.
                let w = if n.is_some_and(|n| n.part.is_some()) {
                    self.weight.get(i).copied().unwrap_or(1.)
                } else {
                    1.
                };
                if let Some(d) = dy.get_mut(site * m + k) {
                    *d = rate * w;
                }
            }
        }
    }
    /// Advance by `dt` of the form's own time, then keep every node's value.
    pub fn step(&mut self, dt: crate::Dt) {
        if let Some(every) = self.form.every {
            let every = every.s();
            let mut left = dt;
            let mut ticks = 0;
            while self.clock + left.s() >= every * (1. - 1e-9) && ticks < MOST_TICKS {
                let d = crate::Dt::new(every - self.clock).unwrap_or_default();
                self.integrate(d);
                left -= d;
                self.clock = 0.;
                self.take_tick();
                ticks += 1;
            }
            self.integrate(left);
            self.clock += left.s();
        } else {
            self.integrate(dt);
        }
        self.refresh();
    }
    /// The integrals moved on by `dt` (the clock alone when there are none).
    fn integrate(&mut self, dt: crate::Dt) {
        if self.integrals.is_empty() {
            self.steps.t += dt.s();
            return;
        }
        let mut steps = std::mem::replace(
            &mut self.steps,
            Stepper::new(Vec::new(), crate::Step::ONE, Method::Rk4),
        );
        steps.advance(dt, &|t, y, dy| self.rates(t, y, dy));
        self.steps = steps;
    }
    /// One tick: every member's held values become their next values, all at once, read
    /// from the values (and the gathered values) before it; then the members meet afresh
    /// and the gathered values are read again.
    pub fn take_tick(&mut self) {
        let state = self.state_of(&self.steps.y);
        let h = self.holds.len();
        let mut next = self.held.clone();
        for site in 0..self.form.pieces() {
            let v = self.form.eval(&self.at_site(&state, site));
            for (k, &i) in self.holds.iter().enumerate() {
                if !self.present(i) {
                    continue;
                }
                let x = self
                    .form
                    .nodes
                    .get(i)
                    .and_then(|n| n.args.first())
                    .and_then(|&r| v.get(r).copied());
                if let (Some(slot), Some(x)) = (next.get_mut(site * h + k), x) {
                    *slot = x;
                }
            }
        }
        self.held = next;
        self.tick += 1;
        self.meet();
        let state = self.state_of(&self.steps.y);
        self.gathered = self.gather(&state);
    }
    /// The members paired for this tick by a shuffle of the dice: a member left over meets
    /// itself. No pairs when the form reads no partner.
    fn meet(&mut self) {
        let n = self.form.pieces();
        if !self.form.nodes.iter().any(|m| m.op == Op::Partner) {
            self.pairs.clear();
            return;
        }
        let mut order: Vec<usize> = (0..n).collect();
        let mut dice = crate::Dice::new(self.dice() ^ self.tick.wrapping_mul(0x9E37_79B9));
        for i in (1..n).rev() {
            let j = (dice.unit() * (i + 1) as f64) as usize;
            order.swap(i, j.min(i));
        }
        self.pairs = (0..n).collect();
        for w in order.chunks(2) {
            if let [a, b] = w {
                if let Some(s) = self.pairs.get_mut(*a) {
                    *s = *b;
                }
                if let Some(s) = self.pairs.get_mut(*b) {
                    *s = *a;
                }
            }
        }
    }
    /// Each gathered node's value from every member's state `state` (a gathered value is
    /// never made of another, so one pass over the members gives them all).
    fn gather(&self, state: &[f64]) -> Vec<f64> {
        let gathers = self.form.gathers();
        if gathers.is_empty() {
            return Vec::new();
        }
        let of: Vec<usize> = gathers
            .iter()
            .map(|&g| {
                self.form
                    .nodes
                    .get(g)
                    .and_then(|n| n.args.first().copied())
                    .unwrap_or(g)
            })
            .collect();
        let mut cols = vec![Vec::with_capacity(self.form.pieces()); gathers.len()];
        let empty = Vec::new();
        for site in 0..self.form.pieces() {
            let at = At {
                chance: Chance {
                    gathered: &empty,
                    ..self.chance()
                },
                ..self.at_site(state, site)
            };
            let v = self.form.eval(&at);
            for (c, &i) in cols.iter_mut().zip(&of) {
                c.push(v.get(i).copied().unwrap_or(0.));
            }
        }
        let mut out = vec![0.; self.form.nodes.len()];
        for (&g, c) in gathers.iter().zip(&cols) {
            let stat = match self.form.nodes.get(g).map(|n| n.op) {
                Some(Op::Gather(s)) => s,
                _ => Stat::Sum,
            };
            if let Some(o) = out.get_mut(g) {
                *o = stat.of(c);
            }
        }
        out
    }
    /// The run let go again by itself: the next round of draws, from the start.
    pub fn again(&mut self) {
        self.round += 1;
        self.restart();
    }
    fn refresh(&mut self) {
        let state = self.state_of(&self.steps.y);
        let v = self.form.eval(&self.at_here(&state, self.here));
        let t = self.steps.t;
        for (h, x) in self.history.iter_mut().zip(&v) {
            if h.last().is_some_and(|p| p[0] >= t) {
                continue;
            }
            h.push([t, *x]);
        }
        self.values = v;
    }
    /// The piece of a lattice watched: its values are the run's from now on, kept in its
    /// history after the pieces watched before.
    pub fn watch(&mut self, site: usize) {
        let site = site.min(self.form.pieces() - 1);
        if site != self.watch {
            self.watch = site;
            // A member of an ensemble watched: only its own values from now on (the values
            // gathered over all members keep theirs).
            if self.form.ticks() {
                let mut own = vec![false; self.form.nodes.len()];
                for (i, n) in self.form.nodes.iter().enumerate() {
                    let mine = match n.op {
                        Op::Gather(_) => false,
                        Op::Site
                        | Op::Place(_)
                        | Op::Draw
                        | Op::Partner
                        | Op::Other
                        | Op::Hold
                        | Op::Integral => true,
                        _ => n.args.iter().any(|&a| own.get(a).copied().unwrap_or(false)),
                    };
                    if let Some(o) = own.get_mut(i) {
                        *o = mine;
                    }
                }
                for (h, mine) in self.history.iter_mut().zip(&own) {
                    if *mine {
                        h.clear();
                    }
                }
            }
            let state = self.state_of(&self.steps.y);
            self.values = self.form.eval(&self.at_here(&state, self.here));
        }
    }
    /// The integral `i`'s value now in the piece `piece` of a lattice or grid (0 for no such).
    pub fn piece_value(&self, i: usize, piece: usize) -> f64 {
        let m = self.integrals.len();
        self.integrals
            .iter()
            .position(|&j| j == i)
            .and_then(|k| self.steps.y.get(piece * m + k))
            .copied()
            .unwrap_or(0.)
    }
    /// The piece watched, from 0.
    pub fn watched(&self) -> usize {
        self.watch
    }
    /// Node `i`'s value now in every piece of the lattice, in order.
    pub fn along(&self, i: usize) -> Vec<f64> {
        let state = self.state_of(&self.steps.y);
        (0..self.form.pieces())
            .map(|site| {
                self.form
                    .eval(&self.at_site(&state, site))
                    .get(i)
                    .copied()
                    .unwrap_or(0.)
            })
            .collect()
    }
    /// Node `i`'s value now.
    pub fn value(&self, i: usize) -> f64 {
        self.values.get(i).copied().unwrap_or(0.)
    }
    /// The quantity now that the letter `l` names, in its unit (converted from the unit its
    /// node holds when the two differ in size; not a number when no node of its dimension
    /// has that name, or none of a kind it fits ([`crate::units::Kind::fits`]: a node in hertz
    /// is not read in radians a second), which the tests of every lens's rows catch).
    pub fn q<U: crate::units::Unit>(&self, l: super::Letter<U>) -> crate::units::Q<U> {
        let v = self.form.named(l.name).and_then(|i| {
            let unit = self.form.nodes.get(i)?.unit;
            (unit.dim == U::MEASURE.dim && unit.kind.fits(U::KIND))
                .then(|| self.value(i) * unit.scale / U::SCALE)
        });
        crate::units::Q::new(v.unwrap_or(f64::NAN))
    }
    /// The value now of the quantity named `name` (0 when there is none).
    pub fn get(&self, name: &str) -> f64 {
        self.form.named(name).map_or(0., |i| self.value(i))
    }
    /// A row of the node named `letter`, in the unit the form's builder gave it (a holder's
    /// typed build hands a kernel's form its unit as it runs).
    pub fn row(&self, name: &'static str, letter: &str) -> crate::Observable {
        let unit = self
            .form
            .named(letter)
            .and_then(|i| self.form.nodes.get(i))
            .map_or(crate::units::Measure::PURE, |n| n.unit);
        crate::Observable::bare(name, self.get(letter)).handed(unit)
    }
    /// The row of the quantity named `letter` set against `law`, a number in the same unit:
    /// what a holder feeds the form's nodes in its own unit (a given's expected value).
    pub fn row_against(&self, name: &'static str, letter: &str, law: f64) -> crate::Observable {
        self.row(name, letter).scored(law)
    }
    /// Set the fixed number named `name` (a given a lens holding this one feeds it).
    pub fn set_const(&mut self, name: &str, v: f64) {
        if let Some(n) = self.form.nodes.iter_mut().find(|n| n.name == name)
            && let super::Op::Const(c) = &mut n.op
            && *c != v
        {
            *c = v;
            let state = self.state_of(&self.steps.y);
            self.values = self.form.eval(&self.at_here(&state, self.here));
        }
    }
    /// Parameter `i` as set.
    pub fn get_param(&self, i: usize) -> f64 {
        self.params.get(i).copied().unwrap_or(0.)
    }
    /// The slider `s` as the run is set, a quantity of its unit.
    pub fn slider<U: crate::units::Named>(&self, s: crate::Slider<U>) -> crate::units::Q<U> {
        s.read(&self.params)
    }
    /// Every node's value now.
    pub fn values(&self) -> &[f64] {
        &self.values
    }
    /// Every node's value and gradient now, at another point.
    pub fn field(&self, here: [f64; 3]) -> Vec<(f64, [f64; 3])> {
        let state = self.state_of(&self.steps.y);
        self.form.eval_grad(&self.at_here(&state, here))
    }
    /// The limit node `i` measures now: its approach from each side and its verdict.
    pub fn limit(&self, i: usize) -> Option<super::Limit> {
        let state = self.state_of(&self.steps.y);
        self.form
            .limit_of(i, &self.values, &self.at_here(&state, self.here))
    }
    /// The steps the root node `i` takes now: each x, with g(x) and g′(x).
    pub fn solve_steps(&self, i: usize) -> Vec<[f64; 3]> {
        let state = self.state_of(&self.steps.y);
        self.form
            .solve_steps(i, &self.values, &self.at_here(&state, self.here))
    }
    /// Node `i`'s value now with the coordinate `k` at each of `xs` (only what it is made of
    /// evaluated again).
    pub fn across(&self, i: usize, k: usize, xs: &[f64]) -> Vec<f64> {
        let state = self.state_of(&self.steps.y);
        self.form
            .across(i, k, xs, &self.values, &self.at_here(&state, self.here))
    }
    /// Node `i`'s value now at another point: only what it is made of evaluated again.
    pub fn value_at(&self, i: usize, here: [f64; 3]) -> f64 {
        let state = self.state_of(&self.steps.y);
        self.form
            .value_here(i, &self.values, &self.at_here(&state, here))
    }
    /// The value at another point of the node the letter `l` names; NaN when the form names
    /// no node so.
    pub fn value_of<U>(&self, l: super::Letter<U>, here: [f64; 3]) -> f64 {
        self.form
            .named(l.name)
            .map_or(f64::NAN, |i| self.value_at(i, here))
    }
    /// [`Run::value_of`] along x alone (y and z 0).
    pub fn value_of_x<U>(&self, l: super::Letter<U>, x: f64) -> f64 {
        self.value_of(l, [x, 0., 0.])
    }
    /// Node `i`'s recent values: (time, value).
    pub fn history(&self, i: usize) -> Vec<[f64; 2]> {
        self.history.get(i).map_or(Vec::new(), Tape::to_vec)
    }
    /// The recent values (time, value) of the node of letter `l`: none when no node is `l`
    /// (never another node's).
    pub fn history_of<U>(&self, l: super::Letter<U>) -> Vec<[f64; 2]> {
        self.form
            .named(l.name)
            .map_or(Vec::new(), |i| self.history(i))
    }
    /// The values of the nodes of letters `a` and `b` kept at the same steps, side by side:
    /// a path through (a, b) as it was run (none when either is no node).
    pub fn paired_history<A, B>(&self, a: super::Letter<A>, b: super::Letter<B>) -> Vec<[f64; 2]> {
        let (a, b) = (self.history_of(a), self.history_of(b));
        a.iter().zip(&b).map(|(p, q)| [p[1], q[1]]).collect()
    }
    /// The last whole swing of node `i`, if it has swung through its middle twice upward
    /// in the values kept.
    pub fn swing(&self, i: usize) -> Option<Swing> {
        let h = self.history(i);
        let (lo, hi) = h
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), p| {
                (l.min(p[1]), u.max(p[1]))
            });
        if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        let ups = |mid: f64, from: usize| -> Vec<f64> {
            h.windows(2)
                .skip(from)
                .filter_map(|w| match w {
                    [a, b] if a[1] < mid && b[1] >= mid => {
                        Some(a[0] + (b[0] - a[0]) * (mid - a[1]) / (b[1] - a[1]))
                    }
                    _ => None,
                })
                .collect()
        };
        // First by the middle of all kept, then by the middle of the last swing found.
        let mut mid = (lo + hi) / 2.;
        let mut out = None;
        for _ in 0..3 {
            let c = ups(mid, 0);
            let (Some(&b), Some(&a)) = (c.last(), c.get(c.len().wrapping_sub(2))) else {
                return out;
            };
            let (l, u) = h
                .iter()
                .filter(|p| p[0] >= a && p[0] <= b)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), p| {
                    (l.min(p[1]), u.max(p[1]))
                });
            if u.partial_cmp(&l) != Some(std::cmp::Ordering::Greater) {
                return out;
            }
            out = Some(Swing {
                period: b - a,
                middle: (u + l) / 2.,
                amplitude: (u - l) / 2.,
            });
            mid = (u + l) / 2.;
        }
        out
    }
    /// The run's nodes that are integrals.
    pub fn integrals(&self) -> &[usize] {
        &self.integrals
    }
    /// Whether node `i` is an integral.
    pub fn holds(&self, i: usize) -> bool {
        self.form.nodes.get(i).is_some_and(|n| n.op == Op::Integral)
    }
    /// The run's nodes that are held values.
    pub fn held_nodes(&self) -> &[usize] {
        &self.holds
    }
    /// How many members (or pieces) it runs.
    pub fn members(&self) -> usize {
        self.form.pieces()
    }
    /// Node `i`'s value in member `site` in each term k = 1..=n of a series.
    pub fn terms_of(&self, i: usize, site: usize, n: usize) -> Vec<f64> {
        let state = self.state_of(&self.steps.y);
        let at = self.at_site(&state, site);
        self.form.terms_of(i, &at, 1..=n)
    }
    /// Each member's value now of each of the nodes `nodes`: `out[k][member]`, one pass.
    pub fn columns(&self, nodes: &[usize]) -> Vec<Vec<f64>> {
        let state = self.state_of(&self.steps.y);
        let mut out = vec![Vec::with_capacity(self.members()); nodes.len()];
        for site in 0..self.members() {
            let v = self.form.eval(&self.at_site(&state, site));
            for (c, &i) in out.iter_mut().zip(nodes) {
                c.push(v.get(i).copied().unwrap_or(0.));
            }
        }
        out
    }
}
