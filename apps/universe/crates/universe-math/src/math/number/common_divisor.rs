use super::{caption, formed, given, remainder_of, size_of, value_of, values_at, whole};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::units::count::Pieces;
use crate::units::{KPure, One, Pure, Q, Si};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the two numbers, the rectangle's sides.
const FIRST: Slider<Pure> =
    Slider::new(0, Range::new("first number", 1., 60., 42.).whole().sym("a"));
const SECOND: Slider<Pure> = Slider::new(
    1,
    Range::new("second number", 1., 60., 24.).whole().sym("b"),
);

pub(crate) const GCD_PARAMS: &[Param] = &[FIRST.param, SECOND.param];

/// The letters of the form.
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const SMALLER: Letter<Pure> = Letter::new("the smaller");
const D: Letter<Pure> = Letter::new("d(n)");
const RA: Letter<Pure> = Letter::new("a mod d(n)");
const RB: Letter<Pure> = Letter::new("b mod d(n)");
const NEXT: Letter<Pure> = Letter::new("d(n+1)");
const G: Letter<Pure> = Letter::new("greatest common divisor");
const AMODB: Letter<Pure> = Letter::new("a mod b");
const LCM: Letter<Pure> = Letter::new("least common multiple");

/// The greatest common divisor as a form: from the smaller of a and b, step down by one
/// while d leaves a remainder in either: d(n+1) = d(n) − [a mod d(n) > 0 or b mod d(n) > 0],
/// sixty steps; and a mod b, the first cut of Euclid's way, which keeps the same divisor.
pub fn common_divisor_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(FIRST, A);
    let b = f.slider(SECOND, B);
    let steps = f.number(60.);
    // The smaller: (a + b − |a − b|)/2.
    let half = f.number(0.5);
    let smaller = f.named(f.scaled(a + b - size_of(&f, a - b), &[half]), SMALLER);
    let d = f.prev(D);
    let ra = f.named(remainder_of(&f, a, d), RA);
    // Every remainder is division's one part.
    let rb = f.named(remainder_of(&f, b, d), RB);
    f.join(rb, ra);
    // Anything left: remainders of whole numbers are 0 or at least 1, so any more than a hair.
    let misses = f.less(f.number(1e-6), ra + rb);
    let next = f.named(d - misses, NEXT);
    let g = f.named(f.iterate(steps, next, smaller), G);
    let amodb = f.named(remainder_of(&f, a, b), AMODB);
    f.join(amodb, ra);
    f.named(a * b / g, LCM);
    f.root(g);
    f.finish()
}

/// Euclid's way, by hand: the remainders until one is zero.
fn euclid(mut a: u32, mut b: u32) -> u32 {
    while b > 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// How many times the divisor goes into a number: a count of pieces (the quotient is whole).
fn pieces(q: Q<Si<One, KPure>>) -> Q<Pieces> {
    crate::math::counted(whole(q.to::<Pure>().value(), usize::MAX) as f64)
}

/// The form's divisor, found by stepping down, against Euclid's way by hand; a mod b, Euclid's
/// first cut; the least common multiple against a·b over Euclid's divisor. The
/// squares of the largest tile along each side are counted.
fn gcd_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(FIRST), run.slider(SECOND));
    let (ai, bi) = (a.value() as u32, b.value() as u32);
    let by_hand = given::<Pure>(f64::from(euclid(ai, bi)));
    let g = run.q(G);
    vec![
        Row::new("greatest common divisor", g)
            .against(by_hand)
            .row(),
        Row::new("a mod b", run.q(AMODB))
            .against(given(f64::from(ai % bi.max(1))))
            .row(),
        Row::new("least common multiple", run.q(LCM))
            .against((a * b / by_hand).to())
            .row(),
        Row::new("a over the divisor", pieces(a / g)).row(),
        Row::new("b over the divisor", pieces(b / g)).row(),
    ]
}

/// The squares Euclid's way cuts from the a by b rectangle, each from the form's a mod b:
/// (side, how many) at each cut.
fn cuts(run: &Run) -> Vec<(f64, f64)> {
    let (mut a, mut b) = (run.get_param(0), run.get_param(1));
    let mut out = Vec::new();
    while b >= 1. && out.len() < 12 {
        let r = value_of(run, &values_at(run, &[a, b]), AMODB.name);
        out.push((b, ((a - r) / b).round()));
        (a, b) = (b, r);
    }
    out
}

const ORIGIN: [f32; 2] = [0.12, 0.84];

