use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::linear::{acting, product_in, product_of, toward};
use crate::math::number::formed;
use crate::math::trigonometry::{cos, cosine, sin, sine};
use crate::math::{pure, val};
use crate::units::{One, Pure, Radian, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const TURN: Slider<Radian> = Slider::new(0, Range::new("turn of the map", -3., 3., 1.).sym("φ"));
const STRETCH_ACROSS: Slider<Pure> =
    Slider::new(1, Range::new("stretch across", 0.3, 2., 1.5).sym("s₁"));
const STRETCH_UP: Slider<Pure> = Slider::new(2, Range::new("stretch up", -1.5, 2., 0.8).sym("s₂"));
const SHEAR: Slider<Pure> = Slider::new(3, Range::new("shear", -1., 1., 0.4).sym("h"));

pub(crate) const MAP_PARAMS: &[Param] = &[
    TURN.param,
    STRETCH_ACROSS.param,
    STRETCH_UP.param,
    SHEAR.param,
];

const M11: Letter<Pure> = Letter::new("m₁₁");
const M21: Letter<Pure> = Letter::new("m₂₁");
const M12: Letter<Pure> = Letter::new("m₁₂");
const M22: Letter<Pure> = Letter::new("m₂₂");
const SIN_TAU_PHI: Letter<Pure> = Letter::new("sin τφ");
const STRETCH_UP_: Letter<Pure> = Letter::new("stretch up");
const SHEAR_: Letter<Pure> = Letter::new("shear");
const GROWN: Letter<Pure> = Letter::new("τ");
const MU_1: Letter<Pure> = Letter::new("(Mu)₁");
const M_U_PLUS_W_1: Letter<Pure> = Letter::new("M(u + w)₁");
const M_U_PLUS_W_2: Letter<Pure> = Letter::new("M(u + w)₂");

/// Seconds the map takes to grow from doing nothing to all of itself and back.
pub(crate) const SWEEP: f64 = 12.;

/// The map M = R(τφ)·D·H grown by τ = (1 − cos(2π·t/12))/2 from doing nothing (τ = 0) to
/// all of itself (τ = 1): first a shear H = [[1, τh], [0, 1]], then the stretches
/// D = [[1 + τ(s₁ − 1), 0], [0, 1 + τ(s₂ − 1)]], then a turn by τφ, R = [[cos, −sin], [sin,
/// cos]] (by the cosine's and the sine's own laws), one after another by the matrix product's
/// own law; its sliders the first four. The linear map's lens and its entry both compute
/// through it.
fn grow(b: &Build<Pure>) -> Matrix<'_, One, 2, 2> {
    let phi = b.param::<Radian>(0, "φ");
    let s1 = b.param::<Pure>(1, "s₁");
    let s2 = b.param::<Pure>(2, "s₂");
    let h = b.param::<Pure>(3, "h");
    let t = b.t();
    let half = b.number(0.5);
    let w = b.constant::<Pure>(TAU / SWEEP, "2π/12");
    let back = cosine(b, w * t);
    let tau = b.named(half - half * back, GROWN);
    let one = b.number(1.);
    let turn = b.name::<Pure>(tau * phi, "turned");
    b.hush(turn);
    let c = b.name::<Pure>(cosine(b, turn), "cos τφ");
    b.join(back, c);
    let s = b.named(sine(b, turn), SIN_TAU_PHI);
    let d1 = b.name::<Pure>(one + tau * (s1 - one), "stretch across");
    let d2 = b.named(one + tau * (s2 - one), STRETCH_UP_);
    b.mark(d2, "the stretch up", 1., None);
    let hh = b.named(tau * h, SHEAR_);
    b.mark(hh, "the shear", 0., None);
    let m = compose(b, [c, s], d1, d2, hh);
    let names = [["m₁₁", "m₁₂"], ["m₂₁", "m₂₂"]];
    for (row, nr) in m.rows.iter().zip(names) {
        for (e, n) in row.iter().zip(nr) {
            b.name::<Pure>(*e, n);
        }
    }
    m
}

