//! A thin hollow sphere of mass, cut into rings, made of its formulas: in spherical
//! coordinates the ring at angle θ carries the share sin θ·dθ/2 of the mass, the change of
//! coordinates' Jacobian; every point of a ring lies d = √(r² + R² − 2rR·cos θ) from a probe r
//! from the middle, so the ring adds −G·dm/d to the potential and G·dm·(r − R cos θ)/d³ to
//! the pull. Added up, the sphere pulls as if its mass were at its middle when the probe is
//! outside, and the potential is the same everywhere inside, so there it does not pull at all,
//! as Gauss's law says: the pull's flux through a sphere is set by the mass within.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::summed;
use crate::math::calculus::area_of;
use crate::math::number::{square_root, squared};
use crate::math::trigonometry::{cosine, sine};
use crate::math::vector_calculus::{double_integral, in_spherical, outward_flux};
use crate::phys::constants::GRAVITATION;
use crate::phys::gravitation::field_along;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::PI;

/// The rings the sphere is cut into.
pub const RINGS: usize = 48;

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("sphere's mass", 100., 5000., 1000.));
const RADIUS: Slider<Metre> = Slider::new(1, Range::new("sphere's radius", 0.5, 2., 1.));
const PROBE: Slider<Metre> = Slider::new(2, Range::new("probe from the middle", 0.05, 5., 3.));

pub const SHELL_PARAMS: &[Param] = &[MASS.param, RADIUS.param, PROBE.param];

/// The letters of the form, each with the unit it is read in.
const M: Letter<Kilogram> = Letter::new("M");
const R: Letter<Metre> = Letter::new("R");
const P: Letter<Metre> = Letter::new("r");
const GC: Letter<NewtonMetreSquaredPerKilogramSquared> = Letter::new("G");
const PHI: Letter<JoulePerKilogram> = Letter::new("Φ");
const PULL: Letter<MetrePerSecondSquared> = Letter::new("g");
const INSIDE: Letter<Kilogram> = Letter::new("M within r");
const GAUSS: Letter<MetrePerSecondSquared> = Letter::new("G·M within/r²");

/// For each ring k: θ = (k − ½)π/N, dm = M·sin θ/Σ sin θ, d = √(r² + R² − 2rR cos θ);
/// Φ = Σ −G·dm/d, g = Σ G·dm·(r − R cos θ)/d³ (towards the middle). Beside them Gauss's
/// law: the mass within r, M·[R < r], and G·(M within)/r². The root is Φ.
pub fn shell_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let r = b.slider(RADIUS, R);
    let p = b.slider(PROBE, P);
    let g = b.constant_as(GRAVITATION.value(), GC);
    let rings = b.number(RINGS as f64);
    let step = b.number(PI / RINGS as f64);
    let half = b.number(0.5);
    // Ring k at θ = (k − ½)·π/n, its share of the mass sin θ·dθ/2 (the sine's own law), its
    // cos θ (the cosine's).
    let th = b.mul(b.index() - half, step);
    let dm = b.mul4(m, sine(&b, th), step, half);
    let cos = cosine(&b, th);
    // Each point of the ring from the probe: d² = r² + R² − 2rR·cos θ (the power's), d its root
    // (the roots').
    let (p2, r2) = (squared(&b, p), squared(&b, r));
    b.join(r2, p2);
    let two = b.number(2.);
    let d2 = p2 + r2 - b.mul4(two, p, r, cos);
    let d = square_root(&b, d2);
    let pot = -(b.mul(g, dm) / d);
    let toward_middle = p - b.mul(r, cos);
    let pull = b.mul3(g, dm, toward_middle) / b.mul(d2, d);
    // The rings added, by the sum's own law.
    let phi = b.named(summed(&b, rings, pot), PHI);
    let pulls = b.named(summed(&b, rings, pull), PULL);
    b.join(pulls, phi);
    let within = b.named(b.mul(m, b.less(r, p)), INSIDE);
    // Gauss's law: the field of the mass within, as if all at the middle (the gravitational
    // field's own law), its size toward the middle.
    let across = field_along(&b, b.mul(g, within), p);
    b.named(-across, GAUSS);
    b.root(phi);
    b.finish()
}

/// The potential apart: −GM/R inside, −GM/r outside.
fn potential(m: Q<Kilogram>, radius: Q<Metre>, r: Q<Metre>) -> Q<JoulePerKilogram> {
    let far = if r.value() > radius.value() {
        r
    } else {
        radius
    };
    -(GRAVITATION * m / far).to::<JoulePerKilogram>()
}

/// The pull apart, outside: GM/r².
fn point_pull(m: Q<Kilogram>, r: Q<Metre>) -> Q<MetrePerSecondSquared> {
    (GRAVITATION * m / (r * r)).to()
}

