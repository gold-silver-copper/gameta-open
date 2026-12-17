use crate::algebra::{self, Build, Form, Letter, Op, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::{
    area_under, by_antiderivative, ln_by_area, slope_of_composite, slope_of_cos,
};
use crate::math::functions::{exp, exp_of};
use crate::math::number::{formed, to_the_real};
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::sym::{self, Book, Reading, Rewrite, Tree};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POWER: Slider<Pure> = Slider::new(0, Range::new("power", 0., 3., 2.).whole().sym("n"));
const WEIGHT_SINE: Slider<Pure> =
    Slider::new(1, Range::new("weight of the sine", -2., 2., 1.).sym("s"));
const RATE_EXPONENTIAL: Slider<Pure> = Slider::new(
    2,
    Range::new("rate of the exponential", -1., 1., 0.5).sym("c"),
);
const UPPER_END: Slider<Pure> = Slider::new(3, Range::new("upper end", 0.5, 3., 2.).sym("b"));

pub(crate) const ANTI_PARAMS: &[Param] = &[
    POWER.param,
    WEIGHT_SINE.param,
    RATE_EXPONENTIAL.param,
    UPPER_END.param,
];

const AREA_FROM_0_TO_X: Letter<Pure> = Letter::new("area from 0 to x");
const F_T: Letter<Pure> = Letter::new("f(t)");
const TN: Letter<Pure> = Letter::new("tⁿ");
const S_SIN_T: Letter<Pure> = Letter::new("s·sin t");
const E_C_T: Letter<Pure> = Letter::new("e^(c·t)");
const X: Letter<Pure> = Letter::new("x");

/// How long the moving end takes from 0 to b, s.
const SWEEP: f64 = 6.;
/// Points of F kept across 0..b.
const KEPT: usize = 80;

/// Antiderivatives as a form: f(t) = tⁿ + s·sin t + e^(c·t), and the area under it from 0 to x.
/// The table of antiderivatives (the rules first true here) turns f into a formula F whose
/// slope is f; every F + C has the same slopes, and the area is the one with F(0) taken off.
pub fn antiderivatives_form() -> Form {
    let f = Build::<Pure>::new();
    let n = f.slider(POWER, Letter::new("n"));
    let s = f.slider(WEIGHT_SINE, Letter::new("s"));
    let c = f.slider(RATE_EXPONENTIAL, Letter::new("c"));
    let _b = f.slider(UPPER_END, Letter::new("b"));
    let x = f.named(f.axis::<Pure>(0), X);
    let t = f.name::<Pure>(f.axis::<Pure>(1), "t");
    // f's three terms by the power's, the sine's and the exponential's own laws.
    let tn = f.named(to_the_real(&f, t, n), TN);
    let ss = f.named(s * sine(&f, t), S_SIN_T);
    let ex = f.named(exp_of(&f, c * t), E_C_T);
    let ft = f.named(f.sum(&[tn, ss, ex]), F_T);
    // The area so far, by the integral's own law.
    let area = f.named(area_under(&f, ft, t, f.number(0.), x), AREA_FROM_0_TO_X);
    f.root(area);
    f.finish()
}

fn rules() -> &'static [Rewrite] {
    static RULES: std::sync::OnceLock<Vec<Rewrite>> = std::sync::OnceLock::new();
    RULES.get_or_init(|| sym::compile(crate::math::rules::all()).unwrap_or_default())
}

/// F by the table, from the form's f as it stands (a part taken away reads as its neutral
/// value), the power written as the whole number it is; F(x) − F(0) at `xs`, or none when the
/// table has no way.
fn by_the_rules(run: &Run, xs: &[f64]) -> Option<Vec<f64>> {
    let i = run.form.named("f(t)")?;
    let weight: Vec<f64> = (0..run.form.nodes.len())
        .map(|k| f64::from(u8::from(run.present(k))))
        .collect();
    let r = Reading {
        form: &run.form,
        values: run.values(),
        weight: &weight,
    };
    let mut book = Book::new();
    let mut tree = sym::formula_now(&r, i, &mut book);
    // The named nodes it reads written out in turn, down to the sliders and the coordinate.
    for _ in 0..4 {
        for (j, node) in run.form.nodes.iter().enumerate() {
            let leaf = matches!(node.op, Op::Param(_) | Op::Axis(_) | Op::Const(_));
            let Some(v) = book.find(node.name).and_then(|v| u16::try_from(v).ok()) else {
                continue;
            };
            if !leaf && !node.name.is_empty() && j != i {
                let inner = sym::formula_now(&r, j, &mut book);
                tree = tree.subst(v, &inner);
            }
        }
    }
    if let Some(v) = book.find("n").and_then(|v| u16::try_from(v).ok()) {
        tree = tree.subst(v, &Tree::int(run.slider(POWER).value().round() as i64));
    }
    // A rate of exactly nothing is the number 0 (e⁰ = 1), not a symbol to divide by.
    if run.slider(RATE_EXPONENTIAL).value() == 0.
        && let Some(v) = book.find("c").and_then(|v| u16::try_from(v).ok())
    {
        tree = tree.subst(v, &Tree::int(0));
    }
    let tv = u16::try_from(book.find("t")?).ok()?;
    let big_f = sym::antiderivative(&tree, tv, rules(), &book)?;
    let mut vals = book.values();
    let mut at = |x: f64| {
        if let Some(slot) = vals.get_mut(usize::from(tv)) {
            *slot = x;
        }
        big_f.eval(&vals)
    };
    let f0 = at(0.);
    Some(xs.iter().map(|&x| at(x) - f0).collect())
}

