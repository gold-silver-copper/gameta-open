use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::calculus::{slope_at, slope_of};
use crate::math::functions::polynomial;
use crate::math::number::{at_x, formed, to_the_real};
use crate::math::{finite, pure};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT: Slider<Pure> = Slider::new(0, Range::new("the point", 0.5, 1.5, 1.).sym("a"));
const POWER_U: Slider<Pure> = Slider::new(1, Range::new("power in u", 1., 3., 2.).whole().sym("m"));
const ADDED_V: Slider<Pure> = Slider::new(2, Range::new("added in v", 0.2, 2., 1.).sym("c"));

pub(crate) const RULES_PARAMS: &[Param] = &[POINT.param, POWER_U.param, ADDED_V.param];

const U: Letter<Pure> = Letter::new("u");
const V: Letter<Pure> = Letter::new("v");
const U_V: Letter<Pure> = Letter::new("u·v");
const U_OVER_V: Letter<Pure> = Letter::new("u/v");
const AS_H_TO_0: Letter<Pure> = Letter::new("as h → 0");
const X: Letter<Pure> = Letter::new("x");

/// The first step h, and how many times it halves (one every 0.6 s).
const H0: f64 = 0.5;
const HALVINGS: usize = 5;

/// The product and quotient rules as a form: u = xᵐ and v = x + c, their product u·v (a
/// rectangle u wide and v tall) and their quotient u/v, each read at x = a and a step h on.
pub fn derivative_rules_form() -> Form {
    let b = Build::<Pure>::new();
    let _a = b.slider(POINT, Letter::new("a"));
    let m = b.slider(POWER_U, Letter::new("m"));
    let c = b.slider(ADDED_V, Letter::new("c"));
    let x = b.named(b.axis::<Pure>(0), X);
    let u = b.named(to_the_real(&b, x, m), U);
    // v = c + 1·x, the polynomial function's own law.
    let one = b.number(1.);
    let v = b.named(polynomial(&b, x, &[c, one]), V);
    let uv = b.named(u * v, U_V);
    b.named(u / v, U_OVER_V);
    // The product a step h on (h the second coordinate), and its rise over h as h → 0, by
    // the derivative's own law.
    let h = b.name::<Pure>(b.axis::<Pure>(1), "h");
    let xh = x + h;
    let u2 = to_the_real(&b, xh, m);
    b.join(u2, u);
    let v2 = polynomial(&b, xh, &[c, one]);
    b.join(v2, v);
    let uv2 = u2 * v2;
    b.named(slope_of(&b, uv2, uv, h, b.number(H0)), AS_H_TO_0);
    b.root(uv);
    b.finish()
}

/// The step now: H0 halved once every 0.6 s, up to [`HALVINGS`] times.
fn h_now(run: &Run) -> f64 {
    let k = ((run.t() / 0.6).floor().max(0.) as usize).min(HALVINGS);
    H0 * 0.5f64.powi(k as i32)
}

/// The slope of node `name` at a, by the derivative's own law.
fn slope(run: &Run, name: &str) -> f64 {
    let a = run.slider(POINT).value();
    slope_at(|x| at_x(run, name, x), a, H0)
}

/// (du, dv) over the step now.
fn rises(run: &Run, h: f64) -> (f64, f64) {
    let a = run.slider(POINT).value();
    (
        at_x(run, "u", a + h) - at_x(run, "u", a),
        at_x(run, "v", a + h) - at_x(run, "v", a),
    )
}

fn rules_after(run: &mut Run) {
    run.here = [run.slider(POINT).value(), 0., 0.];
}

/// The slopes worked out apart: u' = m·aᵐ⁻¹, v' = 1, then (u·v)' = u'·v + u·v' and
/// (u/v)' = (u'·v − u·v')/v².
pub(crate) fn rules_law(a: f64, m: f64, c: f64) -> (f64, f64) {
    let (u, du, v, dv) = (a.powf(m), m * a.powf(m - 1.), a + c, 1.);
    (du * v + u * dv, (du * v - u * dv) / (v * v))
}

fn rules_rows(run: &Run) -> Vec<Observable> {
    let (a, m, c) = (
        run.slider(POINT).value(),
        run.slider(POWER_U).value(),
        run.slider(ADDED_V).value(),
    );
    let (prod, quot) = rules_law(a, m, c);
    let h = h_now(run);
    let (du, dv) = rises(run, h);
    vec![
        Row::new("slope of u·v", pure(slope(run, "u·v")))
            .against(pure(prod))
            .row(),
        Row::new("slope of u/v", pure(slope(run, "u/v")))
            .against(pure(quot))
            .row(),
        Row::new(
            "slope of u·v as h → 0",
            pure(finite(at_x(run, "as h → 0", a))),
        )
        .against(pure(prod))
        .row(),
        Row::new("step h", pure(h)).row(),
        Row::new("corner du·dv over h", pure(du * dv / h)).row(),
    ]
}

/// The rectangle's box on the stage, and the stage's size of one unit.
const CORNER: [f32; 2] = [0.35, 0.86];
const ROOM: [f32; 2] = [0.85, 0.7];

fn unit(run: &Run) -> f32 {
    let a = run.slider(POINT).value();
    let (w, t) = (at_x(run, "u", a + H0), at_x(run, "v", a + H0));
    (ROOM[0] / w.max(1e-6) as f32).min(ROOM[1] / t.max(1e-6) as f32)
}

/// The stage's place of the point (across, up) of the rectangle.
fn to_stage(run: &Run, p: [f64; 2]) -> [f32; 2] {
    let k = unit(run);
    [CORNER[0] + k * p[0] as f32, CORNER[1] - k * p[1] as f32]
}

