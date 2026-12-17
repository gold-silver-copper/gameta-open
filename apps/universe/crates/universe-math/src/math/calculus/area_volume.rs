use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::algebra::summed;
use crate::math::calculus::{area_under, by_antiderivative};
use crate::math::number::{formed, to_the_real, value_of, values_at};
use crate::math::pure;
use crate::math::trigonometry::disc_of;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

const LENGTH: Slider<Pure> = Slider::new(0, Range::new("length", 0.5, 2., 1.5).sym("b"));
const POWER: Slider<Pure> = Slider::new(1, Range::new("power", 0.3, 2., 0.8).sym("p"));
const DISCS: Slider<Pure> = Slider::new(2, Range::new("discs", 2., 40., 8.).whole().sym("n"));

pub(crate) const AV_PARAMS: &[Param] = &[LENGTH.param, POWER.param, DISCS.param];

const R_X: Letter<Pure> = Letter::new("r(x)");
const AREA_UNDER_R: Letter<Pure> = Letter::new("area under r");
const PI_R_X_2: Letter<Pure> = Letter::new("π·r(x)²");
const V: Letter<Pure> = Letter::new("V");
const N_DISCS: Letter<Pure> = Letter::new("n discs");
const B_OVER_N: Letter<Pure> = Letter::new("b/n");

/// Areas and volumes as a form: the region under r(x) = xᵖ from 0 to b, A = ∫ r dx, turned
/// about the x axis into a solid whose slice at x is a disc of area π·r(x)², V = ∫ π·r² dx;
/// and n thin discs, each as thick as b/n, cut at the middle of their slices.
pub fn area_volume_form() -> Form {
    let f = Build::<Pure>::new();
    let b = f.slider(LENGTH, Letter::new("b"));
    let p = f.slider(POWER, Letter::new("p"));
    let n = f.slider(DISCS, Letter::new("n"));
    f.name::<Pure>(f.axis::<Pure>(0), "x");
    let t = f.axis::<Pure>(1);
    let rt = f.named(to_the_real(&f, t, p), R_X);
    // Each slice a disc, the circle's own area.
    let disc = f.named(disc_of(&f, rt), PI_R_X_2);
    // The area and the slices added up, by the integral's own law (one part).
    let zero = f.number(0.);
    let area = f.named(area_under(&f, rt, t, zero, b), AREA_UNDER_R);
    let vol = f.named(area_under(&f, disc, t, zero, b), V);
    f.join(vol, area);
    // n discs at the middles x = (k − ½)·b/n, added by the sums' own law.
    let w = f.named(b / n, B_OVER_N);
    let xk = (f.index() - f.number(0.5)) * w;
    let rk = to_the_real(&f, xk, p);
    f.join(rk, rt);
    let slab = disc_of(&f, rk);
    f.join(slab, disc);
    f.named(summed(&f, n, slab * w), N_DISCS);
    f.root(vol);
    f.finish()
}

fn r_at(run: &Run, x: f64) -> f64 {
    run.form
        .named("r(x)")
        .map_or(0., |i| run.value_at(i, [0., x, 0.]))
}

/// Worked out apart: A = b^(p+1)/(p + 1), V = π·b^(2p+1)/(2p + 1).
pub(crate) fn av_law(b: f64, p: f64) -> (f64, f64) {
    (
        b.powf(p + 1.) / (p + 1.),
        PI * b.powf(2. * p + 1.) / (2. * p + 1.),
    )
}

fn av_rows(run: &Run) -> Vec<Observable> {
    let (b, p) = (run.slider(LENGTH).value(), run.slider(POWER).value());
    let (a, v) = av_law(b, p);
    let discs = run.get("n discs");
    vec![
        Row::new("area under r", run.q(AREA_UNDER_R))
            .against(pure(a))
            .row(),
        Row::new("volume turned", run.q(V)).against(pure(v)).row(),
        Row::new("n discs", pure(discs))
            .against(pure({
                // The discs added apart: π·((k − ½)·b/n)^(2p)·b/n, k = 1 … n.
                let n = run.slider(DISCS).value().round().max(1.);
                let w = b / n;
                (1..=n as usize)
                    .map(|k| PI * ((k as f64 - 0.5) * w).powf(2. * p) * w)
                    .sum::<f64>()
            }))
            .row(),
        // The area by the fundamental theorem's own code: F(b) − F(0), F = x^(p+1)/(p + 1).
        match by_antiderivative(|x| r_at(run, x), |x| x.powf(p + 1.) / (p + 1.), 0., b) {
            Some(found) => Row::new("area under r, by the fundamental theorem", pure(found))
                .against(pure(a))
                .checks("fundamental-theorem")
                .row(),
            None => Row::new("area under r, by the fundamental theorem", pure(0.))
                .against(pure(a))
                .checks("fundamental-theorem")
                .row()
                .found_none(),
        },
        Row::new("the discs miss by", pure(discs - run.get("V"))).row(),
    ]
}

