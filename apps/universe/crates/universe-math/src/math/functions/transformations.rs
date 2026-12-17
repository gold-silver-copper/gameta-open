use crate::algebra::{self, At, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::functions::point_of;
use crate::math::number::{
    at_x, formed, given, held_on, negative_of, size_of, squared, to_the_real, value_of,
};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: which shape, the stretch up, the squeeze across, and the two shifts.
const SHAPE: Slider<Pure> = Slider::new(
    0,
    Range::new("shape (1 square, 2 size, 3 cube)", 1., 3., 1.).whole(),
);
const UP: Slider<Pure> = Slider::new(1, Range::new("stretch up", -2., 2., 1.5).sym("A"));
const ACROSS: Slider<Pure> = Slider::new(2, Range::new("squeeze across", 0.5, 2., 1.).sym("B"));
const RIGHT: Slider<Pure> = Slider::new(3, Range::new("shift right", -3., 3., 1.).sym("h"));
const LIFT: Slider<Pure> = Slider::new(4, Range::new("shift up", -3., 3., -2.).sym("k"));

pub(crate) const TR_PARAMS: &[Param] =
    &[SHAPE.param, UP.param, ACROSS.param, RIGHT.param, LIFT.param];

/// The letters of the form.
const SH: Letter<Pure> = Letter::new("shape");
const A: Letter<Pure> = Letter::new("A");
const B: Letter<Pure> = Letter::new("B");
const H: Letter<Pure> = Letter::new("h");
const K: Letter<Pure> = Letter::new("k");
const X: Letter<Pure> = Letter::new("x");
const XH: Letter<Pure> = Letter::new("x − h");
const U: Letter<Pure> = Letter::new("u");
const FU: Letter<Pure> = Letter::new("f(u)");
const AF: Letter<Pure> = Letter::new("A·f(u)");
const Y: Letter<Pure> = Letter::new("y");

/// Shifting and stretching as a form: a shape f (u² and u³ by the power's own law, |u| by
/// order's), read at u = B·(x − h) (h's negative added: the negatives' own law), then
/// stretched by A and lifted by k: y = A·f(B·(x − h)) + k.
pub fn transformations_form() -> Form {
    let f = Build::<Pure>::new();
    let shape = f.slider(SHAPE, SH);
    let a = f.slider(UP, A);
    let b = f.slider(ACROSS, B);
    let h = f.slider(RIGHT, H);
    let k = f.slider(LIFT, K);
    let x = f.named(f.axis::<Pure>(0), X);
    let xh = f.named(x + negative_of(&f, h), XH);
    let u = f.named(b * xh, U);
    // Which shape: [shape < 1.5], [2.5 < shape], and the one between.
    let is_sq = f.less(shape, f.number(1.5));
    let is_cube = f.less(f.number(2.5), shape);
    let is_abs = f.number(1.) - (is_sq + is_cube);
    let (sq, cube) = (squared(&f, u), to_the_real(&f, u, f.number(3.)));
    // The square and the cube are the power's one part.
    f.join(cube, sq);
    let fu = f.named(
        f.sum(&[is_sq * sq, is_abs * size_of(&f, u), is_cube * cube]),
        FU,
    );
    let stretched = f.named(a * fu, AF);
    let y = f.named(stretched + k, Y);
    f.root(y);
    f.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("transformations");

/// A shape stretched, squeezed and shifted, as a law called: A·f(B·(x − h)) + k for the shape
/// `f` at `x`.
pub fn transformed(f: impl Fn(f64) -> f64, a: f64, b: f64, h: f64, k: f64, x: f64) -> f64 {
    LAW.gives(a * f(b * (x - h)) + k)
}

/// The form's y at `x` with the shape set to `shape`.
fn value_shaped(run: &Run, shape: f64, x: f64) -> f64 {
    let mut params = run.params.clone();
    if let Some(v) = params.first_mut() {
        *v = shape;
    }
    let at = At {
        params: &params,
        ..run.at_here(&[], [x, 0., 0.])
    };
    value_of(run, &run.form.eval(&at), Y.name)
}

/// The shape alone, apart from the form.
fn shape(run: &Run, u: f64) -> f64 {
    match run.get_param(0).round() as i32 {
        1 => u * u,
        2 => u.abs(),
        _ => u * u * u,
    }
}

/// Where the shape's point at u carries to: (h + u/B, A·f(u) + k).
fn image(run: &Run, u: f64) -> [f64; 2] {
    let (a, b, h, k) = (
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
        run.get_param(4),
    );
    [h + u / b, a * shape(run, u) + k]
}

/// The form's y where the shape's points (1, f(1)) and (0, 0) are carried to, (h + u/B,
/// A·f(u) + k), against their heights worked by hand.
fn tr_rows(run: &Run) -> Vec<Observable> {
    let [x1, y1] = image(run, 1.);
    let [x0, y0] = image(run, 0.);
    // Each point read off the graph (the graph's own law).
    let (_, at_x1) = point_of(|x| at_x(run, Y.name, x), x1);
    // |x|'s and x³'s (1, 1) carried the same way, whichever shape is shown.
    let (_, size_x1) = point_of(|x| value_shaped(run, 2., x), x1);
    let (_, cube_x1) = point_of(|x| value_shaped(run, 3., x), x1);
    let (a, k) = (run.get_param(1), run.get_param(4));
    vec![
        Row::new("y where the shape's (1, f(1)) lands", given::<Pure>(at_x1))
            .against(given(y1))
            .row(),
        Row::new("y where |x|'s (1, 1) lands", given::<Pure>(size_x1))
            .against(given(a + k))
            .row(),
        Row::new("y where x³'s (1, 1) lands", given::<Pure>(cube_x1))
            .against(given(a + k))
            .row(),
        Row::new(
            "y where the shape's (0, 0) lands",
            given::<Pure>(at_x(run, Y.name, x0)),
        )
        .against(given(y0))
        .row(),
        Row::new("y at x = 0", given::<Pure>(at_x(run, Y.name, 0.))).row(),
    ]
}

const XS: (f64, f64) = (-5., 5.);
const YS: (f64, f64) = (-8., 8.);
const BOX: Frame = Frame::in_box([0.12, 0.14], [1.48, 0.86], XS, YS);

fn g(p: [f64; 2]) -> [f32; 2] {
    held_on(&BOX, p)
}

fn tr_draw(run: &Run, stage: &mut Stage) {
    super::ticked_axes(stage, &BOX, 5);
    // The shape as it is, faint; then moved, from the form.
    let base = crate::curve(XS.0, XS.1, 160, |u| shape(run, u));
    BOX.curve(stage, &base, 0.002, ink::DIM, 0.9);
    let moved = crate::curve(XS.0, XS.1, 200, |x| at_x(run, Y.name, x));
    BOX.curve(stage, &moved, 0.0035, ink::VIOLET, 0.95);
    // Two points of the shape and where each is carried, the move as an arrow.
    for (u, color) in [(0., ink::GOLD), (1., ink::GREEN)] {
        let from = [u, shape(run, u)];
        let to = image(run, u);
        let (p, q) = (g(from), g(to));
        stage.disc(p, 0.009, color, 0.8, 0.);
        if (p[0] - q[0]).hypot(p[1] - q[1]) > 0.02 {
            stage.arrow(p, q, 0.002, color, 0.75, 0.2);
        }
        stage.disc(q, 0.013, color, 1., 0.7);
        stage.tag(
            [q[0] + 0.02, q[1] - 0.02],
            format!("({}, {})", crate::short(to[0]), crate::short(to[1])),
            color,
            Anchor::Start,
        );
    }
}

fn tr_plot(run: &Run) -> Plot {
    let moved = crate::curve(XS.0, XS.1, 100, |x| at_x(run, Y.name, x));
    let (a, b, h, k) = (
        run.get_param(1),
        run.get_param(2),
        run.get_param(3),
        run.get_param(4),
    );
    let law = crate::curve(XS.0, XS.1, 30, |x| a * shape(run, b * (x - h)) + k);
    Plot {
        x: Axis::new("x", XS.0, XS.1),
        y: Axis::new("y", YS.0, YS.1),
        series: vec![
            Series::measured("y", Trace::Line, moved, ink::VIOLET),
            Series::theory("by hand", Trace::Dots, law),
        ],
    }
}

fn tr_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let [x0, y0] = image(run, 0.);
    let [x1, y1] = image(run, 1.);
    algebra::places(
        run,
        &[
            XH.at(g([x0, 0.])),
            Y.at(g([x1, y1])),
            K.at(g([x0, y0])),
            FU.at(g([1., shape(run, 1.)])),
            AF.at(g([(x0 + x1) / 2., (y0 + y1) / 2.])),
        ],
    )
}

pub static TRANSFORMATIONS_SPEC: Spec =
    Spec::new(transformations_form, tr_rows, tr_draw, tr_plot, tr_places);

pub const TRANSFORMATIONS: Lens = Lens {
    params: TR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("transformations", |_| {
        formed(&TRANSFORMATIONS_SPEC, TR_PARAMS)
    })
};
