use super::{Frame, hypotenuse, leg, pure};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{at_x, clock, closes_in, formed, squared, steps, to_the};
use crate::units::count::{Sides, Steps};
use crate::units::{One, Pure};
use crate::{Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

const RADIUS: Slider<Pure> = Slider::new(0, Range::new("radius", 0.5, 2., 1.5).sym("r"));
const DOUBLINGS: Slider<Steps> = Slider::new(
    1,
    Range::new("times the sides double", 0., 6., 5.)
        .whole()
        .sym("n"),
);

pub(crate) const CIRCLE_PARAMS: &[Param] = &[RADIUS.param, DOUBLINGS.param];

const R: Letter<Pure> = Letter::new("r");
const N: Letter<Steps> = Letter::new("n");
const SIDES: Letter<Sides> = Letter::new("N");
const SIDE: Letter<Pure> = Letter::new("s");
const PERIMETER_RATIO: Letter<Pure> = Letter::new("P/(2r)");
const AREA_RATIO: Letter<Pure> = Letter::new("A/r²");
const H: Letter<Pure> = Letter::new("h");

/// The circle as the polygons inside it: a hexagon of side r, then each side's arc halved
/// again and again. The new side is the hypotenuse of a right triangle whose legs are half
/// the old side and what is left of the radius past the old side's apothem h =
/// √(r² − (s/2)²), both by Pythagoras's own law: s(n+1) = √((s/2)² + (r − h)²). The
/// perimeter P = N·s of N = 6·2ⁿ sides (2ⁿ the power's) over the diameter, and the area over
/// r², both reach the same number.
pub fn circle_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RADIUS, R);
    let n = b.constant_as(0., N);
    let poly = inscribed(&b, r, n);
    b.hush(poly.prev);
    b.name::<Pure>(poly.half, "s(n)/2");
    b.hush(poly.half);
    b.named(poly.h, H);
    b.name::<Pure>(poly.sag, "r − h");
    b.name::<Pure>(poly.next, "s(n+1)");
    let side = b.named(poly.side, SIDE);
    let sides = b.named(poly.sides, SIDES);
    let two = b.number(2.);
    let p = b.name::<Pure>(sides * side, "P");
    let ratio = b.named(p / (two * r), PERIMETER_RATIO);
    // The polygon's area: N triangles, each half its side times its apothem.
    let ap = b.name::<Pure>(leg(&b, r, side / two), "apothem");
    b.join(ap, poly.h);
    let area = b.name::<Pure>(b.mul4(b.number(0.5), sides, side, ap), "A");
    let r2 = b.name::<Pure>(squared(&b, r), "r²");
    b.named(area / r2, AREA_RATIO);
    // The same polygons for any number of doublings (the first axis), inside and outside the
    // circle: the perimeters over the diameter bracket π, P/(2r) below and P/(2h) above (the
    // polygon outside has its sides r/h times as long).
    let k = b.axis::<Pure>(0);
    let more = inscribed(&b, r, k);
    for (a, of) in [
        (more.h, poly.h),
        (more.next, poly.next),
        (more.doubled, poly.doubled),
    ] {
        b.join(a, of);
    }
    let around = more.sides * more.side;
    let below = b.name::<Pure>(around / (two * r), "π from inside");
    let ap_k = leg(&b, r, more.side / two);
    b.join(ap_k, poly.h);
    let above = b.name::<Pure>(around / (two * ap_k), "π from outside");
    for n in [more.prev, below, above, ap_k] {
        b.hush(n);
    }
    b.root(ratio);
    b.finish()
}

/// How many doublings the brackets on π are read to: the last within a billionth.
const BRACKETED: usize = 16;

/// The nodes of the polygon in a circle.
struct Polygon<'b> {
    prev: N<'b, One>,
    half: N<'b, One>,
    h: N<'b, One>,
    sag: N<'b, One>,
    next: N<'b, One>,
    side: N<'b, One>,
    sides: N<'b, One>,
    doubled: N<'b, One>,
}

/// The polygon in the circle of radius `r` after `n` doublings of a hexagon: each new side
/// the hypotenuse over half the old side and what is left past its apothem (both
/// Pythagoras's), the sides 6·2ⁿ (the power's).
fn inscribed<'b>(b: &'b Build<Pure>, r: N<'b, One>, n: N<'b, One>) -> Polygon<'b> {
    let two = b.number(2.);
    let prev = b.prev(Letter::<Pure>::new("s(n)"));
    let half = prev / two;
    let h = leg(b, r, half);
    let sag = r - h;
    let next = hypotenuse(b, half, sag);
    let side = b.iterate(n, next, r);
    let doubled = to_the(b, two, n);
    let sides = b.number(6.) * doubled;
    Polygon {
        prev,
        half,
        h,
        sag,
        next,
        side,
        sides,
        doubled,
    }
}