/// A shear by `h`, then stretches `d1` across and `d2` up, then the turn whose cosine and sine
/// are `turn`, one after another by the matrix product's own law (the two products one part):
/// the turn after the stretches, then that after the shear (taken the other way, the stretches
/// after the shear, its corner below is 0, which no row could tell from a wrong product).
fn compose<'b, T: Unit>(
    b: &'b Build<T>,
    [c, s]: [N<'b, One>; 2],
    d1: N<'b, One>,
    d2: N<'b, One>,
    h: N<'b, One>,
) -> Matrix<'b, One, 2, 2> {
    let (one, zero) = (b.number(1.), b.zero());
    let shear = Matrix::new(b, [[one, h], [zero, one]]);
    let stretch = Matrix::new(b, [[d1, zero], [zero, d2]]);
    let turned = Matrix::new(b, [[c, -s], [s, c]]);
    let rd = product_in(b, turned, stretch);
    let m = product_in(b, rd, shear);
    b.join(m.rows[0][0], rd.rows[0][0]);
    m
}

/// The linear map's own law, as a part of another lens's form: a shear `h`, then stretches
/// `s1` across and `s2` up, then a turn by `phi` (its cosine and sine by their own laws), one
/// after another, marked there as this lens (its entries taken away together).
pub fn turn_stretch_shear<'b, T: Unit>(
    b: &'b Build<T>,
    phi: N<'b, One>,
    s1: N<'b, One>,
    s2: N<'b, One>,
    h: N<'b, One>,
) -> Matrix<'b, One, 2, 2> {
    let rows = b.entry("linear-map", || {
        let m = compose(b, [cosine(b, phi), sine(b, phi)], s1, s2, h);
        let [[m11, m12], [m21, m22]] = m.rows;
        b.mark(m11, "turned, stretched and sheared", 1., Some("linear-map"));
        for o in [m12, m21, m22] {
            b.join(o, m11);
        }
        m.rows
    });
    Matrix::new(b, rows)
}

/// The linear map's own law, as a part of another lens's form: the map grown by τ from doing
/// nothing to a turn by φ, stretches s₁ and s₂ and a shear h (the form's first four sliders),
/// one after another, marked there as this lens (its entries taken away together).
pub fn grown_map(b: &Build<Pure>) -> Matrix<'_, One, 2, 2> {
    let rows = b.entry("linear-map", || {
        let m = grow(b);
        let [[m11, m12], [m21, m22]] = m.rows;
        b.mark(m11, "the map, grown", 1., Some("linear-map"));
        for o in [m12, m21] {
            b.join(o, m11);
        }
        // Taken away, the map does nothing: its diagonal is 1 and its corners 0.
        b.join(m22, m11);
        m.rows
    });
    Matrix::new(b, rows)
}

/// [`grown_map`] and [`turn_stretch_shear`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    grown_map(&b);
    let k = |x: f64| b.number(x);
    turn_stretch_shear(&b, k(0.5), k(2.), k(1.), k(0.3));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("linear-map");

/// The linear map's own law, as a law called: a shear `h`, then stretches `s1` across and
/// `s2` up, then a turn by `phi`, one after another by the matrix product's own law.
pub fn map_of(phi: f64, s1: f64, s2: f64, h: f64) -> [[f64; 2]; 2] {
    let (c, s) = (cos(phi), sin(phi));
    let dh = product_of([[s1, 0.], [0., s2]], [[1., h], [0., 1.]]);
    LAW.gives(product_of([[c, -s], [s, c]], dh))
}

/// The grown map's τ, turn, stretches and shear at time `t`, apart from the form.
pub(crate) fn grown(run: &Run, t: f64) -> (f64, f64, f64, f64, f64) {
    let tau = (1. - (TAU * t / SWEEP).cos()) / 2.;
    let p = |i: usize| run.get_param(i);
    (
        tau,
        tau * p(0),
        1. + tau * (p(1) - 1.),
        1. + tau * (p(2) - 1.),
        tau * p(3),
    )
}

