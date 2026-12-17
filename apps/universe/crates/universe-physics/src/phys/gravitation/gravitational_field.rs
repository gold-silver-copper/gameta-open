//! The field of a pair of stars, made of its formulas: each star's pull on a kilogram at the
//! probe, g = GM/r², pointing at the star; the field there is the two pulls added as vectors,
//! g⃗ = g⃗₁ + g⃗₂, the same for any mass put there. Around them, the field the same law gives
//! at every point of a grid.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{added, toward};
use crate::math::number::negative_of;
use crate::math::trigonometry::{angle_to, hypotenuse};
use crate::math::vector_calculus::gradient_at;
use crate::phys::gravitation::universal_gravitation::inverse_square_part;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const COMPANION: Slider<Percent> = Slider::new(
    0,
    Range::new("second star's mass, of the first's", 0., 100., 40.).sym("q"),
);
const APART: Slider<AstronomicalUnit> = Slider::new(1, Range::new("stars apart", 0.5, 3., 2.));
const ACROSS: Slider<AstronomicalUnit> = Slider::new(2, Range::new("probe across", -2., 4., 1.));
const UP: Slider<AstronomicalUnit> = Slider::new(3, Range::new("probe up", -2., 2., 1.));

pub const FIELD_PARAMS: &[Param] = &[COMPANION.param, APART.param, ACROSS.param, UP.param];

/// G M of the first star (the sun's) in AU³ a year²: 4π².
const GM_SUN: f64 = 4. * PI * PI;
const GM: Q<AuCubedPerYearSquared> = Q::new(GM_SUN);

/// The letters of the form, each with the unit it is read in.
const Q_PCT: Letter<Percent> = Letter::new("q in %");
const GM1: Letter<AuCubedPerYearSquared> = Letter::new("GM₁");
const GM2: Letter<AuCubedPerYearSquared> = Letter::new("GM₂");
const D: Letter<AstronomicalUnit> = Letter::new("D");
const X: Letter<AstronomicalUnit> = Letter::new("x");
const Y: Letter<AstronomicalUnit> = Letter::new("y");
const R1: Letter<AstronomicalUnit> = Letter::new("r₁");
const R2: Letter<AstronomicalUnit> = Letter::new("r₂");
const G1: Letter<AuPerYearSquared> = Letter::new("g₁");
const G2: Letter<AuPerYearSquared> = Letter::new("g₂");
const GX: Letter<AuPerYearSquared> = Letter::new("gx");
const GY: Letter<AuPerYearSquared> = Letter::new("gy");
const G: Letter<AuPerYearSquared> = Letter::new("|g|");

/// The pull of what has the G·M `G` at the distance `L`: G·M/L².
type Field<G, L> = <G as Per<<L as Times<L>>::Out>>::Out;

/// A mass's pull at a place: the distance, the pull's size, and its arrow.
type Pull<'b, G, L> = (N<'b, L>, N<'b, Field<G, L>>, Vector<'b, Field<G, L>, 2>);

/// The field of a mass `gm` (its G·M) at a place `to` from where it is: its pull on a
/// kilogram, GM/r² by universal gravitation's own law, an arrow pointing at the mass (r by
/// Pythagoras's, its way by the inverse tangent's, the arrow by the vector's).
fn pull_toward<'b, T: Unit, G, L>(
    b: &'b Build<T>,
    gm: N<'b, G>,
    to: [N<'b, L>; 2],
    name: &'static str,
) -> Pull<'b, G, L>
where
    L: Dimension + Times<L>,
    <L as Times<L>>::Out: Root<Out = L>,
    G: Per<<L as Times<L>>::Out>,
    Field<G, L>: Dimension + Times<One, Out = Field<G, L>>,
{
    let [x, y] = to;
    let r = hypotenuse(b, x, y);
    let (_, g) = inverse_square_part(b, gm, r, name);
    let way = angle_to(b, -y, -x);
    (r, g, toward(b, g, way))
}

