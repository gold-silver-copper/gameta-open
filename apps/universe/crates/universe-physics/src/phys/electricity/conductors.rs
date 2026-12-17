//! Charge spread through a conducting ball, made of its formulas, one shell at a time: the
//! charge Q(r) within the sphere of radius r makes the field E = k·Q(r)/r² there (Gauss's
//! law), which drives the current I = 4πr²·E/ρ out through that sphere, so Q(r) falls as
//! dQ/dt = −I until no charge is left inside and all of it is at the surface.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::squared;
use crate::math::vector_calculus::{laplacian_at, outward_flux};
use crate::phys::constants::PERMITTIVITY;
use crate::phys::electricity::{climbed_by, field_through};
use crate::phys::kinematics::measure::{kept, time};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge put in", -20., 20., 10.));
const RESISTIVITY: Slider<OhmMetre> = Slider::new(1, Range::new("resistivity", 3e10, 3e11, 1e11));

pub const CONDUCTORS_PARAMS: &[Param] = &[CHARGE.param, RESISTIVITY.param];

/// The ball's radius, and the shells it is cut into.
const RADIUS: Q<Centimetre> = Q::new(2.);
const SHELLS: usize = 10;
/// The shell whose sphere the rows read: its radius is 0.9 R.
const WATCHED: usize = SHELLS - 1;

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("Q₀ in nC");
const Q0: Letter<Coulomb> = Letter::new("Q₀");
const RHO: Letter<OhmMetre> = Letter::new("ρ");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const R: Letter<Metre> = Letter::new("r");
const INSIDE: Letter<Coulomb> = Letter::new("Q(r)");
const E: Letter<VoltPerMetre> = Letter::new("E");
const ROUND: Letter<Pure> = Letter::new("4π");
const AREA: Letter<SquareMetre> = Letter::new("4πr²");
const I: Letter<Ampere> = Letter::new("I");
const RATE: Letter<Ampere> = Letter::new("dQ/dt");

/// A conductor's own law, as a part of another lens's form: at rest no field is left inside
/// it (its charge has gone to the surface), so the potential climbed `along` it from where it
/// is held at `held` is none, and every place of it is at `held`; marked there as this lens.
pub fn surface_at<'b, T: Unit>(
    b: &'b Build<T>,
    held: N<'b, <Volt as Unit>::D>,
    along: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Volt as Unit>::D> {
    b.entry("conductors", || {
        let inside = b.constant::<VoltPerMetre>(0., "E inside");
        let v = held - inside * along;
        b.mark(v, "one potential all over it", 0., Some("conductors"));
        v
    })
}

/// [`surface_at`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    surface_at(
        &b,
        b.constant::<Volt>(5., "V"),
        b.constant::<Metre>(0.1, "x"),
    );
    b.finish()
}

/// One shell j of the ball (its sphere of radius r = j·R/n), run as a lattice of n: Q(r) =
/// ∫ dQ/dt dt from Q₀·(r/R)³, E = Q(r)/(ε₀·4πr²), I = 4πr²·E/ρ, dQ/dt = −I inside the ball and 0
/// at its surface, where nothing carries the charge further.
pub fn conductors_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SHELLS));
    let nano = b.convert(1e-9);
    let q0 = b.named(b.scaled(b.slider(CHARGE, QN), &[nano]), Q0);
    let rho = b.slider(RESISTIVITY, RHO);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    let big = b.constant::<Metre>(RADIUS.to::<Metre>().value(), "R");
    b.hush(big);
    let j = b.site();
    let n = b.number(SHELLS as f64);
    let share = j / n;
    let r = b.named(b.mul(share, big), R);
    let start = b.mul4(q0, share, share, share);
    let inside = b.integral::<Coulomb>(Some(start));
    b.named(inside, INSIDE);
    let four_pi = b.constant_as(4. * std::f64::consts::PI, ROUND);
    // What leaves the ball crosses the whole sphere round it: the field out through each
    // square metre added over all 4πr² of them.
    let area = b.named(b.mul(four_pi, squared(&b, r)), AREA);
    // Gauss's law over the sphere: the charge within it, over ε₀, through all of it.
    let e = b.named(field_through(&b, inside, eps, area), E);
    let current = b.named(b.mul(area, e) / rho, I);
    let within = b.less(j, n);
    let rate = b.named(-b.mul(within, current), RATE);
    b.feed(inside, rate);
    b.root(inside);
    b.finish()
}

/// The time the charge inside takes to fall to 1/e: ε₀·ρ, from the sliders.
fn law_time(values: &[f64]) -> Q<Second> {
    (PERMITTIVITY * RESISTIVITY.read(values)).to()
}