fn rules_draw(run: &Run, stage: &mut Stage) {
    let a = run.slider(POINT).value();
    let (u, v) = (at_x(run, "u", a), at_x(run, "v", a));
    let h = h_now(run);
    let (du, dv) = rises(run, h);
    let s = |p: [f64; 2]| to_stage(run, p);
    let rect = |stage: &mut Stage, lo: [f64; 2], hi: [f64; 2], c, alpha| {
        let (p, q) = (s([lo[0], hi[1]]), s([hi[0], lo[1]]));
        stage.rect(p, q, 0.002, c, alpha, 0.2);
    };
    // u·v, then what one step adds: du·v on the right, u·dv on top, du·dv in the corner.
    rect(stage, [0., 0.], [u, v], ink::VIOLET, 0.35);
    rect(stage, [u, 0.], [u + du, v], ink::WARM, 0.7);
    rect(stage, [0., v], [u, v + dv], ink::COOL, 0.7);
    rect(stage, [u, v], [u + du, v + dv], ink::GOLD, 0.95);
    let mid = s([u / 2., v / 2.]);
    stage.tag(
        mid,
        format!("u·v = {}", crate::short(u * v)),
        ink::INK,
        Anchor::Middle,
    );
    let below = s([u / 2., 0.]);
    stage.tag(
        [below[0], below[1] + 0.04],
        format!("u = {}", crate::short(u)),
        ink::MUTED,
        Anchor::Middle,
    );
    let side = s([0., v / 2.]);
    stage.tag(
        [side[0] - 0.015, side[1]],
        format!("v = {}", crate::short(v)),
        ink::MUTED,
        Anchor::End,
    );
    let right = s([u + du, v / 2.]);
    stage.tag(
        [right[0] + 0.015, right[1]],
        format!("du·v = {}", crate::short(du * v)),
        ink::WARM,
        Anchor::Start,
    );
    let top = s([u / 2., v + dv]);
    stage.tag(
        [top[0], top[1] - 0.025],
        format!("u·dv = {}", crate::short(u * dv)),
        ink::COOL,
        Anchor::Middle,
    );
    let corner = s([u + du, v + dv]);
    stage.tag(
        [corner[0] + 0.015, corner[1] - 0.02],
        format!("du·dv = {}", crate::short(du * dv)),
        ink::GOLD,
        Anchor::Start,
    );
    stage.tag(
        [CORNER[0], 0.95],
        format!("h = {}", crate::short(h)),
        ink::INK,
        Anchor::Start,
    );
}

/// The rise of u·v over each step tried, over the step, against the rule.
fn rules_plot(run: &Run) -> Plot {
    let (a, m, c) = (
        run.slider(POINT).value(),
        run.slider(POWER_U).value(),
        run.slider(ADDED_V).value(),
    );
    let (prod, _) = rules_law(a, m, c);
    let y = at_x(run, "u·v", a);
    let pts: Vec<[f64; 2]> = (0..=HALVINGS)
        .map(|k| {
            let h = H0 * 0.5f64.powi(k as i32);
            [k as f64, (at_x(run, "u·v", a + h) - y) / h]
        })
        .collect();
    Plot {
        x: Axis::new("halvings of h", 0., HALVINGS as f64),
        y: Axis::around("rise of u·v over h", pts.iter().map(|p| p[1]).chain([prod])),
        series: vec![
            Series::measured("rise over h", Trace::Dots, pts, ink::VIOLET),
            Series::theory("du·v + u·dv", Trace::Level, vec![[0., prod]]),
        ],
    }
}

fn rules_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.slider(POINT).value();
    let (u, v) = (at_x(run, "u", a), at_x(run, "v", a));
    let s = |p: [f64; 2]| to_stage(run, p);
    algebra::places(
        run,
        &[
            U.at(s([u * 0.75, 0.])),
            V.at(s([0., v * 0.75])),
            U_V.at(s([u * 0.75, v * 0.75])),
            U_OVER_V.at(s([u * 0.25, v * 0.25])),
            AS_H_TO_0.at(s([u * 0.25, v * 0.75])),
            X.at(s([u, 0.])),
        ],
    )
}

pub static DERIVATIVE_RULES_SPEC: Spec = Spec {
    after: Some(rules_after),
    ..Spec::new(
        derivative_rules_form,
        rules_rows,
        rules_draw,
        rules_plot,
        rules_places,
    )
};

pub const DERIVATIVE_RULES: Lens = Lens {
    formula: Some("product-rule"),
    params: RULES_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Shrink the step again"),
    ..crate::math::spine::lens_of("derivative-rules", |_| {
        formed(&DERIVATIVE_RULES_SPEC, RULES_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("derivative-rules");

/// The power rule, the derivative rules' own law, as a part of another lens's form: the
/// slope m·uᵐ⁻¹ of uᵐ (uᵐ⁻¹ the power's), marked there as this lens.
pub fn power_slope<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    u: crate::algebra::N<'b, crate::units::One>,
    m: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("derivative-rules", "the power rule", 0., || {
        m * to_the_real(b, u, m - b.number(1.))
    })
}

/// [`power_slope`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    power_slope(&b, b.number(2.), b.number(3.));
    b.finish()
}

/// The product rule, as a law called: the slope of f·g from f, its slope `df`, g and its
/// slope `dg`: f′·g + f·g′.
pub fn product_slope(f: f64, df: f64, g: f64, dg: f64) -> f64 {
    LAW.gives(df * g + f * dg)
}
