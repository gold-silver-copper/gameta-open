use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::algebra::{solve, solve_pair};
use crate::math::linear::acting;
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const FIRST_PIVOT: Slider<Pure> = Slider::new(0, Range::new("first pivot", 1., 2.5, 2.).sym("a₁₁"));
const RIGHT_SIDE_ROW_1: Slider<Pure> =
    Slider::new(1, Range::new("right side, row 1", -10., 10., 8.).sym("b₁"));
const RIGHT_SIDE_ROW_2: Slider<Pure> = Slider::new(
    2,
    Range::new("right side, row 2", -12., 12., -11.).sym("b₂"),
);
const RIGHT_SIDE_ROW_3: Slider<Pure> =
    Slider::new(3, Range::new("right side, row 3", -10., 10., -3.).sym("b₃"));

pub(crate) const ELIM_PARAMS: &[Param] = &[
    FIRST_PIVOT.param,
    RIGHT_SIDE_ROW_1.param,
    RIGHT_SIDE_ROW_2.param,
    RIGHT_SIDE_ROW_3.param,
];

const A11: Letter<Pure> = Letter::new("a₁₁");
const M21: Letter<Pure> = Letter::new("m₂₁");
const M31: Letter<Pure> = Letter::new("m₃₁");
const M32: Letter<Pure> = Letter::new("m₃₂");
const A_PRIME_22: Letter<Pure> = Letter::new("a′₂₂");
const A_PRIME_23: Letter<Pure> = Letter::new("a′₂₃");
const B_PRIME_2: Letter<Pure> = Letter::new("b′₂");
const A_PRIME_32: Letter<Pure> = Letter::new("a′₃₂");
const A_SECOND_33: Letter<Pure> = Letter::new("a″₃₃");
const B_SECOND_3: Letter<Pure> = Letter::new("b″₃");
const X1: Letter<Pure> = Letter::new("x₁");
const X2: Letter<Pure> = Letter::new("x₂");
const X3: Letter<Pure> = Letter::new("x₃");
const AX_1: Letter<Pure> = Letter::new("(Ax)₁");

/// The matrix's other entries, row by row (the first is the slider).
const REST: [[f64; 3]; 3] = [[0., 1., -1.], [-3., -1., 2.], [-2., 1., 2.]];

/// Gaussian elimination's steps on a 3 by 3 system: the multipliers, the rows after them,
/// and the unknowns solved back up (each one a linear equation, by its own law).
struct Steps<'b> {
    m21: N<'b, One>,
    m31: N<'b, One>,
    m32: N<'b, One>,
    rows: [(&'static str, N<'b, One>); 8],
    x: [N<'b, One>; 3],
}

