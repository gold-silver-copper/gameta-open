use super::Frame;
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::number::{formed, power_of, square_root, square_root_of, squared};
use crate::units::{Dimension, Pure, Q, Root, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const LEG_A: Slider<Pure> = Slider::new(0, Range::new("leg a", 0.001, 10., 3.).log().sym("a"));
const LEG_B: Slider<Pure> = Slider::new(1, Range::new("leg b", 0.001, 10., 4.).log().sym("b"));

pub(crate) const PYTH_PARAMS: &[Param] = &[LEG_A.param, LEG_B.param];

const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const A2: Letter<Pure> = Letter::new("a²");
const B2: Letter<Pure> = Letter::new("b²");
const C2: Letter<Pure> = Letter::new("c²");
const C: Letter<Pure> = Letter::new("c");

/// A right triangle as a form: the squares on its legs, a² and b², added, c² = a² + b², and
/// the hypotenuse c = √(c²).
pub fn pythagoras_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(LEG_A, A);
    let bb = b.slider(LEG_B, B);
    let (a2, b2, c2, c) = squares_added(&b, a, bb);
    b.named(a2, A2);
    b.named(b2, B2);
    b.named(c2, C2);
    let c = b.named(c, C);
    b.root(c);
    b.finish()
}

/// The squares on two sides, by the power's own law, added, and the side whose square that
/// is, by the root's: [a², c², a² + c², √(a² + c²)].
fn squares_added<'b, T: Unit, D>(b: &'b Build<T>, a: N<'b, D>, c: N<'b, D>) -> Sides<'b, D>
where
    D: Dimension + Times<D>,
    <D as Times<D>>::Out: Root<Out = D>,
{
    let (a2, c2) = (squared(b, a), squared(b, c));
    let sum = a2 + c2;
    (a2, c2, sum, square_root(b, sum))
}

/// The squares on two sides, their sum and the long side.
type Sides<'b, D> = (
    N<'b, <D as Times<D>>::Out>,
    N<'b, <D as Times<D>>::Out>,
    N<'b, <D as Times<D>>::Out>,
    N<'b, D>,
);

/// The square on the long side less the square on one side, by the power's own law, and the
/// other side, by the root's: √(long² − side²).
fn square_taken<'b, T: Unit, D>(b: &'b Build<T>, long: N<'b, D>, side: N<'b, D>) -> N<'b, D>
where
    D: Dimension + Times<D>,
    <D as Times<D>>::Out: Root<Out = D>,
{
    let (l2, s2) = (squared(b, long), squared(b, side));
    square_root(b, l2 - s2)
}

fn pyth_rows(run: &Run) -> Vec<Observable> {
    let (a, b) = (run.slider(LEG_A), run.slider(LEG_B));
    vec![
        Row::new("hypotenuse c", run.q(C))
            .against((a * a + b * b).sqrt().to())
            .row(),
        Row::new("c²", run.q(C2))
            .against((a * a + b * b).to())
            .row(),
        Row::new("a²", run.q(A2)).against((a * a).to()).row(),
        Row::new("b²", run.q(B2)).against((b * b).to()).row(),
    ]
}

/// The corners of the figure, y up: the right angle at the origin, leg a along x, leg b up,
/// and each square outward on its side; the square on the hypotenuse has the form's c.
struct Figure {
    a: Q<Pure>,
    b: Q<Pure>,
    c: Q<Pure>,
}

