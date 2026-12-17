use super::*;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat, ensemble};
use crate::math::algebra::{chosen, coefficient};
use crate::math::number::{square_root, squared, to_the_real};
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Rows;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Trace, ink, kit};

const R: Letter<Pure> = Letter::new("r");
const K: Letter<Pure> = Letter::new("k");
const U: Letter<Pure> = Letter::new("U");
const RIGHT: Letter<Pure> = Letter::new("right");
const FALLING: Letter<Pure> = Letter::new("falling");
const AGE: Letter<Pure> = Letter::new("age");
const IN: Letter<Pure> = Letter::new("in");
const P: Letter<Pure> = Letter::new("p");
const ROWS_NODE: Letter<Rows> = Letter::new("rows");
const BALLS_IN: Letter<Pure> = Letter::new("balls in");
const SUM_K: Letter<Pure> = Letter::new("Σk");
const SUM_K2: Letter<Pure> = Letter::new("Σk²");
const MEAN_RIGHTS: Letter<Pure> = Letter::new("mean rights");
const SPREAD_OF_RIGHTS: Letter<Pure> = Letter::new("spread of rights");

static LAW: crate::law::Law = crate::law::Law::new("binomial");

/// The binomial's own law, as a law called: the chance of `k` of `n` at `p` each,
/// C(n, k)·pᵏ·(1 − p)ⁿ⁻ᵏ.
pub fn binomial(n: u64, k: u64, p: f64) -> f64 {
    if k > n {
        return LAW.gives(0.);
    }
    let c = (0..k).fold(1f64, |c, i| c * (n - i) as f64 / (i + 1) as f64);
    LAW.gives(c * p.powi(k as i32) * (1. - p).powi((n - k) as i32))
}

/// The chance of `k` of `n` at `p` each, the k-th term of (p + (1 − p))ⁿ multiplied out by
/// the binomial theorem: C(n, k)·pᵏ·(1 − p)ⁿ⁻ᵏ; the two powers one part.
fn chance_of<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, One>,
    k: N<'b, One>,
    p: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let ways = coefficient(b, n, k);
    b.hush(ways);
    let hits = to_the_real(b, p, k);
    b.hush(hits);
    let misses = to_the_real(b, b.number(1.) - p, n - k);
    b.join(misses, hits);
    b.hush(misses);
    (ways * hits * misses, hits)
}

/// The binomial's own law, as a part of another lens's form: the chance of `k` of `n` at
/// `p` each, C(n, k)·pᵏ·(1 − p)ⁿ⁻ᵏ, marked there as this lens.
pub fn binomial_chance<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, One>,
    k: N<'b, One>,
    p: N<'b, One>,
) -> N<'b, One> {
    b.entry("binomial", || {
        let (c, _) = chance_of(b, n, k, p);
        b.mark(c, "the binomial's chance", 0., Some("binomial"));
        c
    })
}

/// [`binomial_chance`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    binomial_chance(&b, b.number(4.), b.number(2.), b.number(0.5));
    b.finish()
}

/// Balls through rows of pegs: at each a step left or right.
#[derive(Clone)]
pub struct Galton {
    pub walk: Walk,
    pub bins: Vec<u64>,
    pub balls: u64,
    /// Whether chance spreads the balls: any of the binomial's switches taken away, a ball's
    /// step is nothing (as the walk's step taken away is, in the binomial's form) and every
    /// ball falls straight to the middle.
    pub on: bool,
}

const ROWS: Slider<Rows> = Slider::new(0, Range::new("rows", 4., 16., 12.).whole());
const CHANCE_RIGHT: Slider<Pure> = Slider::new(1, Range::new("chance right", 0.1, 0.9, 0.5));

pub const GALTON_PARAMS: &[Param] = &[ROWS.param, CHANCE_RIGHT.param];