/// Two equations, two unknowns, eliminated: m = a₂₁/a₁₁ of row 1 taken from row 2 leaves
/// a′₂₂·x₂ = b′₂; solve it, then back up for x₁ (each a linear equation, by its own law,
/// joined to the first). The multiplier, the new row's entry and right side, and x.
fn eliminate2<'b>(
    b: &'b Build<Pure>,
    m: [[N<'b, One>; 2]; 2],
    rhs: [N<'b, One>; 2],
) -> ([N<'b, One>; 3], [N<'b, One>; 2]) {
    let [[a11, a12], [a21, a22]] = m;
    let [b1, b2] = rhs;
    let mult = a21 / a11;
    let a22p = a22 - mult * a12;
    let b2p = b2 - mult * b1;
    let x2 = solve(b, a22p, b.zero(), b2p);
    let x1 = solve(b, a11, a12 * x2, b1);
    b.join(x1, x2);
    ([mult, a22p, b2p], [x1, x2])
}

/// Take m₂₁ = a₂₁/a₁₁ of row 1 from row 2 and m₃₁ = a₃₁/a₁₁ from row 3; what is left of rows 2
/// and 3 is two equations in x₂ and x₃, eliminated the same way (m₃₂ = a′₃₂/a′₂₂ of the new row
/// 2 from row 3, then x₃, then x₂); then back up for x₁. Gaussian elimination's lens and its
/// entries all compute through it.
fn eliminate<'b>(
    b: &'b Build<Pure>,
    m: Matrix<'b, One, 3, 3>,
    rhs: Vector<'b, One, 3>,
) -> Steps<'b> {
    let [[a11, a12, a13], [a21, a22, a23], [a31, a32, a33]] = m.rows;
    let [b1, b2, b3] = rhs.xs;
    let m21 = a21 / a11;
    let m31 = a31 / a11;
    let a22p = a22 - m21 * a12;
    let a23p = a23 - m21 * a13;
    let b2p = b2 - m21 * b1;
    let a32p = a32 - m31 * a12;
    let a33p = a33 - m31 * a13;
    let b3p = b3 - m31 * b1;
    let ([m32, a33pp, b3pp], [x2, x3]) = eliminate2(b, [[a22p, a23p], [a32p, a33p]], [b2p, b3p]);
    let x1 = solve(b, a11, a12 * x2 + a13 * x3, b1);
    // Solving back up is one law, three times.
    b.join(x1, x3);
    Steps {
        m21,
        m31,
        m32,
        rows: [
            ("a′₂₂", a22p),
            ("a′₂₃", a23p),
            ("b′₂", b2p),
            ("a′₃₂", a32p),
            ("a′₃₃", a33p),
            ("b′₃", b3p),
            ("a″₃₃", a33pp),
            ("b″₃", b3pp),
        ],
        x: [x1, x2, x3],
    }
}

/// Gaussian elimination's own law for two equations, as a part of another lens's form: the x
/// with m·x = rhs (2 by 2), marked there as this lens (its unknowns taken away together).
pub fn eliminated2<'b>(
    b: &'b Build<Pure>,
    m: Matrix<'b, One, 2, 2>,
    rhs: Vector<'b, One, 2>,
) -> Vector<'b, One, 2> {
    let x = b.entry("elimination", || {
        let (_, x) = eliminate2(b, m.rows, rhs.xs);
        marked_as_one(b, &x, "the rows taken from each other", "elimination");
        x
    });
    Vector::new(b, x)
}

/// Gaussian elimination's own law, as a part of another lens's form: the x with m·x = rhs
/// (3 by 3), by the rows taken from one another and solved back up, marked there as this lens
/// (its unknowns taken away together).
pub fn eliminated<'b>(
    b: &'b Build<Pure>,
    m: Matrix<'b, One, 3, 3>,
    rhs: Vector<'b, One, 3>,
) -> Vector<'b, One, 3> {
    let x = b.entry("elimination", || {
        let x = eliminate(b, m, rhs).x;
        marked_as_one(b, &x, "the rows taken from each other", "elimination");
        x
    });
    Vector::new(b, x)
}