/// The window: the solid's side view, its slant drawn as an ellipse a third as wide.
fn frame(run: &Run) -> Frame {
    let b = run.slider(LENGTH).value();
    let r = r_at(run, b).max(0.2);
    let (x, y) = ((-0.2 * r, b + 0.4 * r), (-1.15 * r, 1.15 * r));
    // Equal scales across and up, centred in the usual box.
    let (w, h) = (x.1 - x.0, y.1 - y.0);
    let k = (1.0 / w).min(0.78 / h) as f32;
    let (sw, sh) = (k * w as f32 / 2., k * h as f32 / 2.);
    Frame::in_box([0.8 - sw, 0.49 - sh], [0.8 + sw, 0.49 + sh], x, y)
}

/// An ellipse about (x, 0): half-width `rx`, half-height `ry`, in the window's units.
fn ellipse(fr: &Frame, x: f64, rx: f64, ry: f64) -> Vec<[f32; 2]> {
    (0..=40)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 40.;
            fr.at([x + rx * a.cos(), ry * a.sin()])
        })
        .collect()
}

fn av_draw(run: &Run, stage: &mut Stage) {
    let b = run.slider(LENGTH).value();
    let n = run.slider(DISCS).value().round().max(1.) as usize;
    let fr = frame(run);
    let w = b / n as f64;
    // Each disc: its two faces (slanted) and its rim.
    for k in 0..n {
        let x0 = k as f64 * w;
        let r = r_at(run, x0 + w / 2.);
        let c = if k % 2 == 0 { ink::COOL } else { ink::VIOLET };
        stage.rect(fr.at([x0, r]), fr.at([x0 + w, -r]), 0.0015, c, 0.18, 0.);
        stage.path(&ellipse(&fr, x0 + w, 0.3 * r, r), 0.0015, c, 0.7, 0.1);
        stage.path(&ellipse(&fr, x0, 0.3 * r, r), 0.0015, c, 0.4, 0.);
    }
    // The curve and its mirror: the solid's outline.
    let up = sample(0., b, 120, |x| r_at(run, x));
    let down: Vec<[f64; 2]> = up.iter().map(|q| [q[0], -q[1]]).collect();
    fr.curve(stage, &up, 0.003, ink::GOLD, 0.95);
    fr.curve(stage, &down, 0.002, ink::GOLD, 0.5);
    stage.path(
        &ellipse(&fr, b, 0.3 * r_at(run, b), r_at(run, b)),
        0.0025,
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
    stage.tag(
        [fr.min[0], fr.max[1] + 0.05],
        format!("{n} discs, each {} thick", crate::short(w)),
        ink::INK,
        Anchor::Start,
    );
}

/// The discs' volume as n grows, against V.
fn av_plot(run: &Run) -> Plot {
    let (b, p) = (run.slider(LENGTH).value(), run.slider(POWER).value());
    let (_, v) = av_law(b, p);
    let pts: Vec<[f64; 2]> = (1..=40)
        .map(|n| {
            let v = values_at(run, &[b, p, f64::from(n)]);
            [f64::from(n), value_of(run, &v, "n discs")]
        })
        .collect();
    Plot {
        x: Axis::new("discs", 1., 40.),
        y: Axis::around("volume", pts.iter().map(|q| q[1]).chain([v])),
        series: vec![
            Series::measured("n discs", Trace::Dots, pts, ink::COOL),
            Series::theory("π·b^(2p+1)/(2p + 1)", Trace::Level, vec![[1., v]]),
        ],
    }
}

fn av_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let b = run.slider(LENGTH).value();
    let fr = frame(run);
    let n = run.slider(DISCS).value().max(1.);
    algebra::places(
        run,
        &[
            R_X.at(fr.at([b * 0.6, r_at(run, b * 0.6)])),
            AREA_UNDER_R.at(fr.at([b * 0.5, r_at(run, b * 0.5) * 0.5])),
            PI_R_X_2.at(fr.at([b, 0.])),
            V.at(fr.at([b * 0.75, -r_at(run, b * 0.75) * 0.5])),
            N_DISCS.at(fr.at([b / n * 0.5, 0.])),
            B_OVER_N.at(fr.at([b / n, -r_at(run, b / n)])),
        ],
    )
}

pub static AREA_VOLUME_SPEC: Spec =
    Spec::new(area_volume_form, av_rows, av_draw, av_plot, av_places);

pub const AREA_VOLUME: Lens = Lens {
    formula: Some("disk-method"),
    params: AV_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("area-volume", |_| formed(&AREA_VOLUME_SPEC, AV_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("area-volume");

/// A volume by its slices, as a law called: ∫ₐᵇ A(x) dx of the area `area` of the slice at
/// x, added up by the integral's own law.
pub fn volume_by_slices(area: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    LAW.gives(crate::math::calculus::area_of(area, a, b, 2000))
}

/// A volume by its slices in `steps` pieces, as a law called: ∫ₐᵇ A(x) dx of the area `area`
/// of the slice at x, added up by the integral's own law.
pub fn volume_of(area: impl Fn(f64) -> f64, a: f64, b: f64, steps: usize) -> f64 {
    LAW.gives(crate::math::calculus::area_of(area, a, b, steps))
}