/// Kept in the run's log for the settings it was made at: [n, s], [c, b], [parts, found], then
/// (x, F(x) − F(0)) across 0..b.
fn anti_after(run: &mut Run) {
    let present = run.parts_mask();
    let key = [
        [run.slider(POWER).value(), run.slider(WEIGHT_SINE).value()],
        [
            run.slider(RATE_EXPONENTIAL).value(),
            run.slider(UPPER_END).value(),
        ],
    ];
    if run.log.get(..2) != Some(&key[..]) || run.log.get(2).map(|p| p[0]) != Some(present) {
        let b = run.slider(UPPER_END).value();
        let xs: Vec<f64> = (0..=KEPT).map(|i| b * i as f64 / KEPT as f64).collect();
        let found = by_the_rules(run, &xs);
        run.log = key.to_vec();
        run.log
            .push([present, f64::from(u8::from(found.is_some()))]);
        if let Some(fs) = found {
            run.log.extend(xs.iter().zip(fs).map(|(x, v)| [*x, v]));
        }
    }
    run.here = [sweep_x(run), 0., 0.];
}

/// The kept F(x) − F(0) points.
fn kept(run: &Run) -> &[[f64; 2]] {
    run.log.get(3..).unwrap_or_default()
}

fn sweep_x(run: &Run) -> f64 {
    run.slider(UPPER_END).value() * (run.t() / SWEEP).clamp(0., 1.)
}

/// The area from 0 to b worked out apart: bⁿ⁺¹/(n + 1) + s(1 − cos b) + (e^(cb) − 1)/c.
pub(crate) fn anti_law(n: f64, s: f64, c: f64, b: f64) -> f64 {
    let ex = if c.abs() < 1e-12 {
        b
    } else {
        ((c * b).exp() - 1.) / c
    };
    b.powf(n + 1.) / (n + 1.) + s * (1. - b.cos()) + ex
}

fn anti_rows(run: &Run) -> Vec<Observable> {
    let (n, s, c, b) = (
        run.slider(POWER).value(),
        run.slider(WEIGHT_SINE).value(),
        run.slider(RATE_EXPONENTIAL).value(),
        run.slider(UPPER_END).value(),
    );
    let law = anti_law(n, s, c, b);
    let mut rows = vec![
        Row::new(
            "area from 0 to b",
            pure(run.value_of(AREA_FROM_0_TO_X, [b, 0., 0.])),
        )
        .against(pure(law))
        .row(),
        Row::new("x", pure(sweep_x(run))).row(),
        Row::new(
            "area to x",
            pure(run.value_of(AREA_FROM_0_TO_X, [sweep_x(run), 0., 0.])),
        )
        .row(),
    ];
    // The area by the fundamental theorem's own code, F(b) − F(0), F this lens's own law
    // term by term (bⁿ⁺¹/(n + 1), −s·cos, e^(c·t)/c); against the area worked out apart.
    let big_f = |t: f64| {
        let e = if c.abs() < 1e-12 { t } else { of_exp(c, t) };
        of_power(n, t) + s * of_sin(1., t) + e
    };
    let f_of = |t: f64| run.value_of(F_T, [0., t, 0.]);
    rows.push(match by_antiderivative(f_of, big_f, 0., b) {
        Some(found) => Row::new("area from 0 to b, by the fundamental theorem", pure(found))
            .against(pure(law))
            .checks("fundamental-theorem")
            .row(),
        None => Row::new("area from 0 to b, by the fundamental theorem", pure(0.))
            .against(pure(law))
            .checks("fundamental-theorem")
            .row()
            .found_none(),
    });
    // Why the table's rules hold: the slope of −s·cos at x is s·sin x (the cosine's slope,
    // the trig derivatives' own law), and of e^(c·x)/c is e^(c·x) (the chain rule's).
    let x = sweep_x(run);
    rows.push(
        Row::new("slope of −s·cos at x", pure(-s * slope_of_cos(1., x)))
            .against(pure(s * x.sin()))
            .row(),
    );
    if c.abs() > 1e-9 {
        rows.push(
            Row::new(
                "slope of e^(c·x)/c at x",
                pure(slope_of_composite(exp, |u| c * u, x) / c),
            )
            .against(pure((c * x).exp()))
            .row(),
        );
    }
    // And the one f the power's rule leaves out, 1/t: its area from 1 to b is the
    // logarithm's own law.
    rows.push(
        Row::new("∫₁ᵇ dt/t, the logarithm", pure(ln_by_area(b)))
            .against(pure(b.ln()))
            .row(),
    );
    // The table's value only where it found one: no antiderivative is no value, not zero.
    if let Some(p) = kept(run).last() {
        rows.insert(
            1,
            Row::new("F(b) − F(0) by the table", pure(p[1]))
                .against(pure(law))
                .row(),
        );
    }
    rows
}