/// R·D·H written out: [[c·d₁, c·d₁·h − s·d₂], [s·d₁, s·d₁·h + c·d₂]].
pub(crate) fn grown_entries(run: &Run, t: f64) -> [[f64; 2]; 2] {
    let (_, turn, d1, d2, h) = grown(run, t);
    let (s, c) = turn.sin_cos();
    [[c * d1, c * d1 * h - s * d2], [s * d1, s * d1 * h + c * d2]]
}

/// The grown map's entries from the form.
pub(crate) fn entries(run: &Run) -> [[f64; 2]; 2] {
    [["m₁₁", "m₁₂"], ["m₂₁", "m₂₂"]].map(|r| r.map(|n| val(run, n)))
}

pub(crate) fn act(m: [[f64; 2]; 2], v: [f64; 2]) -> [f64; 2] {
    let [[a, b], [c, d]] = m;
    [a * v[0] + b * v[1], c * v[0] + d * v[1]]
}

/// A fixed vector w, and u turning, 0.05 turns a second from its start, rad.
const W: [f64; 2] = [0.6, -0.4];
const U_TURN: f64 = 0.05;
const U_START: f64 = 0.4;

/// u now, apart from the form.
fn u_now(run: &Run) -> [f64; 2] {
    let th = TAU * U_TURN * run.t() + U_START;
    [th.cos(), th.sin()]
}

/// A linear map as a form: the grown map M acting on u turning (by the vector's own law), on
/// w, and on u + w (each by the matrix's own law).
pub fn linear_map_form() -> Form {
    let b = Build::<Pure>::new();
    let m = grow(&b);
    let t = b.t();
    let rate = b.constant::<Pure>(TAU * U_TURN, "2π·0.05");
    let th = b.name::<Pure>(rate * t + b.constant::<Pure>(U_START, "θ₀"), "θ");
    b.hush(th);
    let u = toward(&b, b.number(1.), th);
    let w = Vector::new(&b, W.map(|x| b.number(x)));
    let [mu1, mu2] = acting(&b, m, u).xs;
    b.named(mu1, MU_1);
    b.hush(b.name::<Pure>(mu2, "(Mu)₂"));
    let [mw1, mw2] = acting(&b, m, w).xs;
    b.hush(b.name::<Pure>(mw1, "(Mw)₁"));
    b.hush(b.name::<Pure>(mw2, "(Mw)₂"));
    let [s1, s2] = acting(&b, m, u + w).xs;
    // The matrix acting, three times, is one part.
    b.join(mw1, mu1);
    b.join(s1, mu1);
    b.named(s1, M_U_PLUS_W_1);
    b.named(s2, M_U_PLUS_W_2);
    b.root(s2);
    b.finish()
}

fn map_rows(run: &Run) -> Vec<Observable> {
    let want = grown_entries(run, run.t());
    let got = entries(run);
    let mut rows = Vec::new();
    for (j, (across, up)) in [("M e₁, across", "M e₁, up"), ("M e₂, across", "M e₂, up")]
        .into_iter()
        .enumerate()
    {
        for (i, name) in [across, up].into_iter().enumerate() {
            let (g, w) = (
                got.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.),
                want.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.),
            );
            rows.push(Row::new(name, pure(g)).against(pure(w)).row());
        }
    }
    // The map now on u turning, on w, and on u + w, apart from the form: Mu + Mw.
    let u = u_now(run);
    let (mu, mw) = (act(want, u), act(want, W));
    for (name, law) in [
        ("(Mu)₁", mu[0]),
        ("(Mu)₂", mu[1]),
        ("(Mw)₁", mw[0]),
        ("(Mw)₂", mw[1]),
    ] {
        rows.push(
            Row::new(name, pure(val(run, name)))
                .against(pure(law))
                .row(),
        );
    }
    rows.extend([
        Row::new("M(u + w), across", run.q(M_U_PLUS_W_1))
            .against(pure(mu[0] + mw[0]))
            .row(),
        Row::new("M(u + w), up", run.q(M_U_PLUS_W_2))
            .against(pure(mu[1] + mw[1]))
            .row(),
    ]);
    rows
}

