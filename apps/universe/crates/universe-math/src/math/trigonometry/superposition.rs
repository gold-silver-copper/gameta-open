use super::*;
use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{square_root, squared};
use crate::math::vector_calculus::marked_as_one;
use crate::units::{One, Pure, Radian};
use crate::{
    Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape, Trace, ink,
};
use std::f64::consts::TAU;

/// Two turning vectors, the second added at the tip of the first.
#[derive(Clone)]
pub struct Superposition {
    pub a: Rotor,
    pub b: Rotor,
    pub both: bool,
    pub trace: Tape,
}

const FIRST: Slider<Pure> = Slider::new(
    0,
    Range::new("first, turns a second", 0.1, 1.5, 1.2).sym("f₁"),
);
const SECOND: Slider<Pure> = Slider::new(
    1,
    Range::new("second, turns a second", 0.1, 1.5, 1.45).sym("f₂"),
);
const SHARE: Slider<Pure> = Slider::new(2, Range::new("second's length", 0., 1., 1.));

pub const SUPER_PARAMS: &[Param] = &[FIRST.param, SECOND.param, SHARE.param];

const F1: Letter<Pure> = Letter::new("f₁");
const F2: Letter<Pure> = Letter::new("f₂");
const SHARE_OF: Letter<Pure> = Letter::new("share");
const THETA1: Letter<Radian> = Letter::new("θ₁");
const THETA2: Letter<Radian> = Letter::new("θ₂");
const BETWEEN: Letter<Pure> = Letter::new("cos(θ₁ − θ₂)");
const LENGTH: Letter<Pure> = Letter::new("|sum|");
const YS: Letter<Pure> = Letter::new("Y");
const A2: Letter<Pure> = Letter::new("A₂");
const X1: Letter<Pure> = Letter::new("x₁");
const Y1: Letter<Pure> = Letter::new("y₁");
const X2: Letter<Pure> = Letter::new("x₂");
const Y2: Letter<Pure> = Letter::new("y₂");

impl Superposition {
    pub fn new() -> Self {
        Self {
            a: Rotor::new(0.5, 1.2, 0.),
            b: Rotor::new(0.5, 1.45, 0.),
            both: true,
            trace: Tape::new(900),
        }
    }
    pub fn height(&self) -> f64 {
        self.a.tip()[1] + if self.both { self.b.tip()[1] } else { 0. }
    }
    /// The law: the sum's length is set by the angle between the two. It does not read the
    /// switch: with the second vector gone the length no longer follows it.
    pub fn envelope(&self) -> f64 {
        let d = self.a.angle() - self.b.angle();
        sum_length(self.a.amplitude, self.b.amplitude, d)
    }
    pub fn length(&self) -> f64 {
        let [ax, ay] = self.a.tip();
        let [bx, by] = if self.both { self.b.tip() } else { [0.; 2] };
        ((ax + bx).powi(2) + (ay + by).powi(2)).sqrt()
    }
}

impl Default for Superposition {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Superposition {
    fn set(&mut self, values: &[f64]) {
        self.a.frequency = FIRST.read(values).value();
        self.b.frequency = SECOND.read(values).value();
        self.b.amplitude = 0.5 * SHARE.read(values).value();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.both = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.a.advance(dt);
        self.b.advance(dt);
        self.trace.push_timed([self.a.time, self.height()]);
    }
    fn observables(&self) -> Vec<Observable> {
        let beat = (self.a.frequency - self.b.frequency).abs();
        let mut out = vec![
            Row::new("length of the sum", pure(self.length()))
                .against(pure(self.envelope()))
                .row(),
        ];
        if self.both && beat > 1e-9 {
            out.push(Row::new("beats a second", pure(beat)).row());
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let (c, k) = ([0.3, 0.5], 0.3);
        self.a.draw_at(stage, c, k, ink::VIOLET);
        let [x, y] = self.a.tip();
        let mid = [c[0] + x as f32 * k, c[1] - y as f32 * k];
        if self.both {
            self.b.draw_at(stage, mid, k, ink::COOL);
            let [bx, by] = self.b.tip();
            let tip = [mid[0] + bx as f32 * k, mid[1] - by as f32 * k];
            stage.arrow(c, tip, 0.003, ink::GOLD, 1., 1.);
        }
        stage.ring(
            c,
            (self.envelope() * f64::from(k)) as f32,
            0.0015,
            ink::INK,
            0.3,
            0.,
        );
        let pts = traced(&self.trace.to_vec(), self.a.time, [0.75, c[1]], 0.1, k);
        stage.path(&pts, 0.003, ink::GOLD, 0.95, 0.5);
        stage.line([0.75, c[1]], [1.55, c[1]], 0.0015, ink::DIM, 0.8, 0.);
    }
    fn plot(&self) -> Plot {
        let (a, b) = (&self.a, &self.b);
        let turned = TAU * (a.frequency - b.frequency);
        let env = |t: f64| sum_length(a.amplitude, b.amplitude, turned * t + a.phase - b.phase);
        envelope_plot(self.a.time, self.trace.to_vec(), env)
    }
    fn poke(&mut self) {
        self.a.reset();
        self.b.reset();
        self.trace.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.3, 0.5]), Some([0.43, 0.43])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("sine", &self.a), ("sine", &self.b)]
    }
}