fn frames(run: &Run) -> (Frame, Frame) {
    let b = run.slider(UPPER_END).value();
    let xs = (-0.05 * b, 1.05 * b);
    let fs = sample(0., b, 40, |t| run.value_of(F_T, [0., t, 0.]));
    let ys = room(fs.iter().map(|p| p[1]).chain([0.]));
    let top = Frame::in_box([0.3, 0.06], [1.3, 0.4], xs, ys);
    let spread = family_gap(run);
    let ys = kept(run).iter().map(|p| p[1]);
    let (lo, hi) = room(ys.chain([0.]));
    let ys = (lo - 2. * spread, hi + 2. * spread);
    let low = Frame::in_box([0.3, 0.5], [1.3, 0.94], xs, ys);
    (top, low)
}

/// The gap between the members of the family F + C drawn.
fn family_gap(run: &Run) -> f64 {
    let (lo, hi) = room(kept(run).iter().map(|p| p[1]).chain([0.]));
    ((hi - lo) / 4.).max(0.2)
}

fn anti_draw(run: &Run, stage: &mut Stage) {
    let x = sweep_x(run);
    let (top, low) = frames(run);
    top.axes(stage);
    let fs = sample(top.x.0, top.x.1, 160, |t| run.value_of(F_T, [0., t, 0.]));
    top.curve(stage, &fs, 0.003, ink::VIOLET, 0.95);
    let fx = run.value_of(F_T, [0., x, 0.]);
    stage.disc(top.at([x, fx]), 0.01, ink::GOLD, 1., 0.6);
    low.axes(stage);
    // The family F + C, each the table's F shifted; the one through 0 at x = 0 is the area.
    let gap = family_gap(run);
    for k in -2..=2 {
        let c = f64::from(k) * gap;
        let pts: Vec<[f64; 2]> = kept(run).iter().map(|p| [p[0], p[1] + c]).collect();
        let (half, alpha) = if k == 0 { (0.003, 0.95) } else { (0.0015, 0.5) };
        low.curve(stage, &pts, half, ink::GREEN, alpha);
        // Every member's slope at x is f(x): a short tangent on each.
        let fxk = pts
            .iter()
            .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
            .map_or(0., |p| p[1]);
        let d = 0.06 * (low.x.1 - low.x.0);
        low.curve(
            stage,
            &[[x - d, fxk - fx * d], [x + d, fxk + fx * d]],
            0.002,
            ink::GOLD,
            0.85,
        );
    }
    // The area so far, measured by the definite integral, on the member through 0.
    let ax = run.value_of(AREA_FROM_0_TO_X, [x, 0., 0.]);
    stage.disc(low.at([x, ax]), 0.012, ink::GOLD, 1., 0.8);
    let p = low.at([x, ax]);
    stage.tag(
        [p[0] + 0.015, p[1] - 0.03],
        format!("area {}", crate::short(ax)),
        ink::GOLD,
        Anchor::Start,
    );
    let q = top.at([top.x.0, top.y.1]);
    stage.tag([q[0], q[1] + 0.02], "f(t)", ink::VIOLET, Anchor::Start);
    let q = low.at([low.x.0, low.y.1]);
    stage.tag([q[0], q[1] + 0.02], "F(x) + C", ink::GREEN, Anchor::Start);
}

