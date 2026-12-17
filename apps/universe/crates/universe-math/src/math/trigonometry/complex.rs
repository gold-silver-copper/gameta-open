use super::{Frame, distance_of};
use crate::algebra::{self, Build, Complex, Form, Letter, Run, Spec};
use crate::math::algebra::discriminant;
use crate::math::number::{formed, less_than, size_of, square_root};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const SQUARED: Slider<Pure> =
    Slider::new(0, Range::new("coefficient of z²", 0.25, 2., 1.).sym("a"));
const LINEAR: Slider<Pure> = Slider::new(1, Range::new("coefficient of z", -3., 3., 1.).sym("b"));
const CONSTANT: Slider<Pure> = Slider::new(2, Range::new("constant term", -2., 5., 2.5).sym("c"));

pub(crate) const CPX_PARAMS: &[Param] = &[SQUARED.param, LINEAR.param, CONSTANT.param];

const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const C: Letter<Pure> = Letter::new("c");
const C_NOW: Letter<Pure> = Letter::new("c now");
const DISCRIMINANT: Letter<Pure> = Letter::new("b² − 4ac");
const PUT_BACK: Letter<Pure> = Letter::new("a·z₁² + b·z₁");
const PRODUCT: Letter<Pure> = Letter::new("z₁·z₂");
const SUM: Letter<Pure> = Letter::new("z₁ + z₂");
const SIZE: Letter<Pure> = Letter::new("|z₁|");
const H: Letter<Pure> = Letter::new("h");
const K: Letter<Pure> = Letter::new("k");
const II: Letter<Pure> = Letter::new("k²·i²");

/// The quadratic a·z² + b·z + c = 0 when its parabola misses zero: the roots leave the line
/// for the plane. z = h ± k·i with h = −b/(2a) and k = √|b² − 4ac|/(2a) when b² − 4ac < 0
/// (on the line, h ± k, when not). Each root put back with the product of complex numbers,
/// (h + k·i)² = h² + 2hk·i + k²·i², i² = −1, leaves −c; the roots' product is c/a and their
/// sum −b/a; the distance of a root from 0, √(h² + k²), by the polar reading.
pub fn complex_form() -> Form {
    let b = Build::<Pure>::new();
    let ca = b.slider(SQUARED, A);
    let cb = b.slider(LINEAR, B);
    let given = b.slider(CONSTANT, C);
    let two = b.number(2.);
    let four = b.number(4.);
    // The constant term rises in over the first seconds from where both roots are on the
    // line two below the vertex: they slide together, meet, and leave the line.
    let from = cb * cb / (four * ca) - two;
    let share = b.constant::<Pure>(0., "share risen");
    b.hush(share);
    let cc = b.named(from + (given - from) * share, C_NOW);
    b.hush(cc);
    let two_a = two * ca;
    let h = b.named(-cb / two_a, H);
    let d = b.named(discriminant(&b, ca, cb, cc), DISCRIMINANT);
    // Below zero, and how far: order's own law (one part); the root of that, the root's.
    let below = less_than(&b, d, b.zero());
    let far = size_of(&b, d);
    b.join(far, below);
    let k = b.named(square_root(&b, far) / two_a, K);
    let one = b.number(1.);
    let re = b.name::<Pure>(h + (one - below) * k, "re z₁");
    let im = b.name::<Pure>(below * k, "im z₁");
    b.hush(re);
    b.hush(im);
    let z1 = Complex::new(re, im);
    let z2 = Complex::new(h - (one - below) * k, -im);
    // z₁² by the product of complex numbers, the i² of its real part marked.
    let ii = b.named(z1.im * z1.im, II);
    b.mark(ii, "i² = −1", 0., None);
    let sq = Complex::new(z1.re * z1.re - ii, two * z1.re * z1.im);
    let put = sq.scale(ca) + z1.scale(cb);
    b.named(put.re, PUT_BACK);
    b.hush(put.im);
    let prod = Complex::new(z1.re * z2.re - z1.im * z2.im, z1.re * z2.im + z1.im * z2.re);
    b.named(prod.re, PRODUCT);
    let sum = z1 + z2;
    b.named(sum.re, SUM);
    b.hush(sum.re);
    // The distance from 0, read in polar.
    b.named(distance_of(&b, z1.re, z1.im), SIZE);
    b.root(re);
    b.finish()
}

/// Seconds the constant term takes to rise in.
const RISE: f64 = 4.;

fn cpx_rows(run: &Run) -> Vec<Observable> {
    let (a, b, c) = (run.slider(SQUARED), run.slider(LINEAR), run.q(C_NOW));
    let mut rows = vec![
        Row::new("a·z₁² + b·z₁", run.q(PUT_BACK)).against(-c).row(),
        Row::new("z₁·z₂", run.q(PRODUCT))
            .against((c / a).to())
            .row(),
        Row::new("z₁ + z₂", run.q(SUM)).against((-b / a).to()).row(),
    ];
    if (b * b).value() < (a * c).value() * 4. {
        rows.push(
            Row::new("|z₁|", run.q(SIZE))
                .against((c / a).sqrt().to())
                .row(),
        );
    }
    rows.push(Row::new("b² − 4ac", run.q(DISCRIMINANT)).row());
    rows
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.06], [1.25, 0.94]);

fn frame() -> Frame {
    Frame::fit(&[[-3.2, -2.6], [3.2, 2.6]], BOX)
}