impl Galton {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, 24, false, 0.5, 0));
        walk.rate = crate::rate!(14.);
        walk.limit = 12;
        Self {
            walk,
            bins: vec![0; 17],
            balls: 0,
            on: true,
        }
    }
    /// `balls` at a time through `rows` of pegs, each going right at `right`.
    pub fn with(seed: u64, balls: usize, rows: u64, right: f64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, balls, false, 0.5, 0));
        walk.rate = crate::rate!(14.);
        walk.limit = rows;
        walk.walkers.right = right;
        Self {
            walk,
            bins: vec![0; rows as usize + 1],
            balls: 0,
            on: true,
        }
    }
    pub fn rows(&self) -> u64 {
        self.walk.limit
    }
    pub fn p(&self) -> f64 {
        self.walk.walkers.right
    }
    pub fn clear(&mut self) {
        self.empty();
        self.walk.poke();
    }
    /// The rights of each ball of the batch that last landed, k: steps of a half from the
    /// middle, rights = place + rows / 2 (straight down, with chance's spread taken away,
    /// rows / 2). What a holder reads of the board.
    pub fn rights(&self) -> Vec<f64> {
        let rows = self.rows() as f64;
        self.walk
            .last
            .iter()
            .map(|p| (if self.on { p[0] } else { 0. } + rows / 2.).round())
            .collect()
    }
    /// The balls fall for `dt`; whether a batch landed (its rights are [`Galton::rights`]).
    pub fn fall(&mut self, dt: crate::Dt) -> bool {
        let landed = self.walk.advance(dt);
        if landed {
            for k in self.rights() {
                if k >= 0.
                    && let Some(b) = self.bins.get_mut(k as usize)
                {
                    *b += 1;
                    self.balls += 1;
                }
            }
        }
        landed
    }
    /// The bins emptied (the pegs' chance is about to change), the balls left falling.
    pub fn empty(&mut self) {
        self.bins = vec![0; self.rows() as usize + 1];
        self.balls = 0;
    }
}

impl Model for Galton {
    fn set(&mut self, values: &[f64]) {
        let rows = ROWS.read(values).value() as u64;
        let p = CHANCE_RIGHT.read(values).value();
        if rows != self.rows() || p != self.p() {
            self.walk.limit = rows;
            self.walk.walkers.right = p;
            self.clear();
        }
    }
    fn switch(&mut self, _: usize, on: bool) {
        self.on = on;
    }
    fn step(&mut self, dt: crate::Dt) {
        self.fall(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.balls.max(1) as f64;
        let mean = self
            .bins
            .iter()
            .enumerate()
            .map(|(k, c)| k as f64 * *c as f64)
            .sum::<f64>()
            / n;
        let rows = self.rows() as f64;
        vec![
            Row::new("mean rights", pure(mean))
                .against(pure(rows * self.p()))
                .row()
                .waiting_if(self.balls == 0),
            Row::new("balls", pure(self.balls as f64)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let rows = self.rows() as usize;
        let dx = 1.0 / (rows as f32 + 2.);
        let dy = 0.5 / rows as f32;
        let top = 0.1;
        for r in 0..rows {
            for i in 0..=r {
                let x = 0.8 + (i as f32 - r as f32 / 2.) * dx;
                stage.disc([x, top + r as f32 * dy], 0.006, ink::WALL, 1., 0.2);
            }
        }
        let s = self.walk.walkers.steps as f32;
        for (i, p) in self.walk.walkers.pos.iter().enumerate() {
            let x = 0.8 + p[0] as f32 * dx;
            let jitter = (i % 5) as f32 * 0.004;
            stage.disc(
                [x, top + (s - 0.5) * dy + jitter],
                0.007,
                ink::VIOLET,
                1.,
                1.,
            );
        }
        let peak = self.bins.iter().copied().max().unwrap_or(1).max(1) as f32;
        let base = 0.95;
        for (k, c) in self.bins.iter().enumerate() {
            let x = 0.8 + (k as f32 - rows as f32 / 2.) * dx;
            let h = 0.3 * *c as f32 / peak;
            stage.rect(
                [x - dx * 0.4, base - h],
                [x + dx * 0.4, base],
                0.004,
                ink::VIOLET,
                0.75,
                0.4,
            );
            let law = binomial(rows as u64, k as u64, self.p()) * self.balls as f64;
            let ly = base - 0.3 * law as f32 / peak;
            stage.line(
                [x - dx * 0.4, ly],
                [x + dx * 0.4, ly],
                0.0025,
                ink::INK,
                0.9,
                0.2,
            );
        }
    }
    fn plot(&self) -> Plot {
        let n = self.balls.max(1) as f64;
        bins_plot(
            self.rows(),
            self.p(),
            self.bins.iter().map(|c| *c as f64 / n),
        )
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
    /// The board in three dimensions: its pegs, the balls falling now where the model has
    /// them, each bin's pile as high as its count against the fullest, and the binomial
    /// law's count for it marked on the same scale.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let rows = self.rows();
        let height = 1.4 + rows as f32 * 0.16;
        let mut s = Solid::new(
            "galton",
            View {
                at: [0., height * 0.5, 0.],
                distance: height * 1.45 + 0.6,
                yaw: 0.25,
                pitch: 0.12,
            },
        );
        let peak = self.bins.iter().copied().max().unwrap_or(0).max(1) as f64;
        s.put(0, rows as f32);
        s.put(1, self.walk.walkers.steps as f32);
        let falling = self.walk.walkers.pos.len().min(GB_MOST);
        s.put(2, falling as f32);
        for (k, c) in self.bins.iter().enumerate().take(GB_LAW - GB_BINS) {
            s.put(GB_BINS + k, (*c as f64 / peak) as f32);
            let law = binomial(rows, k as u64, self.p()) * self.balls as f64 / peak;
            s.put(GB_LAW + k, law as f32);
        }
        for (j, p) in self.walk.walkers.pos.iter().take(falling).enumerate() {
            s.put(GB_FALL + j, p[0] as f32);
        }
        s.flat.tag(
            [0.06, 0.07],
            format!("{} balls through {rows} rows", self.balls),
            ink::INK,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.13],
            "glowing: the binomial law's count",
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., height * 0.7, 0.])];
        Some(s)
    }
}