/// Two turning vectors as a form: θᵢ = 2π·fᵢ·t + φᵢ, each tip (Aᵢ cos θᵢ, Aᵢ sin θᵢ), the
/// second at the tip of the first. The sum's length is X² + Y² multiplied out:
/// A₁² + A₂² + 2A₁A₂(cos θ₁ cos θ₂ + sin θ₁ sin θ₂), the bracket the cosine of the angle between
/// by the sum formula. The second's length is a part (taken away, one vector is left), and so
/// is the bracket (taken away, the length no longer beats).
pub fn superposition_form() -> Form {
    let f = Build::<Pure>::new();
    let f1 = f.slider(FIRST, F1);
    let f2 = f.slider(SECOND, F2);
    let share = f.slider(SHARE, SHARE_OF);
    let tau = f.constant::<Pure>(TAU, "2π");
    let a1 = f.constant::<Pure>(0.5, "A₁");
    let a2 = f.named(f.number(0.5) * share, A2);
    f.term(a2, "second vector");
    let p1 = f.constant_as(0., Letter::<Radian>::new("φ₁"));
    let p2 = f.constant_as(std::f64::consts::FRAC_PI_3, Letter::<Radian>::new("φ₂"));
    let [x1, y1, c1, s1] = tip(
        &f,
        [tau, f1, a1, p1],
        THETA1,
        [X1, Y1, Letter::new("cos θ₁"), Letter::new("sin θ₁")],
    );
    let [x2, y2, c2, s2] = tip(
        &f,
        [tau, f2, a2, p2],
        THETA2,
        [X2, Y2, Letter::new("cos θ₂"), Letter::new("sin θ₂")],
    );
    f.join(c2, c1);
    f.join(s2, s1);
    let x = f.name::<Pure>(x1 + x2, "X");
    f.hush(x);
    f.named(y1 + y2, YS);
    // The cosine of the angle between, by the identities' own difference formula.
    let between = f.named(cos_of_difference(&f, [s1, c1], [s2, c2]), BETWEEN);
    let a2s = squared(&f, a2);
    let a1s = squared(&f, a1);
    f.join(a1s, a2s);
    let cross = f.mul4(f.number(2.), a1, a2, between);
    let l2 = f.name::<Pure>(a1s + a2s + cross, "length²");
    let l = f.named(square_root(&f, l2), LENGTH);
    f.root(l);
    f.finish()
}

/// A turning vector of length `a` at the angle 2π·fr·t + p (named `angle`), its cosine and
/// sine by their own laws: [x, y, cos θ, sin θ].
fn tip<'b>(
    f: &'b Build<Pure>,
    [tau, fr, a, p]: [N<'b, One>; 4],
    angle: Letter<Radian>,
    names: [Letter<Pure>; 4],
) -> [N<'b, One>; 4] {
    let th = f.named(f.mul3(tau, fr, f.t()) + p, angle);
    let c = f.named(cosine(f, th), names[2]);
    f.hush(c);
    let sn = f.named(sine(f, th), names[3]);
    f.hush(sn);
    let x = f.named(a * c, names[0]);
    let y = f.named(a * sn, names[1]);
    [x, y, c, sn]
}

