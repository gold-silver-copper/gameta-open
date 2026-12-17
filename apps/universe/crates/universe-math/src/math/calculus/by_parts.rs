use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::calculus::{area_under, of_sin_in};
use crate::math::number::{formed, value_of, values_at};
use crate::math::pure;
use crate::math::trigonometry::sine;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

const UPPER_END: Slider<Pure> = Slider::new(
    0,
    Range::new("upper end, share of the half turn", 0.2, 1., 0.8).sym("s"),
);
const FREQUENCY: Slider<Pure> = Slider::new(1, Range::new("frequency", 0.5, 2., 1.).sym("k"));

pub(crate) const PARTS_PARAMS: &[Param] = &[UPPER_END.param, FREQUENCY.param];

const INTU_DV: Letter<Pure> = Letter::new("∫u dv");
const INTV_DU: Letter<Pure> = Letter::new("∫v du");
const V: Letter<Pure> = Letter::new("v");
const U_B_V_B: Letter<Pure> = Letter::new("u(b)·v(b)");
const UV_MINUS_INTV_DU: Letter<Pure> = Letter::new("uv − ∫v du");
const B: Letter<Pure> = Letter::new("b");

/// Integration by parts as a form: u = t and v = −cos(k·t)/k, so dv = sin(k·t) dt; the area
/// ∫ u dv from 0 to b (b = s·π/k) is the rectangle u(b)·v(b) − u(0)·v(0) less ∫ v du. Drawn in
/// the (v, u) plane: under the path the first area, beside it the second, together the
/// rectangles' difference.
pub fn by_parts_form() -> Form {
    let f = Build::<Pure>::new();
    let s = f.slider(UPPER_END, Letter::new("s"));
    let k = f.slider(FREQUENCY, Letter::new("k"));
    let b = f.named(s * f.number(PI) / k, B);
    let t = f.name::<Pure>(f.axis::<Pure>(1), "t");
    // u = t, dv/dt = sin(kt) (the sine's), du/dt = 1.
    let dv = f.name::<Pure>(sine(&f, k * t), "dv/dt");
    let u_dv = f.name::<Pure>(t * dv, "u·dv/dt");
    let zero = f.number(0.);
    let left = f.named(area_under(&f, u_dv, t, zero, b), INTU_DV);
    // v = −cos(kt)/k, the antiderivatives' own law for sin(kt).
    let v = f.named(of_sin_in(&f, k, t), V);
    let right = f.named(area_under(&f, v, t, zero, b), INTV_DU);
    // u·v at the ends: at t = b, and at 0 (u = 0 there).
    let vb = of_sin_in(&f, k, b);
    f.join(vb, v);
    let uvb = f.named(b * vb, U_B_V_B);
    f.named(uvb - right, UV_MINUS_INTV_DU);
    f.root(left);
    f.finish()
}

/// Worked out apart: ∫₀ᵇ t·sin(kt) dt = (sin kb − kb·cos kb)/k².
pub(crate) fn parts_law(b: f64, k: f64) -> f64 {
    ((k * b).sin() - k * b * (k * b).cos()) / (k * k)
}

fn parts_rows(run: &Run) -> Vec<Observable> {
    let (k, b) = (run.slider(FREQUENCY).value(), run.get("b"));
    let law = parts_law(b, k);
    vec![
        Row::new("∫u dv", run.q(INTU_DV)).against(pure(law)).row(),
        Row::new("uv − ∫v du", run.q(UV_MINUS_INTV_DU))
            .against(pure(law))
            .row(),
        Row::new("∫v du", run.q(INTV_DU)).row(),
        Row::new("u(b)·v(b)", run.q(U_B_V_B)).row(),
    ]
}

/// v runs from −1/k to the end's v; u from 0 to b.
fn frame(run: &Run) -> Frame {
    let (k, b) = (run.slider(FREQUENCY).value(), run.get("b"));
    let v_end = run.value_of(V, [0., b, 0.]);
    let x = (-1.15 / k, (v_end.max(0.) + 0.15 / k).max(0.2 / k));
    let y = (-0.1 * b, 1.1 * b);
    let (w, h) = (x.1 - x.0, y.1 - y.0);
    let scale = (1.1 / w).min(0.8 / h) as f32;
    let (sw, sh) = (scale * w as f32 / 2., scale * h as f32 / 2.);
    Frame::in_box([0.8 - sw, 0.5 - sh], [0.8 + sw, 0.5 + sh], x, y)
}