/// Where the Galton scene reads the bins, the law's heights and the falling balls.
pub const GB_BINS: usize = 8;
pub const GB_LAW: usize = 32;
pub const GB_FALL: usize = 56;
/// The most falling balls the scene draws.
pub const GB_MOST: usize = 32;

pub const BINOMIAL: crate::Lens = crate::Lens {
    params: GALTON_PARAMS,
    switches: GALTON_PARTS,
    offer: Some(offered),
    poke: Some("Empty the bins"),
    ..crate::math::spine::lens_of("binomial", |seed| {
        Box::new(Algebra::seeded(&GALTON_SPEC, GALTON_PARAMS, seed))
    })
};

/// Judged once the first thousand balls are in (the board lets them go in about 8 s).
static GALTON_PARTS: &[crate::Switch] =
    &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(10.)];

/// The balls one board lets go, a batch every tick.
pub const GALTON_BALLS: usize = 1000;
const GALTON_BATCH: f64 = 10.;
const GALTON_TICK: f64 = 1. / 14.;

/// One ball's formulas, run as an ensemble of balls: its turn comes when j − 1 < B·age;
/// while it is on the board (r < rows) each tick takes it down a row and a step of the walk
/// across, x ← x + falling·(±1), right by a coin of chance p; its rights k = (r + x)/2. Over
/// the balls in, the mean and spread of the rights k, and of the binomial's chance of the
/// bin each landed in.
pub fn galton_form() -> Form {
    let b = Build::<Pure>::new();
    let rows = b.slider(ROWS, ROWS_NODE);
    let p = b.slider(CHANCE_RIGHT, P);
    b.many(GALTON_BALLS, crate::step!(GALTON_TICK));
    let j = b.site();
    let batch = b.constant::<Pure>(GALTON_BATCH, "B");
    let age = b.hold::<Pure>(None, AGE.name);
    b.hush(age);
    let one = b.number(1.);
    b.next(age, age + one);
    let turn = b.less(j - one, batch * age);
    let r = b.hold::<Pure>(None, R.name);
    let x = b.hold::<Pure>(None, "x");
    b.hush(x);
    let on = b.less(r, rows);
    let falling = b.named(turn * on, FALLING);
    let u = thrown(&b, None, U.name);
    b.hush(u);
    let step = b.named(step_of(&b, u, p, one), RIGHT);
    b.next(r, r + falling);
    b.next(x, x + falling * step);
    let two = b.number(2.);
    let k = b.named((r + x) / two, K);
    let half = b.number(0.5);
    let landed = b.named(b.less(rows - half, r), IN);
    let k2 = b.name::<Pure>(squared(&b, k), "k²");
    let balls = b.gather(Stat::Sum, landed, BALLS_IN.name);
    let rights = b.gather(Stat::Sum, k * landed, SUM_K.name);
    b.hush(rights);
    let squares = b.gather(Stat::Sum, k2 * landed, SUM_K2.name);
    b.hush(squares);
    let mean = b.named(rights / balls, MEAN_RIGHTS);
    let mm = squared(&b, mean);
    b.join(mm, k2);
    b.hush(mm);
    let var = squares / balls - mm;
    b.named(square_root(&b, var), SPREAD_OF_RIGHTS);
    let (chance, hits) = chance_of(&b, rows, k, p);
    b.join(hits, k2);
    let chance = b.name::<Pure>(chance, "P(k)");
    let chances = b.gather(Stat::Sum, chance * landed, "");
    b.hush(chances);
    b.name::<Pure>(chances / balls, "chance of a ball's bin");
    // The paths down the board to each ball's bin: its rights among its rows, chosen.
    let paths = b.name::<Pure>(chosen(&b, rows, k), "paths to its bin");
    b.hush(paths);
    let all_paths = b.gather(Stat::Sum, paths * landed, "");
    b.hush(all_paths);
    b.name::<Pure>(all_paths / balls, "paths to a ball's bin");
    b.root(mean);
    b.finish()
}