/// The law's charge within the sphere of shell `j` at time `t`: Q₀·(j/n)³·e^(−t/ε₀ρ).
fn law_inside(values: &[f64], j: usize, t: Q<Second>) -> Q<Coulomb> {
    let share = (j as f64 / SHELLS as f64).powi(3);
    let fall = (-(t / law_time(values)).value()).exp();
    CHARGE.read(values).to::<Coulomb>() * (share * fall)
}

/// The rows and cards read the sphere at 0.9 R; from the start again after five times ε₀ρ.
fn after(run: &mut Run) {
    run.watch(WATCHED - 1);
    if run.t() > 5. * law_time(&run.params).value() {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let inside = run.q(INSIDE);
    let q0 = CHARGE.read(&run.params).to::<Coulomb>();
    let area: Q<SquareMetre> = {
        let r = RADIUS.to::<Metre>();
        (r * r * (4. * std::f64::consts::PI)).to()
    };
    let surface = |q: Q<Coulomb>| -> Q<CoulombPerSquareMetre> { ((q0 - q) / area).to() };
    // How fast the charge inside goes: the share of it carried out each second, I/Q(r).
    let rate: Q<PerSecond> = if inside.value().abs() > 1e-30 {
        (run.q(I) / inside).to()
    } else {
        Q::new(0.)
    };
    vec![
        Row::new("charge within 0.9 R", inside.to::<Nanocoulomb>())
            .against(law_inside(&run.params, WATCHED, t).to())
            .row(),
        // I/Q(r) = 4πr²·kQ/r²/ρ over Q, 1/(ε₀ρ) at every r: an identity, not scored.
        Row::new("share carried out a second", rate).row(),
        Row::new("outside 0.9 R, a m² of surface", surface(inside)).row(),
        Row::new("potential, the middle to 0.9 R", climbed(run))
            .against(law_climbed(&run.params, t))
            .row(),
        theorem_row(run),
        Row::new("∇²V at 0.45 R, of −ρ/ε₀", ONE * poisson(run))
            .against(ONE)
            .row(),
    ]
}

/// One, and a volt metre: the units a share and a flux are read in.
const ONE: Q<Pure> = Q::new(1.);
const VOLT_METRE: Q<VoltMetre> = Q::new(1.);

/// The charge within each shell's sphere and the field on it, from the run (C, V/m), from
/// the middle out.
fn shells(run: &Run) -> (Vec<f64>, Vec<f64>) {
    let q = super::along_of(run, INSIDE)
        .iter()
        .map(|q| q.value())
        .collect();
    let e = super::along_of(run, E).iter().map(|e| e.value()).collect();
    (q, e)
}

/// The charge's density at `r` (m) from the run's shells, over ε₀: the charge between two
/// spheres over the room between them.
fn density_over_eps(q: &[f64], r: f64) -> f64 {
    let dr = thickness().value();
    let j = (r / dr).ceil().max(1.) as usize;
    let (inner, outer) = (
        q.get(j.wrapping_sub(2)).copied().unwrap_or(0.),
        q.get(j - 1).copied().unwrap_or(0.),
    );
    let (a, b) = ((j - 1) as f64 * dr, j as f64 * dr);
    let room = 4. / 3. * std::f64::consts::PI * (b.powi(3) - a.powi(3));
    (outer - inner) / room / PERMITTIVITY.value()
}

/// What the divergence theorem finds on this run: the flux out of the watched sphere as the
/// charge's density over ε₀ added through the ball within it, against the flux the run's
/// field makes there, E·4πr².
fn theorem_row(run: &Run) -> Observable {
    let (q, e) = shells(run);
    let r = thickness().value() * WATCHED as f64;
    let found = outward_flux(
        |p| density_over_eps(&q, (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()),
        [0.; 3],
        r,
        16,
    );
    let measured = VOLT_METRE
        * (e.get(WATCHED - 1).copied().unwrap_or(0.) * 4. * std::f64::consts::PI * r * r);
    match found {
        Some(v) => Row::new(
            "∭ρ/ε₀ dV within 0.9 R, the divergence theorem's",
            VOLT_METRE * v,
        )
        .against(measured)
        .checks("divergence-theorem")
        .row(),
        None => Row::new("the divergence theorem finds nothing", measured).row(),
    }
}

/// The potential's laplacian halfway out, by its own law, over −ρ/ε₀ there (Poisson's
/// equation): V(r) = −∫₀ʳ E dr′, E between the shells along a straight line.
fn poisson(run: &Run) -> f64 {
    let (q, e) = shells(run);
    let dr = thickness().value();
    let field = |r: f64| {
        let k = r / dr;
        let j = k.floor();
        let below = if j < 1. {
            0.
        } else {
            e.get(j as usize - 1).copied().unwrap_or(0.)
        };
        let above = e.get(j as usize).copied().unwrap_or(below);
        below + (above - below) * (k - j)
    };
    // The potential climbed in from r: the field added over each small piece.
    let v = |r: f64| -> f64 {
        let n = 64;
        let h = r / n as f64;
        -(0..n).map(|i| field((i as f64 + 0.5) * h) * h).sum::<f64>()
    };
    let at = 0.45 * RADIUS.to::<Metre>().value();
    let rho = density_over_eps(&q, at);
    if rho.abs() < 1e-30 {
        return 1.;
    }
    laplacian_at(
        |p: [f64; 3]| v((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()),
        [at, 0., 0.],
        1e-4,
    ) / -rho
}

/// Each shell's thickness.
fn thickness() -> Q<Metre> {
    RADIUS.to::<Metre>() / SHELLS as f64
}

/// The potential from the middle out to the watched sphere: each shell's field across its
/// thickness, by the potential's own law, added.
fn climbed(run: &Run) -> Q<Volt> {
    super::along_of(run, E)
        .into_iter()
        .take(WATCHED)
        .fold(Q::new(0.), |v, e| v + climbed_by(e, thickness()))
}

/// [`climbed`] by the law: each shell's field Q(r)/(4πε₀r²) from the law's charge within it.
fn law_climbed(values: &[f64], t: Q<Second>) -> Q<Volt> {
    (1..=WATCHED).fold(Q::new(0.), |v, j| {
        let r = thickness() * j as f64;
        let e: Q<VoltPerMetre> =
            (law_inside(values, j, t) / (PERMITTIVITY * r * r * (4. * std::f64::consts::PI))).to();
        v + (e * thickness()).to()
    })
}

/// The ball's middle on the stage, and its radius drawn.
const MIDDLE: [f32; 2] = [0.72, 0.5];
const DRAWN: f32 = 0.34;

fn draw(run: &Run, stage: &mut Stage) {
    let along = |l: &str| {
        run.form
            .named(l)
            .map_or_else(|| vec![0.; SHELLS], |i| run.along(i))
    };
    let inside = along(INSIDE.name);
    let fields = along(E.name);
    let q0 = CHARGE.read(&run.params).to::<Coulomb>().value();
    let c = if q0 >= 0. { ink::HOT } else { ink::COOL };
    kit::ball(stage, MIDDLE, DRAWN, kit::shade(ink::WALL, 0.25), 0.15);
    stage.ring(MIDDLE, DRAWN, kit::pen::LINE, ink::WALL, 0.9, 0.);
    // Each shell's charge, Q(r) less what the sphere inside it holds, as dots: 160 for all
    // the charge, spread round the shell.
    let mut below = 0.;
    for (s, q) in inside.iter().enumerate() {
        let held = q - below;
        below = *q;
        let dots = if q0 == 0. {
            0
        } else {
            (held / q0 * 160.).round().max(0.) as usize
        };
        let (r_in, r_out) = (s as f32 / SHELLS as f32, (s + 1) as f32 / SHELLS as f32);
        for k in 0..dots {
            let turn = (k as f32 * 2.399_963) + s as f32;
            let f = ((k * 7 + s * 3) % 11) as f32 / 11.;
            let rr = if s + 1 == SHELLS {
                DRAWN
            } else {
                DRAWN * (r_in + (r_out - r_in) * f)
            };
            let at = [MIDDLE[0] + rr * turn.cos(), MIDDLE[1] + rr * turn.sin()];
            kit::sign(stage, at, 0.009, q0 > 0., c);
        }
    }
    // The field inside, on a ray to the right: an arrow at each shell's sphere, as long as
    // the field there and pointing the way its sign gives.
    let top = fields.iter().map(|e| e.abs()).fold(1e-30, f64::max);
    for (s, e) in fields.iter().enumerate().take(SHELLS - 1) {
        let x = MIDDLE[0] + DRAWN * (s + 1) as f32 / SHELLS as f32;
        let len = (e / top) as f32 * 0.03;
        if len.abs() > 0.002 {
            stage.arrow(
                [x - len / 2., MIDDLE[1] + 0.02],
                [x + len / 2., MIDDLE[1] + 0.02],
                kit::pen::FINE,
                ink::VIOLET,
                0.9,
                0.2,
            );
        }
    }
    let watched = DRAWN * WATCHED as f32 / SHELLS as f32;
    stage.ring(MIDDLE, watched, kit::pen::HAIR, ink::GREEN, 0.7, 0.);
    kit::readout(
        stage,
        [MIDDLE[0], MIDDLE[1] + DRAWN + 0.06],
        format!(
            "within 0.9 R: {}",
            super::quantity_text(run.q(INSIDE).to::<Nanocoulomb>())
        ),
        ink::GREEN,
    );
    kit::note(
        stage,
        format!(
            "a conducting ball, R = {}; arrows: the field inside",
            super::quantity_text(RADIUS)
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let end = 5. * law_time(&values).value();
    let top = CHARGE.read(&values).value().abs().max(1.);
    let inside = kept::<Second, Coulomb>(run, INSIDE);
    Graph::<Second, Nanocoulomb>::new(
        Axis::new("time", 0., end),
        Axis::new("charge within 0.9 R", -top, top),
    )
    .law(move |t| law_inside(&values, WATCHED, t).to())
    .measured(
        "within 0.9 R",
        Trace::Line,
        inside.into_iter().map(|(t, q)| (t, q.to())),
        ink::GREEN,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let watched = DRAWN * WATCHED as f32 / SHELLS as f32;
    algebra::places(
        run,
        &[
            Q0.at([MIDDLE[0], MIDDLE[1] - DRAWN - 0.05]),
            INSIDE.at([MIDDLE[0], MIDDLE[1]]),
            R.at([MIDDLE[0] + watched * 0.5, MIDDLE[1] - 0.02]),
            E.at([MIDDLE[0] + watched * 0.8, MIDDLE[1] + 0.02]),
            AREA.at([MIDDLE[0] - watched * 0.7, MIDDLE[1] - watched * 0.7]),
            I.at([MIDDLE[0] + watched, MIDDLE[1]]),
            RATE.at([MIDDLE[0] - watched, MIDDLE[1]]),
            RHO.at([MIDDLE[0] + 0.1, MIDDLE[1] + DRAWN * 0.5]),
        ],
    )
}

pub static CONDUCTORS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    // The small step where the charge inside the watched sphere falls.
    spots: |_| vec![Some([MIDDLE[0] - DRAWN * 0.9, MIDDLE[1]])],
    ..Spec::new(conductors_form, rows, draw, plot, places)
};

pub const CONDUCTORS: crate::Lens = crate::Lens {
    scale: Some(-2),
    params: CONDUCTORS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("conductors", "4C", |_| {
        Box::new(Algebra::new(&CONDUCTORS_SPEC, CONDUCTORS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_charge_inside_falls_as_e_to_the_minus_t_over_epsilon_rho_and_ends_at_the_surface() {
        let mut m = Algebra::new(&CONDUCTORS_SPEC, CONDUCTORS_PARAMS);
        m.set(&[10., 1e11]);
        // Closed form: τ = 8.854 187 8128e-12 F/m × 1e11 Ω·m = 0.885 s; within 0.9 R,
        // 10 nC × 0.729 × e^(−t/τ); at the surface, all 10 nC.
        let tau = 8.854_187_812_8e-12 * 1e11;
        for _ in 0..120 {
            m.step(crate::dt!(1. / 60.));
        }
        let t = m.run.t();
        let inner = m.run.q(INSIDE).value();
        let want = 10e-9 * 0.729 * (-t / tau).exp();
        assert!((inner / want - 1.).abs() < 1e-2, "{inner} {want} {t}");
        let i = m.run.form.named(INSIDE.name).unwrap_or(0);
        let along = m.run.along(i);
        assert!((along[SHELLS - 1] - 10e-9).abs() < 1e-15, "{along:?}");
        for (s, q) in along.iter().enumerate().take(SHELLS - 1) {
            let want = 10e-9 * ((s + 1) as f64 / 10.).powi(3) * (-t / tau).exp();
            assert!((q / want - 1.).abs() < 1e-2, "{s} {q} {want}");
        }
        // Without Gauss's field (the part after the sphere's square) nothing moves.
        for part in [1] {
            let mut m = Algebra::new(&CONDUCTORS_SPEC, CONDUCTORS_PARAMS);
            m.set(&[10., 1e11]);
            m.switch(part, false);
            for _ in 0..30 {
                m.step(crate::dt!(1. / 60.));
            }
            let t = m.run.t();
            let inner = m.run.q(INSIDE).value();
            let want = 10e-9 * 0.729 * (-t / tau).exp();
            assert!((inner / want - 1.).abs() > 0.1, "{part}: {inner} {want}");
        }
    }
}
