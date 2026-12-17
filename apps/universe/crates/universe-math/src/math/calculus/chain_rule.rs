use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::tick_step;
use crate::math::calculus::{limit_of, power_slope};
use crate::math::functions::inverse_at;
use crate::math::number::{at_x, formed, squared, to_the_real};
use crate::math::{NumberLine, pure};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT: Slider<Pure> = Slider::new(0, Range::new("the point", 0.3, 1.5, 0.8).sym("a"));
const POWER_OUTSIDE: Slider<Pure> =
    Slider::new(1, Range::new("power outside", 2., 4., 3.).whole().sym("m"));
const ADDED_INSIDE: Slider<Pure> = Slider::new(2, Range::new("added inside", 0., 1., 0.5).sym("c"));

pub(crate) const CHAIN_PARAMS: &[Param] = &[POINT.param, POWER_OUTSIDE.param, ADDED_INSIDE.param];

const X: Letter<Pure> = Letter::new("x");
const X2: Letter<Pure> = Letter::new("x²");
const U: Letter<Pure> = Letter::new("u");
const Y: Letter<Pure> = Letter::new("y");

const H0: f64 = 0.5;
const HALVINGS: usize = 6;
const MEASURED: usize = 44;

/// The chain rule as a form: u = g(x) = x² + c inside, y = f(u) = uᵐ outside. A step h in x
/// is stretched by g into a step in u, and that again by f into a step in y.
pub fn chain_rule_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(POINT, Letter::new("a"));
    let m = b.slider(POWER_OUTSIDE, Letter::new("m"));
    let c = b.slider(ADDED_INSIDE, Letter::new("c"));
    let x = b.named(b.axis::<Pure>(0), X);
    let x2 = b.named(squared(&b, x), X2);
    let u = b.named(x2 + c, U);
    let y = b.named(to_the_real(&b, u, m), Y);
    // The outside's slope by the power rule, the derivative rules' own law: m·uᵐ⁻¹.
    b.name::<Pure>(power_slope(&b, u, m), "f′(u)");
    // The inside undone: the x at which g gives g(a), by the inverse function's own law.
    let a2 = squared(&b, a);
    b.join(a2, x2);
    let back = inverse_at(&b, u, x, a2 + c, b.number(0.), b.number(2.));
    b.name::<Pure>(back, "a, back from g(a)");
    b.root(y);
    b.finish()
}

fn h_now(run: &Run) -> f64 {
    let k = ((run.t() / 0.6).floor().max(0.) as usize).min(HALVINGS);
    (0..k).fold(H0, |h, _| h / 2.)
}

/// The limit as h goes to 0 of `ratio(h)`, by the limit's own law.
fn limit_at_zero(ratio: impl Fn(f64) -> f64) -> f64 {
    limit_of(ratio, 0., H0, MEASURED)
}

/// g's stretch, f's stretch and the whole stretch, each over a step h at a.
fn stretches(run: &Run, h: f64) -> [f64; 3] {
    let a = run.slider(POINT).value();
    let (u0, u1) = (at_x(run, "u", a), at_x(run, "u", a + h));
    let (y0, y1) = (at_x(run, "y", a), at_x(run, "y", a + h));
    let du = u1 - u0;
    let sf = if du.abs() > 1e-300 {
        (y1 - y0) / du
    } else {
        0.
    };
    [du / h, sf, (y1 - y0) / h]
}

fn chain_after(run: &mut Run) {
    run.here = [run.slider(POINT).value(), 0., 0.];
}

/// The slopes worked out apart: g′(a) = 2a, f′(g(a)) = m·g(a)ᵐ⁻¹, and their product.
pub(crate) fn chain_law(a: f64, m: f64, c: f64) -> [f64; 3] {
    let g = a * a + c;
    let (dg, df) = (2. * a, m * g.powf(m - 1.));
    [dg, df, df * dg]
}