fn galton_geometry(run: &Run) -> (f32, f32, f32, f32) {
    let rows = run.get_param(0).max(1.) as f32;
    let dx = 0.9 / (rows + 2.);
    (0.12, dx, 0.42 / rows, 0.94)
}

fn galton_at(run: &Run, r: f64, k: f64) -> [f32; 2] {
    let (top, dx, dy, _) = galton_geometry(run);
    [0.62 + (k as f32 - r as f32 / 2.) * dx, top + r as f32 * dy]
}

/// Every ball's rights, and whether it is in, in order.
fn galton_balls(run: &Run) -> Vec<(f64, f64, bool)> {
    let [rs, ks, ins] = columns_of(run, [R.name, K.name, IN.name]);
    rs.iter()
        .zip(&ks)
        .zip(&ins)
        .map(|((r, k), i)| (*r, *k, *i > 0.5))
        .collect()
}

/// The balls let go again once all are in and have rested two seconds; each ball's place.
fn galton_after(run: &mut Run) {
    let rows = run.get_param(0);
    let done = (GALTON_BALLS as f64 / GALTON_BATCH) + rows + 30.;
    if run.get(AGE.name) > done {
        run.again();
    }
    let floor = galton_geometry(run).3;
    let mut filled = vec![0usize; rows as usize + 1];
    run.spots = galton_balls(run)
        .into_iter()
        .map(|(r, k, landed)| {
            if landed {
                let n = filled.get(k as usize).copied().unwrap_or(0);
                if let Some(f) = filled.get_mut(k as usize) {
                    *f += 1;
                }
                let at = galton_at(run, rows, k);
                [at[0], floor - 0.003 - (n as f32 * 0.0026).min(0.36)]
            } else {
                galton_at(run, r, k)
            }
        })
        .collect();
}

/// The law: n·p rights on average, spread √(n·p·(1 − p)); the chance spreads of the mean
/// and of the spread over the balls in.
fn galton_rows(run: &Run) -> Vec<Observable> {
    let (n, p) = (run.get_param(0), run.get_param(1));
    let balls = run.get(BALLS_IN.name);
    let sd = (n * p * (1. - p)).sqrt();
    let counted = Count::new("balls in", balls.round().max(0.) as u64, "balls").row();
    if balls < 30. {
        return vec![counted];
    }
    // Each ball's bin's chance, on average: Σ P(k)², spread by Σ P(k)³ − (Σ P(k)²)².
    let rows = n.round().max(0.) as u64;
    let chances: Vec<f64> = (0..=rows).map(|k| binomial(rows, k, p)).collect();
    let two: f64 = chances.iter().map(|c| c * c).sum();
    let three: f64 = chances.iter().map(|c| c * c * c).sum();
    // The paths to bin k: C(rows, k), by the product (rows − i)/(i + 1), apart.
    let paths: Vec<f64> = (0..=rows)
        .map(|k| (0..k).fold(1., |c, i| c * (rows - i) as f64 / (i + 1) as f64))
        .collect();
    let mean_paths: f64 = paths.iter().zip(&chances).map(|(c, q)| c * q).sum();
    let sq_paths: f64 = paths.iter().zip(&chances).map(|(c, q)| c * c * q).sum();
    vec![
        Row::new("mean rights", run.q(MEAN_RIGHTS))
            .against(pure(n * p))
            .spread(pure(sd / balls.sqrt()))
            .row(),
        Row::new("spread of rights", run.q(SPREAD_OF_RIGHTS))
            .against(pure(sd))
            .spread(pure(sd / (2. * balls).sqrt()))
            .row(),
        Row::new(
            "chance of a ball's bin",
            run.q(Letter::<Pure>::new("chance of a ball's bin")),
        )
        .against(pure(two))
        .spread(pure(((three - two * two).max(0.) / balls).sqrt()))
        .row(),
        Row::new(
            "paths to a ball's bin, on average",
            run.q(Letter::<Pure>::new("paths to a ball's bin")),
        )
        .against(pure(mean_paths))
        .spread(pure(
            ((sq_paths - mean_paths * mean_paths).max(0.) / balls).sqrt(),
        ))
        .row(),
        counted,
    ]
}