/// The area the form measures against the table's F(x) − F(0).
fn anti_plot(run: &Run) -> Plot {
    let b = run.slider(UPPER_END).value();
    let measured = sample(0., b, 20, |x| run.value_of(AREA_FROM_0_TO_X, [x, 0., 0.]));
    let table: Vec<[f64; 2]> = kept(run).to_vec();
    Plot {
        x: Axis::new("x", 0., b),
        y: Axis::around(
            "area from 0 to x",
            measured.iter().chain(&table).map(|p| p[1]),
        ),
        series: vec![
            Series::measured("area", Trace::Dots, measured, ink::GOLD),
            Series::theory("F(x) − F(0)", Trace::Line, table),
        ],
    }
}

fn anti_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.slider(UPPER_END).value();
    let x = sweep_x(run);
    let (top, low) = frames(run);
    let on = |t: f64| top.at([t, run.value_of(F_T, [0., t, 0.])]);
    algebra::places(
        run,
        &[
            AREA_FROM_0_TO_X.at(low.at([x, run.value_of(AREA_FROM_0_TO_X, [x, 0., 0.])])),
            F_T.at(on(x)),
            TN.at(on(b * 0.9)),
            S_SIN_T.at(on(b * 0.3)),
            E_C_T.at(on(b * 0.6)),
            X.at(top.at([x, 0.])),
        ],
    )
}

pub static ANTIDERIVATIVES_SPEC: Spec = Spec {
    after: Some(anti_after),
    ..Spec::new(
        antiderivatives_form,
        anti_rows,
        anti_draw,
        anti_plot,
        anti_places,
    )
};

pub const ANTIDERIVATIVES: Lens = Lens {
    formula: Some("antiderivative"),
    params: ANTI_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Sweep again"),
    ..crate::math::spine::lens_of("antiderivatives", |_| {
        formed(&ANTIDERIVATIVES_SPEC, ANTI_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("antiderivatives");

/// The antiderivative's own law, as a law called: xⁿ⁺¹/(n + 1), whose slope is xⁿ (n ≠ −1,
/// x above 0 where n is not whole).
pub fn of_power(n: f64, x: f64) -> f64 {
    LAW.gives(crate::math::number::real_power(x, n + 1.) / (n + 1.))
}

/// The antiderivative's own law, as a law called: e^(c·x)/c, whose slope is e^(c·x) (c ≠ 0).
pub fn of_exp(c: f64, x: f64) -> f64 {
    LAW.gives(crate::math::functions::exp(c * x) / c)
}

/// The antiderivative's own law, as a law called: ln|x|, whose slope is 1/x (x ≠ 0), the
/// logarithm function's.
pub fn of_reciprocal(x: f64) -> f64 {
    LAW.gives(crate::math::functions::ln(crate::math::number::size(x)))
}

/// The antiderivative's own law, as a law called: −cos(c·x)/c, whose slope is sin(c·x)
/// (c ≠ 0).
pub fn of_sin(c: f64, x: f64) -> f64 {
    LAW.gives(-crate::math::trigonometry::cos(c * x) / c)
}

/// The antiderivative's own law, as a part of another lens's form: −cos(c·x)/c, whose slope
/// is sin(c·x) (c ≠ 0), the cosine the cosine's, marked there as this lens.
pub fn of_sin_in<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    c: crate::algebra::N<'b, crate::units::One>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("antiderivatives", "the sine's antiderivative", 0., || {
        -crate::math::trigonometry::cosine(b, c * x) / c
    })
}

/// [`of_sin_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    of_sin_in(&b, b.number(2.), b.number(0.5));
    b.finish()
}

/// The antiderivative's own law, as a law called: sin(c·x)/c, whose slope is cos(c·x)
/// (c ≠ 0).
pub fn of_cos(c: f64, x: f64) -> f64 {
    LAW.gives(crate::math::trigonometry::sin(c * x) / c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    use crate::algebra::Algebra;

    /// When the table finds no antiderivative, there is no "by the table" value: the row is
    /// left out, never shown as a measured zero (at n = 2, s = c = 0, b = 2 the area is 14/3).
    #[test]
    fn a_table_that_finds_nothing_shows_no_value() {
        let mut m = Algebra::new(&ANTIDERIVATIVES_SPEC, ANTI_PARAMS);
        m.set(&[2., 0., 0., 2.]);
        anti_after(&mut m.run);
        let present = m.run.log.get(2).map_or(0., |p| p[0]);
        // The table, as if it had no way: its log says not found and holds no points.
        m.run.log.truncate(2);
        m.run.log.push([present, 0.]);
        let rows = anti_rows(&m.run);
        assert!(
            rows.iter().all(|o| o.name() != "F(b) − F(0) by the table"),
            "{rows:?}"
        );
        let area = rows.iter().find(|o| o.name() == "area from 0 to b");
        assert!(area.is_some_and(|o| o.predicted().is_some_and(|p| (p - 14. / 3.).abs() < 1e-9)));
    }
}