/// How many times the polygon a lens above takes for the circle has doubled its sides: 384
/// sides, its perimeter within 2·10⁻⁵ of the circle's.
const DOUBLED: f64 = 6.;

/// The circle's own law, as a part of another lens's form: π as this lens finds it, the
/// perimeter of the polygon of 6·2⁶ sides in the circle of radius `r` over its diameter,
/// marked there as this lens (taken away, it is 1).
pub fn pi_of<'b>(b: &'b Build<Pure>, r: N<'b, One>) -> N<'b, One> {
    b.part("circle", "the circle's π", 1., || {
        let poly = inscribed(b, r, b.number(DOUBLED));
        poly.sides * poly.side / (b.number(2.) * r)
    })
}

fn circle_rows(run: &Run) -> Vec<Observable> {
    // The real numbers' own code on the brackets the polygons put on π.
    let read = |name: &str, k: usize| at_x(run, name, k as f64);
    let lower: Vec<f64> = (0..=BRACKETED).map(|k| read("π from inside", k)).collect();
    let upper: Vec<f64> = (0..=BRACKETED).map(|k| read("π from outside", k)).collect();
    let closed = match closes_in(&lower, &upper) {
        Some(on) => Row::new("the number the brackets close on", pure(on))
            .against(pure(PI))
            .checks("real-numbers")
            .row(),
        None => Row::new("the number the brackets close on", pure(0.))
            .against(pure(PI))
            .checks("real-numbers")
            .row()
            .found_none(),
    };
    // The last bracket, against the polygons' perimeters worked apart: 6·2ᵏ sides, each
    // seen from the middle at π/(6·2ᵏ), inside (sin) and outside (tan).
    let n = 6. * 2f64.powi(BRACKETED as i32);
    let sides = 6. * 2f64.powf(run.q(N).value().round());
    let last = |v: &[f64]| v.last().copied().unwrap_or(f64::NAN);
    vec![
        closed,
        Row::new("π from inside, the last bracket", pure(last(&lower)))
            .against(pure(n * (PI / n).sin()))
            .row(),
        Row::new("π from outside, the last bracket", pure(last(&upper)))
            .against(pure(n * (PI / n).tan()))
            .row(),
        // The polygon's ratios, its sides doubled n times so far, against its sides seen from
        // the middle worked apart (π is where the brackets close, above).
        Row::new("perimeter ÷ diameter", run.q(PERIMETER_RATIO))
            .against(pure(sides * (PI / sides).sin()))
            .row(),
        Row::new("area ÷ r²", run.q(AREA_RATIO))
            .against(pure(sides / 2. * (TAU / sides).sin()))
            .row(),
        Row::new("sides", run.q(SIDES)).row(),
        Row::new("side", run.q(SIDE)).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.4, 0.1], [1.2, 0.9]);

fn frame() -> Frame {
    // The largest circle fills the box; a smaller one is drawn smaller.
    Frame::fit(&[[-2., -2.], [2., 2.]], BOX)
}

/// The corners of a polygon of `n` sides of length `s`, each a side further round: a side
/// that is wrong does not close the polygon.
fn polygon(r: f64, s: f64, n: f64) -> Vec<[f64; 2]> {
    let n = if n.is_finite() {
        (n.round().max(3.) as usize).min(400)
    } else {
        3
    };
    let half = (s / (2. * r)).clamp(-1., 1.);
    let step = 2. * half.asin();
    (0..=n)
        .map(|i| {
            let a = PI / 2. + step * i as f64;
            [r * a.cos(), r * a.sin()]
        })
        .collect()
}

/// The polygon the form has now.
fn corners(run: &Run) -> Vec<[f64; 2]> {
    polygon(run.slider(RADIUS).value(), run.get("s"), run.get("N"))
}

fn circle_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let r = run.slider(RADIUS).value();
    let o = fr.at([0., 0.]);
    stage.ring(o, fr.len(r), 0.003, ink::COOL, 0.8, 0.5);
    // The polygons of the steps before, faint, from the perimeter each step reached.
    let now = run.get("n");
    for [k, ratio] in steps(run) {
        if k >= now {
            continue;
        }
        let n = 6. * 2f64.powf(k);
        let line: Vec<[f32; 2]> = polygon(r, ratio * 2. * r / n, n)
            .iter()
            .map(|p| fr.at(*p))
            .collect();
        stage.path(&line, 0.0016, ink::MUTED, 0.5, 0.);
    }
    let pts = corners(run);
    let line: Vec<[f32; 2]> = pts.iter().map(|p| fr.at(*p)).collect();
    stage.path(&line, 0.0028, ink::GOLD, 0.95, 0.3);
    if pts.len() <= 50 {
        for p in &line {
            stage.disc(*p, 0.006, ink::GOLD, 1., 0.4);
        }
    }
    // One side's right triangle: the centre, the side's middle, its end.
    if let (Some(p0), Some(p1)) = (pts.first(), pts.get(1)) {
        let mid = [(p0[0] + p1[0]) / 2., (p0[1] + p1[1]) / 2.];
        let tri = [o, fr.at(mid), fr.at(*p1), o];
        stage.path(&tri, 0.0018, ink::INK, 0.8, 0.);
        stage.line(o, fr.at(*p0), 0.0018, ink::INK, 0.5, 0.);
    }
}