/// The potential at the probe as one integral over the whole sphere, −(G·M/4π)∬ sin θ/d dθ dφ,
/// by the double integral's own law.
fn over_sphere(run: &Run) -> Q<JoulePerKilogram> {
    let (gm, radius, r) = (
        GRAVITATION.value() * run.q(M).value(),
        run.q(R).value(),
        run.q(P).value(),
    );
    let at = |th: f64, _: f64| {
        let d = (r * r + radius * radius - 2. * r * radius * th.cos()).sqrt();
        th.sin() / d
    };
    let unit: Q<JoulePerKilogram> = Q::new(1.);
    unit * (-gm / (4. * PI) * double_integral(at, [0., PI], [0., 2. * PI], 96))
}

/// The shell's mass spread smoothly over R/2 either side of R: its density at s from the
/// middle, a bump that holds the sphere's mass (its shells added up by the integral's own
/// law).
fn spread(run: &Run) -> impl Fn(f64) -> f64 {
    let (m, radius) = (run.q(M).value(), run.q(R).value());
    let w = radius / 2.;
    let bump = move |s: f64| {
        let u = (s - radius) / w;
        if u.abs() < 1. {
            (PI * u / 2.).cos().powi(2)
        } else {
            0.
        }
    };
    let held = area_of(|s| 4. * PI * s * s * bump(s), radius - w, radius + w, 64);
    move |s| m / held * bump(s)
}