pub(crate) const PLANE: Plane = Plane::new([0.8, 0.52], 0.44, 3.);

/// The grid's lines through whole points out to 2, and their images under `m`.
pub(crate) fn draw_grid_image(p: &Plane, stage: &mut Stage, m: [[f64; 2]; 2]) {
    for k in -2..=2 {
        let k = f64::from(k);
        let (a, b) = (act(m, [k, -2.]), act(m, [k, 2.]));
        let (c, d) = (act(m, [-2., k]), act(m, [2., k]));
        let alpha = if k == 0. { 0.9 } else { 0.45 };
        p.line(stage, a, b, ink::VIOLET, alpha);
        p.line(stage, c, d, ink::COOL, alpha);
    }
}

fn map_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let m = entries(run);
    draw_grid_image(&p, stage, m);
    let circle: Vec<[f64; 2]> = unit_circle().map(|v| act(m, v)).collect();
    p.path(stage, &circle, ink::GOLD, 0.0016);
    let (e1, e2) = (act(m, [1., 0.]), act(m, [0., 1.]));
    p.arrow(stage, [0., 0.], e1, ink::VIOLET, 0.005);
    p.arrow(stage, [0., 0.], e2, ink::COOL, 0.005);
    stage.tag(
        p.to(e1.map(|x| x * 1.15)),
        "M e₁",
        ink::VIOLET,
        Anchor::Middle,
    );
    stage.tag(
        p.to(e2.map(|x| x * 1.15)),
        "M e₂",
        ink::COOL,
        Anchor::Middle,
    );
    let mu = [val(run, "(Mu)₁"), val(run, "(Mu)₂")];
    let muw = [val(run, "M(u + w)₁"), val(run, "M(u + w)₂")];
    p.arrow(stage, [0., 0.], mu, ink::INK, 0.003);
    p.arrow(stage, mu, muw, ink::MUTED, 0.003);
    stage.disc(p.to(muw), 0.011, ink::GOLD, 1., 0.8);
    stage.tag(
        [0.8, 0.04],
        format!("τ = {}", crate::short(val(run, "τ"))),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn map_plot(run: &Run) -> Plot {
    let traced = run.paired_history(M_U_PLUS_W_1, M_U_PLUS_W_2);
    let now = grown_entries(run, run.t());
    let law: Vec<[f64; 2]> = unit_circle()
        .map(|[x, y]| act(now, [x + W[0], y + W[1]]))
        .collect();
    Plot {
        x: Axis::new("across", -3.5, 3.5),
        y: Axis::new("up", -3.5, 3.5),
        series: vec![
            Series::measured("M(u + w)", Trace::Line, traced, ink::GOLD),
            Series::theory("Mu + Mw, as it is now", Trace::Line, law),
        ],
    }
}

fn map_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let m = entries(run);
    let (e1, e2) = (act(m, [1., 0.]), act(m, [0., 1.]));
    let mu = [val(run, "(Mu)₁"), val(run, "(Mu)₂")];
    let muw = [val(run, "M(u + w)₁"), val(run, "M(u + w)₂")];
    algebra::places(
        run,
        &[
            M11.at(p.to([e1[0], 0.])),
            M21.at(p.to(e1)),
            M12.at(p.to([e2[0], 0.])),
            M22.at(p.to(e2)),
            SIN_TAU_PHI.at(p.to(e1.map(|x| x * 0.5))),
            STRETCH_UP_.at(p.to(e2.map(|x| x * 0.5))),
            SHEAR_.at(p.to([e2[0] * 0.8, e2[1] * 0.8])),
            GROWN.at([0.8, 0.04]),
            MU_1.at(p.to(mu)),
            M_U_PLUS_W_1.at(p.to(muw)),
        ],
    )
}

pub static LINEAR_MAP_SPEC: Spec =
    Spec::new(linear_map_form, map_rows, map_draw, map_plot, map_places);

pub const LINEAR_MAP: Lens = Lens {
    params: MAP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("linear-map", |_| formed(&LINEAR_MAP_SPEC, MAP_PARAMS))
};
