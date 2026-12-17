//! A probe launched straight away from the sun, made of its formulas: the work to take a
//! kilogram from r₀ out to where the pull is gone, the improper integral ∫GM/r² dr = GM/r₀,
//! sets the escape speed v = √(2GM/r₀); the probe goes out at a share of it, slowed by the pull
//! GM/r², its speed and place moved on by integrals. Its energy a kilogram, ½v² plus the
//! potential −GM/r, stays what it was: below 0 it turns back where the potential meets it,
//! at r₀/(1 − q²); at 0 or above it never does.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::to_infinity;
use crate::math::number::{square_root, squared};
use crate::math::vector_calculus::force_from;
use crate::phys::energy::kept_along;
use crate::phys::gravitation::field_along;
use crate::phys::kinematics::measure::{kept, most, time};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const START: Slider<AstronomicalUnit> = Slider::new(0, Range::new("launched from", 0.3, 2., 1.));
const SHARE: Slider<Percent> = Slider::new(
    1,
    Range::new("launch speed, of the escape speed", 50., 130., 90.).sym("q"),
);

pub const POTENTIAL_PARAMS: &[Param] = &[START.param, SHARE.param];

/// G M of the sun in AU³ a year²: 4π²; a speed of an AU a year squared in J/kg.
const GM_SUN: f64 = 4. * PI * PI;
const GM_Q: Q<AuCubedPerYearSquared> = Q::new(GM_SUN);
const ONE: Q<Pure> = Q::new(1.);
const PER_KG: f64 = (AU_M / YEAR_S) * (AU_M / YEAR_S);

/// The letters of the form, each with the unit it is read in.
const GM: Letter<AuCubedPerYearSquared> = Letter::new("GM");
const R0: Letter<AstronomicalUnit> = Letter::new("r₀");
const Q_PCT: Letter<Percent> = Letter::new("q in %");
const VESC: Letter<AuPerYear> = Letter::new("v_esc");
const V0: Letter<AuPerYear> = Letter::new("v₀");
const R: Letter<AstronomicalUnit> = Letter::new("r");
const V: Letter<AuPerYear> = Letter::new("v");
const A: Letter<AuPerYearSquared> = Letter::new("a");
const PHI: Letter<JoulePerKilogram> = Letter::new("Φ");
const E: Letter<JoulePerKilogram> = Letter::new("E");

/// How far out a run goes before it starts again, in starting distances; how long at most.
const FAR: f64 = 12.;
const LONGEST: f64 = 30.;

