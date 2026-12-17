use super::{caption, formed, given, remainder_of, squared, value_of, values_at};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::units::Pure;
use crate::units::count::Factors;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The slider: the number factored.
const NUMBER: Slider<Pure> = Slider::new(0, Range::new("number", 2., 60., 46.).whole().sym("N"));

pub(crate) const PRIME_PARAMS: &[Param] = &[NUMBER.param];

/// The letters of the form.
const BIG: Letter<Pure> = Letter::new("N");
const D: Letter<Pure> = Letter::new("d(n)");
const REM: Letter<Pure> = Letter::new("N mod d(n)");
const NEXT: Letter<Pure> = Letter::new("d(n+1)");
const FOUND: Letter<Pure> = Letter::new("d");
const PRIME: Letter<Pure> = Letter::new("prime");
const SMALLEST: Letter<Pure> = Letter::new("smallest factor");

/// The numbers the sieve shows: 2 to 60.
const TOP: u32 = 60;

/// Primes as a form: the smallest factor of N, found by trying d = 2, 3, … while d leaves a
/// remainder and d·d is at most N: d(n+1) = d(n) + [N mod d(n) > 0]·[d(n)² < N + ½], eight
/// tries from 2 (enough up to 64); N is prime when the trying ran past √N.
pub fn primes_form() -> Form {
    let f = Build::<Pure>::new();
    let big = f.slider(NUMBER, BIG);
    let tries = f.number(8.);
    let two = f.number(2.);
    let d = f.prev(D);
    let rem = f.named(remainder_of(&f, big, d), REM);
    let half = f.number(0.5);
    // Anything left: a remainder of whole numbers is 0 or at least 1, so any more than a hair.
    let leaves = f.less(f.number(ANY), rem);
    let bound = big + half;
    let d2 = squared(&f, d);
    let within = f.less(d2, bound);
    let next = f.named(d + leaves * within, NEXT);
    let found = f.named(f.iterate(tries, next, two), FOUND);
    // Both squares are the power's one part.
    let found2 = squared(&f, found);
    f.join(found2, d2);
    let prime = f.named(f.less(bound, found2), PRIME);
    // The smallest factor: d, or N itself when nothing up to √N divides it.
    let not = f.number(1.) - prime;
    let smallest = f.named(not * found + prime * big, SMALLEST);
    f.root(smallest);
    f.finish()
}

/// More than this left over is something left.
const ANY: f64 = 1e-6;

/// The form's (smallest factor, prime) for N = `n`.
fn read(run: &Run, n: f64) -> (f64, f64) {
    let v = values_at(run, &[n]);
    (
        value_of(run, &v, SMALLEST.name),
        value_of(run, &v, PRIME.name),
    )
}

/// N's prime factors, from the form: its smallest factor, then the smallest of what is left.
fn factors(run: &Run) -> Vec<u32> {
    let mut n = run.get_param(0).round().max(1.) as u32;
    let mut out = Vec::new();
    while n > 1 && out.len() < 12 {
        let p = read(run, f64::from(n)).0.round().max(1.) as u32;
        if p <= 1 || !n.is_multiple_of(p) {
            break;
        }
        out.push(p);
        n /= p;
    }
    out
}

/// By trial division, apart from the form.
fn smallest_by_hand(n: u32) -> u32 {
    (2..=n).find(|d| n.is_multiple_of(*d)).unwrap_or(n)
}

/// The form's smallest factor and its verdict against trial division by hand; the factors
/// the form finds, multiplied, against N; and how many there are.
fn prime_rows(run: &Run) -> Vec<Observable> {
    let big = run.slider(NUMBER);
    let n = big.value().round().max(2.) as u32;
    let found = factors(run);
    let product: u32 = found.iter().product();
    vec![
        Row::new("smallest factor", run.q(SMALLEST))
            .against(given(f64::from(smallest_by_hand(n))))
            .row(),
        Row::new("prime (1 yes, 0 no)", run.q(PRIME))
            .against(given(f64::from(u8::from(smallest_by_hand(n) == n))))
            .row(),
        Row::new("the factors multiplied", given::<Pure>(f64::from(product)))
            .against(big)
            .row(),
        Row::new("prime factors", given::<Factors>(found.len() as f64)).row(),
        // The form's verdict on every number up to the slider's top, against trial division.
        Row::new(
            "primes up to 60, by the form",
            given::<Pure>((2..=60).map(|n| read(run, f64::from(n)).1).sum::<f64>()),
        )
        .against(given(
            (2..=60u32).filter(|&n| smallest_by_hand(n) == n).count() as f64,
        ))
        .row(),
    ]
}