/// The gravitational field's own law, as a part of another lens's form: the field of a mass
/// `gm` (its G·M) at a place `to` (across, up) from it, an arrow of GM/r² pointing at the
/// mass, in whatever units they are given, marked there as this lens (its components taken
/// away together).
pub fn field_toward<'b, T: Unit, G, L>(
    b: &'b Build<T>,
    gm: N<'b, G>,
    to: [N<'b, L>; 2],
) -> Vector<'b, Field<G, L>, 2>
where
    L: Dimension + Times<L>,
    <L as Times<L>>::Out: Root<Out = L>,
    G: Per<<L as Times<L>>::Out>,
    Field<G, L>: Dimension + Times<One, Out = Field<G, L>>,
{
    b.entry("gravitational-field", || {
        let (_, _, g) = pull_toward(b, gm, to, "the pull, GM/r²");
        let [x, y] = g.xs;
        b.mark(
            x,
            "the field, an arrow at the mass",
            0.,
            Some("gravitational-field"),
        );
        b.join(y, x);
        b.hush(y);
        g
    })
}

/// The gravitational field's own law on a line through the mass, as a part of another lens's
/// form: the field of a mass `gm` (its G·M) at the distance `r` out along the line, GM/r²
/// pointing back at the mass, −GM/r² (its one component; across the line it is none), marked
/// there as this lens.
pub fn field_along<'b, T: Unit, G, L>(
    b: &'b Build<T>,
    gm: N<'b, G>,
    r: N<'b, L>,
) -> N<'b, Field<G, L>>
where
    L: Dimension + Times<L>,
    G: Per<<L as Times<L>>::Out>,
    Field<G, L>: Dimension,
{
    b.part(
        "gravitational-field",
        "the field, back along the line to the mass",
        0.,
        || {
            let (_, g) = inverse_square_part(b, gm, r, "the pull, GM/r²");
            negative_of(b, g)
        },
    )
}

/// [`field_toward`] and [`field_along`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Year>::new();
    let gm = b.constant::<AuCubedPerYearSquared>(39.5, "GM");
    let at = [
        b.constant::<AstronomicalUnit>(1., "x"),
        b.constant::<AstronomicalUnit>(0., "y"),
    ];
    field_toward(&b, gm, at);
    field_along(&b, gm, b.constant::<AstronomicalUnit>(1., "r"));
    b.finish()
}

/// The first star at the origin, the second D along x; GM₂ = GM₁·q; r₁ = |(x, y)|,
/// r₂ = |(x − D, y)| by Pythagoras's own law; g = GM/r² by universal gravitation's; each
/// pull an arrow toward its star (the inverse tangent's and the vector's), the two added head
/// to tail (the vector sum's): (gx, gy); |g| by Pythagoras's. The root is |g|.
pub fn field_form() -> Form {
    let b = Build::<Year>::new();
    let pct = b.slider(COMPANION, Q_PCT);
    let gm1 = b.constant_as(GM_SUN, GM1);
    let gm2 = b.named(b.mul(gm1, b.scaled(pct, &[b.convert(1e-2)])), GM2);
    let d = b.slider(APART, D);
    let x = b.slider(ACROSS, X);
    let y = b.slider(UP, Y);
    let dx = x - d;
    let (r1, g1, one) = pull_toward(&b, gm1, [x, y], "the first star's pull, GM/r²");
    let (r2, g2, two) = pull_toward(&b, gm2, [dx, y], "the second star's pull, GM/r²");
    b.named(r1, R1);
    b.named(r2, R2);
    b.named(g1, G1);
    b.named(g2, G2);
    // One switch for each law, both stars' uses joined.
    b.join(r2, r1);
    b.join(g2, g1);
    for (n, of) in two.xs.into_iter().zip(one.xs) {
        b.join(n, of);
    }
    let [gx, gy] = added(&b, one, &[two]).xs;
    let gx = b.named(gx, GX);
    let gy = b.named(gy, GY);
    let size = b.named(hypotenuse(&b, gx, gy), G);
    b.join(size, r1);
    b.root(size);
    b.finish()
}

/// The field at the probe as the slope of the stars' potential, −∂φ/∂x and −∂φ/∂y with
/// φ = −GM₁/r₁ − GM₂/r₂, by the gradient's own law.
fn by_gradient(run: &Run) -> [Q<AuPerYearSquared>; 2] {
    let (q, d, x, y) = numbers(run);
    let phi = |p: [f64; 2]| {
        let (r1, r2) = (
            (p[0] * p[0] + p[1] * p[1]).sqrt(),
            ((p[0] - d).powi(2) + p[1] * p[1]).sqrt(),
        );
        -GM_SUN / r1 - GM_SUN * q / r2
    };
    let unit: Q<AuPerYearSquared> = Q::new(1.);
    gradient_at(phi, [x, y]).map(|s| unit * -s)
}