/// The stretches measured over steps shrinking to nothing, against the chain rule worked out
/// apart: g′(a) = 2a, f′(g(a)) = m·g(a)ᵐ⁻¹ and the whole slope their product; and the chain
/// rule itself, the outside's slope by the power rule (the form's f′(u), the derivative
/// rules' own law) times the inside's measured stretch.
fn chain_rows(run: &Run) -> Vec<Observable> {
    let (a, m, c) = (
        run.slider(POINT).value(),
        run.slider(POWER_OUTSIDE).value(),
        run.slider(ADDED_INSIDE).value(),
    );
    let [dg, df, both] = chain_law(a, m, c);
    let s = |k: usize| limit_at_zero(|h| stretches(run, h).get(k).copied().unwrap_or(0.));
    let inside = s(0);
    vec![
        Row::new("g′(a)", pure(inside)).against(pure(dg)).row(),
        Row::new("f′(g(a))", pure(s(1))).against(pure(df)).row(),
        Row::new("slope of f(g(x))", pure(s(2)))
            .against(pure(both))
            .row(),
        Row::new(
            "f′(u) by the power rule, times g′(a)",
            pure(at_x(run, "f′(u)", a) * inside),
        )
        .against(pure(both))
        .row(),
        Row::new(
            "a, back from g(a) by the inside undone",
            pure(at_x(run, "a, back from g(a)", a)),
        )
        .against(pure(a))
        .row(),
        Row::new("step h", pure(h_now(run))).row(),
    ]
}

/// The heights of the three number lines (x, u, y) on the stage.
const LINES: [f32; 3] = [0.2, 0.5, 0.8];
const LEFT: f32 = 0.2;
const WIDE: f32 = 1.2;

/// Each line's (start, end) values now: centred on the step's image, all at one scale, wide
/// enough for the longest image.
fn windows(run: &Run) -> [(f64, f64); 3] {
    let a = run.slider(POINT).value();
    let h = h_now(run);
    let ends = [
        (a, a + h),
        (at_x(run, "u", a), at_x(run, "u", a + h)),
        (at_x(run, "y", a), at_x(run, "y", a + h)),
    ];
    let longest = ends
        .iter()
        .map(|(p, q)| (q - p).abs())
        .fold(1e-12, f64::max);
    let half = longest * 0.75;
    ends.map(|(p, q)| ((p + q) / 2. - half, (p + q) / 2. + half))
}

/// Number line `k` (x, u or y), showing the window `w`.
fn line(w: (f64, f64), k: usize) -> NumberLine {
    let y = LINES.get(k).copied().unwrap_or(0.5);
    NumberLine {
        x: (LEFT, LEFT + WIDE),
        y,
        span: w,
    }
}

fn chain_draw(run: &Run, stage: &mut Stage) {
    let a = run.slider(POINT).value();
    let h = h_now(run);
    let ws = windows(run);
    let ends = [
        (a, a + h),
        (at_x(run, "u", a), at_x(run, "u", a + h)),
        (at_x(run, "y", a), at_x(run, "y", a + h)),
    ];
    let colours = [ink::INK, ink::COOL, ink::WARM];
    let names = ["x", "u", "y"];
    for (k, w) in ws.iter().enumerate() {
        let line = line(*w, k);
        line.draw(stage, tick_step(w.1 - w.0, 4.), 1);
        stage.tag(
            [LEFT - 0.03, line.y],
            names.get(k).copied().unwrap_or(""),
            ink::MUTED,
            Anchor::End,
        );
    }
    // Each step's image, and the beam carrying it to the next line.
    let col = |k: usize| colours.get(k).copied().unwrap_or(ink::INK);
    for (k, (w, (p, q))) in ws.iter().zip(ends).enumerate() {
        let (s, e) = (line(*w, k).at(p), line(*w, k).at(q));
        stage.line(s, e, 0.008, col(k), 0.95, 0.5);
        if let (Some(nw), Some((np, nq))) = (ws.get(k + 1), ends.get(k + 1)) {
            let (ns, ne) = (line(*nw, k + 1).at(*np), line(*nw, k + 1).at(*nq));
            stage.line(s, ns, 0.0015, col(k + 1), 0.5, 0.);
            stage.line(e, ne, 0.0015, col(k + 1), 0.5, 0.);
        }
    }
    let [sg, sf, _] = stretches(run, h);
    stage.tag(
        [LEFT + WIDE + 0.02, (LINES[0] + LINES[1]) / 2.],
        format!("× {}", crate::short(sg)),
        ink::COOL,
        Anchor::Start,
    );
    stage.tag(
        [LEFT + WIDE + 0.02, (LINES[1] + LINES[2]) / 2.],
        format!("× {}", crate::short(sf)),
        ink::WARM,
        Anchor::Start,
    );
    stage.tag(
        [LEFT, 0.95],
        format!("h = {}", crate::short(h)),
        ink::INK,
        Anchor::Start,
    );
}