/// The divergence theorem's own code, run on the probe's sphere with the shell's mass spread
/// smoothly over R/2 either side of R (the same mass, outside the same pull): what it finds,
/// ∭∇·g dV, the field's flux out through that sphere; none when it finds none.
fn flux_found(run: &Run) -> Option<f64> {
    let r = run.q(P).value();
    let rho = spread(run);
    let g = GRAVITATION.value();
    outward_flux(
        |q| -4. * PI * g * rho((q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt()),
        [0., 0., 0.],
        r,
        40,
    )
}

fn rows(run: &Run) -> Vec<Observable> {
    let (m, radius, r) = (run.q(M), run.q(R), run.q(P));
    let rho = spread(run);
    let kilogram: Q<Kilogram> = Q::new(1.);
    let mut out = vec![
        Row::new("potential, rings added", run.q(PHI))
            .against(potential(m, radius, r))
            .row(),
        Row::new("potential, ∬ over the sphere", over_sphere(run))
            .against(potential(m, radius, r))
            .row(),
        // The spread shell's mass, ∭ρ dV over the ball it fills in spherical coordinates (the
        // change of coordinates' own law), against the sphere's mass.
        Row::new(
            "the spread mass, ∭ρ·r²sin θ dr dθ dφ",
            kilogram * in_spherical(|s, _, _| rho(s), 1.5 * radius.value(), 32),
        )
        .against(m)
        .row(),
    ];
    // Well outside the spread shell, the field the divergence theorem's flux gives at the
    // probe, inward over the sphere's 4πr², against the rings' pull.
    if r.value() > 1.5 * radius.value() {
        let unit: Q<MetrePerSecondSquared> = Q::new(1.);
        let area = 4. * PI * r.value() * r.value();
        out.push(match flux_found(run) {
            Some(found) => Row::new(
                "the pull, the flux ∭∇·g dV over 4πr²",
                unit * (-found / area),
            )
            .against(run.q(PULL))
            .checks("divergence-theorem")
            .row(),
            None => Row::new("the divergence theorem finds no flux", unit * 0.).row(),
        });
    }
    // The pull is compared only well outside: inside the law's 0 has no share to be off by,
    // and at the sphere itself the pull jumps.
    if r.value() > 1.1 * radius.value() {
        out.push(
            Row::new("pull, rings added", run.q(PULL))
                .against(point_pull(m, r))
                .row(),
        );
        // Gauss's law against the rings added: the two ways to the pull agree.
        out.push(
            Row::new("pull by Gauss's law", run.q(GAUSS))
                .against(run.q(PULL))
                .row(),
        );
    } else {
        out.push(Row::new("pull, rings added", run.q(PULL)).row());
    }
    out
}

/// The sphere's middle on the stage and stage units a metre.
const MIDDLE: [f32; 2] = [0.3, 0.5];
const SCALE: f32 = 0.12;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (radius, r) = (run.q(R).value() as f32, run.q(P).value() as f32);
    let probe = [MIDDLE[0] + SCALE * r, MIDDLE[1]];
    algebra::places(
        run,
        &[
            M.at([MIDDLE[0], MIDDLE[1] - SCALE * radius - 0.03]),
            R.at([MIDDLE[0] - SCALE * radius / 2., MIDDLE[1] - 0.02]),
            P.at([probe[0], MIDDLE[1] + 0.05]),
            GC.at([MIDDLE[0], MIDDLE[1] + SCALE * radius + 0.05]),
            PHI.at([probe[0], MIDDLE[1] - 0.06]),
            PULL.at([probe[0] - 0.04, MIDDLE[1] - 0.03]),
            INSIDE.at([MIDDLE[0] + 0.03, MIDDLE[1] + 0.03]),
            GAUSS.at([probe[0] + 0.05, MIDDLE[1] + 0.03]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The sphere seen side on, its rings as thin ellipses (a ring at θ is R·sin θ wide and
    // sits R·cos θ along the probe's line); the probe, and the model's pull on it as an arrow
    // towards the middle, as long as against a point mass's pull at the sphere's surface;
    // the dashed sphere through the probe whose flux Gauss's law takes.
    let (radius, r) = (run.q(R).value(), run.q(P).value());
    let k = SCALE * radius as f32;
    stage.ring(MIDDLE, k, kit::pen::LINE, ink::GOLD, 0.9, 0.2);
    for j in (1..=RINGS).step_by(4) {
        let th = (j as f64 - 0.5) * PI / RINGS as f64;
        let x = MIDDLE[0] + k * th.cos() as f32;
        let half = k * th.sin() as f32;
        let ring: Vec<[f32; 2]> = (0..=24)
            .map(|i| {
                let a = 2. * PI * f64::from(i) / 24.;
                [
                    x + 0.12 * half * a.cos() as f32,
                    MIDDLE[1] + half * a.sin() as f32,
                ]
            })
            .collect();
        stage.path(&ring, kit::pen::HAIR, ink::GOLD, 0.5, 0.);
    }
    let probe = [MIDDLE[0] + SCALE * r as f32, MIDDLE[1]];
    let dashed = SCALE * r as f32;
    if dashed > 0.01 {
        let on = |k: f64| kit::at_angle(MIDDLE, dashed, PI * k / 18.);
        for i in (0..36).map(f64::from) {
            stage.line(on(i), on(i + 0.5), kit::pen::HAIR, ink::DIM, 0.7, 0.);
        }
    }
    stage.disc(MIDDLE, 0.005, ink::INK, 1., 0.);
    kit::ball(stage, probe, 0.012, ink::COOL, 0.3);
    let surface = point_pull(run.q(M), run.q(R)).value().max(1e-30);
    let len = 0.15 * (run.q(PULL).value() / surface) as f32;
    if len.abs() > 1e-3 {
        stage.arrow(
            probe,
            [probe[0] - len, probe[1]],
            kit::pen::BOLD,
            ink::HOT,
            1.,
            0.5,
        );
    }
    stage.tag(
        [MIDDLE[0], MIDDLE[1] + 0.32],
        "gold: the sphere's rings; dashed: the sphere through the probe; red: the pull",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (m, radius) = (run.q(M), run.q(R));
    let low = potential(m, radius, radius).value();
    Graph::<Metre, JoulePerKilogram>::new(
        Axis::new("probe from the middle", 0., 5.),
        Axis::new("potential", low * 1.1, 0.),
    )
    .law(move |r| potential(m, radius, r))
    .now((run.q(P), run.q(PHI)), ink::COOL)
    .done()
}

pub static SHELL_SPEC: Spec = Spec::new(shell_form, rows, draw, plot, places);

pub const SHELL_THEOREM: crate::Lens = crate::Lens {
    scale: Some(0),
    params: SHELL_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("shell-theorem", "4A", |_| {
        Box::new(Algebra::new(&SHELL_SPEC, SHELL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn probed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&SHELL_SPEC, SHELL_PARAMS);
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
    fn outside_it_pulls_as_a_point_and_inside_not_at_all() {
        let g = 6.674_30e-11;
        for (mass, radius, r) in [(1000., 1., 3.), (5000., 2., 5.), (100., 0.5, 1.5)] {
            let m = probed(&[mass, radius, r], None);
            // Apart: outside Φ = −GM/r and g = GM/r².
            assert!((m.run.q(PHI).value() / (-g * mass / r) - 1.).abs() < 1e-3);
            assert!((m.run.q(PULL).value() / (g * mass / (r * r)) - 1.).abs() < 1e-3);
        }
        for (mass, radius, r) in [(1000., 1., 0.05), (5000., 2., 1.), (100., 0.5, 0.2)] {
            let m = probed(&[mass, radius, r], None);
            // Inside: Φ = −GM/R, the same everywhere, and no pull.
            assert!((m.run.q(PHI).value() / (-g * mass / radius) - 1.).abs() < 1e-3);
            assert!(m.run.q(PULL).value().abs() < 1e-2 * g * mass / (radius * radius));
            assert!(m.run.q(GAUSS).value().abs() < 1e-30);
        }
    }

    #[test]
    fn taking_away_each_part_breaks_a_row() {
        let form = shell_form();
        for (key, name) in [
            ("sine", "potential, rings added"),
            ("sums", "potential, rings added"),
            ("gravitational-field", "pull by Gauss's law"),
        ] {
            let i = crate::phys::kinematics::measure::switch_of(&form, key);
            let m = probed(&[1000., 1., 3.], i);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.2),
                "{key}"
            );
        }
    }
}
