//! Bohr's atom: an electron circles a nucleus of Z charges, its wave, of wavelength h/mv,
//! fitting a whole number n of times round the orbit. With the nucleus's pull holding it in
//! its circle, that leaves one speed for each n, v = 2πZke²/(nh); its wave λ = h/(mv); the
//! orbit r = nλ/2π; its energy ½mv² − Zke²/r. So r = n²a₀/Z and E = −13.6 eV·Z²/n².
//! The electron is then let go at r with the speed the pull its circle needs holds it round at,
//! √(F·r/m), and its path stepped under the nucleus's pull: the radius it keeps and the energy
//! it has are measured from the path.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{parts_taken, square_root_of, squared};
use crate::math::trigonometry::long_side;
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, PERMITTIVITY, PLANCK};
use crate::phys::dynamics::centripetal;
use crate::phys::electricity::coulomb_push;
use crate::phys::quantum::kernel::with_numbers;
use crate::phys::quantum::matter_wavelength;
use crate::phys::relativity::kernel::{metres, speed};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::{PI, TAU};

/// The orbit's number and the nucleus's charges.
const ORBIT: Slider<Pure> = Slider::new(0, Range::new("orbit's number n", 1., 5., 1.).whole());
const CHARGES: Slider<count::Charges> =
    Slider::new(1, Range::new("charges in the nucleus", 1., 3., 1.).whole());

pub const BOHR_PARAMS: &[Param] = &[ORBIT.param, CHARGES.param];

const H: Letter<JouleSecond> = Letter::new("h");
const M: Letter<Kilogram> = Letter::new("m");
const CHARGE: Letter<Coulomb> = Letter::new("e");
const EPS: Letter<FaradPerMetre> = Letter::new("ε₀");
const N: Letter<Pure> = Letter::new("n");
const Z: Letter<count::Charges> = Letter::new("Z");
const V: Letter<MetrePerSecond> = Letter::new("v");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const R: Letter<Metre> = Letter::new("r");
const KIN: Letter<Joule> = Letter::new("K");
const NEED: Letter<Newton> = Letter::new("F");
const PULL: Letter<Joule> = Letter::new("U");
const E: Letter<Joule> = Letter::new("E");
const WAVES: Letter<Pure> = Letter::new("2πr/λ");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const TURN: Letter<Pure> = Letter::new("θ");
const TWO_PI: Letter<Pure> = Letter::new("2π");
const FOUR_PI: Letter<Pure> = Letter::new("4π");

/// One orbit of Bohr's atom, its cards.
struct Orbit<'b> {
    waves: N<'b, One>,
    v: N<'b, Velocity>,
    lambda: N<'b, Length>,
    r: N<'b, Length>,
    kin: N<'b, Energy>,
    need: N<'b, Force>,
    pull: N<'b, Energy>,
    energy: N<'b, Energy>,
}

/// Orbit `n` about a nucleus of `z` charges: Zke² = Ze²/(4πε₀); v = 2π·Zke²/(n·h); λ = h/(m·v),
/// de Broglie's; r = n·λ/2π; the waves round it 2πr/λ; K = ½mv²; the pull the circle needs
/// mv²/r; U = −Zke²/r; E = K + U.
fn orbit<'b, T: Unit>(b: &'b Build<T>, n: N<'b, One>, z: N<'b, One>) -> Orbit<'b> {
    let h = b.constant_as(PLANCK.value(), H);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    b.hush(m);
    let e = b.constant_as(ELEMENTARY.value(), CHARGE);
    let eps = b.constant_as(PERMITTIVITY.value(), EPS);
    let four_pi = b.constant_as(4. * PI, FOUR_PI);
    b.hush(four_pi);
    let two_pi = b.constant_as(TAU, TWO_PI);
    b.hush(two_pi);
    // The nucleus's Z·e on the electron's e: the product of the two charges.
    let zke2 = b.mul3(z, e, e) / b.mul(four_pi, eps);
    let v = b.mul(two_pi, zke2) / b.mul(n, h);
    let lambda = matter_wavelength(b, b.mul(m, v));
    let r = b.mul(n, lambda) / two_pi;
    let v2 = squared(b, v);
    let kin = b.mul3(b.number(0.5), m, v2);
    let need = centripetal(b, m, v, r);
    // The nucleus's push on the electron at r, Coulomb's, times r: the energy it stores there.
    let pull = -b.mul(coulomb_push(b, b.mul(z, e), e, r), r);
    Orbit {
        waves: b.mul(two_pi, r) / lambda,
        v,
        lambda,
        r,
        kin,
        need,
        pull,
        energy: kin + pull,
    }
}

