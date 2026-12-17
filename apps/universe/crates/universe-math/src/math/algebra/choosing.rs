use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{caption, formed, given, one_part, times, value_of, values_at};
use crate::units::count::{Groups, Members, Ways};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the things to choose from, and how many are chosen (C(n, r), as the law
/// writes it).
const THINGS: Slider<Members> = Slider::new(0, Range::new("things", 1., 10., 6.).whole().sym("n"));
const CHOSEN: Slider<Members> = Slider::new(1, Range::new("chosen", 0., 10., 2.).whole().sym("r"));

pub(crate) const CHOOSE_PARAMS: &[Param] = &[THINGS.param, CHOSEN.param];

/// The letters of the form.
const N: Letter<Members> = Letter::new("n");
const K: Letter<Members> = Letter::new("r");
const NF: Letter<Pure> = Letter::new("n!");
const RF: Letter<Pure> = Letter::new("(n − r)!");
const ORDERED: Letter<Ways> = Letter::new("ordered ways");
const KF: Letter<Pure> = Letter::new("r!");
const CHOICES: Letter<Groups> = Letter::new("choices");
const C: Letter<Groups> = Letter::new("n choose k");

/// The rows of Pascal's triangle drawn.
const ROWS: u32 = 10;

/// Choosing as a form: the ordered ways to pick r of n, picking one after another,
/// n!/(n − r)!, none when r is more than n: the picks before the last, n!/(n − r + 1)!, each
/// with n − r + 1 ways left for the last (multiplication's own law, added again n − r + 1
/// times); each choice of r comes in r! orders, so the choices are one part of r! of them
/// (the fractions' own law); and n choose r in one.
pub fn choosing_form() -> Form {
    let f = Build::<Pure>::new();
    let n = f.slider(THINGS, N);
    let k = f.slider(CHOSEN, K);
    let nf = f.named(factorial_of_node(&f, n), NF);
    f.named(factorial_of_node(&f, n - k), RF);
    // No ways to pick more than there are: [r < n + ½].
    let can = f.less(k, n + f.number(0.5));
    let left = n - k + f.number(1.);
    let before = nf / factorial_of_node(&f, left);
    let ordered = f.named(times(&f, before, left) * can, ORDERED);
    let kf = f.named(factorial_of_node(&f, k), KF);
    let choices = f.named(ordered * one_part(&f, kf), CHOICES);
    f.named(f.choose(n, k), C);
    f.root(choices);
    f.finish()
}

/// n!, choosing's own count of the orders of n things.
fn factorial_of_node<'b, T: Unit>(f: &'b Build<T>, n: N<'b, One>) -> N<'b, One> {
    f.factorial(n)
}

/// Choosing's own law, as a part of another lens's form: `n`! (n whole), the orders of n
/// things, marked there as this lens.
pub fn factorial<'b, T: Unit>(f: &'b Build<T>, n: N<'b, One>) -> N<'b, One> {
    f.part("choosing", "the orders of n things", 1., || {
        factorial_of_node(f, n)
    })
}

/// n choose k by hand, factor by factor.
fn by_hand(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.;
    }
    (0..k).fold(1., |c, j| c * f64::from(n - j) / f64::from(j + 1))
}

/// The form's n choose k at another n and k.
fn c_at(run: &Run, n: u32, k: u32) -> f64 {
    value_of(run, &values_at(run, &[f64::from(n), f64::from(k)]), C.name)
}

/// n and r as set, n within the triangle drawn.
fn nk(run: &Run) -> (u32, u32) {
    let n = run
        .slider(THINGS)
        .value()
        .round()
        .clamp(1., f64::from(ROWS)) as u32;
    let k = run.slider(CHOSEN).value().round().max(0.) as u32;
    (n, k)
}

/// The form's choices, its n choose r and its ordered ways against the same by hand, factor
/// by factor; Pascal's rule from the form's row above.
fn choose_rows(run: &Run) -> Vec<Observable> {
    let (n, k) = nk(run);
    let law = given::<Groups>(by_hand(n, k));
    let ordered: f64 = (0..k).map(|j| f64::from(n) - f64::from(j)).product();
    let mut out = vec![
        Row::new("choices", run.q(CHOICES)).against(law).row(),
        Row::new("n choose k", run.q(C)).against(law).row(),
        Row::new("ordered ways", run.q(ORDERED))
            .against(given::<Ways>(ordered.max(0.)))
            .row(),
    ];
    if k >= 1 && k < n {
        // Pascal's rule: the two above it added.
        out.push(
            Row::new(
                "the two above, added",
                given::<Groups>(c_at(run, n - 1, k - 1) + c_at(run, n - 1, k)),
            )
            .against(law)
            .row(),
        );
    }
    out
}

