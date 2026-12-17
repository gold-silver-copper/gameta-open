use super::plane::{Space, along};
use crate::algebra::{self, Build, Form, Letter, Run, Spec, Vector};
use crate::math::linear::dot;
use crate::math::number::{formed, negative_of, square_root};
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const LENGTH_OF_A: Slider<Pure> =
    Slider::new(0, Range::new("length of a", 0.5, 2.5, 2.).sym("|a|"));
const LENGTH_OF_B: Slider<Pure> =
    Slider::new(1, Range::new("length of b", 0.5, 2.5, 1.5).sym("|b|"));
const TURNS_A_SECOND_OF_B: Slider<Pure> = Slider::new(
    2,
    Range::new("turns a second of b", 0.05, 0.3, 0.1).sym("f"),
);

pub(crate) const CROSS_PARAMS: &[Param] = &[
    LENGTH_OF_A.param,
    LENGTH_OF_B.param,
    TURNS_A_SECOND_OF_B.param,
];

const A1: Letter<Pure> = Letter::new("a₁");
const B1: Letter<Pure> = Letter::new("b₁");
const CROSS_3: Letter<Pure> = Letter::new("(a×b)₃");
const CROSS_SIZE: Letter<Pure> = Letter::new("|a×b|");
const A_B: Letter<Pure> = Letter::new("a·b");
const CROSS_1: Letter<Pure> = Letter::new("(a×b)₁");
const CROSS_2: Letter<Pure> = Letter::new("(a×b)₂");
const BETA: Letter<Pure> = Letter::new("β");

/// Where a points on the floor, where b starts (an eighth of a turn on), and how far b rises
/// off the floor.
const ALPHA: f64 = 0.3;
const BETA0: f64 = ALPHA + std::f64::consts::FRAC_PI_4;
const RISE: f64 = 0.45;

/// The cross product as a form: a = |a|·(cos α, sin α, 0) and b = |b|·(cos β·cos e,
/// sin β·cos e, sin e) turning, β = β₀ + 2π·f·t (typed vectors of three, by the cosine's and
/// the sine's own laws); a×b from their components, its length the root of its dot product
/// with itself, and a·b beside it.
pub fn cross_form() -> Form {
    let b = Build::<Pure>::new();
    let la = b.param::<Pure>(0, "|a|");
    let lb = b.param::<Pure>(1, "|b|");
    let f = b.param::<Pure>(2, "f");
    let t = b.t();
    let alpha = b.constant::<Pure>(ALPHA, "α");
    let beta0 = b.constant::<Pure>(BETA0, "β₀");
    let rise = b.constant::<Pure>(RISE, "e");
    let tau = b.constant::<Pure>(TAU, "2π");
    let beta = b.named(beta0 + b.mul3(tau, f, t), BETA);
    let zero = b.zero::<crate::units::One>();
    let cb = cosine(&b, beta);
    let ca = cosine(&b, alpha);
    let ce = cosine(&b, rise);
    let sb = sine(&b, beta);
    let sa = sine(&b, alpha);
    let se = sine(&b, rise);
    // Each law used three times is one part, marked where it turns with b.
    for (n, first) in [(ca, cb), (ce, cb), (sa, sb), (se, sb)] {
        b.join(n, first);
        b.hush(n);
    }
    let a1 = b.named(la * ca, A1);
    let a2 = b.name::<Pure>(la * sa, "a₂");
    let flat = lb * ce;
    let b1 = b.named(flat * cb, B1);
    let b2 = b.name::<Pure>(flat * sb, "b₂");
    let b3 = b.name::<Pure>(lb * se, "b₃");
    let av = Vector::new(&b, [a1, a2, zero]);
    let bv = Vector::new(&b, [b1, b2, b3]);
    let c = turned(av, bv);
    let [c1, c2, c3] = c.xs;
    b.named(c1, CROSS_1);
    b.named(c2, CROSS_2);
    b.named(c3, CROSS_3);
    b.mark(c3, "the upright component", 0., None);
    let cc = dot(&b, c, c);
    // Its length's card stands for it.
    b.hush(cc);
    let len = b.named(square_root(&b, cc), CROSS_SIZE);
    let ab = dot(&b, av, bv);
    b.join(ab, cc);
    b.named(ab, A_B);
    b.root(len);
    b.finish()
}