/// Bohr's own law, as a part of another lens's form: the energy of orbit `n` (a whole number)
/// about a nucleus of `z` charges, built as Bohr's atom builds it, marked there as this lens.
pub fn level<'b, T: Unit>(b: &'b Build<T>, n: N<'b, One>, z: N<'b, One>) -> N<'b, Energy> {
    b.entry("bohr", || {
        let e = orbit(b, n, z).energy;
        b.mark(e, "the orbit's energy, Bohr's", 0., Some("bohr"));
        e
    })
}

/// [`level`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    level(&b, b.number(2.), b.number(1.));
    b.finish()
}

/// The orbit of the sliders, its cards named; ω = v/r; θ = ω·t.
pub fn bohr_form() -> Form {
    let b = Build::<Second>::new();
    let n = b.slider(ORBIT, N);
    let z = b.slider(CHARGES, Z);
    let o = orbit(&b, n, z);
    b.named(o.v, V);
    b.named(o.lambda, LAMBDA);
    b.named(o.r, R);
    b.named(o.kin, KIN);
    b.named(o.need, NEED);
    b.named(o.pull, PULL);
    let energy = b.named(o.energy, E);
    b.named(o.waves, WAVES);
    let omega = b.named(o.v / o.r, OMEGA);
    b.hush(omega);
    let turn = b.named(b.mul(omega, b.t()), TURN);
    b.hush(turn);
    b.root(energy);
    b.finish()
}

const A0: Q<BohrRadius> = Q::new(1.);

/// The laws apart: the orbit n²a₀/Z, the energy −me⁴Z²/(8ε₀²h²n²).
pub fn bohr_radius_law(n: f64, z: f64) -> Q<Nanometre> {
    (A0 * (n * n / z.max(1.))).to()
}

static LAW: Law = Law::new("bohr");

/// Bohr's own law, as a law called: the energy of orbit `n` about a nucleus of `z` charges,
/// worked by the steps Bohr's atom takes ([`orbit`]: the speed, de Broglie's wavelength, the
/// radius, the kinetic energy and Coulomb's pull), never by the closed form −Ry·Z²/n² its rows
/// are set against.
pub fn level_energy(n: f64, z: f64) -> Q<ElectronVolt> {
    let b = Build::<Second>::new();
    let o = orbit(&b, b.number(n), b.number(z));
    let e = b.named(o.energy, E);
    b.root(e);
    let run = Run::new(b.finish(), &[], crate::step!(0.01));
    LAW.gives(run.q(E).to())
}

/// Bohr's law apart: −me⁴Z²/(8ε₀²h²n²).
pub fn bohr_energy_law(n: f64, z: f64) -> Q<ElectronVolt> {
    let e2 = ELEMENTARY * ELEMENTARY;
    let rydberg: Q<Joule> =
        (ELECTRON_MASS * e2 * e2 / (PERMITTIVITY * PERMITTIVITY * PLANCK * PLANCK)).to();
    (-rydberg * (z * z / (8. * n * n))).to()
}

/// The electron's path as the run keeps it in its log: its place (m), its velocity (m/s), the
/// form's time it was stepped to and the radius it was let go at, and the pull's strength over
/// the mass and the speed it was let go with.
fn path(run: &Run) -> Option<(Q<Metre>, Q<Joule>)> {
    let ([x, y], [vx, vy]) = match run.log.as_slice() {
        [p, v, _, _] => (*p, *v),
        _ => return None,
    };
    let rho = metres(x.hypot(y));
    let v = speed(vx.hypot(vy));
    // ½mv² less the pull's Zke²/ρ, Zke² read from the cards as −U·r.
    let kinetic = ELECTRON_MASS * v * v * 0.5;
    let strength = -run.q(PULL) * run.q(R);
    Some((rho, (kinetic - strength / rho.max(Q::new(1e-30))).to()))
}