/// Entry (row, place)'s spot in the triangle.
fn spot(row: u32, place: u32) -> [f32; 2] {
    let dx = 0.105;
    let x = 0.8 + (place as f32 - row as f32 / 2.) * dx;
    [x, 0.17 + row as f32 * 0.066]
}

fn choose_draw(run: &Run, stage: &mut Stage) {
    let (n, k) = nk(run);
    for row in 0..=ROWS {
        for place in 0..=row {
            let p = spot(row, place);
            let v = c_at(run, row, place);
            let chosen = row == n && place == k;
            let parent = row + 1 == n && (place + 1 == k || place == k);
            let color = if chosen {
                ink::GOLD
            } else if parent {
                ink::GREEN
            } else if row == n {
                ink::VIOLET
            } else {
                ink::DIM
            };
            stage.disc(
                [p[0], p[1] - 0.008],
                0.026,
                color,
                if chosen || parent { 0.35 } else { 0.1 },
                if chosen || parent { 0.4 } else { 0. },
            );
            stage.tag(
                p,
                crate::short(v),
                if chosen { ink::INK } else { color },
                Anchor::Middle,
            );
        }
    }
    if k >= 1 && k < n {
        let c = spot(n, k);
        for place in [k - 1, k] {
            let q = spot(n - 1, place);
            stage.arrow(
                [q[0], q[1] + 0.01],
                [c[0], c[1] - 0.03],
                0.002,
                ink::GREEN,
                0.8,
                0.,
            );
        }
    }
    caption(
        stage,
        [0.1, 0.86],
        format!(
            "{} ordered ways ÷ {} orders = {} choices",
            crate::short(run.get("ordered ways")),
            crate::short(run.get("r!")),
            crate::short(run.get("choices"))
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn choose_plot(run: &Run) -> Plot {
    let (n, _) = nk(run);
    let row: Vec<[f64; 2]> = (0..=n).map(|k| [f64::from(k), c_at(run, n, k)]).collect();
    let law: Vec<[f64; 2]> = (0..=n).map(|k| [f64::from(k), by_hand(n, k)]).collect();
    Plot {
        x: Axis::new("chosen", -0.5, f64::from(n) + 0.5),
        y: Axis::fit("ways", law.iter().map(|p| p[1])),
        series: vec![
            Series::measured("n choose k", Trace::Bars, row, ink::VIOLET),
            Series::theory("factor by factor", Trace::Dots, law),
        ],
    }
}

fn choose_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (n, k) = nk(run);
    algebra::places(
        run,
        &[
            C.at(spot(n, k)),
            CHOICES.at([0.5, 0.86]),
            ORDERED.at([0.15, 0.86]),
            KF.at([0.35, 0.86]),
            N.at(spot(n, 0)),
        ],
    )
}

pub static CHOOSING_SPEC: Spec = Spec::new(
    choosing_form,
    choose_rows,
    choose_draw,
    choose_plot,
    choose_places,
);

pub const CHOOSING: Lens = Lens {
    formula: Some("combination"),
    params: CHOOSE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("choosing", |_| formed(&CHOOSING_SPEC, CHOOSE_PARAMS))
};

/// Choosing's own law, as a part of another lens's form: `n` choose `k`, marked there as
/// this lens.
pub fn chosen<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    n: crate::algebra::N<'b, crate::units::One>,
    k: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("choosing", "the ways to choose", 1., || b.choose(n, k))
}

static LAW: crate::law::Law = crate::law::Law::new("choosing");

/// Choosing's own law, as a law called: the ways to choose `k` of `n`, the product
/// (n − k + 1)/1 · (n − k + 2)/2 · … · n/k.
pub fn ways(n: u64, k: u64) -> f64 {
    if k > n {
        return LAW.gives(0.);
    }
    let k = k.min(n - k);
    LAW.gives((1..=k).fold(1., |c, i| c * (n - k + i) as f64 / i as f64))
}

/// Choosing's own law, as a law called: the ways to choose `k` of `r` for any real `r`, the
/// product r/1 · (r − 1)/2 · … · (r − k + 1)/k (the binomial coefficient).
pub fn ways_of(r: f64, k: u32) -> f64 {
    LAW.gives((0..k).fold(1., |c, j| c * (r - f64::from(j)) / f64::from(j + 1)))
}

/// Choosing's own law, as a law called: `n`!, the orders of n things.
pub fn factorial_of(n: u64) -> f64 {
    LAW.gives((1..=n).fold(1., |p, i| p * i as f64))
}

/// [`chosen`] and [`factorial`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    chosen(&b, b.number(5.), b.number(2.));
    factorial(&b, b.number(4.));
    b.finish()
}