/// The sine of the angle between a and b, apart from the components: its cosine is
/// cos e·cos(β − α).
fn sin_between(run: &Run) -> f64 {
    let d = BETA0 + TAU * run.get_param(2) * run.t() - ALPHA;
    let c = RISE.cos() * d.cos();
    (1. - c * c).max(0.).sqrt()
}

fn cross_rows(run: &Run) -> Vec<Observable> {
    let (la, lb) = (run.get_param(0), run.get_param(1));
    let (len, dot) = (val(run, "|a×b|"), val(run, "a·b"));
    vec![
        Row::new("|a×b|", pure(len))
            .against(pure(la * lb * sin_between(run)))
            .row(),
        Row::new("|a×b|² + (a·b)²", pure(len * len + dot * dot))
            .against(pure(la * la * lb * lb))
            .row(),
        Row::new("a·b", pure(dot)).row(),
        Row::new("(a×b)₃", run.q(CROSS_3)).row(),
    ]
}

fn space(run: &Run) -> Space {
    Space {
        mid: [0.8, 0.55],
        k: 0.1,
        yaw: -0.5 + 0.25 * (TAU * 0.02 * run.t()).sin(),
        tilt: 0.38,
    }
}

fn three(run: &Run, names: [&str; 3]) -> [f64; 3] {
    names.map(|n| val(run, n))
}

fn cross_draw(run: &Run, stage: &mut Stage) {
    let s = space(run);
    s.axes(stage, 2.5);
    let a = [val(run, "a₁"), val(run, "a₂"), 0.];
    let b = three(run, ["b₁", "b₂", "b₃"]);
    let c = three(run, ["(a×b)₁", "(a×b)₂", "(a×b)₃"]);
    let ab = along(a, b, 1.);
    // The parallelogram a and b span, its area the length of a×b.
    for i in 1..10 {
        let u = f64::from(i) / 10.;
        s.line(
            stage,
            along([0.; 3], a, u),
            along(b, a, u),
            ink::VIOLET,
            0.25,
        );
    }
    s.line(stage, a, ab, ink::MUTED, 0.6);
    s.line(stage, b, ab, ink::MUTED, 0.6);
    s.arrow(stage, [0.; 3], a, ink::GOLD, 0.0045);
    s.arrow(stage, [0.; 3], b, ink::COOL, 0.0045);
    s.arrow(stage, [0.; 3], c, ink::VIOLET, 0.0055);
    stage.tag(
        s.to(along([0.; 3], a, 1.12)),
        "a",
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        s.to(along([0.; 3], b, 1.15)),
        "b",
        ink::COOL,
        Anchor::Middle,
    );
    stage.tag(
        s.to(along([0.; 3], c, 1.1)),
        "a×b",
        ink::VIOLET,
        Anchor::Middle,
    );
    let rows = [
        ("|a×b|", val(run, "|a×b|"), ink::VIOLET),
        ("a·b", val(run, "a·b"), ink::GREEN),
        ("(a×b)₁", c[0], ink::MUTED),
        ("(a×b)₂", c[1], ink::MUTED),
        ("(a×b)₃", c[2], ink::MUTED),
    ];
    for (i, (name, v, color)) in rows.iter().enumerate() {
        stage.tag(
            [1.15, 0.2 + i as f32 * 0.08],
            format!("{name} = {}", crate::short(*v)),
            *color,
            Anchor::Start,
        );
    }
}

fn cross_plot(run: &Run) -> Plot {
    let measured = run.history_of(CROSS_SIZE);
    let (la, lb, f) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let law: Vec<[f64; 2]> = measured
        .iter()
        .map(|p| {
            let d = BETA0 + TAU * f * p[0] - ALPHA;
            let c = RISE.cos() * d.cos();
            [p[0], la * lb * (1. - c * c).max(0.).sqrt()]
        })
        .collect();
    let t1 = measured.last().map_or(1., |p| p[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("|a×b|", 0., la * lb * 1.15),
        series: vec![
            Series::measured("from the components", Trace::Line, measured, ink::VIOLET),
            Series::theory("|a|·|b|·sin", Trace::Line, law),
        ],
    }
}

fn cross_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let s = space(run);
    let a = [val(run, "a₁"), val(run, "a₂"), 0.];
    let b = three(run, ["b₁", "b₂", "b₃"]);
    let c = three(run, ["(a×b)₁", "(a×b)₂", "(a×b)₃"]);
    let mid = along(along([0.; 3], a, 0.5), b, 0.5);
    algebra::places(
        run,
        &[
            A1.at(s.to(along([0.; 3], a, 0.7))),
            B1.at(s.to(along([0.; 3], b, 0.7))),
            CROSS_3.at(s.to(along([0.; 3], c, 0.7))),
            CROSS_SIZE.at(s.to(mid)),
            A_B.at([1.15, 0.28]),
            CROSS_1.at([1.15, 0.36]),
            CROSS_2.at([1.15, 0.44]),
            BETA.at(s.to(along([0.; 3], b, 0.35))),
        ],
    )
}