/// The rows that have a number (see [`with_numbers`]).
fn rows(run: &Run) -> Vec<Observable> {
    let (n, z) = (run.q(N).value(), run.q(Z).value());
    // 2πr/λ is n by the orbit's making (r = nλ/2π), and mv²/r the cards' own: rows of their
    // own, scored against nothing.
    let mut out = vec![
        Row::new("waves round the orbit", run.q(WAVES)).row(),
        Row::new("pull its circle needs, mv²/r", run.q(NEED)).row(),
        // Each level a fraction of the ground level's energy, 1/n² of it, by the fractions'
        // own law, against the cards' energy over the ground level's, apart.
        Row::new(
            "the level, a share of the ground level",
            Q::<Pure>::new(1.) * parts_taken(1, n * n),
        )
        .against((run.q(E) / bohr_energy_law(1., z)).to())
        .row(),
        // The cards' own sum, ½mv² + U, against Bohr's law apart.
        Row::new("energy, from the cards", run.q(E).to::<ElectronVolt>())
            .against(bohr_energy_law(n, z))
            .row(),
    ];
    if let Some((rho, energy)) = path(run) {
        out.insert(
            0,
            Row::new("electron's energy", energy.to::<ElectronVolt>())
                .against(bohr_energy_law(n, z))
                .row(),
        );
        out.insert(
            1,
            Row::new("orbit's radius", rho.to::<Nanometre>())
                .against(bohr_radius_law(n, z))
                .row(),
        );
    }
    with_numbers(out)
}

fn pace(run: &Run) -> f64 {
    // A turn in about two seconds.
    TAU / run.q(OMEGA).value().max(1.) / 2.
}

/// Steps of a turn the path is stepped in.
const STEPS: f64 = 400.;

/// The path stepped on to the run's time (kick, drift, kick, a turn in 400 steps), or let go
/// afresh where the cards start it when the run has begun again; the run again after ten turns.
fn after(run: &mut Run) {
    let t = run.t();
    let r = run.q(R).value();
    // The pull's strength Zke² over the mass, from the cards: the energy it stores at r, −U·r.
    let k = -run.q(PULL).value() * r / ELECTRON_MASS.value();
    // Let go at r with the speed the pull its circle needs holds it round at, √(F·r/m).
    let v0 = square_root_of((run.q(NEED).value() * r / ELECTRON_MASS.value()).max(0.));
    match *run.log.as_slice() {
        [[x, y], [vx, vy], [last, at], from] if t >= last && at == r && from == [k, v0] => {
            let turn = TAU / run.q(OMEGA).value().max(1e-30);
            let n = ((t - last) / (turn / STEPS)).ceil().clamp(1., 1e5);
            let h = (t - last) / n;
            let (mut p, mut v) = ([x, y], [vx, vy]);
            let pull = |p: [f64; 2]| {
                let rho = long_side(p[0], p[1]).max(1e-3 * r);
                let a = -k / (rho * rho * rho);
                [a * p[0], a * p[1]]
            };
            for _ in 0..n as usize {
                let a = pull(p);
                v = [v[0] + 0.5 * h * a[0], v[1] + 0.5 * h * a[1]];
                p = [p[0] + h * v[0], p[1] + h * v[1]];
                let a = pull(p);
                v = [v[0] + 0.5 * h * a[0], v[1] + 0.5 * h * a[1]];
            }
            run.log = vec![p, v, [t, r], [k, v0]];
        }
        _ => run.log = vec![[r, 0.], [0., v0], [t, r], [k, v0]],
    }
    if run.q(TURN).value() > 20. * PI {
        run.again();
    }
}

const MIDDLE: [f32; 2] = [0.55, 0.5];
const RADIUS: f32 = 0.26;
const LADDER: [f32; 2] = [1.15, 1.35];

/// Where the ladder puts an energy: from the lowest level at Z (a little below) up to 0.
fn ladder_y(z: f64, e: Q<ElectronVolt>) -> f32 {
    let low = bohr_energy_law(1., z).value() * 1.08;
    0.15 + 0.7 * (e.value() / low).clamp(0., 1.) as f32
}

