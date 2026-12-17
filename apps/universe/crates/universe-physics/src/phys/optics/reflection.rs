//! Reflection, made of its formulas: a ray going along d meets a mirror whose normal is n;
//! the part of d along n, (d·n)·n, is turned back and the part along the mirror kept, so the
//! ray leaves along r = d − 2(d·n)·n, a linear map of d. It leaves the normal at the angle it
//! came in at, and as long as it came.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{cross_in_plane, dot, toward, turn_stretch_shear};
use crate::math::number::size_of;
use crate::math::trigonometry::angle_to;
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::magnetism::light_speed_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const INCIDENCE: Slider<Degree> = Slider::new(0, Range::new("ray comes in at", 5., 85., 35.));
const TILT: Slider<Degree> = Slider::new(1, Range::new("mirror tilted", -30., 30., 10.));

pub const REFLECTION_PARAMS: &[Param] = &[INCIDENCE.param, TILT.param];

/// The letters of the form, each with the unit it is read in.
const IN: Letter<Degree> = Letter::new("θ_i");
const OUT: Letter<Degree> = Letter::new("θ_r");
const TILTED: Letter<Degree> = Letter::new("tilt");
const DX: Letter<Pure> = Letter::new("dx");
const DY: Letter<Pure> = Letter::new("dy");
const NX: Letter<Pure> = Letter::new("nx");
const NY: Letter<Pure> = Letter::new("ny");
const TWO: Letter<Pure> = Letter::new("2");
const RX: Letter<Pure> = Letter::new("rx");
const RY: Letter<Pure> = Letter::new("ry");

/// The angle between two directions, degrees.
fn between(a: [f64; 2], b: [f64; 2]) -> f64 {
    let cos = (a[0] * b[0] + a[1] * b[1]) / (a[0].hypot(a[1]) * b[0].hypot(b[1])).max(1e-12);
    cos.clamp(-1., 1.).acos().to_degrees()
}

/// n = (−sin tilt, cos tilt), up from the mirror; d comes down at θin from −n, turned with the
/// mirror; r = d − 2(d·n)·n.
pub fn reflection_form() -> Form {
    let b = Build::<Second>::new();
    let theta = b.slider(INCIDENCE, IN);
    let tilt = b.slider(TILT, TILTED);
    // Degrees as radians.
    let rad = |a| b.mul(a, b.convert(std::f64::consts::PI / 180.));
    let (tr, ar) = (rad(tilt), rad(b.sum(&[theta, tilt])));
    let quarter = b.number(std::f64::consts::FRAC_PI_2);
    let one = b.number(1.);
    // The mirror's normal, a quarter turn past its tilt; the ray in, a quarter turn short of
    // its angle: arrows of length one.
    let normal = toward(&b, one, tr + quarter);
    let way_in = toward(&b, one, ar - quarter);
    let [nx, ny] = normal.xs;
    let [dx, dy] = way_in.xs;
    for n in way_in.xs {
        b.join(n, nx);
    }
    b.named(nx, NX);
    b.named(ny, NY);
    b.named(dx, DX);
    b.named(dy, DY);
    let two = b.constant_as(2., TWO);
    b.factor(two, "turned back, not stopped");
    // r = (1 − 2nnᵀ)d: the mirror's linear map, its own law (a turn by twice the tilt after
    // the part along the normal is flipped, 1 − 2 = −1, turned back), applied to the ray.
    let mirror = turn_stretch_shear(&b, b.mul(b.number(2.), tr), one, one - two, b.number(0.));
    let [rx, ry] = mirror.apply(way_in).xs;
    let rx = b.named(rx, RX);
    let ry = b.named(ry, RY);
    // The angle the ray leaves the normal at: between r and n, back from their cross and
    // dot products.
    let cz = cross_in_plane(&b, Vector::new(&b, [rx, ry]), Vector::new(&b, [nx, ny]));
    let along = dot(&b, Vector::new(&b, [rx, ry]), normal);
    b.hush(along);
    b.named(
        b.mul(
            angle_to(&b, size_of(&b, cz), along),
            b.convert(180. / std::f64::consts::PI),
        ),
        OUT,
    );
    b.root(ry);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("reflection");

/// Reflection's own law, as a law called: what a mirror of unit normal `n` adds to a ray of
/// heading `d`, its part along the normal turned back, −2·(d·n)·n.
pub fn turned_back(d: [f64; 2], n: [f64; 2]) -> [f64; 2] {
    let along = d[0] * n[0] + d[1] * n[1];
    LAW.gives([-2. * along * n[0], -2. * along * n[1]])
}

/// A degree, and the ray's own length: the units an angle and a length out are read in.
const DEGREE: Q<Degree> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// The ray in, the ray out and the normal, from the form.
fn rays(run: &Run) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let v = |l: Letter<Pure>| run.q(l).value();
    ([v(DX), v(DY)], [v(RX), v(RY)], [v(NX), v(NY)])
}

fn rows(run: &Run) -> Vec<Observable> {
    let (d, r, _) = rays(run);
    // The law reads the slider, not the form.
    let came = run.slider(INCIDENCE);
    // Light leaves as fast as it came: the wave of fields' c, times its length out over in.
    let c = light_speed_of(PERMEABILITY, PERMITTIVITY);
    let kept = r[0].hypot(r[1]) / d[0].hypot(d[1]).max(1e-12);
    vec![
        Row::new("leaves the normal at", run.q(OUT))
            .against(came)
            .row(),
        Row::new("light's speed out", (c * kept).to::<MegametrePerSecond>())
            .against(LIGHT.to())
            .row(),
        Row::new(
            "length out, of in",
            ONE * (r[0].hypot(r[1]) / d[0].hypot(d[1]).max(1e-12)),
        )
        .against(Q::new(1.))
        .row(),
        Row::new("turned through", DEGREE * between(d, r)).row(),
    ]
}

