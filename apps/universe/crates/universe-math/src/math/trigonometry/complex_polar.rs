use super::{
    Frame, complex_times, cos_of_difference, cosine, from_polar_in, hypotenuse, path_of, pure,
    sine, sine_of_sum,
};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::number::{clock, formed, steps, to_the, to_the_real};
use crate::math::vector_calculus::marked_as_one;
use crate::units::count::Steps;
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

const LENGTH: Slider<Pure> = Slider::new(0, Range::new("length", 0.7, 1.2, 1.06).sym("r"));
const ANGLE: Slider<Radian> = Slider::new(1, Range::new("angle of z", 0.1, PI, 0.5).sym("θ"));
const HIGHEST: Slider<Steps> =
    Slider::new(2, Range::new("highest power", 1., 12., 9.).whole().sym("n"));

pub(crate) const CPOLAR_PARAMS: &[Param] = &[LENGTH.param, ANGLE.param, HIGHEST.param];

const R: Letter<Pure> = Letter::new("r");
const THETA: Letter<Radian> = Letter::new("θ");
const N: Letter<Steps> = Letter::new("n");
const RE: Letter<Pure> = Letter::new("re zⁿ");
const IM: Letter<Pure> = Letter::new("im zⁿ");
const SIZE: Letter<Pure> = Letter::new("|zⁿ|");
const RN: Letter<Pure> = Letter::new("rⁿ");
const BEFORE: Letter<Radian> = Letter::new("(n − 1)θ");

/// z = r(cos θ + i sin θ) in its polar form (polar coordinates' own law), and its powers by
/// de Moivre: zⁿ = rⁿ(cos nθ + i sin nθ): each multiplication by z stretches by r (the lengths
/// multiply, rⁿ the power's) and turns by θ (the angles add: nθ = (n − 1)θ + θ by the
/// identities' sum formulas), n going up a step at a time.
pub fn cpolar_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(LENGTH, R);
    let th = b.slider(ANGLE, THETA);
    let n = b.constant_as(0., N);
    let [zx, zy] = from_polar_in(&b, r, th).xs;
    b.name::<Pure>(zx, "re z");
    b.name::<Pure>(zy, "im z");
    let rn = b.named(to_the(&b, r, n), RN);
    let before = b.named((n - b.number(1.)) * th, BEFORE);
    b.hush(before);
    let (sa, ca) = (sine(&b, before), cosine(&b, before));
    let (st, ct) = (sine(&b, th), cosine(&b, th));
    b.join(st, sa);
    b.join(ct, ca);
    for x in [sa, ca, st, ct] {
        b.hush(x);
    }
    let sn = sine_of_sum(&b, [sa, ca], [st, ct]);
    let cn = cos_of_difference(&b, [sa, ca], [-st, ct]);
    b.join(cn, sn);
    b.named(rn * cn, RE);
    b.named(rn * sn, IM);
    let size = b.named(rn * hypotenuse(&b, cn, sn), SIZE);
    b.hush(size);
    b.root(size);
    b.finish()
}

/// De Moivre's law, as a part of another lens's form: the `n`-th power of the number at
/// distance `r` and angle `theta`, rⁿ(cos nθ + i sin nθ) (the power's, the cosine's and the
/// sine's own laws), marked there as this lens (both parts taken away together).
pub fn power_in_polar<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    r: crate::algebra::N<'b, crate::units::One>,
    theta: crate::algebra::N<'b, crate::units::One>,
    n: crate::algebra::N<'b, crate::units::One>,
) -> [crate::algebra::N<'b, crate::units::One>; 2] {
    b.entry("complex-polar", || {
        let rn = to_the_real(b, r, n);
        let a = n * theta;
        let (re, im) = (rn * cosine(b, a), rn * sine(b, a));
        marked_as_one(b, &[re, im], "the power by de Moivre", "complex-polar");
        [re, im]
    })
}

/// [`power_in_polar`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    power_in_polar(&b, b.number(1.1), b.number(0.5), b.number(3.));
    b.finish()
}

/// zⁿ found apart: z multiplied by itself n times, (a + b·i)(c + d·i) = (ac − bd) + (ad + bc)·i.
fn by_products(r: f64, th: f64, n: f64) -> [f64; 2] {
    let z = [r * th.cos(), r * th.sin()];
    let mut p = [1., 0.];
    for _ in 0..(n.round().max(0.) as usize) {
        p = [p[0] * z[0] - p[1] * z[1], p[0] * z[1] + p[1] * z[0]];
    }
    p
}

