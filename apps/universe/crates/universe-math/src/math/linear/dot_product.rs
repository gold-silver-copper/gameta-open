use super::plane::Plane;
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec, Vector};
use crate::math::linear::{added, toward};
use crate::math::number::formed;
use crate::math::trigonometry::cos_difference;
use crate::math::{pure, val};
use crate::units::{Dimension, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const LENGTH_OF_A: Slider<Pure> = Slider::new(0, Range::new("length of a", 0.5, 3., 2.).sym("|a|"));
const LENGTH_OF_B: Slider<Pure> =
    Slider::new(1, Range::new("length of b", 0.5, 3., 1.5).sym("|b|"));
const TURNS_A_SECOND_OF_B: Slider<Pure> =
    Slider::new(2, Range::new("turns a second of b", 0.1, 0.4, 0.1).sym("f"));

pub(crate) const DOT_PARAMS: &[Param] = &[
    LENGTH_OF_A.param,
    LENGTH_OF_B.param,
    TURNS_A_SECOND_OF_B.param,
];

const A1: Letter<Pure> = Letter::new("a₁");
const A2: Letter<Pure> = Letter::new("a₂");
const B1: Letter<Pure> = Letter::new("b₁");
const B2: Letter<Pure> = Letter::new("b₂");
const SHADOW_OF_B_ON_A: Letter<Pure> = Letter::new("shadow of b on a");
const A_B: Letter<Pure> = Letter::new("a·b");
const A1B1: Letter<Pure> = Letter::new("a₁b₁");
const A2B2: Letter<Pure> = Letter::new("a₂b₂");
const BETA: Letter<Pure> = Letter::new("β");
const B_AGAIN_ACROSS: Letter<Pure> = Letter::new("b again, across");
const B_AGAIN_UP: Letter<Pure> = Letter::new("b again, up");

/// Where a points, and where b starts.
const ALPHA: f64 = 0.4;
const BETA0: f64 = 1.2;

/// The sum of the components' products of `v` and `w`: the dot product's lens and its entry
/// both compute through it.
fn products<'b, D: Dimension + Times<E>, E, const K: usize>(
    v: Vector<'b, D, K>,
    w: Vector<'b, E, K>,
) -> N<'b, <D as Times<E>>::Out> {
    v.dot(w)
}

/// The dot product's own law, as a part of another lens's form: the sum of the components'
/// products of `v` and `w`, marked there as this lens.
pub fn dot<'b, T: Unit, D: Dimension + Times<E>, E, const K: usize>(
    b: &'b Build<T>,
    v: Vector<'b, D, K>,
    w: Vector<'b, E, K>,
) -> N<'b, <D as Times<E>>::Out> {
    b.part("dot-product", "the components' products added", 0., || {
        products(v, w)
    })
}

/// [`dot`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64| Vector::new(&b, [b.number(x), b.number(y)]);
    dot(&b, v(1., 2.), v(3., 4.));
    b.finish()
}