/// [`eliminated`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |v: f64| b.number(v);
    let m = Matrix::new(
        &b,
        [
            [n(2.), n(1.), n(0.)],
            [n(1.), n(3.), n(1.)],
            [n(0.), n(1.), n(4.)],
        ],
    );
    eliminated(&b, m, Vector::new(&b, [n(1.), n(2.), n(3.)]));
    let m2 = Matrix::new(&b, [[n(2.), n(1.)], [n(1.), n(3.)]]);
    eliminated2(&b, m2, Vector::new(&b, [n(1.), n(2.)]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("elimination");

/// Gaussian elimination's own law, as a law called: the x with m·x = rhs, each row taken
/// from those below it (the largest pivot first), then solved back up; None when a pivot is
/// zero (no one answer).
pub fn eliminate_of<const K: usize>(m: [[f64; K]; K], rhs: [f64; K]) -> Option<[f64; K]> {
    let mut a: Vec<Vec<f64>> = m
        .iter()
        .zip(rhs)
        .map(|(row, r)| row.iter().copied().chain([r]).collect())
        .collect();
    for col in 0..K {
        let pivot = (col..K).max_by(|&i, &j| {
            let g = |r: usize| {
                a.get(r)
                    .and_then(|row| row.get(col))
                    .map_or(0., |v| v.abs())
            };
            g(i).total_cmp(&g(j))
        })?;
        a.swap(col, pivot);
        let top = a.get(col)?.clone();
        let p = *top.get(col)?;
        if p.abs() < 1e-12 {
            return LAW.gives(None);
        }
        for row in a.iter_mut().skip(col + 1) {
            let f = row.get(col).copied().unwrap_or(0.) / p;
            for (e, t) in row.iter_mut().zip(&top) {
                *e -= f * t;
            }
        }
    }
    let mut x = [0.; K];
    for i in (0..K).rev() {
        let row = a.get(i)?;
        let known: f64 = (i + 1..K)
            .map(|j| row.get(j).copied().unwrap_or(0.) * x.get(j).copied().unwrap_or(0.))
            .sum();
        let v = (row.get(K).copied().unwrap_or(0.) - known) / row.get(i).copied().unwrap_or(1.);
        if let Some(xi) = x.get_mut(i) {
            *xi = v;
        }
    }
    LAW.gives(Some(x))
}

/// Gaussian elimination as a form: A (a typed 3 by 3, its first pivot a slider) and b; the
/// rows taken from each other and solved back up (each unknown a linear equation, by its own
/// law); then A acting on x (by the matrix's own law), which must give b again.
pub fn elimination_form() -> Form {
    let b = Build::<Pure>::new();
    let a11 = b.param::<Pure>(0, "a₁₁");
    let rhs = Vector::new(
        &b,
        [
            b.param::<Pure>(1, "b₁"),
            b.param::<Pure>(2, "b₂"),
            b.param::<Pure>(3, "b₃"),
        ],
    );
    let k = |v: f64| b.number(v);
    let [r0, r1, r2] = REST;
    let m = Matrix::new(
        &b,
        [
            [a11, k(r0[1]), k(r0[2])],
            [k(r1[0]), k(r1[1]), k(r1[2])],
            [k(r2[0]), k(r2[1]), k(r2[2])],
        ],
    );
    let steps = eliminate(&b, m, rhs);
    let name = |n: N<'_, One>, s| b.name::<Pure>(n, s);
    let m21 = name(steps.m21, "m₂₁");
    b.mark(m21, "row 1 taken from row 2", 0., None);
    name(steps.m31, "m₃₁");
    let m32 = name(steps.m32, "m₃₂");
    b.mark(m32, "row 2 taken from row 3", 0., None);
    for (s, n) in steps.rows {
        name(n, s);
    }
    let [x1, x2, x3] = steps.x;
    name(x1, "x₁");
    name(x2, "x₂");
    name(x3, "x₃");
    let back = acting(&b, m, Vector::new(&b, steps.x));
    // Checks, read as rows: no card of their own.
    for (n, s) in back.xs.into_iter().zip(BACK) {
        b.hush(name(n, s));
    }
    b.root(x1);
    b.finish()
}

/// A acting on the answer, each component's name.
const BACK: [&str; 3] = ["(Ax)₁", "(Ax)₂", "(Ax)₃"];

/// The whole matrix as set.
fn matrix(run: &Run) -> [[f64; 3]; 3] {
    let mut a = REST;
    if let Some(first) = a.first_mut().and_then(|r| r.first_mut()) {
        *first = run.get_param(0);
    }
    a
}

/// The right side as set.
fn rhs(run: &Run) -> [f64; 3] {
    [1, 2, 3].map(|i| run.get_param(i))
}

/// The 3 by 3 determinant, by its first row.
fn det3(m: [[f64; 3]; 3]) -> f64 {
    let [[a, b, c], [d, e, f], [g, h, i]] = m;
    a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
}

/// The answer apart from elimination, by Cramer's rule: each unknown the determinant with
/// its column put in place of the right side, over the determinant.
pub(crate) fn cramer(m: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let d = det3(m);
    [0, 1, 2].map(|j| {
        let mut mj = m;
        for (row, bi) in mj.iter_mut().zip(b) {
            if let Some(e) = row.get_mut(j) {
                *e = bi;
            }
        }
        det3(mj) / d
    })
}

/// x₂ and x₃ from the two equations left after row 1 is taken from rows 2 and 3 (the linear
/// system's own law), x₂.
fn by_two_equations(run: &Run) -> f64 {
    let g = |n: &str| val(run, n);
    solve_pair(
        [[g("a′₂₂"), g("a′₂₃")], [g("a′₃₂"), g("a′₃₃")]],
        [g("b′₂"), g("b′₃")],
    )
    .map_or(0., |x| x[0])
}

fn elim_rows(run: &Run) -> Vec<Observable> {
    let want = cramer(matrix(run), rhs(run));
    let names = ["x₁", "x₂", "x₃"];
    let mut rows: Vec<Observable> = names
        .iter()
        .zip(want)
        .map(|(n, w)| Row::new(n, pure(val(run, n))).against(pure(w)).row())
        .collect();
    rows.extend(
        BACK.iter()
            .zip(["(Ax)₁, A acting on x", "(Ax)₂", "(Ax)₃"])
            .zip(rhs(run))
            .map(|((n, s), b)| Row::new(s, pure(val(run, n))).against(pure(b)).row()),
    );
    rows.push(
        Row::new(
            "x₂, from the two equations left",
            pure(by_two_equations(run)),
        )
        .against(pure(cramer(matrix(run), rhs(run))[1]))
        .row(),
    );
    rows.push(Row::new("m₃₂", run.q(M32)).row());
    rows
}

/// The step shown: 0 the system, 1 row 1 taken from the rows below, 2 row 2 from row 3,
/// 3 the last row solved, 4 solved back up; a step every second and a half, then it holds.
fn phase(run: &Run) -> usize {
    (run.t() / 1.5).floor().clamp(0., 4.) as usize
}

/// The augmented matrix at step `p`, from the form.
fn table(run: &Run, p: usize) -> [[f64; 4]; 3] {
    let m = matrix(run);
    let b = rhs(run);
    let g = |n: &str| val(run, n);
    let [r0, r1, r2] = m;
    let row0 = [r0[0], r0[1], r0[2], b[0]];
    let row1 = if p >= 1 {
        [0., g("a′₂₂"), g("a′₂₃"), g("b′₂")]
    } else {
        [r1[0], r1[1], r1[2], b[1]]
    };
    let row2 = match p {
        0 => [r2[0], r2[1], r2[2], b[2]],
        1 => [0., g("a′₃₂"), g("a′₃₃"), g("b′₃")],
        _ => [0., 0., g("a″₃₃"), g("b″₃")],
    };
    [row0, row1, row2]
}

/// Where unknown `k` is written, beside its row.
fn unknown(k: usize) -> [f32; 2] {
    [1.15, 0.3 + k as f32 * 0.12]
}

/// The table's cells on the stage.
fn cell(i: usize, j: usize) -> [f32; 2] {
    let gap = if j == 3 { 0.06 } else { 0. };
    [0.45 + j as f32 * 0.17 + gap, 0.3 + i as f32 * 0.12]
}

fn elim_draw(run: &Run, stage: &mut Stage) {
    let p = phase(run);
    let t = table(run, p);
    // Brackets and the bar before the right side.
    for (x, s) in [(0.38f32, 1f32), (1.08, -1.)] {
        stage.line([x, 0.24], [x, 0.6], 0.002, ink::MUTED, 0.9, 0.);
        stage.line([x, 0.24], [x + s * 0.02, 0.24], 0.002, ink::MUTED, 0.9, 0.);
        stage.line([x, 0.6], [x + s * 0.02, 0.6], 0.002, ink::MUTED, 0.9, 0.);
    }
    stage.line([0.925, 0.25], [0.925, 0.59], 0.0015, ink::DIM, 0.9, 0.);
    let changed = |i: usize| match p {
        1 => i >= 1,
        2 => i == 2,
        _ => false,
    };
    for (i, row) in t.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            let zeroed = j < i && p > j && v.abs() < 1e-12;
            let color = if zeroed {
                ink::DIM
            } else if changed(i) {
                ink::GOLD
            } else if j == 3 {
                ink::COOL
            } else {
                ink::INK
            };
            stage.tag(cell(i, j), crate::short(*v), color, Anchor::Middle);
        }
        if p >= i {
            stage.ring(cell(i, i), 0.035, 0.0025, ink::VIOLET, 0.8, 0.3);
        }
    }
    // Which row is taken from which, and how many times.
    let take = |stage: &mut Stage, from: usize, to: usize, by: f64| {
        let (a, b) = (cell(from, 0), cell(to, 0));
        stage.arrow(
            [a[0] - 0.12, a[1]],
            [b[0] - 0.12, b[1]],
            0.0025,
            ink::GOLD,
            0.85,
            0.3,
        );
        stage.tag(
            [a[0] - 0.14, (a[1] + b[1]) / 2. + 0.015],
            format!("×{}", crate::short(by)),
            ink::GOLD,
            Anchor::End,
        );
    };
    match p {
        1 => {
            take(stage, 0, 1, val(run, "m₂₁"));
            take(stage, 0, 2, val(run, "m₃₁"));
        }
        2 => take(stage, 1, 2, val(run, "m₃₂")),
        _ => {}
    }
    // The unknowns as they are found, from the bottom up.
    for (k, name) in ["x₁", "x₂", "x₃"].iter().enumerate() {
        let found = (k == 2 && p >= 3) || p >= 4;
        let text = if found {
            format!("{name} = {}", crate::short(val(run, name)))
        } else {
            format!("{name} = ?")
        };
        let color = if found { ink::GREEN } else { ink::DIM };
        let at = unknown(k);
        stage.disc([at[0] - 0.03, at[1] - 0.01], 0.008, color, 0.9, 0.4);
        stage.tag(at, text, color, Anchor::Start);
    }
}

