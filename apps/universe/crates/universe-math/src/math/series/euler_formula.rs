use super::{by_n, march, taylor_sum};
use crate::algebra::{self, Build, Complex, Form, Letter, Run, Spec};
use crate::math::algebra::{factorial, summed};
use crate::math::number::{formed, whole};
use crate::math::trigonometry::{Frame, power_in_polar};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{counted, pure};
use crate::units::count::Steps;
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{FRAC_PI_2, TAU};

const ANGLE: Slider<Radian> = Slider::new(
    0,
    Range::new("angle round the circle", 0.2, TAU, 2.).sym("θ"),
);

const THETA: Letter<Radian> = Letter::new("θ");
const N: Letter<Steps> = Letter::new("n");

pub(crate) const EULER_PARAMS: &[Param] = &[ANGLE.param];

const RE_Z_N: Letter<Pure> = Letter::new("re z(n)");
const IM_Z_N: Letter<Pure> = Letter::new("im z(n)");
const Z_N: Letter<Pure> = Letter::new("|z(n)|");
const ANGLE_OF_Z_N: Letter<Pure> = Letter::new("angle of z(n)");

/// The highest power the sums reach.
const MOST: usize = 30;

/// The exponential's series at iθ: z(n) = Σ (iθ)ʲ/j! for j = 0 … n. The powers of i turn a
/// quarter each, iʲ = cos(jπ/2) + i·sin(jπ/2), so each term is the last turned a quarter and
/// shrunk by θ/j; the sums wind in to the point at angle θ on the circle of radius one,
/// cos θ + i·sin θ.
pub fn euler_form() -> Form {
    let b = Build::<Pure>::new();
    let th = b.slider(ANGLE, THETA);
    let n = b.constant_as(0., N);
    let one = b.number(1.);
    let j = b.index() - one;
    // (iθ)ʲ in polar form, by de Moivre (polar form and powers' own law): its length θʲ, its
    // angle j·π/2; over j! (choosing's).
    let [re_p, im_p] = power_in_polar(&b, th, b.number(FRAC_PI_2), j);
    let fact = b.name::<Pure>(factorial(&b, j), "j!");
    let re_t = b.name::<Pure>(re_p / fact, "re of the term");
    b.hush(re_t);
    let im_t = b.name::<Pure>(im_p / fact, "im of the term");
    b.hush(im_t);
    // The terms added, by the sums' own law (one part).
    let re = b.named(summed(&b, n + one, re_t), RE_Z_N);
    let im = b.named(summed(&b, n + one, im_t), IM_Z_N);
    b.join(im, re);
    let z = Complex::new(re, im);
    b.named(z.abs(&b), Z_N);
    b.named(z.arg(&b), ANGLE_OF_Z_N);
    b.root(re);
    b.finish()
}

fn euler_after(run: &mut Run) {
    march(run, MOST);
}

/// The partial sums found apart, the real and imaginary parts of Σ (iθ)ʲ/j!.
fn apart(th: f64, n: usize) -> [f64; 2] {
    let (mut re, mut im, mut term) = (0., 0., 1.);
    for j in 0..=n {
        if j > 0 {
            term *= th / j as f64;
        }
        match j % 4 {
            0 => re += term,
            1 => im += term,
            2 => re -= term,
            _ => im -= term,
        }
    }
    [re, im]
}