fn galton_draw(run: &Run, stage: &mut Stage) {
    let rows = run.get_param(0) as usize;
    let p = run.get_param(1);
    let (top, dx, dy, floor) = galton_geometry(run);
    for r in 0..rows {
        for i in 0..=r {
            let at = galton_at(run, r as f64, i as f64);
            stage.disc([at[0], at[1] + dy * 0.5], 0.005, ink::WALL, 1., 0.2);
        }
    }
    // The bins: walls, and the binomial law's count for each over the balls in.
    let balls = run.get(BALLS_IN.name);
    let bottom = galton_at(run, rows as f64, 0.)[1];
    for k in 0..=rows + 1 {
        let x = galton_at(run, rows as f64, k as f64 - 0.5)[0];
        stage.line([x, bottom + 0.01], [x, floor], 0.0012, ink::WALL, 0.8, 0.);
    }
    for k in 0..=rows {
        let law = binomial(rows as u64, k as u64, p) * balls;
        let x = galton_at(run, rows as f64, k as f64)[0];
        let y = floor - 0.003 - (law as f32 * 0.0026).min(0.36);
        stage.line(
            [x - dx * 0.42, y],
            [x + dx * 0.42, y],
            0.002,
            ink::INK,
            0.9,
            0.3,
        );
    }
    let (left, right) = (
        galton_at(run, rows as f64, -0.5)[0],
        galton_at(run, rows as f64, rows as f64 + 0.5)[0],
    );
    stage.line([left, floor], [right, floor], 0.0015, ink::WALL, 1., 0.);
    let watched = run.watched();
    for (m, at) in run.spots.iter().enumerate() {
        if at[1] < top - 0.001 {
            continue;
        }
        if m == watched {
            kit::ball(stage, *at, 0.009, ink::GOLD, 0.6);
        } else {
            stage.disc(*at, 0.0042, ink::VIOLET, 0.9, 0.4);
        }
    }
    stage.tag(
        [0.62, top - 0.04],
        format!("{balls} balls in, {rows} rows of pegs"),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn galton_plot(run: &Run) -> Plot {
    let rows = run.get_param(0) as u64;
    let p = run.get_param(1);
    let balls = galton_balls(run);
    let ks: Vec<f64> = balls.iter().filter(|b| b.2).map(|b| b.1).collect();
    let n = ks.len().max(1) as f64;
    let counts = ensemble::count(&ks, -0.5, rows as f64 + 0.5, rows as usize + 1);
    bins_plot(rows, p, counts.iter().map(|c| c / n))
}

/// The share of the balls in each bin, `shares` from no rights up, against the binomial law of
/// `rows` rows at `p` each.
fn bins_plot(rows: u64, p: f64, shares: impl Iterator<Item = f64>) -> Plot {
    let bars = shares.enumerate().map(|(k, s)| [k as f64, s]).collect();
    let law: Vec<[f64; 2]> = (0..=rows)
        .map(|k| [k as f64, binomial(rows, k, p)])
        .collect();
    let peak = law.iter().map(|q| q[1]).fold(0., f64::max);
    Plot {
        x: Axis::new("rights", -0.5, rows as f64 + 0.5),
        y: Axis::new("share of balls", 0., peak * 1.5),
        series: vec![
            Series::measured("balls", Trace::Bars, bars, ink::VIOLET),
            Series::theory("binomial", Trace::Dots, law),
        ],
    }
}

/// The watched ball's formulas at it; the gathered ones at the bins.
fn galton_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.62, 0.3]);
    let rows = run.get_param(0);
    let bins = galton_at(run, rows, rows / 2.);
    let bins = [bins[0], (bins[1] + galton_geometry(run).3) / 2.];
    algebra::places(
        run,
        &[
            R.at(me),
            K.at(me),
            U.at(me),
            RIGHT.at(me),
            FALLING.at(me),
            AGE.at(me),
            IN.at(me),
            P.at(me),
            ROWS_NODE.at([0.62, 0.12]),
            BALLS_IN.at(bins),
            SUM_K.at(bins),
            SUM_K2.at(bins),
            MEAN_RIGHTS.at(bins),
            SPREAD_OF_RIGHTS.at(bins),
        ],
    )
}