fn cpolar_rows(run: &Run) -> Vec<Observable> {
    let (r, th, n) = (run.slider(LENGTH), run.slider(ANGLE), run.q(N));
    let p = by_products(r.value(), th.value(), n.value());
    // zⁿ by multiplying: the form's z times itself n times, the complex product's own law,
    // against de Moivre worked out apart.
    let z = [run.get("re z"), run.get("im z")];
    // From 1 = 1·1, then times z n times.
    let times = (0..(n.value().round().max(0.) as usize))
        .fold(complex_times([1., 0.], [1., 0.]), |p, _| {
            complex_times(p, z)
        });
    let rn = r.value().powf(n.value().round());
    vec![
        Row::new("re zⁿ, z times itself n times", pure(times[0]))
            .against(pure(rn * (n.value().round() * th.value()).cos()))
            .row(),
        Row::new("|zⁿ|", run.q(SIZE))
            .against(pure(p[0].hypot(p[1])))
            .row(),
        Row::new("re zⁿ", run.q(RE)).against(pure(p[0])).row(),
        Row::new("im zⁿ", run.q(IM)).against(pure(p[1])).row(),
        Row::new("n", n).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.06], [1.3, 0.94]);

fn frame() -> Frame {
    Frame::fit(&[[-2.2, -2.2], [2.2, 2.2]], BOX)
}

fn cpolar_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    fr.axes(stage, [2.1, 2.1], 0.0018, ink::MUTED, 0.8);
    stage.ring(o, fr.len(1.), 0.0015, ink::WALL, 0.9, 0.);
    // Every power so far, as the form gave it at each step.
    let pts = path_of(run, RE, IM);
    let line: Vec<[f32; 2]> = pts.iter().map(|p| fr.at(*p)).collect();
    stage.path(&line, 0.002, ink::VIOLET, 0.6, 0.);
    let last = line.len().saturating_sub(1);
    for (k, p) in line.iter().enumerate() {
        let now = k == last;
        stage.line(o, *p, 0.0015, ink::VIOLET, if now { 0.9 } else { 0.25 }, 0.);
        stage.disc(
            *p,
            if now { 0.013 } else { 0.008 },
            if now { ink::GOLD } else { ink::VIOLET },
            1.,
            0.6,
        );
        if !now {
            continue;
        }
        let away = 0.045;
        let d = ((p[0] - o[0]).hypot(p[1] - o[1])).max(1e-6);
        stage.tag(
            [
                p[0] + (p[0] - o[0]) / d * away,
                p[1] + (p[1] - o[1]) / d * away,
            ],
            format!(
                "z{}",
                algebra::superscript(run.get("n").round().max(0.) as i32)
            ),
            ink::GOLD,
            Anchor::Middle,
        );
    }
}

fn cpolar_plot(run: &Run) -> Plot {
    let (r, most) = (run.slider(LENGTH).value(), run.slider(HIGHEST).value());
    let law = crate::curve(0., most, 60, |n| r.powf(n));
    Plot {
        x: Axis::new("power n", 0., most + 0.5),
        y: Axis::fit("|zⁿ|", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("rⁿ", Trace::Line, law),
            Series::measured("|zⁿ|", Trace::Dots, steps(run), ink::GOLD),
        ],
    }
}

fn cpolar_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (re, im) = (run.get("re zⁿ"), run.get("im zⁿ"));
    let (zr, zi) = (run.get("re z"), run.get("im z"));
    let th = run.slider(ANGLE).value();
    algebra::places(
        run,
        &[
            R.at(fr.at([zr / 2., zi / 2.])),
            THETA.at(fr.at([0.3 * (th / 2.).cos(), 0.3 * (th / 2.).sin()])),
            RN.at(fr.at([re / 2., im / 2.])),
            RE.at(fr.at([re, 0.])),
            IM.at(fr.at([0., im])),
        ],
    )
}

pub static COMPLEX_POLAR_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(HIGHEST).value())),
    ..Spec::new(
        cpolar_form,
        cpolar_rows,
        cpolar_draw,
        cpolar_plot,
        cpolar_places,
    )
};

pub const COMPLEX_POLAR: Lens = Lens {
    formula: Some("de-moivre"),
    params: CPOLAR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Multiply again"),
    ..crate::math::spine::lens_of("complex-polar", |_| {
        formed(&COMPLEX_POLAR_SPEC, CPOLAR_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("complex-polar");

/// The polar form, as a law called: [r, θ] of z = [re, im], its size and its angle.
pub fn polar_parts(z: [f64; 2]) -> [f64; 2] {
    use crate::math::trigonometry::{angle, long_side};
    LAW.gives([long_side(z[0], z[1]), angle(z[1], z[0])])
}

/// De Moivre's law, as a law called: zⁿ = rⁿ·(cos nθ + i·sin nθ) of z = [re, im].
pub fn complex_power(z: [f64; 2], n: i32) -> [f64; 2] {
    use crate::math::trigonometry::{angle, cos, long_side, sin};
    let (r, th) = (long_side(z[0], z[1]), angle(z[1], z[0]));
    let rn = crate::math::number::real_power(r, f64::from(n));
    let a = f64::from(n) * th;
    LAW.gives([rn * cos(a), rn * sin(a)])
}