/// The law: the sum's length set by the angle between the two, √(A₁² + A₂² + 2A₁A₂ cos Δθ),
/// with A₂ read from its slider, and the cosine of the angle between is cos(θ₁ − θ₂). The
/// beats a second counted from the sum's length so far, against |f₁ − f₂|.
fn super_rows(run: &Run) -> Vec<Observable> {
    let beat = (run.slider(FIRST) - run.slider(SECOND)).abs();
    let between = run.q(THETA1) - run.q(THETA2);
    let d = between.cos();
    let env = sum_length(0.5, 0.5 * run.slider(SHARE).value(), between.value());
    let mut out = vec![
        // The length swings within A₁ + A₂, through 0 where the two cancel.
        Row::new("length of the sum", run.q(LENGTH))
            .against(pure(env))
            .sized(pure(0.5 + 0.5 * run.slider(SHARE).value()))
            .row(),
        Row::new(
            "the length squared, A₁² + A₂² + 2A₁A₂·cos",
            pure(run.get("length²")),
        )
        .against(pure(env * env))
        .row(),
        Row::new("cos θ₁ cos θ₂ + sin θ₁ sin θ₂", run.q(BETWEEN))
            .against(pure(d))
            .row(),
    ];
    // Two dips of the sum's length make the first count: they come within two beats. None by
    // then (a lone wave has none): none found.
    if beat.value() > 1e-9 {
        out.push(match beats(run) {
            Some(counted) => Row::new("beats a second", counted).against(beat).row(),
            None if run.t() * beat.value() < 2. => Row::new("beats a second", beat * 0.)
                .against(beat)
                .row()
                .waiting(),
            None => Row::new("beats a second", beat * 0.)
                .against(beat)
                .row()
                .found_none(),
        });
    }
    out
}

/// The beats a second the run has shown so far: the dips of the sum's length, one a beat,
/// over the time from the first to the last (none before two).
fn beats(run: &Run) -> Option<Q<Pure>> {
    let dips: Vec<f64> = run
        .history(run.form.root)
        .windows(3)
        .filter_map(|w| match w {
            [a, b, c] if b[1] < a[1] && b[1] <= c[1] => Some(b[0]),
            _ => None,
        })
        .collect();
    let (first, last) = (dips.first()?, dips.last()?);
    (dips.len() >= 2 && last > first).then(|| pure((dips.len() - 1) as f64 / (last - first)))
}

fn super_draw(run: &Run, stage: &mut Stage) {
    let (c, k) = ([0.3f32, 0.5f32], 0.3f32);
    let g = |n: &str| run.get(n) as f32;
    let (x1, y1, x2, y2) = (g("x₁"), g("y₁"), g("x₂"), g("y₂"));
    let mid = [c[0] + x1 * k, c[1] - y1 * k];
    let tip = [mid[0] + x2 * k, mid[1] - y2 * k];
    stage.ring(c, 0.5 * k, 0.002, ink::WALL, 0.9, 0.);
    stage.arrow(c, mid, 0.004, ink::VIOLET, 1., 0.8);
    if run.form.named(A2.name).is_some_and(|i| run.present(i)) {
        stage.ring(mid, g(A2.name) * k, 0.002, ink::WALL, 0.9, 0.);
        stage.arrow(mid, tip, 0.004, ink::COOL, 1., 0.8);
        stage.arrow(c, tip, 0.003, ink::GOLD, 1., 1.);
    }
    let ys = run.history_of(YS);
    let pts = traced(&ys, run.t(), [0.75, c[1]], 0.1, k);
    stage.path(&pts, 0.003, ink::GOLD, 0.95, 0.5);
    stage.line([0.75, c[1]], [1.55, c[1]], 0.0015, ink::DIM, 0.8, 0.);
}

fn super_plot(run: &Run) -> Plot {
    let turned = TAU * (run.slider(FIRST) - run.slider(SECOND)).value();
    let a2 = 0.5 * run.slider(SHARE).value();
    let dp = run.get("φ₁") - run.get("φ₂");
    let env = |t: f64| sum_length(0.5, a2, turned * t + dp);
    let ys = run.history_of(YS);
    envelope_plot(run.t(), ys, env)
}

/// The length of the sum of two turning vectors `a` and `b` long, `d` the angle between them.
fn sum_length(a: f64, b: f64, d: f64) -> f64 {
    (a * a + b * b + 2. * a * b * d.cos()).sqrt()
}

/// The sum's height `measured` over the eight seconds to `now`, against its envelope `env`.
fn envelope_plot(now: f64, measured: Vec<[f64; 2]>, env: impl Fn(f64) -> f64) -> Plot {
    let t0 = (now - 8.).max(0.);
    Plot {
        x: Axis::new("time", t0, t0 + 8.),
        y: Axis::new("height", -1.1, 1.1),
        series: vec![
            Series::measured("sum", Trace::Line, measured, ink::GOLD),
            Series::law("envelope", t0, t0 + 8., 200, env),
        ],
    }
}