/// v_esc = √(2·GM/r₀), v₀ = q·v_esc; r = ∫v dt from r₀, v = ∫a dt from v₀, a = −GM/r²;
/// Φ = −GM/r, E = ½v² + Φ (a kilogram, in J/kg). The root is r.
pub fn potential_form() -> Form {
    let b = Build::<Year>::new();
    let gm = b.constant_as(GM_SUN, GM);
    let r0 = b.slider(START, R0);
    let pct = b.slider(SHARE, Q_PCT);
    let two = b.number(2.);
    let vesc = b.named(square_root(&b, b.mul(two, gm) / r0), VESC);
    let v0 = b.named(b.mul(b.scaled(pct, &[b.convert(1e-2)]), vesc), V0);
    let r = b.named(b.integral::<AstronomicalUnit>(Some(r0)), R);
    let v = b.named(b.integral::<AuPerYear>(Some(v0)), V);
    let a = b.named(field_along(&b, gm, r), A);
    b.feed(v, a);
    b.feed(r, v);
    let si = b.convert(PER_KG);
    let phi = b.named(b.scaled(-(gm / r), &[si]), PHI);
    let half = b.number(0.5);
    let motion = b.scaled(b.mul(half, squared(&b, v)), &[si]);
    b.named(motion + phi, E);
    b.root(r);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("gravitational-potential");

/// The gravitational potential's own law, as a law called: −GM/r, the energy a kilogram has
/// at `r` from a mass of G·M `gm`, none far away.
pub fn potential_of(gm: Q<AuCubedPerYearSquared>, r: Q<AstronomicalUnit>) -> Q<JoulePerKilogram> {
    LAW.gives(-(gm / r).to::<JoulePerKilogram>())
}

/// The run's numbers: where it started, AU, and its share of the escape speed.
fn numbers(run: &Run) -> (f64, f64) {
    (run.q(R0).value(), run.q(Q_PCT).to::<Pure>().value())
}

/// The energy a kilogram apart: GM/r₀·(q² − 1).
fn energy(r0: Q<AstronomicalUnit>, q: Q<Pure>) -> Q<JoulePerKilogram> {
    (GM_Q / r0).to::<JoulePerKilogram>() * (q.value() * q.value() - 1.)
}

/// The speed apart at `r`, by the energy kept: √(q²·2GM/r₀ + 2GM(1/r − 1/r₀)).
fn speed_at(r0: Q<AstronomicalUnit>, q: Q<Pure>, r: Q<AstronomicalUnit>) -> Q<AuPerYear> {
    let q2 = q.value() * q.value();
    let per = ONE / r0 * q2 + ONE / r - ONE / r0;
    (GM_Q * per * 2.).max(Q::new(0.)).sqrt().to()
}

/// Where it turns back, if it does: r₀/(1 − q²).
fn farthest(r0: Q<AstronomicalUnit>, q: Q<Pure>) -> Option<Q<AstronomicalUnit>> {
    (q.value() < 1.).then(|| r0 / (1. - q.value() * q.value()))
}

/// The run's start and share of the escape speed, as quantities.
fn given(run: &Run) -> (Q<AstronomicalUnit>, Q<Pure>) {
    (run.q(R0), run.q(Q_PCT).to())
}

fn rows(run: &Run) -> Vec<Observable> {
    let (r0, q) = given(run);
    let (r, v) = (run.q(R), run.q(V));
    let mut out = vec![
        Row::new("energy a kilogram", run.q(E))
            .against(energy(r0, q))
            .row(),
        Row::new("speed out", v)
            .against(speed_at(r0, q, r) * v.value().signum())
            .row(),
    ];
    let top = most(
        kept::<Year, AstronomicalUnit>(run, R)
            .into_iter()
            .map(|(_, x)| x),
    )
    .unwrap_or(r);
    // Still going out: it goes at least as far as it has (judged once that passes the law's);
    // falling back, or still, the farthest it went is read.
    if let Some(far) = farthest(r0, q) {
        let row = Row::new("farthest it went", top.max(r)).against(far).row();
        out.push(if v.value() > 0. { row.not_by() } else { row });
    }
    out.push(Row::new("time", time::<Year>(run)).row());
    out.push(
        Row::new("Φ, −GM/r", potential_of(GM_Q, r))
            .against(run.q(PHI))
            .row(),
    );
    let (r0v, rv) = (r0.value(), r.value());
    let per_kg: Q<JoulePerKilogram> = Q::new(PER_KG);
    // The work to send a kilogram away for good, ∫GM/r² dr from r₀ on, by the improper
    // integral's own law: GM/r₀.
    out.push(
        Row::new(
            "work to send it away for good",
            per_kg * to_infinity(|s| GM_SUN / (s * s), r0v),
        )
        .against((GM_Q / r0).to())
        .row(),
    );
    // The pull a kilogram feels as the potential's slope, −dΦ/dr, by the potential's own law.
    let pull: Q<AuPerYearSquared> = Q::new(1.);
    let [down, _] = force_from(
        |p: [f64; 2]| -GM_SUN / (p[0] * p[0] + p[1] * p[1]).sqrt(),
        [rv, 0.],
    );
    out.push(
        Row::new("the pull, −dΦ/dr", pull * down)
            .against(run.q(A))
            .row(),
    );
    // The energy a kilogram has kept against the pull since launched, by potential energy's.
    out.push(
        Row::new(
            "kept against the pull, −∫F dr",
            per_kg * kept_along(|s| -GM_SUN / (s * s), r0v, rv),
        )
        .against(run.q(PHI) + (GM_Q / r0).to::<JoulePerKilogram>())
        .row(),
    );
    out
}

fn pace(_: &Run) -> f64 {
    1.
}

fn after(run: &mut Run) {
    let (r0, _) = numbers(run);
    let (r, v) = (run.q(R).value(), run.q(V).value());
    if (v < 0. && r < r0) || r > FAR * r0 || run.t() > LONGEST {
        run.restart();
    }
}

/// The sun on the stage; the potential's picture: its zero line and stage units a J/kg.
const SUN: [f32; 2] = [0.06, 0.3];
const ZERO: f32 = 0.5;
/// Stage units an AU along the line: a run's farthest, FAR starting distances, 0.9 long.
fn along(run: &Run) -> f32 {
    0.9 / (FAR * numbers(run).0) as f32
}
fn deep(run: &Run) -> f32 {
    let (r0, _) = numbers(run);
    0.35 / (GM_SUN / r0 * PER_KG) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r0, _) = numbers(run);
    let r = run.q(R).value();
    let probe = [SUN[0] + along(run) * r as f32, SUN[1]];
    let k = deep(run);
    algebra::places(
        run,
        &[
            GM.at([SUN[0], SUN[1] + 0.05]),
            R0.at([SUN[0] + along(run) * r0 as f32, SUN[1] + 0.05]),
            VESC.at([SUN[0] + along(run) * r0 as f32, SUN[1] - 0.06]),
            Q_PCT.at([SUN[0] + along(run) * r0 as f32 + 0.06, SUN[1] - 0.06]),
            V0.at([SUN[0] + along(run) * r0 as f32 + 0.03, SUN[1] - 0.1]),
            R.at([probe[0], SUN[1] + 0.05]),
            V.at([probe[0] + 0.04, SUN[1] - 0.04]),
            A.at([probe[0] - 0.04, SUN[1] - 0.04]),
            PHI.at([probe[0], ZERO - k * run.q(PHI).value() as f32 + 0.03]),
            E.at([probe[0] + 0.08, ZERO - k * run.q(E).value() as f32 - 0.03]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Above: the sun and the line out from it, the probe at the model's r, its velocity as
    // long as its speed against the escape speed. Below: the potential −GM/r a kilogram (the
    // law's curve), the model's Φ at the probe on it, and the model's energy as a level gold
    // line; where they meet, the probe turns back.
    let (r0, _) = numbers(run);
    let r = run.q(R).value();
    let k = deep(run);
    kit::ball(stage, SUN, 0.025, ink::GOLD, 0.6);
    stage.line(SUN, [0.95, SUN[1]], kit::pen::HAIR, ink::DIM, 0.7, 0.);
    let probe = [SUN[0] + along(run) * r as f32, SUN[1]];
    let vesc = run.q(VESC).value().max(1e-9);
    let len = 0.1 * (run.q(V).value() / vesc) as f32;
    kit::push(stage, probe, [len, 0.], ink::COOL);
    kit::ball(stage, probe, 0.01, ink::INK, 0.3);
    stage.line(
        [SUN[0], ZERO],
        [0.95, ZERO],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    let well: Vec<[f32; 2]> = (0..=120)
        .map(|i| {
            let s = r0 * 0.5 + (FAR * r0) * f64::from(i) / 120.;
            let phi = -GM_SUN / s * PER_KG;
            [
                SUN[0] + along(run) * s as f32,
                (ZERO - k * phi as f32).min(0.98),
            ]
        })
        .filter(|p| p[0] < 0.97)
        .collect();
    stage.path(&well, kit::pen::LINE, ink::VIOLET, 0.9, 0.);
    let e = run.q(E).value() as f32;
    stage.line(
        [SUN[0], ZERO - k * e],
        [0.95, ZERO - k * e],
        kit::pen::FINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    let at = [probe[0], ZERO - k * run.q(PHI).value() as f32];
    kit::ball(stage, at, 0.008, ink::VIOLET, 0.4);
    let (r0q, qq) = given(run);
    if let Some(far) = farthest(r0q, qq).map(Q::value) {
        let x = SUN[0] + along(run) * far as f32;
        if x < 0.95 {
            stage.line(
                [x, SUN[1]],
                [x, ZERO - k * e],
                kit::pen::HAIR,
                ink::GOLD,
                0.6,
                0.,
            );
        }
    }
    stage.tag(
        [0.5, 0.95],
        "violet: the potential −GM/r; gold: the energy a kilogram",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (r0, q) = given(run);
    let g = Graph::<Year, AstronomicalUnit>::new(
        Axis::new("time", 0., LONGEST.min(run.t().max(1.) * 1.2)),
        Axis::new("distance from the sun", 0., FAR * r0.value()),
    )
    .measured("stepped", Trace::Line, kept(run, R), ink::COOL);
    match farthest(r0, q) {
        Some(far) => g.level("turns back at r₀/(1 − q²)", far),
        None => g,
    }
    .done()
}

pub static POTENTIAL_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    pace,
    after: Some(after),
    ..Spec::new(potential_form, rows, draw, plot, places)
};

pub const GRAVITATIONAL_POTENTIAL: crate::Lens = crate::Lens {
    scale: Some(11),
    formula: Some("escape-velocity"),
    params: POTENTIAL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Launch again"),
    ..crate::phys::spine::lens_of("gravitational-potential", "4A", |_| {
        Box::new(Algebra::new(&POTENTIAL_SPEC, POTENTIAL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn launched(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&POTENTIAL_SPEC, POTENTIAL_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_energy_is_kept_and_a_slow_probe_turns_back_where_the_potential_meets_it() {
        for (r0, pct) in [(1., 90.), (0.3, 120.), (2., 50.)] {
            let m = launched(&[r0, pct], None, 20);
            let q: f64 = pct / 100.;
            // Apart: v_esc = √(2GM/r₀), E = GM/r₀·(q² − 1), in AU²/yr² and then J/kg.
            let gm = 4. * PI * PI;
            assert!((m.run.q(VESC).value() - (2. * gm / r0).sqrt()).abs() < 1e-9);
            let e = gm / r0 * (q * q - 1.) * PER_KG;
            assert!(
                (m.run.q(E).value() - e).abs() < 1e-6 * gm / r0 * PER_KG,
                "{r0} {pct}"
            );
        }
        // Launched at half the escape speed from 1 AU it turns back at 1/(1 − ¼) = 4/3 AU.
        let mut m = Algebra::new(&POTENTIAL_SPEC, POTENTIAL_PARAMS);
        m.set(&[1., 50.]);
        let mut top: f64 = 0.;
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
            top = top.max(m.run.q(R).value());
            if m.run.q(V).value() < 0. {
                break;
            }
        }
        assert!((top - 4. / 3.).abs() < 1e-2, "{top}");
    }

    #[test]
    fn taking_away_the_escape_speed_or_the_potential_breaks_a_row() {
        let form = potential_form();
        for (key, name) in [
            ("roots", "energy a kilogram"),
            ("gravitational-field", "energy a kilogram"),
        ] {
            let i = crate::phys::kinematics::measure::switch_of(&form, key);
            let m = launched(&[1., 90.], i, 20);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.2),
                "{key}"
            );
        }
    }
}
