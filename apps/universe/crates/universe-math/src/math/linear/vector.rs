use super::plane::{Plane, wrap};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec, Vector};
use crate::math::number::formed;
use crate::math::trigonometry::{angle_to, cos, cosine, hypotenuse, sin, sine};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{radians, val};
use crate::units::{Dimension, One, Pure, Radian, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const LENGTH: Slider<Pure> = Slider::new(0, Range::new("length", 0.5, 4., 3.).sym("r"));
const RATE: Slider<Pure> = Slider::new(1, Range::new("turns a second", 0.1, 0.5, 0.1).sym("f"));
const START: Slider<Radian> = Slider::new(2, Range::new("start angle", -3., 3., 0.6).sym("θ₀"));

pub(crate) const VECTOR_PARAMS: &[Param] = &[LENGTH.param, RATE.param, START.param];

const R: Letter<Pure> = Letter::new("r");
const F: Letter<Pure> = Letter::new("f");
const TH0: Letter<Radian> = Letter::new("θ₀");
const TH: Letter<Radian> = Letter::new("θ");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const LEN: Letter<Pure> = Letter::new("|v|");
const ANGLE: Letter<Radian> = Letter::new("angle");

/// The arrow of length `r` at the angle `theta` from the x axis by its components: r·cos θ
/// across by the cosine's own law, r·sin θ up by the sine's. The vector's lens and its entry
/// both compute through it.
fn arrow<'b, T: Unit, D: Dimension + Times<One, Out = D>>(
    b: &'b Build<T>,
    r: N<'b, D>,
    theta: N<'b, One>,
) -> Vector<'b, D, 2> {
    let across = cosine(b, theta);
    let up = sine(b, theta);
    Vector::new(b, [r * across, r * up])
}

/// The vector's own law, as a part of another lens's form: the arrow of length `r` at the
/// angle `theta` from the x axis, by its components r·cos θ across and r·sin θ up, marked
/// there as this lens (both taken away together).
pub fn toward<'b, T: Unit, D: Dimension + Times<One, Out = D>>(
    b: &'b Build<T>,
    r: N<'b, D>,
    theta: N<'b, One>,
) -> Vector<'b, D, 2> {
    b.entry("vector", || {
        let v = arrow(b, r, theta);
        // One card for the arrow: its up is taken away with its across.
        marked_as_one(b, &v.xs, "the arrow by its components", "vector");
        v
    })
}

/// The vector's own law for one part of an arrow, as a part of another lens's form: of the
/// arrow of length `r` at the angle `theta` from the x axis, only its part along `axis`, r·cos θ
/// (0, across) or r·sin θ (else, up), where the lens's law uses that part alone; marked there
/// as this lens.
pub fn part_toward<'b, T: Unit, D: Dimension + Times<One, Out = D>>(
    b: &'b Build<T>,
    r: N<'b, D>,
    theta: N<'b, One>,
    axis: usize,
) -> N<'b, D> {
    b.entry("vector", || {
        let p = if axis == 0 {
            r * cosine(b, theta)
        } else {
            r * sine(b, theta)
        };
        b.mark(p, "the arrow's part", 0., Some("vector"));
        p
    })
}

/// [`toward`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    toward(&b, b.number(2.), b.number(0.5));
    along_axis::<Pure, One, 2>(&b, b.number(2.), 1);
    part_toward(&b, b.number(2.), b.number(0.5), 0);
    b.finish()
}

/// A vector as a form: an arrow of length r at the angle θ = θ₀ + 2π·f·t, its components
/// x = r·cos θ across and y = r·sin θ up (a typed vector of two, by the cosine's and the
/// sine's own laws), and from the components alone its length by Pythagoras and its angle by
/// the inverse tangent.
pub fn vector_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(LENGTH, R);
    let f = b.slider(RATE, F);
    let th0 = b.slider(START, TH0);
    let t = b.t();
    let tau = b.constant::<Radian>(TAU, "2π");
    let th = b.named(th0 + b.mul3(tau, f, t), TH);
    let v = arrow(&b, r, th);
    let [x, y] = v.xs;
    let x = b.named(x, X);
    let y = b.named(y, Y);
    let len = b.named(hypotenuse(&b, x, y), LEN);
    b.named(angle_to(&b, y, x), ANGLE);
    b.root(len);
    b.finish()
}

/// The angle the law gives at time `t`, in −π..π.
fn law_angle(run: &Run) -> f64 {
    let (f, th0) = (run.get_param(1), run.get_param(2));
    wrap(th0 + TAU * f * run.t())
}