fn on_orbit(angle: f64, reach: f32) -> [f32; 2] {
    [
        MIDDLE[0] + reach * angle.cos() as f32,
        MIDDLE[1] - reach * angle.sin() as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let electron = on_orbit(run.q(TURN).value(), RADIUS);
    let z = run.q(Z).value();
    algebra::places(
        run,
        &[
            V.at([electron[0] + 0.05, electron[1]]),
            LAMBDA.at(on_orbit(1.2, RADIUS + 0.06)),
            WAVES.at(on_orbit(2.0, RADIUS + 0.06)),
            R.at([MIDDLE[0] + RADIUS / 2., MIDDLE[1] + 0.03]),
            N.at(on_orbit(2.6, RADIUS + 0.06)),
            OMEGA.at([electron[0] - 0.05, electron[1]]),
            NEED.at(on_orbit(run.q(TURN).value(), RADIUS - 0.07)),
            TURN.at(on_orbit(0.4, RADIUS + 0.06)),
            Z.at([MIDDLE[0], MIDDLE[1] - 0.05]),
            PULL.at([MIDDLE[0] - 0.04, MIDDLE[1] + 0.02]),
            CHARGE.at([MIDDLE[0] + 0.04, MIDDLE[1] - 0.05]),
            EPS.at([MIDDLE[0] - 0.04, MIDDLE[1] - 0.05]),
            KIN.at([LADDER[0], ladder_y(z, run.q(E).to::<ElectronVolt>()) - 0.04]),
            E.at([LADDER[1], ladder_y(z, run.q(E).to::<ElectronVolt>())]),
            H.at([0.1, 0.12]),
            M.at([0.16, 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The orbit, drawn the same size whatever its radius, with a bar of its radius; round it
    // the electron's wave, 2πr/λ of its crests (it closes only if that is whole); the
    // nucleus; the electron where it has turned to; at the right the levels of the law and
    // the energy from the cards.
    let (z, waves) = (run.q(Z).value(), run.q(WAVES).value());
    stage.ring(MIDDLE, RADIUS, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    let wave: Vec<[f32; 2]> = (0..=360)
        .map(|i| {
            let a = TAU * f64::from(i) / 360.;
            on_orbit(a, RADIUS * (1. + 0.07 * (waves * a).cos() as f32))
        })
        .collect();
    kit::glow_path(stage, &wave, 0.002, ink::COOL, 0.9);
    kit::ball(stage, MIDDLE, 0.018 + 0.004 * z as f32, ink::WARM, 0.8);
    kit::ball(
        stage,
        on_orbit(run.q(TURN).value(), RADIUS),
        0.012,
        ink::GOLD,
        1.2,
    );
    let foot = MIDDLE[1] + RADIUS + 0.08;
    stage.line(
        [MIDDLE[0], foot],
        [MIDDLE[0] + RADIUS, foot],
        kit::pen::LINE,
        ink::MUTED,
        0.9,
        0.,
    );
    stage.tag(
        [MIDDLE[0] + RADIUS / 2., foot + 0.04],
        format!(
            "r = {} nm",
            crate::short(run.q(R).to::<Nanometre>().value())
        ),
        ink::MUTED,
        Anchor::Middle,
    );
    for k in 1..=6 {
        let y = ladder_y(z, bohr_energy_law(f64::from(k), z));
        stage.line(
            [LADDER[0], y],
            [LADDER[1], y],
            kit::pen::HAIR,
            ink::COOL,
            0.7,
            0.,
        );
    }
    let y = ladder_y(z, run.q(E).to::<ElectronVolt>());
    stage.line(
        [LADDER[0], y],
        [LADDER[1], y],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.3,
    );
    stage.tag(
        [LADDER[1] + 0.02, y],
        format!("{} eV", crate::short(run.q(E).to::<ElectronVolt>().value())),
        ink::GOLD,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let z = run.q(Z).value();
    Graph::<Pure, ElectronVolt>::new(
        Axis::new("orbit's number n", 1., 5.),
        Axis::new("energy", bohr_energy_law(1., z).value() * 1.1, 0.),
    )
    .law(move |n| bohr_energy_law(n.value(), z))
    .now((run.q(N), run.q(E).to::<ElectronVolt>()), ink::COOL)
    .done()
}

pub static BOHR_SPEC: Spec = Spec {
    h: crate::step!(1e-18),
    pace,
    after: Some(after),
    ..Spec::new(bohr_form, rows, draw, plot, places)
};

pub const BOHR: crate::Lens = crate::Lens {
    scale: Some(-10),
    offer: Some(offered),
    formula: Some("bohr-energy"),
    params: BOHR_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("bohr", "4E", |_| {
        Box::new(Algebra::new(&BOHR_SPEC, BOHR_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_orbits_grow_as_n_squared_and_the_levels_fall_as_one_over_n_squared() {
        for (n, z) in [(1., 1.), (2., 1.), (3., 2.), (5., 3.)] {
            let mut m = Algebra::new(&BOHR_SPEC, BOHR_PARAMS);
            m.set(&[n, z]);
            m.step(crate::dt!(1. / 60.));
            // Closed forms apart: a₀ = 0.052 917 721 nm, the Rydberg energy 13.605 693 eV.
            let r = 0.052_917_721 * n * n / z;
            let e = -13.605_693 * z * z / (n * n);
            assert!(
                (m.run.q(R).to::<Nanometre>().value() / r - 1.).abs() < 1e-6,
                "{n} {z}"
            );
            assert!(
                (m.run.q(E).to::<ElectronVolt>().value() / e - 1.).abs() < 1e-6,
                "{n} {z}"
            );
            assert!((m.run.q(WAVES).value() - n).abs() < 1e-9);
            assert!(m.observables().iter().all(|o| o.off().unwrap_or(0.) < 1e-6));
        }
    }

    #[test]
    fn the_path_the_pull_bends_keeps_bohrs_radius_and_energy() {
        // Let go at n²a₀/Z with the speed mv²/r = Zke²/r² gives, stepped for two turns: the
        // radius and the energy measured from the path stay Bohr's (within the stepping's
        // wobble, a few in ten thousand), and with the nucleus's pull taken away it flies off.
        for (n, z) in [(1., 1.), (3., 2.)] {
            let mut m = Algebra::new(&BOHR_SPEC, BOHR_PARAMS);
            m.set(&[n, z]);
            for _ in 0..240 {
                m.step(crate::dt!(1. / 60.));
            }
            let rows = m.observables();
            for name in ["orbit's radius", "electron's energy"] {
                let row = rows.iter().find(|o| o.name() == name);
                assert!(
                    row.is_some_and(|o| o.off().is_some_and(|off| off < 1e-3)),
                    "{row:?}"
                );
            }
        }
        let mut m = Algebra::new(&BOHR_SPEC, BOHR_PARAMS);
        // The nucleus's pull, after the wave, the square and the pull the circle needs.
        m.switch(3, false);
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
        }
        let rows = m.observables();
        let row = rows.iter().find(|o| o.name() == "orbit's radius");
        assert!(
            row.is_some_and(|o| o.off().is_some_and(|off| off > 0.5)),
            "{row:?}"
        );
    }

    #[test]
    fn without_the_wave_the_square_or_the_pull_a_row_breaks() {
        // Without the wave the orbit has no size: its rows have no number and are not shown.
        let whole = {
            let mut m = Algebra::new(&BOHR_SPEC, BOHR_PARAMS);
            m.step(crate::dt!(1. / 60.));
            m.observables().len()
        };
        for part in 0..4 {
            let mut m = Algebra::new(&BOHR_SPEC, BOHR_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let rows = m.observables();
            let broken =
                rows.len() < whole || rows.iter().any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }

    /// The energy of an orbit called by other lenses is worked through the orbit's steps:
    /// Coulomb's law asked wrong moves it, and it agrees with the closed form apart.
    #[test]
    fn a_level_called_is_worked_by_the_orbit_not_the_closed_form() {
        for (n, z) in [(1., 1.), (2., 1.), (3., 2.)] {
            let (got, law) = (level_energy(n, z).value(), bohr_energy_law(n, z).value());
            assert!((got / law - 1.).abs() < 1e-8, "{n} {z}: {got} {law}");
            let wrong = crate::law::wrong("charges", || level_energy(n, z)).value();
            assert!((wrong / law - 1.).abs() > 0.05, "{n} {z}: {wrong}");
        }
    }
}