/// The whole stretch over each step tried, against g′·f′.
fn chain_plot(run: &Run) -> Plot {
    let (a, m, c) = (
        run.slider(POINT).value(),
        run.slider(POWER_OUTSIDE).value(),
        run.slider(ADDED_INSIDE).value(),
    );
    let law = chain_law(a, m, c);
    let pts: Vec<[f64; 2]> = (0..=HALVINGS)
        .map(|k| {
            let s = stretches(run, H0 * 0.5f64.powi(k as i32));
            [k as f64, s[2]]
        })
        .collect();
    Plot {
        x: Axis::new("halvings of h", 0., HALVINGS as f64),
        y: Axis::around("rise of y over h", pts.iter().map(|p| p[1]).chain([law[2]])),
        series: vec![
            Series::measured("rise over h", Trace::Dots, pts, ink::WARM),
            Series::theory("f′(g(a))·g′(a)", Trace::Level, vec![[0., law[2]]]),
        ],
    }
}

fn chain_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.slider(POINT).value();
    let h = h_now(run);
    let ws = windows(run);
    let mid = |k: usize, name: &str| {
        let w = ws.get(k).copied().unwrap_or((0., 1.));
        let v = if name == "x" {
            a + h / 2.
        } else {
            (at_x(run, name, a) + at_x(run, name, a + h)) / 2.
        };
        line(w, k).at(v)
    };
    algebra::places(
        run,
        &[
            X.at(mid(0, "x")),
            X2.at([LEFT + WIDE * 0.85, (LINES[0] + LINES[1]) / 2.]),
            U.at(mid(1, "u")),
            Y.at(mid(2, "y")),
        ],
    )
}

pub static CHAIN_RULE_SPEC: Spec = Spec {
    after: Some(chain_after),
    ..Spec::new(
        chain_rule_form,
        chain_rows,
        chain_draw,
        chain_plot,
        chain_places,
    )
};

pub const CHAIN_RULE: Lens = Lens {
    formula: Some("chain-rule"),
    params: CHAIN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Shrink the step again"),
    ..crate::math::spine::lens_of("chain-rule", |_| formed(&CHAIN_RULE_SPEC, CHAIN_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("chain-rule");

/// The chain rule, as a part of another lens's form: the slope of an outside function of an
/// inside one, the outside's slope `outside` (at the inside's value) times the inside's slope
/// `inside`, marked there as this lens.
pub fn chained<'b, T, D, E>(
    b: &'b Build<T>,
    outside: crate::algebra::N<'b, D>,
    inside: crate::algebra::N<'b, E>,
) -> crate::algebra::N<'b, <D as crate::units::Times<E>>::Out>
where
    T: crate::units::Unit,
    D: crate::units::Times<E>,
{
    b.part("chain-rule", "slope times slope", 0., || outside * inside)
}

/// [`chained`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    chained(&b, b.number(2.), b.number(3.));
    b.finish()
}

/// The chain rule, as a law called: the slope of f(g(x)) at `x`, f′(g(x))·g′(x), each slope
/// by the derivative's own law.
pub fn slope_of_composite(f: impl Fn(f64) -> f64, g: impl Fn(f64) -> f64, x: f64) -> f64 {
    use crate::math::calculus::slope_at;
    LAW.gives(slope_at(&f, g(x), 0.01) * slope_at(&g, x, 0.01))
}