impl Figure {
    fn of(run: &Run) -> Self {
        Self {
            a: run.slider(LEG_A),
            b: run.slider(LEG_B),
            c: run.q(C),
        }
    }
    /// The legs, as numbers of the picture.
    fn legs(&self) -> (f64, f64) {
        (self.a.value(), self.b.value())
    }
    /// The square on a (below), on b (left), on c (outward), each four corners.
    fn squares(&self) -> [[[f64; 2]; 4]; 3] {
        let (a, b) = self.legs();
        let c = self.c.value();
        let c = crate::math::finite(c);
        let len = (a * a + b * b).sqrt().max(1e-12);
        // Along the hypotenuse from (a, 0) towards (0, b), and out from the triangle.
        let (ux, uy) = (-a / len, b / len);
        let (nx, ny) = (uy, -ux);
        let p = [a, 0.];
        let q = [a + ux * c, uy * c];
        [
            [[0., 0.], [a, 0.], [a, -a], [0., -a]],
            [[0., 0.], [0., b], [-b, b], [-b, 0.]],
            [
                p,
                q,
                [q[0] + nx * c, q[1] + ny * c],
                [p[0] + nx * c, p[1] + ny * c],
            ],
        ]
    }
    fn frame(&self) -> Frame {
        let pts: Vec<[f64; 2]> = self.squares().iter().flatten().copied().collect();
        Frame::fit(&pts, BOX)
    }
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.08], [1.25, 0.92]);

fn centre(q: &[[f64; 2]; 4]) -> [f64; 2] {
    [
        q.iter().map(|p| p[0]).sum::<f64>() / 4.,
        q.iter().map(|p| p[1]).sum::<f64>() / 4.,
    ]
}

fn pyth_draw(run: &Run, stage: &mut Stage) {
    let fig = Figure::of(run);
    let fr = fig.frame();
    let squares = fig.squares();
    let names = ["a²", "b²", "c²"];
    let inks = [ink::COOL, ink::GREEN, ink::GOLD];
    for ((q, name), colour) in squares.iter().zip(names).zip(inks) {
        let v = run.get(name);
        if v <= 0. || !v.is_finite() {
            continue;
        }
        let mut pts: Vec<[f32; 2]> = q.iter().map(|p| fr.at(*p)).collect();
        pts.extend(pts.first().copied());
        // The square's area as a wash of lines across it.
        let (p0, p1, p3) = (q[0], q[1], q[3]);
        for i in 1..12 {
            let f = f64::from(i) / 12.;
            let s = [p0[0] + (p3[0] - p0[0]) * f, p0[1] + (p3[1] - p0[1]) * f];
            let e = [s[0] + p1[0] - p0[0], s[1] + p1[1] - p0[1]];
            stage.line(fr.at(s), fr.at(e), 0.0012, colour, 0.18, 0.);
        }
        stage.path(&pts, 0.003, colour, 0.9, 0.3);
        stage.tag(
            fr.at(centre(q)),
            format!("{name} = {}", crate::short(v)),
            ink::INK,
            Anchor::Middle,
        );
    }
    // The triangle, its right angle marked.
    let (a, b) = fig.legs();
    let tri = [
        fr.at([0., 0.]),
        fr.at([a, 0.]),
        fr.at([0., b]),
        fr.at([0., 0.]),
    ];
    stage.path(&tri, 0.004, ink::INK, 1., 0.5);
    let m = 0.12 * a.min(b);
    stage.path(
        &[fr.at([m, 0.]), fr.at([m, m]), fr.at([0., m])],
        0.0015,
        ink::INK,
        0.8,
        0.,
    );
    stage.tag(
        fr.at([a / 2., b * 0.12]),
        format!("a = {}", crate::short(a)),
        ink::COOL,
        Anchor::Middle,
    );
    stage.tag(
        fr.at([a * 0.1, b / 2.]),
        format!("b = {}", crate::short(b)),
        ink::GREEN,
        Anchor::Start,
    );
    stage.tag(
        fr.at([a * 0.42, b * 0.42]),
        format!("c = {}", crate::short(fig.c.value())),
        ink::GOLD,
        Anchor::Middle,
    );
}

fn pyth_plot(run: &Run) -> Plot {
    let (a, b) = (run.slider(LEG_A).value(), run.slider(LEG_B).value());
    let top = (a * 2.).max(1.);
    let law = crate::curve(0., top, 80, |x| (x * x + b * b).sqrt());
    Plot {
        x: Axis::new("leg a", 0., top),
        y: Axis::fit("hypotenuse c", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("√(a² + b²)", Trace::Line, law),
            Series::measured("c", Trace::Dots, vec![[a, run.get("c")]], ink::GOLD),
        ],
    }
}

