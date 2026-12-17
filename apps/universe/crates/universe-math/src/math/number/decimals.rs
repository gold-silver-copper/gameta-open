use super::{caption, clock, formed, given, once_made, one_part, power_of, steps, to_the, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::units::count::Digits;
use crate::units::{Dimension, One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the digit in each place.
const ONES: Slider<Pure> = Slider::new(0, Range::new("ones", 0., 9., 3.).whole().sym("w"));
const TENTHS: Slider<Pure> = Slider::new(1, Range::new("tenths", 0., 9., 1.).whole().sym("d(1)"));
const HUNDREDTHS: Slider<Pure> =
    Slider::new(2, Range::new("hundredths", 0., 9., 4.).whole().sym("d(2)"));
const THOUSANDTHS: Slider<Pure> =
    Slider::new(3, Range::new("thousandths", 0., 9., 2.).whole().sym("d(3)"));

pub(crate) const DEC_PARAMS: &[Param] = &[
    ONES.param,
    TENTHS.param,
    HUNDREDTHS.param,
    THOUSANDTHS.param,
];

/// The letters of the form.
const W: Letter<Pure> = Letter::new("w");
const N: Letter<Digits> = Letter::new("n");
const DIGIT: [Letter<Pure>; PLACES] = [
    Letter::new("d(1)"),
    Letter::new("d(2)"),
    Letter::new("d(3)"),
];
const PLACE: [Letter<Pure>; PLACES] = [Letter::new("10¹"), Letter::new("10²"), Letter::new("10³")];
const TERM: [Letter<Pure>; PLACES] = [
    Letter::new("d(1)/10¹"),
    Letter::new("d(2)/10²"),
    Letter::new("d(3)/10³"),
];
const AFTER: Letter<Pure> = Letter::new("after the point");
const NUMBER: Letter<Pure> = Letter::new("the number");

/// The places after the point.
const PLACES: usize = 3;

/// A decimal as a form: the ones, then each digit after the point worth its place: d(k)
/// times one part of 10^k (the fractions' own law), 10^k ten multiplied again k times (the
/// power's own law), the digit's point moved k places left: w + d(1)/10¹ + d(2)/10² +
/// d(3)/10³, the places shown one by one, n going up to three.
pub fn decimals_form() -> Form {
    let f = Build::<Pure>::new();
    let w = f.slider(ONES, W);
    let n = f.constant_as(0., N);
    let mut after = f.number(0.);
    let mut first: Option<[N<'_, One>; 2]> = None;
    let letters = DIGIT.into_iter().zip(PLACE).zip(TERM);
    for (k, (digit, ((dl, pl), tl))) in
        (1..).zip([TENTHS, HUNDREDTHS, THOUSANDTHS].into_iter().zip(letters))
    {
        let d = f.slider(digit, dl);
        let (place, part, term) = moved(&f, d, -k);
        f.named(place, pl);
        let term = f.named(term, tl);
        // The places are one power and one fraction each: taken away together.
        match first {
            Some([p, q]) => {
                f.join(place, p);
                f.join(part, q);
            }
            None => first = Some([place, part]),
        }
        let shown = f.less(f.number(f64::from(k) - 0.5), n);
        after = after + term * shown;
    }
    let after = f.named(after, AFTER);
    let x = f.named(w + after, NUMBER);
    f.root(x);
    f.finish()
}

/// `x` with its point moved `places` to the right (to the left when below 0): x times the
/// place 10^places, ten multiplied again (the power's own law), or times one part of
/// 10^−places (the fractions' own law): the place, what x is multiplied by, and x moved.
fn moved<'b, T: Unit, D: Dimension>(
    f: &'b Build<T>,
    x: N<'b, D>,
    places: i32,
) -> (N<'b, One>, N<'b, One>, N<'b, D>) {
    let place = to_the(f, f.number(10.), f.number(f64::from(places.unsigned_abs())));
    let by = if places < 0 {
        one_part(f, place)
    } else {
        place
    };
    (place, by, f.scaled(x, &[by]))
}

/// The decimals' own law, as a part of another lens's form: `x` (any unit) with its point
/// moved `places` to the right (to the left when below 0), x·10^places, marked there as this
/// lens (taken away, it is 1 of x's unit).
pub fn shifted<'b, T: Unit, D: Dimension>(f: &'b Build<T>, x: N<'b, D>, places: i32) -> N<'b, D> {
    f.part("decimals", "the point moved", 1., || moved(f, x, places).2)
}

/// [`shifted`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let f = Build::<Pure>::new();
    shifted(&f, f.number(4.), -2);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("decimals");

/// The decimals' own law, as a law called: `x` with its point moved `places` to the right
/// (to the left when below 0), x·10^places.
pub fn shift(x: f64, places: i32) -> f64 {
    let place = power_of(10., places.unsigned_abs());
    LAW.gives(if places < 0 { x / place } else { x * place })
}

/// The decimals' own law, as a law called: `x` (not below 0) written to `k` places after the
/// point, each place's digit worth its part of 10^k (the places after the k-th left off).
pub fn to_places(x: f64, k: u32) -> f64 {
    let place = power_of(10., k);
    LAW.gives((x * place).floor() / place)
}

/// The digits, ones first.
fn digits(run: &Run) -> [f64; 4] {
    [ONES, TENTHS, HUNDREDTHS, THOUSANDTHS].map(|s| run.slider(s).value())
}

/// The number the digits write, to `places` places, summed apart from the form.
fn written(run: &Run, places: usize) -> f64 {
    let d = digits(run);
    d[0] + d
        .iter()
        .skip(1)
        .take(places)
        .zip(1..)
        .map(|(v, k)| v / 10f64.powi(k))
        .sum::<f64>()
}

/// The number as the places written so far make it, against the number all the digits
/// write: the two meet at the last place.
fn dec_rows(run: &Run) -> Vec<Observable> {
    let all = given::<Pure>(written(run, PLACES));
    let mut rows = vec![
        once_made(
            Row::new("the number", run.q(NUMBER)).against(all).row(),
            run,
            N.name,
            PLACES as f64,
        ),
        once_made(
            Row::new("after the point", run.q(AFTER))
                .against(all - run.slider(ONES))
                .row(),
            run,
            N.name,
            PLACES as f64,
        ),
        Row::new("places after the point", run.q(N)).row(),
    ];
    // Each digit's worth at its place, against d(k)/10ᵏ worked apart.
    let d = digits(run);
    for (k, l) in (1..).zip(TERM) {
        let digit = d.get(k as usize).copied().unwrap_or(0.);
        rows.push(
            Row::new(l.name, run.q(l))
                .against(given(digit / 10f64.powi(k)))
                .row(),
        );
    }
    rows
}

/// Each zoomed line's left end and width in its own numbers: the first from 0 to 10, then
/// the tenth, hundredth and thousandth the number falls in, each a tenth of the one above.
fn spans(run: &Run) -> [(f64, f64); 4] {
    let d = digits(run);
    let mut out = [(0., 10.); 4];
    let mut left = 0.;
    let mut width = 10.;
    for (slot, digit) in out.iter_mut().skip(1).zip(d) {
        left += digit * width / 10.;
        width /= 10.;
        *slot = (left, width);
    }
    out
}

const X0: f32 = 0.16;
const X1: f32 = 1.44;

fn line_y(i: usize) -> f32 {
    0.2 + i as f32 * 0.17
}

fn on(span: (f64, f64), v: f64) -> f32 {
    X0 + (X1 - X0) * ((v - span.0) / span.1).clamp(-0.02, 1.02) as f32
}

fn dec_draw(run: &Run, stage: &mut Stage) {
    let n = whole(run.get("n"), PLACES);
    let x = run.get("the number");
    let spans = spans(run);
    let inks = [ink::VIOLET, ink::GOLD, ink::GREEN, ink::COOL];
    for (i, (span, tint)) in spans.iter().zip(inks).enumerate() {
        let y = line_y(i);
        let lit = i <= n;
        let color = if lit { tint } else { ink::WALL };
        stage.line([X0, y], [X1, y], 0.003, color, 0.9, 0.);
        for t in 0..=10 {
            let tx = X0 + (X1 - X0) * t as f32 / 10.;
            let big = t == 0 || t == 10;
            stage.line(
                [tx, y - if big { 0.025 } else { 0.013 }],
                [tx, y + if big { 0.025 } else { 0.013 }],
                0.002,
                if lit { ink::MUTED } else { ink::WALL },
                0.9,
                0.,
            );
        }
        if lit {
            for (t, end) in [(0., Anchor::Start), (1., Anchor::End)] {
                stage.tag(
                    [X0 + (X1 - X0) * t as f32, y + 0.06],
                    crate::short(span.0 + span.1 * t),
                    ink::MUTED,
                    end,
                );
            }
            // Where the number falls on this line, from the form's sum so far.
            let px = on(*span, x);
            stage.disc([px, y], 0.017, tint, 1., if i == n { 0.9 } else { 0.4 });
        }
        // The next line zooms into the tenth of this one the number is in.
        if let Some(&next) = spans.get(i + 1)
            && i < n
        {
            let (a, b) = (on(*span, next.0), on(*span, next.0 + next.1));
            crate::kit::outline(
                stage,
                [a, y - 0.03],
                [b, y + 0.03],
                0.003,
                inks.get(i + 1).copied().unwrap_or(tint),
                0.9,
            );
            let below = line_y(i + 1);
            stage.line([a, y + 0.03], [X0, below - 0.03], 0.0015, ink::DIM, 0.8, 0.);
            stage.line([b, y + 0.03], [X1, below - 0.03], 0.0015, ink::DIM, 0.8, 0.);
        }
    }
    // The number as written so far.
    let text = format!("{x:.n$}");
    caption(stage, [X1, 0.84], text, ink::INK, Anchor::End);
}

fn dec_plot(run: &Run) -> Plot {
    let law: Vec<[f64; 2]> = (0..=PLACES).map(|k| [k as f64, written(run, k)]).collect();
    Plot {
        x: Axis::new("places after the point", -0.2, PLACES as f64 + 0.2),
        y: Axis::around(
            "the number",
            law.iter().map(|p| p[1]).chain([digits(run)[0] + 1.]),
        ),
        series: vec![
            Series::measured("the number", Trace::Dots, steps(run), ink::GOLD),
            Series::theory("digits written", Trace::Line, law),
        ],
    }
}

fn dec_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = whole(run.get("n"), PLACES);
    let spans = spans(run);
    let x = run.get("the number");
    let deepest = spans.get(n).copied().unwrap_or(spans[3]);
    let pick = spans.get(n.max(1)).copied().unwrap_or(spans[3]);
    let (k, y) = (n.clamp(1, PLACES) - 1, line_y(n.max(1)));
    let mut spots = vec![
        W.at([on(spans[0], digits(run)[0]), line_y(0)]),
        NUMBER.at([on(deepest, x), line_y(n)]),
        AFTER.at([X1 - 0.05, y]),
    ];
    spots.extend(PLACE.get(k).map(|l| l.at([X0 + 0.05, y])));
    spots.extend(TERM.get(k).map(|l| l.at([on(pick, x), y])));
    algebra::places(run, &spots)
}

pub static DECIMALS_SPEC: Spec = Spec {
    // A place every second and a half.
    pace: |_| 1. / 3.,
    after: Some(|run| clock(run, PLACES as f64)),
    ..Spec::new(decimals_form, dec_rows, dec_draw, dec_plot, dec_places)
};

pub const DECIMALS: Lens = Lens {
    params: DEC_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Write again"),
    ..crate::math::spine::lens_of("decimals", |_| formed(&DECIMALS_SPEC, DEC_PARAMS))
};