/// Where the ray meets the mirror on the stage, and a unit of direction's length there.
const HIT: [f32; 2] = [0.8, 0.7];
const LONG: f32 = 0.55;

fn along(from: [f32; 2], d: [f64; 2], k: f32) -> [f32; 2] {
    // The stage's y grows downwards.
    [from[0] + k * d[0] as f32, from[1] - k * d[1] as f32]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (d, r, n) = rays(run);
    let into = along(HIT, [-d[0], -d[1]], 0.35);
    let out = along(HIT, r, 0.35);
    let up = along(HIT, n, 0.42);
    algebra::places(
        run,
        &[
            IN.at(along(HIT, [-d[0], -d[1]], 0.15)),
            TILTED.at(along(HIT, [n[1], -n[0]], 0.4)),
            DX.at([into[0] - 0.06, into[1]]),
            DY.at([into[0] - 0.06, into[1] + 0.05]),
            NX.at([up[0] + 0.06, up[1]]),
            NY.at([up[0] + 0.06, up[1] + 0.05]),
            TWO.at([HIT[0] + 0.1, HIT[1] + 0.1]),
            RX.at([out[0] + 0.06, out[1]]),
            RY.at([out[0] + 0.06, out[1] + 0.05]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The mirror as the tilt has it, its normal dotted; the ray coming in to where it meets
    // the mirror and going out along r; each angle from the normal written by it.
    let (d, r, n) = rays(run);
    let face = [n[1], -n[0]];
    let (a, b) = (along(HIT, face, -0.6), along(HIT, face, 0.6));
    stage.line(a, b, kit::pen::BOLD, ink::WALL, 1., 0.);
    for k in 0..12 {
        let s = -0.6 + 0.1 * k as f32 + 0.05;
        let p = along(HIT, face, s);
        stage.line(
            p,
            along(p, [-n[0] - face[0], -n[1] - face[1]], 0.04),
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
    }
    for k in 0..8 {
        let (p, q) = (
            along(HIT, n, 0.06 * k as f32),
            along(HIT, n, 0.06 * k as f32 + 0.03),
        );
        stage.line(p, q, kit::pen::HAIR, ink::MUTED, 0.9, 0.);
    }
    let from = along(HIT, [-d[0], -d[1]], LONG);
    stage.arrow(from, HIT, kit::pen::LINE, ink::GOLD, 0.95, 0.4);
    let to = along(HIT, r, LONG * r[0].hypot(r[1]) as f32);
    stage.arrow(HIT, to, kit::pen::LINE, ink::HOT, 0.95, 0.4);
    stage.tag(
        along(HIT, [n[0] - d[0], n[1] - d[1]], 0.18),
        format!("{}°", crate::short(between([-d[0], -d[1]], n))),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        along(HIT, [n[0] + r[0], n[1] + r[1]], 0.18),
        format!("{}°", crate::short(between(r, n))),
        ink::HOT,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    // The angle out against the angle in: the law's line, and the ray now.
    let (_, r, n) = rays(run);
    Graph::<Degree, Degree>::new(
        Axis::new("ray comes in at", 0., 90.),
        Axis::new("leaves at", 0., 90.),
    )
    .law(|a| a)
    .measured(
        "the ray",
        Trace::Dots,
        [(run.q(IN), DEGREE * between(r, n))],
        ink::HOT,
    )
    .done()
}

pub static REFLECTION_SPEC: Spec = Spec::new(reflection_form, rows, draw, plot, places);

pub const REFLECTION: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("law-of-reflection"),
    params: REFLECTION_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("reflection", "4D", |_| {
        Box::new(Algebra::new(&REFLECTION_SPEC, REFLECTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&REFLECTION_SPEC, REFLECTION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn the_ray_leaves_the_normal_at_the_angle_it_came_in_at() {
        for v in [[35., 10.], [5., -30.], [85., 30.], [60., 0.]] {
            let a = run(&v, None);
            let (d, r, n) = rays(&a.run);
            // Closed form, worked apart: with the mirror flat (n up), a ray coming in at θ
            // along (sin θ, −cos θ) leaves along (sin θ, cos θ); a tilt turns all three.
            let (t, th) = (v[1].to_radians(), v[0].to_radians());
            let turn = |x: f64, y: f64| [x * t.cos() - y * t.sin(), x * t.sin() + y * t.cos()];
            let want = turn(th.sin(), th.cos());
            assert!(
                (r[0] - want[0]).abs() < 1e-12 && (r[1] - want[1]).abs() < 1e-12,
                "{v:?}"
            );
            assert!((between(r, n) - v[0]).abs() < 1e-9);
            assert!((between(d, r) - (180. - 2. * v[0])).abs() < 1e-9);
        }
    }

    #[test]
    fn without_the_dot_product_or_the_turn_back_a_row_breaks() {
        let v = [35., 10.];
        assert!(off(&run(&v, None), "leaves the normal at") < 1e-9);
        // Parts in order: the arrows, the 2, the map applied, r × n, r·n.
        for i in [1, 4] {
            assert!(off(&run(&v, Some(i)), "leaves the normal at") > 0.5, "{i}");
        }
    }
}