fn euler_rows(run: &Run) -> Vec<Observable> {
    let (th, n) = (run.slider(ANGLE).value(), run.q(N).value());
    let [re, im] = apart(th, n.round().max(0.) as usize);
    // The real part as the Taylor polynomial of cos θ about 0 (its slopes 1, 0, −1, 0, …), by
    // the Taylor law.
    let k = n.round().max(0.) as usize;
    let slopes: Vec<f64> = (0..=k)
        .map(|j| match j % 4 {
            0 => 1.,
            2 => -1.,
            _ => 0.,
        })
        .collect();
    let mut rows = vec![
        Row::new("re z(n)", run.q(RE_Z_N)).against(pure(re)).row(),
        Row::new(
            "re z(n), the Taylor polynomial of cos θ",
            pure(taylor_sum(&slopes, th)),
        )
        .against(pure(re))
        .row(),
        Row::new("im z(n)", run.q(IM_Z_N)).against(pure(im)).row(),
    ];
    if n >= MOST as f64 {
        rows.push(Row::new("|z(n)|", run.q(Z_N)).against(pure(1.)).row());
        rows.push(
            Row::new("re z(n), at the end", run.q(RE_Z_N))
                .against(pure(th.cos()))
                .row(),
        );
    }
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

const BOX: ([f32; 2], [f32; 2]) = ([0.25, 0.06], [1.35, 0.94]);

/// The plane it shows: the circle of radius one and every partial sum so far.
fn frame(run: &Run) -> Frame {
    let mut pts = path(run);
    pts.extend([[-1.2, -1.2], [1.2, 1.2]]);
    Frame::fit(&pts, BOX)
}

/// The partial sums so far, each the last plus one more term, from the form's terms.
fn path(run: &Run) -> Vec<[f64; 2]> {
    let n = run.get("n").round().max(0.) as usize + 1;
    let (Some(ri), Some(ii)) = (
        run.form.named("re of the term"),
        run.form.named("im of the term"),
    ) else {
        return Vec::new();
    };
    let (re, im) = (run.terms_of(ri, 0, n), run.terms_of(ii, 0, n));
    let mut p = [0., 0.];
    let mut out = vec![p];
    for (a, b) in re.iter().zip(&im) {
        p = [p[0] + a, p[1] + b];
        out.push(p);
    }
    out
}

fn euler_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    let o = fr.at([0., 0.]);
    let reach = fr.len(1.);
    stage.line(
        fr.at([-40., 0.]),
        fr.at([40., 0.]),
        0.0015,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.line(
        fr.at([0., -40.]),
        fr.at([0., 40.]),
        0.0015,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.ring(o, reach, 0.002, ink::COOL, 0.7, 0.2);
    let th = run.slider(ANGLE).value();
    // Where the law says the sums go: the point at angle θ on the circle.
    let target = fr.at([th.cos(), th.sin()]);
    stage.ring(target, 0.016, 0.003, ink::GREEN, 1., 0.6);
    let pts: Vec<[f32; 2]> = path(run).iter().map(|p| fr.at(*p)).collect();
    for (i, pair) in pts.windows(2).enumerate() {
        if let [a, b] = pair {
            let colour = if i % 2 == 0 { ink::GOLD } else { ink::VIOLET };
            stage.arrow(*a, *b, 0.003, colour, 0.95, 0.4);
        }
    }
    if let Some(last) = pts.last() {
        stage.disc(*last, 0.011, ink::INK, 1., 0.8);
    }
    stage.tag(
        [target[0] + 0.02, target[1] - 0.03],
        "cos θ + i·sin θ",
        ink::GREEN,
        Anchor::Start,
    );
}

fn euler_plot(run: &Run) -> Plot {
    let th = run.slider(ANGLE).value();
    let law: Vec<[f64; 2]> = (0..=MOST).map(|n| [n as f64, apart(th, n)[0]]).collect();
    Plot {
        x: Axis::new("highest power n", 0., MOST as f64),
        y: Axis::around("re z(n)", law.iter().map(|p| p[1].clamp(-30., 30.))),
        series: vec![
            Series::theory("Σ re (iθ)^j/j!", Trace::Line, law),
            Series::measured("re z(n)", Trace::Dots, by_n(run, "re z(n)"), ink::GOLD),
            Series::theory("cos θ", Trace::Level, vec![[0., th.cos()]]),
        ],
    }
}

fn euler_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame(run);
    let pts = path(run);
    let last = pts.last().copied().unwrap_or([1., 0.]);
    let th = run.slider(ANGLE).value();
    algebra::places(
        run,
        &[
            THETA.at(fr.at([0.3 * (th / 2.).cos(), 0.3 * (th / 2.).sin()])),
            RE_Z_N.at(fr.at([last[0], 0.])),
            IM_Z_N.at(fr.at([0., last[1]])),
            Z_N.at(fr.at([last[0] / 2., last[1] / 2.])),
            ANGLE_OF_Z_N.at(fr.at([0.5 * th.cos(), 0.5 * th.sin()])),
        ],
    )
}

pub static EULER_FORMULA_SPEC: Spec = Spec {
    after: Some(euler_after),
    ..Spec::new(euler_form, euler_rows, euler_draw, euler_plot, euler_places)
};

pub const EULER_FORMULA: Lens = Lens {
    params: EULER_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Add powers again"),
    ..crate::math::spine::lens_of("euler-formula", |_| {
        formed(&EULER_FORMULA_SPEC, EULER_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("euler-formula");

/// Euler's formula, as a law called: e^z = e^re·(cos im + i·sin im) of z = [re, im].
pub fn e_to_the(z: [f64; 2]) -> [f64; 2] {
    use crate::math::trigonometry::{cos, sin};
    let r = crate::math::functions::exp(z[0]);
    LAW.gives([r * cos(z[1]), r * sin(z[1])])
}

/// Euler's formula, as a part of another lens's form: e^(iθ) = cos θ + i·sin θ, the turn by
/// `theta`, marked there as this lens (both parts taken away together).
pub fn e_to_the_i<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    theta: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::Complex<'b, crate::units::One> {
    let (re, im) = b.entry("euler-formula", || {
        let re = crate::math::trigonometry::cosine(b, theta);
        let im = crate::math::trigonometry::sine(b, theta);
        marked_as_one(b, &[re, im], "e to the iθ", "euler-formula");
        (re, im)
    });
    crate::algebra::Complex::new(re, im)
}

/// [`e_to_the_i`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    e_to_the_i(&b, b.number(0.5));
    b.finish()
}