fn super_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, k) = ([0.3f32, 0.5f32], 0.3f32);
    let g = |n: &str| run.get(n) as f32;
    let mid = [c[0] + g("x₁") * k, c[1] - g("y₁") * k];
    let tip = [mid[0] + g("x₂") * k, mid[1] - g("y₂") * k];
    algebra::places(
        run,
        &[
            THETA1.at(c),
            Y1.at([(c[0] + mid[0]) / 2., (c[1] + mid[1]) / 2.]),
            THETA2.at(mid),
            Y2.at([(mid[0] + tip[0]) / 2., (mid[1] + tip[1]) / 2.]),
            LENGTH.at(tip),
            BETWEEN.at([c[0], c[1] + 0.2]),
            YS.at([0.75, c[1] - g("Y") * k]),
        ],
    )
}

pub static SUPERPOSITION_SPEC: Spec = Spec::new(
    superposition_form,
    super_rows,
    super_draw,
    super_plot,
    super_places,
);

pub const SUPERPOSITION: crate::Lens = crate::Lens {
    params: SUPER_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("superposition", |_| {
        Box::new(Algebra::new(&SUPERPOSITION_SPEC, SUPER_PARAMS))
    })
};

static LAW: crate::law::Law = crate::law::Law::new("superposition");

/// Superposition, as a law called: Σ a·sin(ω·t + φ) of the waves `terms` (a, ω, φ) at `t`.
pub fn superposed(terms: &[(f64, f64, f64)], t: f64) -> f64 {
    use crate::math::trigonometry::sin;
    LAW.gives(terms.iter().map(|&(a, w, p)| a * sin(w * t + p)).sum())
}

/// Superposition, as a part of another lens's form: turning arrows (length, angle) added head
/// to tail, (Σ a·cos φ, Σ a·sin φ), marked there as this lens (both parts taken away
/// together).
pub fn superposed_in<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    arrows: &[(
        crate::algebra::N<'b, crate::units::One>,
        crate::algebra::N<'b, crate::units::One>,
    )],
) -> (
    crate::algebra::N<'b, crate::units::One>,
    crate::algebra::N<'b, crate::units::One>,
) {
    use crate::math::trigonometry::{cosine, sine};
    b.entry("superposition", || {
        let xs: Vec<_> = arrows.iter().map(|&(a, p)| a * cosine(b, p)).collect();
        let ys: Vec<_> = arrows.iter().map(|&(a, p)| a * sine(b, p)).collect();
        let (re, im) = (b.sum(&xs), b.sum(&ys));
        marked_as_one(b, &[re, im], "the arrows added", "superposition");
        (re, im)
    })
}

/// [`superposed_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    let one = b.number(1.);
    superposed_in(&b, &[(one, b.number(0.)), (one, b.number(0.5))]);
    waves_added(&b, &[one, b.number(0.5)]);
    b.finish()
}

/// Superposition, as a part of another lens's form: waves of one unit added point by point,
/// marked there as this lens (taken away, only the first is left).
pub fn waves_added<'b, T, D>(
    b: &'b crate::algebra::Build<T>,
    waves: &[crate::algebra::N<'b, D>],
) -> crate::algebra::N<'b, D>
where
    T: crate::units::Unit,
    D: crate::units::Dimension,
{
    b.entry("superposition", || {
        let (first, rest) = waves
            .split_first()
            .map_or((b.zero(), &[][..]), |(f, r)| (*f, r));
        let others = b.sum(rest);
        b.mark(others, "the other waves added", 0., Some("superposition"));
        first + others
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_vectors_beat_at_the_difference_of_their_rates() {
        let mut s = Superposition::new();
        s.set(&[1.2, 1.45, 1.]);
        // Equal lengths: the sum vanishes once every beat, 1 / 0.25 = 4 s apart.
        let mut zeros = Vec::new();
        let mut last = s.length();
        let mut falling = false;
        for _ in 0..12000 {
            s.step(crate::dt!(0.001));
            let l = s.length();
            if falling && l > last && last < 0.02 {
                zeros.push(s.a.time);
            }
            falling = l < last;
            last = l;
            assert!((s.length() - s.envelope()).abs() < 1e-9);
        }
        assert!(zeros.len() >= 2, "{zeros:?}");
        for w in zeros.windows(2) {
            if let [a, b] = w {
                assert!((b - a - 4.).abs() < 0.01, "{zeros:?}");
            }
        }
    }
}