pub static CROSS_PRODUCT_SPEC: Spec =
    Spec::new(cross_form, cross_rows, cross_draw, cross_plot, cross_places);

pub const CROSS_PRODUCT: Lens = Lens {
    formula: Some("cross-product-magnitude"),
    params: CROSS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("cross-product", |_| {
        formed(&CROSS_PRODUCT_SPEC, CROSS_PARAMS)
    })
};

/// `v` × `w`, component by component: the cross product's lens and its entry both compute
/// through it.
fn turned<'b, D, E>(
    v: crate::algebra::Vector<'b, D, 3>,
    w: crate::algebra::Vector<'b, E, 3>,
) -> crate::algebra::Vector<'b, <D as crate::units::Times<E>>::Out, 3>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    v.cross(w)
}

/// The cross product's own law, as a part of another lens's form: `v` × `w`, component by
/// component, marked there as this lens (its components taken away together).
pub fn cross<'b, T: crate::units::Unit, D, E>(
    b: &'b Build<T>,
    v: crate::algebra::Vector<'b, D, 3>,
    w: crate::algebra::Vector<'b, E, 3>,
) -> crate::algebra::Vector<'b, <D as crate::units::Times<E>>::Out, 3>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    b.entry("cross-product", || {
        let c = turned(v, w);
        marked_as_one(b, &c.xs, "the cross product", "cross-product");
        c
    })
}

/// The cross product's own law in a plane, as a part of another lens's form: `v` × `w` of two
/// vectors in the x-y plane is along z alone, v_x·w_y − v_y·w_x, so only that component is
/// computed (the x and y of a planar product are 0 on every run), marked there as this lens.
pub fn cross_in_plane<'b, T: crate::units::Unit, D, E>(
    b: &'b Build<T>,
    v: crate::algebra::Vector<'b, D, 2>,
    w: crate::algebra::Vector<'b, E, 2>,
) -> crate::algebra::N<'b, <D as crate::units::Times<E>>::Out>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    b.entry("cross-product", || {
        let [vx, vy] = v.xs;
        let [wx, wy] = w.xs;
        let z = vx * wy - vy * wx;
        b.mark(z, "the cross product", 0., Some("cross-product"));
        z
    })
}

/// The cross product's own law with an upright arrow, as a part of another lens's form: `v` in
/// the x-y plane crossed with `w_z` along z is in the plane, (v_y·w_z, −v_x·w_z) (its z is 0 on
/// every run, so not computed), marked there as this lens (its two parts joined).
pub fn cross_with_upright<'b, T: crate::units::Unit, D, E>(
    b: &'b Build<T>,
    v: crate::algebra::Vector<'b, D, 2>,
    w_z: crate::algebra::N<'b, E>,
) -> crate::algebra::Vector<'b, <D as crate::units::Times<E>>::Out, 2>
where
    D: crate::units::Dimension + crate::units::Times<E>,
{
    b.entry("cross-product", || {
        let [vx, vy] = v.xs;
        let c = crate::algebra::Vector::new(b, [vy * w_z, negative_of(b, vx * w_z)]);
        marked_as_one(b, &c.xs, "the cross product", "cross-product");
        c
    })
}

static LAW: crate::law::Law = crate::law::Law::new("cross-product");

/// The cross product's own law, as a law called: `v` × `w`.
pub fn cross_of(v: [f64; 3], w: [f64; 3]) -> [f64; 3] {
    let [a, b, c] = v;
    let [d, e, f] = w;
    LAW.gives([b * f - c * e, c * d - a * f, a * e - b * d])
}

/// [`cross`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64, z: f64| {
        crate::algebra::Vector::new(&b, [b.number(x), b.number(y), b.number(z)])
    };
    cross(&b, v(1., 0., 0.), v(0., 1., 0.));
    let u = |x: f64, y: f64| crate::algebra::Vector::new(&b, [b.number(x), b.number(y)]);
    cross_in_plane(&b, u(1., 0.), u(0., 1.));
    cross_with_upright(&b, u(1., 0.), b.number(1.));
    b.finish()
}