fn elim_plot(run: &Run) -> Plot {
    let want = cramer(matrix(run), rhs(run));
    let got: Vec<[f64; 2]> = ["x₁", "x₂", "x₃"]
        .iter()
        .enumerate()
        .map(|(k, n)| [k as f64 + 1., val(run, n)])
        .collect();
    let law: Vec<[f64; 2]> = want
        .iter()
        .enumerate()
        .map(|(k, v)| [k as f64 + 1., *v])
        .collect();
    Plot {
        x: Axis::new("unknown", 0.5, 3.5),
        y: Axis::around("value", got.iter().chain(&law).map(|p| p[1]).chain([0.])),
        series: vec![
            Series::measured("eliminated", Trace::Bars, got, ink::GREEN),
            Series::theory("Cramer's rule", Trace::Dots, law),
        ],
    }
}

fn elim_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let c = |i: usize, j: usize| cell(i, j);
    algebra::places(
        run,
        &[
            A11.at(c(0, 0)),
            M21.at([0.3, 0.36]),
            M31.at([0.3, 0.42]),
            M32.at([0.3, 0.48]),
            A_PRIME_22.at(c(1, 1)),
            A_PRIME_23.at(c(1, 2)),
            B_PRIME_2.at(c(1, 3)),
            A_PRIME_32.at(c(2, 1)),
            A_SECOND_33.at(c(2, 2)),
            B_SECOND_3.at(c(2, 3)),
            X1.at(unknown(0)),
            X2.at(unknown(1)),
            X3.at(unknown(2)),
            AX_1.at([1.15, 0.72]),
        ],
    )
}

pub static ELIMINATION_SPEC: Spec = Spec::new(
    elimination_form,
    elim_rows,
    elim_draw,
    elim_plot,
    elim_places,
);

pub const ELIMINATION: Lens = Lens {
    formula: Some("row-echelon"),
    params: ELIM_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Eliminate again"),
    ..crate::math::spine::lens_of("elimination", |_| formed(&ELIMINATION_SPEC, ELIM_PARAMS))
};