pub static GALTON_SPEC: Spec = Spec {
    after: Some(galton_after),
    ..Spec::new(
        galton_form,
        galton_rows,
        galton_draw,
        galton_plot,
        galton_places,
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Balls a slider or the push lets fall anew owe nothing of the last batch's step: 0.9 of
    /// a step, the restart, then 0.15 of one: no step.
    #[test]
    fn balls_let_fall_anew_owe_no_part_of_a_step() {
        let restarts: [fn(&mut Galton); 2] = [|g| g.poke(), |g| g.set(&[12., 0.3])];
        for (i, restart) in restarts.into_iter().enumerate() {
            let mut g = Galton::new(1);
            g.step(crate::Dt::new(0.9 / g.walk.rate.per()).unwrap());
            restart(&mut g);
            g.step(crate::Dt::new(0.15 / g.walk.rate.per()).unwrap());
            assert_eq!(g.walk.walkers.steps, 0, "restart {i}");
        }
    }

    /// The pegs' mean is not judged before a ball has landed: none have, so nothing is measured.
    #[test]
    fn no_mean_is_judged_before_a_ball_lands() {
        let g = Galton::new(1);
        let mean = g
            .observables()
            .into_iter()
            .find(|o| o.name() == "mean rights");
        assert!(mean.is_some_and(|o| o.is_waiting()));
    }

    #[test]
    fn the_board_holds_each_bin_and_the_falling_balls_as_the_model_does() {
        let mut g = Galton::new(3);
        for _ in 0..80 {
            g.step(crate::dt!(0.1));
            let s = g.solid().unwrap();
            let peak = g.bins.iter().copied().max().unwrap_or(0).max(1) as f32;
            for (k, c) in g.bins.iter().enumerate() {
                assert!((s.data[GB_BINS + k] - *c as f32 / peak).abs() < 1e-6);
            }
            assert_eq!(s.data[1], g.walk.walkers.steps as f32);
            let n = s.data[2] as usize;
            for j in 0..n {
                assert_eq!(s.data[GB_FALL + j], g.walk.walkers.pos[j][0] as f32);
            }
        }
        assert!(g.balls > 0);
    }
    #[test]
    fn the_pegs_fill_the_binomial() {
        let mut g = Galton::new(3);
        g.set(&[10., 0.3]);
        for _ in 0..3000 {
            g.step(crate::dt!(0.1));
        }
        assert!(g.balls > 4000);
        let n = g.balls as f64;
        for k in 0..=10 {
            let share = g.bins.get(k).copied().unwrap_or(0) as f64 / n;
            assert!(
                (share - binomial(10, k as u64, 0.3)).abs() < 0.02,
                "{k}: {share}"
            );
        }
        let total: f64 = (0..=10).map(|k| binomial(10, k, 0.3)).sum();
        assert!((total - 1.).abs() < 1e-12);
    }

    #[test]
    fn the_formed_board_fills_the_binomial_within_its_chance_spread() {
        let mut m = Algebra::seeded(&GALTON_SPEC, GALTON_PARAMS, 7);
        m.set(&[10., 0.3]);
        for _ in 0..(9. * 60.) as usize {
            m.step(crate::dt!(1. / 60.));
        }
        let balls = galton_balls(&m.run);
        let ks: Vec<f64> = balls.iter().filter(|b| b.2).map(|b| b.1).collect();
        assert_eq!(ks.len(), GALTON_BALLS);
        assert_eq!(m.run.get("balls in"), GALTON_BALLS as f64);
        let n = ks.len() as f64;
        // Each bin's count against n·P(k), judged by its own chance spread √(n·P(1 − P)).
        let counts = ensemble::count(&ks, -0.5, 10.5, 11);
        for (k, c) in counts.iter().enumerate() {
            let q = binomial(10, k as u64, 0.3);
            let sd = (n * q * (1. - q)).sqrt().max(0.5);
            assert!((c - n * q).abs() < 4. * sd, "{k}: {c} vs {}", n * q);
        }
        // And the mean of the rights by its spread.
        let mean = m.run.get("mean rights");
        assert!((mean - 3.).abs() < 3. * (2.1f64 / n).sqrt(), "{mean}");
    }
}