/// The field apart at `p`, both stars' pulls added: from each, GM/r² toward it.
fn field(
    q: Q<Pure>,
    d: Q<AstronomicalUnit>,
    p: QV<AstronomicalUnit, 2>,
) -> QV<AuPerYearSquared, 2> {
    let pull = |gm: Q<AuCubedPerYearSquared>, r: QV<AstronomicalUnit, 2>| {
        let n = r.norm().max(Q::new(1e-9));
        QV::along((gm / (n * n)).to::<AuPerYearSquared>(), r.direction()) * -1.
    };
    pull(GM, p) + pull(GM * q.value(), p - QV::of([d, Q::new(0.)]))
}

/// The field the law gives at the probe as the run is set.
fn law_here(run: &Run) -> QV<AuPerYearSquared, 2> {
    field(run.q(Q_PCT).to(), run.q(D), QV::of([run.q(X), run.q(Y)]))
}

/// The run's numbers: the second star's share, the stars apart, the probe's place.
fn numbers(run: &Run) -> (f64, f64, f64, f64) {
    (
        run.q(Q_PCT).to::<Pure>().value(),
        run.q(D).value(),
        run.q(X).value(),
        run.q(Y).value(),
    )
}

fn rows(run: &Run) -> Vec<Observable> {
    let g = law_here(run);
    let [sx, sy] = by_gradient(run);
    vec![
        Row::new("field along x", run.q(GX)).against(g.get(0)).row(),
        Row::new("field along y", run.q(GY)).against(g.get(1)).row(),
        Row::new("along x, the potential's slope", sx)
            .against(run.q(GX))
            .row(),
        Row::new("along y, the potential's slope", sy)
            .against(run.q(GY))
            .row(),
        Row::new("field's size", run.q(G).to::<MetrePerSecondSquared>())
            .against(g.norm().to())
            .row(),
    ]
}

/// The first star on the stage, and stage units an AU.
const SUN: [f32; 2] = [0.28, 0.5];
const SCALE: f32 = 0.13;

fn at(x: f64, y: f64) -> [f32; 2] {
    [SUN[0] + SCALE * x as f32, SUN[1] - SCALE * y as f32]
}

