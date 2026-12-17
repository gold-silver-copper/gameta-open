use super::{Frame, complex_power, cosine, path_of, pure, sine};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::algebra::summed;
use crate::math::number::{formed, root_of};
use crate::math::vector_calculus::marked_as_one;
use crate::units::count::{Points, Turns};
use crate::units::{One, Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const POWER: Slider<Points> = Slider::new(0, Range::new("roots", 2., 12., 6.).whole().sym("n"));

pub(crate) const ROOTS_PARAMS: &[Param] = &[POWER.param];

const N: Letter<Points> = Letter::new("n");
const K: Letter<Turns> = Letter::new("k");
const RE_N: Letter<Pure> = Letter::new("re z(k)ⁿ");
const ANGLE: Letter<Radian> = Letter::new("2πk/n");
const RE: Letter<Pure> = Letter::new("re z(k)");
const IM: Letter<Pure> = Letter::new("im z(k)");
const SUM: Letter<Pure> = Letter::new("Σ (1 + re z(k))");

/// Seconds each root is shown before the next.
const EACH: f64 = 0.8;

/// The n roots of zⁿ = 1: z(k) = cos(2πk/n) + i sin(2πk/n), k = 0 … n − 1, each a share k/n of
/// the whole turn (the cosine's and the sine's own laws); by de Moivre z(k)ⁿ turns n times as
/// far, k whole turns, and lands on 1 (its real part by the cosine's law; its imaginary part,
/// a sine of whole turns, is 0 at every root, so no row could tell a wrong sine there, and is
/// found apart for the picture). Their sum, Σ cos(2πk/n), added term by term by the sums'
/// own law.
pub fn roots_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(POWER, N);
    let k = b.constant_as(0., K);
    let turn = b.constant::<Radian>(TAU, "2π");
    b.mark(turn, "a whole turn", 1., None);
    let share = b.name::<Radian>(turn / n, "2π/n");
    b.named(turn * k / n, ANGLE);
    let (re, im) = turn_by(&b, k, share);
    b.named(re, RE);
    b.named(im, IM);
    let times = b.name::<Pure>(n * b.number(1.), "n times");
    b.factor(times, "the angle added n times");
    let re_n = cosine(&b, times * k * share);
    b.join(re_n, re);
    b.named(re_n, RE_N);
    // Σ over j = 1 … n of 1 + cos(2π(j − 1)/n): n and the real parts of all the roots, which
    // add to nothing (a wrong sum of nothing is still nothing, so the n is there to see it).
    let j = b.index() - b.number(1.);
    let c = cosine(&b, turn * j / n);
    b.join(c, re);
    let sum = b.named(summed(&b, n, b.number(1.) + c), SUM);
    // And their squares: Σ cos²(2πk/n).
    let squares = b.name::<Pure>(summed(&b, n, c * c), "Σ (re z(k))²");
    b.join(squares, sum);
    b.root(re);
    b.finish()
}

/// A turn by `phi`, `k` times: (cos kφ, sin kφ), by the cosine's and the sine's own laws.
fn turn_by<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    k: N<'b, One>,
    phi: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let a = k * phi;
    (cosine(b, a), sine(b, a))
}

/// The root shown now: one more every `EACH` seconds, then the last held.
fn roots_after(run: &mut Run) {
    let n = run.slider(POWER).value();
    let k = (run.t() / EACH).floor().clamp(0., (n - 1.).max(0.));
    if (run.get("k") - k).abs() > 0.5 {
        run.set_const("k", k);
    }
}

/// z(k)ⁿ found apart: z(k) multiplied by itself n times.
fn by_products(n: f64, k: f64) -> [f64; 2] {
    let a = TAU * k / n;
    let z = [a.cos(), a.sin()];
    let mut p = [1., 0.];
    for _ in 0..(n.round().max(0.) as usize) {
        p = [p[0] * z[0] - p[1] * z[1], p[0] * z[1] + p[1] * z[0]];
    }
    p
}

fn roots_rows(run: &Run) -> Vec<Observable> {
    let (n, k) = (run.slider(POWER), run.q(K));
    let p = by_products(n.value(), k.value());
    // z(k)ⁿ by de Moivre (polar form and powers, its own law), and the size of each root, the
    // n-th root of 1's size (the root's own law).
    let z = [run.get("re z(k)"), run.get("im z(k)")];
    let moivre = complex_power(z, n.value().round() as i32);
    vec![
        Row::new("re z(k)ⁿ, by de Moivre", pure(moivre[0]))
            .against(pure(p[0]))
            .row(),
        Row::new(
            "|z(k)|, 1's n-th root",
            pure(root_of(1., n.value().round() as u32)),
        )
        .against(pure(1.))
        .row(),
        Row::new("re z(k)ⁿ", run.q(RE_N)).against(pure(p[0])).row(),
        Row::new("k", k).row(),
        Row::new("Σ (1 + re z(k))", run.q(SUM))
            .against(pure(n.value()))
            .row(),
        Row::new("Σ re z(k)", pure(run.q(SUM).value() - n.value())).row(),
        // Σ cos²(2πk/n) = n/2 for n of 3 or more (2 for n = 2).
        Row::new("Σ (re z(k))²", run.q(Letter::<Pure>::new("Σ (re z(k))²")))
            .against(pure(match n.value().round() {
                2. => 2.,
                v => v / 2.,
            }))
            .row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.08], [1.25, 0.92]);