/// The dot product as a form: a of length |a| at the angle α, b of length |b| turning,
/// β = β₀ + 2π·f·t, both arrows by the vector's own law; a·b = a₁b₁ + a₂b₂, the sum of the
/// components' products, and the shadow of b on a, a·b/|a|. Then b again from its two
/// shadows, along a and across it (each a dot product with a's direction), added head to tail
/// by the vector sum's own law.
pub fn dot_form() -> Form {
    let b = Build::<Pure>::new();
    let la = b.param::<Pure>(0, "|a|");
    let lb = b.param::<Pure>(1, "|b|");
    let f = b.param::<Pure>(2, "f");
    let t = b.t();
    let alpha = b.constant::<Pure>(ALPHA, "α");
    let beta0 = b.constant::<Pure>(BETA0, "β₀");
    let tau = b.constant::<Pure>(TAU, "2π");
    let beta = b.named(beta0 + b.mul3(tau, f, t), BETA);
    let av = toward(&b, la, alpha);
    let bv = toward(&b, lb, beta);
    // Both arrows are one part.
    b.join(bv.xs[0], av.xs[0]);
    let [a1, a2] = av.xs;
    let [b1, b2] = bv.xs;
    b.named(a1, A1);
    b.named(a2, A2);
    b.named(b1, B1);
    b.named(b2, B2);
    let dot = b.named(products(av, bv), A_B);
    // The dot's two products, named, the second one a part.
    b.with(|form| {
        let args = form.nodes.get(dot.id).map(|n| n.args.clone());
        if let Some([p1, p2]) = args.as_deref() {
            form.name(*p1, "a₁b₁");
            form.name(*p2, "a₂b₂");
            form.mark(*p2, "up times up", 0., None);
        }
    });
    let shadow = b.named(dot / la, SHADOW_OF_B_ON_A);
    // a's direction and the direction across it; b's shadow across a by its own dot product.
    let along = av.scale(b.number(1.) / la);
    let [u1, u2] = along.xs;
    let across = Vector::new(&b, [-u2, u1]);
    let side = products(bv, across);
    let back = added(&b, along.scale(shadow), &[across.scale(side)]);
    let [r1, r2] = back.xs;
    // A check, read as rows: no cards of their own.
    b.hush(b.named(r1, B_AGAIN_ACROSS));
    b.hush(b.named(r2, B_AGAIN_UP));
    b.root(shadow);
    b.finish()
}

/// b's angle now, by the law.
fn beta(run: &Run) -> f64 {
    BETA0 + TAU * run.get_param(2) * run.t()
}

/// The angle from a to b now, by the law.
fn between(run: &Run) -> f64 {
    BETA0 + TAU * run.get_param(2) * run.t() - ALPHA
}

/// |a|·|b|·cos of the angle between, apart from the components.
fn law_dot(run: &Run, t: f64) -> f64 {
    let d = BETA0 + TAU * run.get_param(2) * t - ALPHA;
    run.get_param(0) * run.get_param(1) * d.cos()
}

/// a·b again, |a|·|b|·cos(β − α), the cosine of the angle between by the identities' own law.
fn by_identity(run: &Run) -> f64 {
    run.get_param(0) * run.get_param(1) * cos_difference(beta(run), ALPHA)
}

fn dot_rows(run: &Run) -> Vec<Observable> {
    vec![
        Row::new("a·b by the identity", pure(by_identity(run)))
            .against(pure(val(run, "a·b")))
            .row(),
        Row::new("a·b", run.q(A_B))
            .against(pure(law_dot(run, run.t())))
            .row(),
        Row::new("shadow of b on a", run.q(SHADOW_OF_B_ON_A))
            .against(pure(run.get_param(1) * between(run).cos()))
            .row(),
        Row::new("b again, across", run.q(B_AGAIN_ACROSS))
            .against(pure(run.get_param(1) * beta(run).cos()))
            .row(),
        Row::new("b again, up", run.q(B_AGAIN_UP))
            .against(pure(run.get_param(1) * beta(run).sin()))
            .row(),
        Row::new("a₁b₁", run.q(A1B1)).row(),
        Row::new("a₂b₂", run.q(A2B2)).row(),
    ]
}

const PLANE: Plane = Plane::new([0.6, 0.5], 0.45, 3.3);