/// A drawn arrow's length for a field of size `g`, AU/yr²: growing as its logarithm.
fn length(g: f64) -> f32 {
    (0.012 * (1. + g / 2.).ln()).min(0.07) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, d, x, y) = numbers(run);
    let probe = at(x, y);
    algebra::places(
        run,
        &[
            GM1.at([SUN[0], SUN[1] + 0.05]),
            Q_PCT.at(at(d, -0.35)),
            GM2.at(at(d, 0.35)),
            D.at(at(d / 2., -0.2)),
            X.at([probe[0], SUN[1] + 0.08]),
            Y.at([probe[0] + 0.04, (probe[1] + SUN[1]) / 2.]),
            R1.at(at(x / 2., y / 2.)),
            R2.at(at((x + d) / 2., y / 2.)),
            G1.at([probe[0] - 0.05, probe[1] - 0.04]),
            G2.at([probe[0] + 0.05, probe[1] - 0.04]),
            GX.at([probe[0] - 0.05, probe[1] + 0.04]),
            GY.at([probe[0] + 0.05, probe[1] + 0.04]),
            G.at([probe[0], probe[1] - 0.07]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A grid of the law's field, faint, each arrow growing with the logarithm of the field's
    // size; the two stars, as big as the cube root of their masses; the probe and the model's
    // field on it, bright, to the same scale.
    let (q, d, x, y) = numbers(run);
    for i in 0..13 {
        for j in 0..9 {
            let (gx_at, gy_at) = (-2. + 0.5 * f64::from(i), -2. + 0.5 * f64::from(j));
            let near1 = gx_at.hypot(gy_at) < 0.3;
            let near2 = (gx_at - d).hypot(gy_at) < 0.3 && q > 0.;
            if near1 || near2 {
                continue;
            }
            let [fx, fy] = field(run.q(Q_PCT).to(), run.q(D), QV::new([gx_at, gy_at])).values();
            let size = fx.hypot(fy);
            if size <= 0. {
                continue;
            }
            let l = length(size);
            let p = at(gx_at, gy_at);
            let (ux, uy) = ((fx / size) as f32, (fy / size) as f32);
            stage.arrow(
                p,
                [p[0] + l * ux, p[1] - l * uy],
                kit::pen::HAIR,
                ink::MUTED,
                0.6,
                0.,
            );
        }
    }
    kit::ball(stage, SUN, 0.03, ink::GOLD, 0.6);
    if q > 0. {
        kit::ball(stage, at(d, 0.), 0.03 * (q.cbrt() as f32), ink::WARM, 0.5);
    }
    let probe = at(x, y);
    let (gx, gy) = (run.q(GX).value(), run.q(GY).value());
    let size = gx.hypot(gy);
    if size > 0. {
        let l = length(size) * 1.6;
        stage.arrow(
            probe,
            [
                probe[0] + l * (gx / size) as f32,
                probe[1] - l * (gy / size) as f32,
            ],
            kit::pen::BOLD,
            ink::COOL,
            1.,
            0.5,
        );
    }
    kit::ball(stage, probe, 0.01, ink::INK, 0.3);
    stage.tag(
        [SUN[0] + SCALE, SUN[1] + 0.3],
        "grey: the law's field over a grid; blue: the model's at the probe",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (q, d, y) = (run.q(Q_PCT).to::<Pure>(), run.q(D), run.q(Y));
    let now = run.q(G).value();
    Graph::<AstronomicalUnit, AuPerYearSquared>::new(
        Axis::new("probe across", -2., 4.),
        Axis::new("field's size", 0., (now * 3.).max(1.)),
    )
    .law(move |across| field(q, d, QV::of([across, y])).norm())
    .now((run.q(X), run.q(G)), ink::COOL)
    .done()
}

pub static FIELD_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(field_form, rows, draw, plot, places)
};

pub const GRAVITATIONAL_FIELD: crate::Lens = crate::Lens {
    scale: Some(11),
    params: FIELD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("gravitational-field", "4A", |_| {
        Box::new(Algebra::new(&FIELD_SPEC, FIELD_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn probed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&FIELD_SPEC, FIELD_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        m.step(crate::dt!(1. / 60.));
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_field_is_the_two_stars_pulls_added() {
        let gm = 4. * PI * PI;
        for (pct, d, x, y) in [(40., 2., 1., 1.), (0., 1., -1., 2.), (100., 3., 1.5, 0.5)] {
            let m = probed(&[pct, d, x, y], None);
            // Apart, star by star: g = GM/r² towards the star.
            let (r1, r2) = (f64::hypot(x, y), f64::hypot(x - d, y));
            let g2 = gm * pct / 100. / (r2 * r2);
            let gx = -gm / (r1 * r1) * x / r1 - g2 * (x - d) / r2;
            let gy = -gm / (r1 * r1) * y / r1 - g2 * y / r2;
            assert!((m.run.q(GX).value() - gx).abs() < 1e-9 * (1. + gx.abs()));
            assert!((m.run.q(GY).value() - gy).abs() < 1e-9 * (1. + gy.abs()));
        }
        // Half way between equal stars the pulls cancel.
        let m = probed(&[100., 2., 1., 0.], None);
        assert!(m.run.q(G).value() < 1e-9);
        // One star: at 1 AU, 4π² AU/yr², about 5.9 mm/s².
        let m = probed(&[0., 2., 1., 0.], None);
        assert!((m.run.q(G).value() / gm - 1.).abs() < 1e-12);
        assert!((m.run.q(G).to::<MetrePerSecondSquared>().value() - 5.93e-3).abs() < 1e-5);
    }

    #[test]
    fn taking_away_each_part_breaks_a_row() {
        let form = field_form();
        for (key, name) in [
            ("universal-gravitation", "field along x"),
            ("vector", "field along x"),
            ("vector-sum", "field along y"),
        ] {
            let i = crate::phys::kinematics::measure::switch_of(&form, key);
            let m = probed(&[40., 2., 1., 1.], i);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.2),
                "{key}"
            );
        }
    }
}
