use super::{clock, formed, once_made, steps, times, whole};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::NumberLine;
use crate::units::count::Parts;
use crate::units::{One, Over, Per, Pure, Q, Quotient, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the parts a whole is cut into, and the parts taken.
const WHOLE: Slider<Parts> = Slider::new(
    0,
    Range::new("parts in a whole", 1., 12., 4.).whole().sym("q"),
);
const TAKEN: Slider<Parts> =
    Slider::new(1, Range::new("parts taken", 1., 24., 3.).whole().sym("p"));

pub(crate) const FRAC_PARAMS: &[Param] = &[WHOLE.param, TAKEN.param];

/// The letters of the form: the parts in a whole, the parts taken so far, one part, and what
/// they come to.
const Q_: Letter<Parts> = Letter::new("q");
const N: Letter<Parts> = Letter::new("n");
const PART: Letter<Pure> = Letter::new("1/q");
const SO_FAR: Letter<Pure> = Letter::new("taken");

/// A fraction as a form: p/q is the part 1/q added again p times (multiplication's own law),
/// n going up to p.
pub fn fractions_form() -> Form {
    let b = Build::<Pure>::new();
    let q = b.slider(WHOLE, Q_);
    let n = b.constant_as(0., N);
    let part = b.named(part_of(&b, q), PART);
    b.term(part, "one part, 1/q");
    let taken = b.named(times(&b, part, n), SO_FAR);
    b.root(taken);
    b.finish()
}

/// One of `q` equal parts of 1.
fn part_of<'b, T: Unit, D>(b: &'b Build<T>, q: N<'b, D>) -> N<'b, <One as Per<D>>::Out>
where
    One: Per<D>,
{
    b.number(1.) / q
}

/// The fractions' own law, as a part of another lens's form: one of `q` equal parts of 1,
/// 1/q (in the unit one over q's), marked there as this lens (taken away, it is 1: the
/// whole).
pub fn one_part<'b, T: Unit, D>(b: &'b Build<T>, q: N<'b, D>) -> N<'b, <One as Per<D>>::Out>
where
    One: Per<D>,
{
    b.part("fractions", "one part", 1., || part_of(b, q))
}

/// The fractions' own law, as a part of another lens's form: `part` (a whole count) of
/// `whole` equal parts, one part 1/whole added again `part` times, marked there as this lens
/// (taken away, it is 0).
pub fn fraction_of<'b, T: Unit>(
    b: &'b Build<T>,
    part: N<'b, One>,
    whole: N<'b, One>,
) -> N<'b, One> {
    let y = b.part("fractions", "parts taken", 0., || {
        times(b, part_of(b, whole), part)
    });
    b.write_as(y, algebra::Op::Quotient, &[part.id, whole.id]);
    y
}

/// [`one_part`] and [`fraction_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    one_part(&b, b.number(4.));
    fraction_of(&b, b.number(3.), b.number(4.));
    fraction_in(&b, b.number(3.), b.number(4.));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("fractions");

/// The fractions' own law, as a law called: `p` of `q` equal parts, 1/q added again p times.
pub fn parts_taken(p: u32, q: f64) -> f64 {
    let part = 1. / q;
    LAW.gives((0..p).fold(0., |x, _| x + part))
}

/// The fractions' own law on real quantities, as a law called: `a` over `b`, its unit the
/// quotient of theirs (a mass over a volume is a density). For whole numbers it is
/// [`parts_taken`]: `a` of `b` equal parts.
pub fn fraction<U: Unit, V: Unit>(a: Q<U>, b: Q<V>) -> Q<Quotient<U, V>>
where
    U::D: Per<V::D>,
    U::K: Over<V::K>,
{
    LAW.gives(a / b)
}

/// The fractions' own law on real quantities, as a part of another lens's form: `x` over
/// `y`, of any two dimensions, marked there as this lens (taken away, it is 0). For whole
/// numbers it is [`fraction_of`]'s answer.
pub fn fraction_in<'b, T: Unit, A, B>(
    b: &'b Build<T>,
    x: N<'b, A>,
    y: N<'b, B>,
) -> N<'b, <A as Per<B>>::Out>
where
    A: Per<B>,
{
    b.part("fractions", "the quotient", 0., || x / y)
}