fn cpx_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let (a, b, c) = (
        run.slider(SQUARED).value(),
        run.slider(LINEAR).value(),
        run.get("c now"),
    );
    // The real line and the imaginary line, a tick at each whole number.
    fr.axes(stage, [4., 3.5], 0.002, ink::MUTED, 0.9);
    for k in -4i32..=4 {
        let x = f64::from(k);
        stage.line(
            fr.at([x, -0.06]),
            fr.at([x, 0.06]),
            0.0015,
            ink::MUTED,
            0.9,
            0.,
        );
        if k != 0 && k.abs() <= 3 {
            stage.line(
                fr.at([-0.06, x]),
                fr.at([0.06, x]),
                0.0015,
                ink::MUTED,
                0.9,
                0.,
            );
        }
    }
    stage.tag(fr.at([3.9, -0.3]), "re", ink::MUTED, Anchor::End);
    stage.tag(fr.at([0.15, 3.3]), "im", ink::MUTED, Anchor::Start);
    // The parabola over the real line, faint: where it misses zero the roots leave the line.
    let pts: Vec<[f64; 2]> = (0..=160)
        .map(|i| {
            let x = -4. + 8. * f64::from(i) / 160.;
            [x, a * x * x + b * x + c]
        })
        .collect();
    for piece in crate::kit::clipped(&pts, -3.5, 3.5) {
        let line: Vec<[f32; 2]> = piece.iter().map(|p| fr.at(*p)).collect();
        stage.path(&line, 0.0022, ink::VIOLET, 0.45, 0.);
    }
    let (h, re, im, size) = (
        run.get("h"),
        run.get("re z₁"),
        run.get("im z₁"),
        run.get("|z₁|"),
    );
    // The circle every root of this size lies on.
    if size.is_finite() && size > 0. {
        stage.ring(fr.at([0., 0.]), fr.len(size), 0.0015, ink::COOL, 0.5, 0.);
    }
    stage.line(
        fr.at([h, -3.5]),
        fr.at([h, 3.5]),
        0.0015,
        ink::GOLD,
        0.35,
        0.,
    );
    let z2 = [2. * h - re, -im];
    for (z, name) in [([re, im], "z₁"), (z2, "z₂")] {
        let p = fr.at(z);
        stage.line(fr.at([0., 0.]), p, 0.002, ink::GOLD, 0.6, 0.);
        stage.disc(p, 0.013, ink::GOLD, 1., 0.9);
        let sign = if z[1] < 0. { "−" } else { "+" };
        stage.tag(
            [p[0] + 0.02, p[1] - 0.02],
            format!(
                "{name} = {} {sign} {}·i",
                crate::short(z[0]),
                crate::short(z[1].abs())
            ),
            ink::INK,
            Anchor::Start,
        );
    }
}

fn cpx_plot(run: &Run) -> Plot {
    let (a, b) = (run.slider(SQUARED).value(), run.slider(LINEAR).value());
    let c = run.get("c now");
    // The roots as the constant term moves: the imaginary part of z₁.
    let law = crate::curve(-2., 5., 140, |cc| {
        let d = b * b - 4. * a * cc;
        if d < 0. { (-d).sqrt() / (2. * a) } else { 0. }
    });
    Plot {
        x: Axis::new("constant term c", -2., 5.),
        y: Axis::fit("im z₁", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("√(4ac − b²)/(2a)", Trace::Line, law),
            Series::measured("im z₁", Trace::Dots, vec![[c, run.get("im z₁")]], ink::GOLD),
        ],
    }
}

fn cpx_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (h, re, im) = (run.get("h"), run.get("re z₁"), run.get("im z₁"));
    algebra::places(
        run,
        &[
            H.at(fr.at([h, 0.])),
            K.at(fr.at([h, im / 2.])),
            DISCRIMINANT.at(fr.at([h, -0.4])),
            II.at(fr.at([re, im])),
            PUT_BACK.at(fr.at([re + 0.3, im + 0.3])),
            PRODUCT.at(fr.at([2. * h - re, -im])),
            SUM.at(fr.at([2. * h, 0.])),
            SIZE.at(fr.at([re / 2., im / 2.])),
        ],
    )
}

pub static COMPLEX_SPEC: Spec = Spec {
    after: Some(|run| run.set_const("share risen", (run.t() / RISE).clamp(0., 1.))),
    ..Spec::new(complex_form, cpx_rows, cpx_draw, cpx_plot, cpx_places)
};

pub const COMPLEX: Lens = Lens {
    params: CPX_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("complex", |_| formed(&COMPLEX_SPEC, CPX_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("complex");

/// A complex number's size squared, as a law called: |z|² = re² + im².
pub fn size_squared(re: f64, im: f64) -> f64 {
    use crate::math::number::power_of;
    LAW.gives(power_of(re, 2) + power_of(im, 2))
}

/// A complex number's size squared, as a part of another lens's form: |z|² = re² + im², each
/// square by the power's own law, marked there as this lens.
pub fn squared_size<'b, T, D>(
    b: &'b crate::algebra::Build<T>,
    re: crate::algebra::N<'b, D>,
    im: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, <D as crate::units::Times<D>>::Out>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<D>,
{
    use crate::math::number::squared;
    b.part("complex", "its size squared", 0., || {
        squared(b, re) + squared(b, im)
    })
}

/// [`squared_size`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    squared_size(&b, b.number(3.), b.number(4.));
    b.finish()
}