/// Number `k`'s cell in the grid of ten a row, from 1.
fn cell(k: u32) -> [f32; 2] {
    let i = k.saturating_sub(1);
    [
        0.14 + (i % 10) as f32 * 0.075,
        0.2 + (i / 10) as f32 * 0.085,
    ]
}

fn prime_draw(run: &Run, stage: &mut Stage) {
    let n = run.get_param(0).round() as u32;
    let fs = factors(run);
    for k in 2..=TOP {
        let (_, prime) = read(run, f64::from(k));
        let p = cell(k);
        let chosen = k == n;
        let divides = n.is_multiple_of(k);
        let color = if prime > 0.5 { ink::GOLD } else { ink::DIM };
        stage.disc(
            p,
            0.024,
            color,
            if prime > 0.5 { 0.9 } else { 0.4 },
            if chosen { 0.9 } else { 0. },
        );
        if divides {
            stage.ring(p, 0.032, 0.003, ink::VIOLET, 0.9, 0.);
        }
        stage.tag(
            [p[0], p[1] + 0.011],
            format!("{k}"),
            if prime > 0.5 {
                ink::WALL
            } else if chosen {
                ink::INK
            } else {
                ink::MUTED
            },
            Anchor::Middle,
        );
    }
    // N split into its prime factors, each the smallest factor of what is left.
    let text = if fs.is_empty() {
        format!("{n}")
    } else {
        let parts: Vec<String> = fs.iter().map(|p| p.to_string()).collect();
        format!("{n} = {}", parts.join(" × "))
    };
    caption(stage, [0.95, 0.3], text, ink::INK, Anchor::Start);
    let mut left = n;
    for (i, p) in fs.iter().enumerate() {
        let y = 0.4 + i as f32 * 0.07;
        caption(
            stage,
            [0.95, y],
            format!("{left} ÷ {p} = {}", left / p),
            ink::MUTED,
            Anchor::Start,
        );
        left /= p;
    }
}

fn prime_plot(run: &Run) -> Plot {
    // How many primes up to each number, `prime` 1 for each prime.
    let counted = |prime: &dyn Fn(u32) -> f64| -> Vec<[f64; 2]> {
        (2..=TOP)
            .scan(0., |count, k| {
                *count += prime(k);
                Some([f64::from(k), *count])
            })
            .collect()
    };
    // From the form, and by trial division apart from it.
    let pts = counted(&|k| read(run, f64::from(k)).1);
    let law = counted(&|k| f64::from(u8::from(smallest_by_hand(k) == k)));
    let n = run.get_param(0);
    Plot {
        x: Axis::new("number", 0., f64::from(TOP) + 1.),
        y: Axis::new("primes up to it", 0., 20.),
        series: vec![
            Series::measured("primes so far", Trace::Dots, pts, ink::GOLD),
            Series::theory("by trial division", Trace::Line, law),
            Series::measured("N", Trace::Rule, vec![[n, 0.]], ink::VIOLET),
        ],
    }
}

fn prime_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = run.get_param(0).round() as u32;
    let smallest = run.get("smallest factor").round().max(2.) as u32;
    algebra::places(
        run,
        &[
            BIG.at(cell(n)),
            SMALLEST.at(cell(smallest.min(TOP))),
            REM.at([0.98, 0.4]),
            PRIME.at([0.98, 0.3]),
        ],
    )
}

pub static PRIMES_SPEC: Spec = Spec::new(
    primes_form,
    prime_rows,
    prime_draw,
    prime_plot,
    prime_places,
);

pub const PRIMES: Lens = Lens {
    params: PRIME_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("primes", |_| formed(&PRIMES_SPEC, PRIME_PARAMS))
};