fn pyth_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fig = Figure::of(run);
    let fr = fig.frame();
    let [qa, qb, qc] = fig.squares();
    let (a, b) = fig.legs();
    algebra::places(
        run,
        &[
            A.at(fr.at([a / 2., 0.])),
            B.at(fr.at([0., b / 2.])),
            A2.at(fr.at(centre(&qa))),
            B2.at(fr.at(centre(&qb))),
            C2.at(fr.at(centre(&qc))),
            C.at(fr.at([a / 2., b / 2.])),
        ],
    )
}

pub static PYTHAGORAS_SPEC: Spec = Spec::new(
    pythagoras_form,
    pyth_rows,
    pyth_draw,
    pyth_plot,
    pyth_places,
);

pub const PYTHAGORAS: Lens = Lens {
    params: PYTH_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("pythagoras", |_| formed(&PYTHAGORAS_SPEC, PYTH_PARAMS))
};

/// Pythagoras's own law, as a part of another lens's form: the long side √(a² + b²) of a
/// right triangle with sides `a` and `c` of one unit, marked there as this lens.
pub fn hypotenuse<'b, T: Unit, D>(b: &'b Build<T>, a: N<'b, D>, c: N<'b, D>) -> N<'b, D>
where
    D: Dimension + Times<D>,
    <D as Times<D>>::Out: Root<Out = D>,
{
    b.part("pythagoras", "the long side", 0., || {
        squares_added(b, a, c).3
    })
}

/// Pythagoras's own law, as a part of another lens's form: the other side √(long² − side²)
/// of a right triangle with long side `long` and a side `side` of one unit, marked there as
/// this lens.
pub fn leg<'b, T: Unit, D>(b: &'b Build<T>, long: N<'b, D>, side: N<'b, D>) -> N<'b, D>
where
    D: Dimension + Times<D>,
    <D as Times<D>>::Out: Root<Out = D>,
{
    b.part("pythagoras", "the other side", 0., || {
        square_taken(b, long, side)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("pythagoras");

/// Pythagoras's own law, as a law called: the long side of a right triangle with sides `a`
/// and `c`.
pub fn long_side(a: f64, c: f64) -> f64 {
    LAW.gives(square_root_of(power_of(a, 2) + power_of(c, 2)))
}

/// Pythagoras's own law, as a law called: the other side of a right triangle with long side
/// `long` and a side `side`.
pub fn short_side(long: f64, side: f64) -> f64 {
    LAW.gives(square_root_of(power_of(long, 2) - power_of(side, 2)))
}

/// [`hypotenuse`] and [`leg`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    hypotenuse(&b, b.number(3.), b.number(4.));
    leg(&b, b.number(5.), b.number(3.));
    leg_squared(&b, b.number(5.), b.number(3.));
    long_squared(&b, b.number(3.), b.number(4.));
    b.finish()
}

/// Pythagoras's own law, as a part of another lens's form: the square on the long side,
/// a² + c² (each square the power's), of a right triangle with sides `a` and `c`, marked there
/// as this lens.
pub fn long_squared<'b, T: Unit, D>(
    b: &'b Build<T>,
    a: N<'b, D>,
    c: N<'b, D>,
) -> N<'b, <D as Times<D>>::Out>
where
    D: Dimension + Times<D>,
{
    b.part("pythagoras", "the long side's square", 0., || {
        squared(b, a) + squared(b, c)
    })
}

/// Pythagoras's own law, as a part of another lens's form: the square on the other side,
/// long² − side² (each square the power's), of a right triangle with long side `long` and a
/// side `side`, marked there as this lens (its root left to the caller).
pub fn leg_squared<'b, T: Unit, D>(
    b: &'b Build<T>,
    long: N<'b, D>,
    side: N<'b, D>,
) -> N<'b, <D as Times<D>>::Out>
where
    D: Dimension + Times<D>,
{
    b.part("pythagoras", "the other side's square", 0., || {
        squared(b, long) - squared(b, side)
    })
}