fn vec_rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("length from the components", run.q(LEN))
            .against(run.slider(LENGTH))
            .row(),
        Row::new("angle from the components", run.q(ANGLE))
            .against(radians(law_angle(run)))
            .row(),
        Row::new("across x", run.q(X)).row(),
        Row::new("up y", run.q(Y)).row(),
    ]
}

/// The plane, wide enough for the longest arrow.
const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 4.4);

fn vec_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let (x, y) = (val(run, "x"), val(run, "y"));
    let angle = val(run, "angle");
    // The components, across then up, and the corner they make.
    p.arrow(stage, [0., 0.], [x, 0.], ink::VIOLET, 0.003);
    p.arrow(stage, [x, 0.], [x, y], ink::COOL, 0.003);
    let e = 0.25 * x.signum();
    let u = 0.25 * y.signum();
    if x.abs() > 0.3 && y.abs() > 0.3 {
        p.line(stage, [x - e, 0.], [x - e, u], ink::MUTED, 0.7);
        p.line(stage, [x - e, u], [x, u], ink::MUTED, 0.7);
    }
    p.arc(stage, [0., 0.], 0.7, 0., angle, ink::GOLD);
    p.arrow(stage, [0., 0.], [x, y], ink::GOLD, 0.0045);
    let tip = p.to([x, y]);
    stage.disc(tip, 0.01, ink::GOLD, 1., 0.8);
    let below = p.to([x / 2., 0.]);
    let down = if y >= 0. { 0.045 } else { -0.025 };
    stage.tag(
        [below[0], below[1] + down],
        format!("x = {}", crate::short(x)),
        ink::VIOLET,
        Anchor::Middle,
    );
    stage.tag(
        [
            p.to([x, 0.])[0] + 0.02 * x.signum() as f32,
            p.to([0., y / 2.])[1],
        ],
        format!("y = {}", crate::short(y)),
        ink::COOL,
        if x >= 0. { Anchor::Start } else { Anchor::End },
    );
}

fn vec_plot(run: &Run) -> Plot {
    let r = run.get_param(0);
    let xs = run.history_of(X);
    let t1 = xs.last().map_or(1., |p| p[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("component", -4.4, 4.4),
        series: vec![
            Series::measured("across x", Trace::Line, xs, ink::VIOLET),
            Series::measured("up y", Trace::Line, run.history_of(Y), ink::COOL),
            Series::measured("|v|", Trace::Line, run.history_of(LEN), ink::GOLD),
            Series::theory("r", Trace::Level, vec![[0., r]]),
        ],
    }
}

fn vec_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let (x, y) = (val(run, "x"), val(run, "y"));
    let a = val(run, "angle");
    algebra::places(
        run,
        &[
            X.at(p.to([x / 2., 0.])),
            Y.at(p.to([x, y / 2.])),
            LEN.at(p.to([x / 2., y / 2.])),
            TH.at(p.to([0.9 * (a / 2.).cos(), 0.9 * (a / 2.).sin()])),
            ANGLE.at(p.to([0.9 * a.cos(), 0.9 * a.sin()])),
        ],
    )
}

pub static VECTOR_SPEC: Spec = Spec::new(vector_form, vec_rows, vec_draw, vec_plot, vec_places);

pub const VECTOR: Lens = Lens {
    formula: Some("vector-magnitude"),
    params: VECTOR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("vector", |_| formed(&VECTOR_SPEC, VECTOR_PARAMS))
};

/// The vector's own law along an axis, as a part of another lens's form: the arrow of length
/// `r` along axis `axis` of `K` (its other components exactly 0, never the cosine of a right
/// angle), marked there as this lens.
pub fn along_axis<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    r: N<'b, D>,
    axis: usize,
) -> Vector<'b, D, K> {
    b.entry("vector", || {
        let xs: [N<'b, D>; K] = std::array::from_fn(|i| {
            if i == axis {
                b.sum(&[r])
            } else {
                b.zero::<D>()
            }
        });
        let v = Vector::new(b, xs);
        if let Some(&x) = v.xs.get(axis) {
            b.mark(x, "the arrow by its components", 0., Some("vector"));
            // The other components are 0 on every run: not the vector's law, so not its part.
            for (i, o) in v.xs.iter().enumerate() {
                if i != axis {
                    b.hush(*o);
                }
            }
        }
        v
    })
}

static LAW: crate::law::Law = crate::law::Law::new("vector");

/// The vector's own law, as a law called: the components of the arrow of length `r` at the
/// angle `theta` (radians) from the x axis, by the cosine's and the sine's own laws.
pub fn components(r: f64, theta: f64) -> [f64; 2] {
    LAW.gives([r * cos(theta), r * sin(theta)])
}