fn frame() -> Frame {
    Frame::fit(&[[-1.3, -1.3], [1.3, 1.3]], BOX)
}

fn roots_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    fr.axes(stage, [1.25, 1.25], 0.0018, ink::MUTED, 0.8);
    stage.ring(o, fr.len(1.), 0.0018, ink::WALL, 0.9, 0.);
    let n = run.slider(POWER).value().round().max(1.) as usize;
    let k = run.get("k").round().max(0.) as usize;
    // The roots found so far, as the form gave each; the polygon through them.
    let pts = path_of(run, RE, IM);
    let mut ring: Vec<[f32; 2]> = pts.iter().map(|p| fr.at(*p)).collect();
    if k + 1 == n && pts.len() == n {
        ring.extend(ring.first().copied());
    }
    stage.path(&ring, 0.0025, ink::VIOLET, 0.8, 0.2);
    for p in &ring {
        stage.disc(*p, 0.01, ink::VIOLET, 1., 0.5);
    }
    // The root now, and where its n-th power lands.
    let p = fr.at(pts.last().copied().unwrap_or_default());
    stage.line(o, p, 0.003, ink::GOLD, 1., 0.5);
    stage.disc(p, 0.014, ink::GOLD, 1., 0.9);
    stage.tag(
        [p[0] + 0.02, p[1] - 0.025],
        format!("z{}", crate::algebra::subscript(k)),
        ink::GOLD,
        Anchor::Start,
    );
    // Where z(k)ⁿ lands: across by the form's real part, up by z(k) multiplied by itself n
    // times, worked apart.
    let up = by_products(run.slider(POWER).value(), run.get("k"))[1];
    let q = fr.at([run.get("re z(k)ⁿ"), up]);
    stage.ring(q, 0.02, 0.003, ink::GREEN, 1., 0.6);
    stage.tag(
        [q[0] + 0.03, q[1] + 0.04],
        format!("z{}ⁿ", crate::algebra::subscript(k)),
        ink::GREEN,
        Anchor::Start,
    );
}

fn roots_plot(run: &Run) -> Plot {
    let n = run.slider(POWER).value();
    Plot {
        x: Axis::new("root k", -0.5, n - 0.5),
        y: Axis::new("re z(k)", -1.15, 1.15),
        series: vec![
            Series::law("cos(2πk/n)", 0., n - 1., 120, |k| (TAU * k / n).cos()),
            Series::measured(
                "re z(k)",
                Trace::Dots,
                vec![[run.get("k"), run.get("re z(k)")]],
                ink::GOLD,
            ),
        ],
    }
}

fn roots_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (x, y) = (run.get("re z(k)"), run.get("im z(k)"));
    let a = run.get("2πk/n");
    algebra::places(
        run,
        &[
            ANGLE.at(fr.at([0.3 * (a / 2.).cos(), 0.3 * (a / 2.).sin()])),
            RE.at(fr.at([x, 0.])),
            IM.at(fr.at([0., y])),
            RE_N.at(fr.at([1.1, 0.1])),
            SUM.at(fr.at([0., 0.])),
        ],
    )
}

pub static ROOTS_SPEC: Spec = Spec {
    after: Some(roots_after),
    ..Spec::new(roots_form, roots_rows, roots_draw, roots_plot, roots_places)
};

pub const ROOTS_OF_UNITY: Lens = Lens {
    formula: Some("complex-roots"),
    params: ROOTS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Find them again"),
    ..crate::math::spine::lens_of("roots-of-unity", |_| formed(&ROOTS_SPEC, ROOTS_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("roots-of-unity");

/// The roots of unity, as a law called: the `k`-th of the `n` n-th roots of 1,
/// [cos(2πk/n), sin(2πk/n)].
pub fn root_of_unity(k: usize, n: usize) -> [f64; 2] {
    use crate::math::trigonometry::{cos, sin};
    let a = std::f64::consts::TAU * k as f64 / n.max(1) as f64;
    LAW.gives([cos(a), sin(a)])
}

/// The roots of unity, as a part of another lens's form: a turn by `phi`, `k` times,
/// (cos kφ, sin kφ), marked there as this lens (both parts taken away together).
pub fn turned<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    k: crate::algebra::N<'b, crate::units::One>,
    phi: crate::algebra::N<'b, crate::units::One>,
) -> (
    crate::algebra::N<'b, crate::units::One>,
    crate::algebra::N<'b, crate::units::One>,
) {
    b.entry("roots-of-unity", || {
        let (re, im) = turn_by(b, k, phi);
        marked_as_one(b, &[re, im], "turned k times", "roots-of-unity");
        (re, im)
    })
}

/// [`turned`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    turned(&b, b.number(2.), b.number(0.5));
    b.finish()
}