fn unit(run: &Run) -> f32 {
    let (a, b) = (run.get_param(0), run.get_param(1));
    (1.0 / a.max(b) as f32).min(0.68 / b.min(a) as f32)
}

fn gcd_draw(run: &Run, stage: &mut Stage) {
    let (a, b) = (run.get_param(0), run.get_param(1));
    let u = unit(run);
    let g = run.get("greatest common divisor").max(1.);
    // a across and b up, laid with the largest square that fits both sides a whole number
    // of times.
    let (w, h) = (a.max(b), a.min(b));
    let p = |x: f64, y: f64| [ORIGIN[0] + u * x as f32, ORIGIN[1] - u * y as f32];
    let (nx, ny) = ((w / g).round() as i32, (h / g).round() as i32);
    for i in 0..nx {
        for j in 0..ny {
            let (x, y) = (f64::from(i) * g, f64::from(j) * g);
            stage.rect(
                [p(x, y + g)[0] + 0.002, p(x, y + g)[1] + 0.002],
                [p(x + g, y)[0] - 0.002, p(x + g, y)[1] - 0.002],
                0.002,
                ink::VIOLET,
                0.18,
                0.,
            );
        }
    }
    // Euclid's cuts: squares as wide as the shorter side, as many as fit, then the rest.
    let (mut x0, mut y0, mut ww, mut hh) = (0., 0., w, h);
    let mut across = true;
    for (side, count) in cuts(run) {
        for k in 0..(count as i32) {
            let (x, y) = if across {
                (x0 + f64::from(k) * side, y0)
            } else {
                (x0, y0 + f64::from(k) * side)
            };
            crate::kit::outline(stage, p(x, y + side), p(x + side, y), 0.002, ink::GOLD, 0.9);
        }
        if across {
            x0 += count * side;
            ww -= count * side;
        } else {
            y0 += count * side;
            hh -= count * side;
        }
        across = ww >= hh;
    }
    crate::kit::outline(stage, p(0., h), p(w, 0.), 0.003, ink::INK, 0.9);
    caption(
        stage,
        [p(w, h)[0] + 0.03, p(w, h)[1] + 0.02],
        format!("{} by {}", crate::short(w), crate::short(h)),
        ink::MUTED,
        Anchor::Start,
    );
    caption(
        stage,
        [p(w, h)[0] + 0.03, p(w, h)[1] + 0.09],
        format!("largest square tile: {}", crate::short(g)),
        ink::INK,
        Anchor::Start,
    );
}

fn gcd_plot(run: &Run) -> Plot {
    let b = run.get_param(1);
    // The greatest common divisor of a and each b' from 1 to 60, from the form.
    let pts: Vec<[f64; 2]> = (1..=60)
        .map(|k| {
            let v = values_at(run, &[run.get_param(0), f64::from(k)]);
            [f64::from(k), v.get(run.form.root).copied().unwrap_or(0.)]
        })
        .collect();
    let a = run.get_param(0) as u32;
    let law: Vec<[f64; 2]> = (1..=60u32)
        .map(|k| [f64::from(k), f64::from(euclid(a, k))])
        .collect();
    Plot {
        x: Axis::new("second number", 0., 61.),
        y: Axis::fit("greatest common divisor", pts.iter().map(|p| p[1])),
        series: vec![
            Series::measured("from the form", Trace::Bars, pts, ink::VIOLET),
            Series::theory("Euclid's way", Trace::Dots, law),
            Series::measured("b", Trace::Rule, vec![[b, 0.]], ink::GOLD),
        ],
    }
}

fn gcd_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = (run.get_param(0), run.get_param(1));
    let u = unit(run);
    let g = run.get("greatest common divisor");
    let (w, h) = (a.max(b), a.min(b));
    let p = |x: f64, y: f64| [ORIGIN[0] + u * x as f32, ORIGIN[1] - u * y as f32];
    algebra::places(
        run,
        &[
            G.at(p(g / 2., g / 2.)),
            AMODB.at(p(w - 0.5, h / 2.)),
            A.at(p(w / 2., 0.)),
            B.at(p(0., h / 2.)),
            RA.at(p(g, g)),
        ],
    )
}

pub static COMMON_DIVISOR_SPEC: Spec = Spec::new(
    common_divisor_form,
    gcd_rows,
    gcd_draw,
    gcd_plot,
    gcd_places,
);

pub const COMMON_DIVISOR: Lens = Lens {
    params: GCD_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("common-divisor", |_| {
        formed(&COMMON_DIVISOR_SPEC, GCD_PARAMS)
    })
};