/// What the parts taken so far come to, against the law's p/q: the two meet at the last part.
fn frac_rows(run: &Run) -> Vec<Observable> {
    let (q, p) = (run.slider(WHOLE), run.slider(TAKEN));
    vec![
        once_made(
            Row::new("taken so far", run.q(SO_FAR))
                .against((p / q).to())
                .row(),
            run,
            N.name,
            p.value(),
        ),
        Row::new("parts taken", run.q(N)).row(),
        Row::new("one part", run.q(PART)).row(),
    ]
}

/// Wholes drawn: as many as the most that can be taken.
fn wholes(run: &Run) -> usize {
    let (q, p) = (run.get_param(0).max(1.), run.get_param(1));
    whole((p / q).ceil().max(1.), 24)
}

/// Whole `w`'s bar on the stage.
fn bar(run: &Run, w: usize) -> ([f32; 2], [f32; 2]) {
    let count = wholes(run).max(2) as f32;
    let width = 1.2 / count;
    let x = 0.2 + w as f32 * width;
    ([x + 0.01, 0.3], [x + width - 0.01, 0.46])
}

/// The number line under the bars: 0 at the first bar's left, each whole a bar's width.
fn line(run: &Run) -> NumberLine {
    let span = (0., wholes(run).max(2) as f64);
    NumberLine {
        x: (0.21, 1.41),
        y: 0.7,
        span,
    }
}

fn frac_draw(run: &Run, stage: &mut Stage) {
    let q = whole(run.get_param(0), 12).max(1);
    let taken = run.get("taken");
    let part = run.get("1/q");
    // The parts filled: as many as the form's sum holds of its parts.
    let filled = if part > 0. {
        whole(taken / part, 24)
    } else {
        0
    };
    for w in 0..wholes(run) {
        let (min, max) = bar(run, w);
        let cell = (max[0] - min[0]) / q as f32;
        for i in 0..q {
            let k = w * q + i;
            let a = [min[0] + cell * i as f32 + 0.003, min[1]];
            let b = [min[0] + cell * (i + 1) as f32 - 0.003, max[1]];
            if k < filled {
                let newest = k + 1 == filled;
                stage.rect(
                    a,
                    b,
                    0.004,
                    ink::VIOLET,
                    0.9,
                    if newest { 0.8 } else { 0.25 },
                );
            } else {
                stage.rect(a, b, 0.004, ink::WALL, 0.6, 0.);
            }
        }
    }
    let line = line(run);
    line.draw(stage, 1. / q as f64, q as i32);
    let [x, y] = line.at(taken);
    stage.disc([x, y], 0.022, ink::GOLD, 1., 0.9);
    stage.tag(
        [x, y - 0.06],
        format!("{filled}/{q} = {}", crate::short(taken)),
        ink::INK,
        Anchor::Middle,
    );
}

fn frac_plot(run: &Run) -> Plot {
    let (q, p) = (run.get_param(0), run.get_param(1));
    Plot {
        x: Axis::new("parts taken", 0., p + 0.5),
        y: Axis::new("taken", 0., (p / q) * 1.1 + 0.1).word("wholes"),
        series: vec![
            Series::measured("taken", Trace::Dots, steps(run), ink::VIOLET),
            Series::theory(
                "one part 1/q each step",
                Trace::Line,
                vec![[0., 0.], [p, p / q]],
            ),
        ],
    }
}

fn frac_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = bar(run, 0);
    let q = run.get_param(0).max(1.) as f32;

    algebra::places(
        run,
        &[
            PART.at([min[0] + (max[0] - min[0]) / q / 2., (min[1] + max[1]) / 2.]),
            Q_.at([max[0] - 0.02, max[1]]),
            SO_FAR.at(line(run).at(run.get("taken"))),
        ],
    )
}

pub static FRACTIONS_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(TAKEN).value())),
    ..Spec::new(fractions_form, frac_rows, frac_draw, frac_plot, frac_places)
};

pub const FRACTIONS: Lens = Lens {
    params: FRAC_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Take again"),
    ..crate::math::spine::lens_of("fractions", |_| formed(&FRACTIONS_SPEC, FRAC_PARAMS))
};