fn dot_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let a = [val(run, "a₁"), val(run, "a₂")];
    let b = [val(run, "b₁"), val(run, "b₂")];
    let la = run.get_param(0).max(1e-9);
    let dot = val(run, "a·b");
    let shadow = val(run, "shadow of b on a");
    let sign = if dot >= 0. { ink::GREEN } else { ink::HOT };
    // a's line, the foot of b on it, and the shadow along it.
    let u = [a[0] / la, a[1] / la];
    let foot = [u[0] * shadow, u[1] * shadow];
    p.line(
        stage,
        [-u[0] * 3.3, -u[1] * 3.3],
        [u[0] * 3.3, u[1] * 3.3],
        ink::DIM,
        0.7,
    );
    p.line(stage, b, foot, ink::MUTED, 0.8);
    stage.line(p.to([0., 0.]), p.to(foot), 0.007, sign, 0.8, 0.6);
    p.arrow(stage, [0., 0.], a, ink::GOLD, 0.0045);
    p.arrow(stage, [0., 0.], b, ink::COOL, 0.0045);
    stage.tag(
        p.to([a[0] * 1.08, a[1] * 1.08]),
        "a",
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        p.to([b[0] * 1.1, b[1] * 1.1]),
        "b",
        ink::COOL,
        Anchor::Middle,
    );
    // a·b as the area |a| by the shadow: above the base when it is positive.
    let (x0, base, k) = (1.1, 0.62, 0.08);
    let w = (la * k) as f32;
    let h = (shadow * k) as f32;
    let (lo, hi) = if h >= 0. {
        (base - h, base)
    } else {
        (base, base - h)
    };
    stage.rect([x0, lo], [x0 + w, hi], 0.004, sign, 0.45, 0.3);
    stage.line([x0 - 0.02, base], [1.5, base], 0.0015, ink::MUTED, 0.9, 0.);
    stage.tag(
        [x0 + w / 2., base + 0.05],
        format!("|a| = {}", crate::short(la)),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        [x0 + w + 0.02, (lo + hi) / 2.],
        format!("shadow {}", crate::short(shadow)),
        sign,
        Anchor::Start,
    );
    stage.tag(
        [1.12, 0.2],
        format!("a·b = {}", crate::short(dot)),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [1.12, 0.28],
        format!(
            "{} + {}",
            crate::short(val(run, "a₁b₁")),
            crate::short(val(run, "a₂b₂"))
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn dot_plot(run: &Run) -> Plot {
    let measured = run.history_of(A_B);
    let law: Vec<[f64; 2]> = measured
        .iter()
        .map(|p| [p[0], law_dot(run, p[0])])
        .collect();
    let t1 = measured.last().map_or(1., |p| p[0].max(1.));
    let top = run.get_param(0) * run.get_param(1) * 1.15;
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("a·b", -top, top),
        series: vec![
            Series::measured("a₁b₁ + a₂b₂", Trace::Line, measured, ink::GOLD),
            Series::theory("|a|·|b|·cos", Trace::Line, law),
            Series::theory("zero", Trace::Level, vec![[0., 0.]]),
        ],
    }
}

fn dot_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let a = [val(run, "a₁"), val(run, "a₂")];
    let b = [val(run, "b₁"), val(run, "b₂")];
    let la = run.get_param(0).max(1e-9);
    let s = val(run, "shadow of b on a") / la / 2.;
    algebra::places(
        run,
        &[
            A1.at(p.to([a[0], 0.])),
            A2.at(p.to([0., a[1]])),
            B1.at(p.to([b[0], 0.])),
            B2.at(p.to([0., b[1]])),
            SHADOW_OF_B_ON_A.at(p.to([a[0] * s, a[1] * s])),
            A_B.at([1.2, 0.2]),
            A1B1.at([1.15, 0.28]),
            A2B2.at([1.3, 0.28]),
            BETA.at(p.to([b[0] * 0.3, b[1] * 0.3])),
            B_AGAIN_ACROSS.at([1.15, 0.78]),
            B_AGAIN_UP.at([1.35, 0.78]),
        ],
    )
}

pub static DOT_PRODUCT_SPEC: Spec = Spec::new(dot_form, dot_rows, dot_draw, dot_plot, dot_places);

pub const DOT_PRODUCT: Lens = Lens {
    formula: Some("dot-product"),
    params: DOT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("dot-product", |_| formed(&DOT_PRODUCT_SPEC, DOT_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("dot-product");

/// The dot product's own law, as a law called: the sum of the components' products.
pub fn dot_of<const K: usize>(v: [f64; K], w: [f64; K]) -> f64 {
    LAW.gives(v.iter().zip(w).map(|(a, b)| a * b).sum())
}