fn circle_plot(run: &Run) -> Plot {
    let most = run.slider(DOUBLINGS).value();
    Plot {
        x: Axis::new("times the sides doubled", -0.3, most + 0.5),
        y: Axis::around(
            "perimeter ÷ diameter",
            steps(run).iter().map(|p| p[1]).chain([2.95, PI]),
        ),
        series: vec![
            Series::measured("P/(2r)", Trace::Dots, steps(run), ink::GOLD),
            Series::theory("π", Trace::Level, vec![[0., PI]]),
        ],
    }
}

fn circle_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let r = run.slider(RADIUS).value();
    let pts = corners(run);
    let p0 = pts.first().copied().unwrap_or([0., r]);
    let p1 = pts.get(1).copied().unwrap_or(p0);
    let mid = [(p0[0] + p1[0]) / 2., (p0[1] + p1[1]) / 2.];
    algebra::places(
        run,
        &[
            R.at(fr.at([-r * 0.5, 0.])),
            H.at(fr.at([mid[0] / 2., mid[1] / 2.])),
            SIDE.at(fr.at(mid)),
            SIDES.at(fr.at([-r * 0.7, -r * 0.7])),
            PERIMETER_RATIO.at(fr.at([r * 0.7, -r * 0.7])),
            AREA_RATIO.at(fr.at([0., -r * 0.4])),
        ],
    )
}

pub static CIRCLE_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.slider(DOUBLINGS).value())),
    ..Spec::new(
        circle_form,
        circle_rows,
        circle_draw,
        circle_plot,
        circle_places,
    )
};

pub const CIRCLE: Lens = Lens {
    params: CIRCLE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Double again"),
    ..crate::math::spine::lens_of("circle", |_| formed(&CIRCLE_SPEC, CIRCLE_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("circle");

/// The circle, as a law called: 1 when the point (x, y) lies inside the circle of radius `r`
/// about the origin (x² + y² < r²), else 0.
pub fn inside_circle(x: f64, y: f64, r: f64) -> f64 {
    use crate::math::number::power_of;
    LAW.gives(f64::from(u8::from(
        power_of(x, 2) + power_of(y, 2) < power_of(r, 2),
    )))
}

/// The circle through three points, as a law called: its radius |AB|·|BC|·|CA|/(4·area),
/// 0 when they lie on a line.
pub fn radius_through(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    use crate::math::trigonometry::long_side;
    let side = |p: [f64; 2], q: [f64; 2]| long_side(q[0] - p[0], q[1] - p[1]);
    let twice_area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let r = side(a, b) * side(b, c) * side(c, a) / (2. * crate::math::number::size(twice_area));
    LAW.gives(crate::math::finite(r))
}

/// The circle, as a part of another lens's form: 1 when the point (`x`, `y`) lies inside the
/// circle of radius `r` about the origin, else 0 (x² + y² < r², each square by the power's
/// own law), marked there as this lens.
pub fn within<'b, T, D>(
    b: &'b crate::algebra::Build<T>,
    x: crate::algebra::N<'b, D>,
    y: crate::algebra::N<'b, D>,
    r: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, crate::units::One>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<D>,
{
    use crate::math::number::{less_than, squared};
    b.part("circle", "inside the circle", 0., || {
        less_than(b, squared(b, x) + squared(b, y), squared(b, r))
    })
}

/// The circle's own area, as a part of another lens's form: π·r² of a disc of radius `r`, π
/// the circle's (its polygon in the circle of radius one), r² the power's, marked there as
/// this lens (taken away, it is 1).
pub fn disc_of<'b>(b: &'b Build<Pure>, r: N<'b, One>) -> N<'b, One> {
    b.part("circle", "the disc's area", 1., || {
        let poly = inscribed(b, b.number(1.), b.number(DOUBLED));
        poly.sides * poly.side / b.number(2.) * squared(b, r)
    })
}

/// [`within`], [`pi_of`] and [`disc_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    within(&b, b.number(0.3), b.number(0.4), b.number(1.));
    pi_of(&b, b.number(1.));
    disc_of(&b, b.number(2.));
    b.finish()
}

/// The circle's arc, as a law called: the length r·θ of the arc of radius `r` turned through
/// `theta` radians.
pub fn arc_length(r: f64, theta: f64) -> f64 {
    LAW.gives(r * theta)
}