fn parts_draw(run: &Run, stage: &mut Stage) {
    let b = run.get("b");
    let fr = frame(run);
    // The path (v(t), u(t)): ∫u dv is the area between it and the line u = 0 (upright strips),
    // ∫v du the area between it and the line v = 0 (level strips), each counted less where v is
    // below 0.
    let n = 60;
    for j in 0..n {
        let t = b * (f64::from(j) + 0.5) / f64::from(n);
        let (v, u) = (run.value_of(V, [0., t, 0.]), t);
        stage.line(fr.at([v, 0.]), fr.at([v, u]), 0.003, ink::GREEN, 0.35, 0.);
        stage.line(fr.at([0., u]), fr.at([v, u]), 0.003, ink::COOL, 0.35, 0.);
    }
    let path: Vec<[f64; 2]> = sample(0., b, 120, |t| run.value_of(V, [0., t, 0.]))
        .into_iter()
        .map(|p| [p[1], p[0]])
        .collect();
    fr.curve(stage, &path, 0.0035, ink::VIOLET, 0.95);
    let vb = run.value_of(V, [0., b, 0.]);
    // The rectangle u(b)·v(b) − u(0)·v(0) (u(0) = 0) the two areas add up to.
    stage.path(
        &[
            fr.at([0., 0.]),
            fr.at([0., b]),
            fr.at([vb, b]),
            fr.at([vb, 0.]),
            fr.at([0., 0.]),
        ],
        0.002,
        ink::GOLD,
        0.9,
        0.2,
    );
    stage.line(
        fr.at([fr.x.0, 0.]),
        fr.at([fr.x.1, 0.]),
        0.0015,
        ink::MUTED,
        0.9,
        0.,
    );
    stage.line(
        fr.at([0., fr.y.0]),
        fr.at([0., fr.y.1]),
        0.0015,
        ink::DIM,
        0.9,
        0.,
    );
    let v0 = run.value_of(V, [0., 0., 0.]);
    let p = fr.at([(v0 + vb) / 2., b * 0.25]);
    stage.tag(
        p,
        format!("∫u dv = {}", crate::short(run.get("∫u dv"))),
        ink::GREEN,
        Anchor::Middle,
    );
    let q = fr.at([0., b * 0.85]);
    stage.tag(
        [q[0] - 0.01, q[1]],
        format!("∫v du = {}", crate::short(run.get("∫v du"))),
        ink::COOL,
        Anchor::End,
    );
    let o = fr.at([fr.x.1, 0.]);
    stage.tag([o[0] + 0.01, o[1]], "v", ink::MUTED, Anchor::Start);
    let o = fr.at([0., fr.y.1]);
    stage.tag([o[0], o[1] - 0.02], "u", ink::MUTED, Anchor::Middle);
}

/// Both readings of the area for each upper end, against the closed form.
fn parts_plot(run: &Run) -> Plot {
    let k = run.slider(FREQUENCY).value();
    let ends = |name: &'static str| -> Vec<[f64; 2]> {
        (1..=12)
            .map(|j| {
                let s = f64::from(j) / 12.;
                let v = values_at(run, &[s.max(0.2), k]);
                [value_of(run, &v, "b"), value_of(run, &v, name)]
            })
            .collect()
    };
    let b_max = PI / k;
    let law = sample(0., b_max, 80, |b| parts_law(b, k));
    Plot {
        x: Axis::new("upper end b", 0., b_max),
        y: Axis::around("area", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("∫u dv", Trace::Dots, ends("∫u dv"), ink::GREEN),
            Series::measured("uv − ∫v du", Trace::Dots, ends("uv − ∫v du"), ink::COOL),
            Series::theory("(sin kb − kb·cos kb)/k²", Trace::Line, law),
        ],
    }
}

fn parts_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.get("b");
    let fr = frame(run);
    let v0 = run.value_of(V, [0., 0., 0.]);
    let vb = run.value_of(V, [0., b, 0.]);
    let tm = b * 0.6;
    algebra::places(
        run,
        &[
            INTU_DV.at(fr.at([(v0 + vb) / 2., b * 0.15])),
            INTV_DU.at(fr.at([vb / 2., b * 0.7])),
            V.at(fr.at([run.value_of(V, [0., tm, 0.]), tm])),
            U_B_V_B.at(fr.at([vb, b])),
            UV_MINUS_INTV_DU.at(fr.at([(v0 + vb) / 2., b])),
            B.at(fr.at([0., b])),
        ],
    )
}

pub static BY_PARTS_SPEC: Spec = Spec::new(
    by_parts_form,
    parts_rows,
    parts_draw,
    parts_plot,
    parts_places,
);

pub const BY_PARTS: Lens = Lens {
    formula: Some("integration-by-parts"),
    params: PARTS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("by-parts", |_| formed(&BY_PARTS_SPEC, PARTS_PARAMS))
};
