//! A planet round a sun, made of its formulas: its place moved on by its speed, its speed by
//! the sun's pull g = GM·(1/r)·(1/r) along −r̂. The period measured from its crossings comes
//! out as Kepler's third law, T² = a³ in years and astronomical units; with one factor 1/r
//! taken away the pull falls as the inverse distance, the orbit turns as it goes and the law
//! fails.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::differential::euler_step;
use crate::math::linear::toward;
use crate::math::number::square_root;
use crate::math::trigonometry::{angle_to, conic_r, hypotenuse, to_polar};
use crate::phys::gravitation::potential_of;
use crate::phys::gravitation::universal_gravitation::inverse_square_part;
use crate::phys::kinematics::measure::{kept, logged, most, swing_period, time};
use crate::phys::rotation::angular_momentum;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const START: Slider<AstronomicalUnit> = Slider::new(0, Range::new("starts at", 0.5, 3., 0.6));
const SHARE: Slider<Pure> =
    Slider::new(1, Range::new("speed, share of a circle's", 0.75, 1.25, 0.9));

const ORBIT_PARAMS: &[Param] = &[START.param, SHARE.param];
/// G M of the sun in AU³ a year²: 4π².
const FOUR_PI_SQUARED: f64 = 4. * PI * PI;
const GM_SUN: Q<AuCubedPerYearSquared> = Q::new(FOUR_PI_SQUARED);

/// The letters of the form, each with the unit it is read in.
const R0: Letter<AstronomicalUnit> = Letter::new("r₀");
const S: Letter<Pure> = Letter::new("s");
const GM: Letter<AuCubedPerYearSquared> = Letter::new("GM");
const X: Letter<AstronomicalUnit> = Letter::new("x");
const Y: Letter<AstronomicalUnit> = Letter::new("y");
const VX: Letter<AuPerYear> = Letter::new("vx");
const VY: Letter<AuPerYear> = Letter::new("vy");
const R: Letter<AstronomicalUnit> = Letter::new("r");
const G: Letter<AuPerYearSquared> = Letter::new("g");
const AX: Letter<AuPerYearSquared> = Letter::new("ax");
const AY: Letter<AuPerYearSquared> = Letter::new("ay");

/// x = ∫vx dt from r₀, y = ∫vy dt, vx = ∫ax dt, vy = ∫vy dt from s·√(GM/r₀),
/// r = √(x² + y²), g = GM/r² (universal gravitation's pull), ax = −g·x/r, ay = −g·y/r.
pub fn orbit_form() -> Form {
    let b = Build::<Year>::new();
    let r0 = b.slider(START, R0);
    let share = b.slider(SHARE, S);
    let gm = b.constant_as(GM_SUN.value(), GM);
    let x = b.named(b.integral::<AstronomicalUnit>(Some(r0)), X);
    let y = b.integral_as(Y);
    let r = b.named(hypotenuse(&b, x, y), R);
    let (_, g) = inverse_square_part(&b, gm, r, "the sun's pull, GM/r²");
    let g = b.named(g, G);
    // The speed a circle at r₀ needs, √(GM/r₀) (the roots' own law); sent off at its share.
    let vc = square_root(&b, gm / r0);
    let vy0 = b.mul(share, vc);
    let vx = b.integral_as(VX);
    let vy = b.named(b.integral::<AuPerYear>(Some(vy0)), VY);
    // The pull an arrow toward the sun (the inverse tangent's and the vector's).
    let way = angle_to(&b, -y, -x);
    let [ax, ay] = toward(&b, g, way).xs;
    let ax = b.named(ax, AX);
    let ay = b.named(ay, AY);
    b.feed(vx, ax);
    b.feed(vy, ay);
    b.feed(x, vx);
    b.feed(y, vy);
    b.root(y);
    b.finish()
}

/// Nearest and farthest from the sun in the path kept.
fn reach(run: &Run) -> (Q<AstronomicalUnit>, Q<AstronomicalUnit>) {
    let rs: Vec<Q<AstronomicalUnit>> = kept::<Year, AstronomicalUnit>(run, R)
        .into_iter()
        .map(|(_, r)| r)
        .collect();
    let near = rs.iter().copied().reduce(Q::min).unwrap_or(run.q(R));
    (near, most(rs).unwrap_or(run.q(R)))
}

/// Half the long axis, measured: halfway between nearest and farthest.
fn semi_major(run: &Run) -> Q<AstronomicalUnit> {
    let (n, f) = reach(run);
    (n + f) * 0.5
}

/// The time between its last two crossings of the line through the sun, going up.
fn period(run: &Run) -> Option<Q<Year>> {
    swing_period(run, Y)
}

/// The orbit's ends apart: let go square to the sun at r₀ at s times a circle's speed, its
/// other end is r₀·s²/(2 − s²) from the sun (by the energy and the angular momentum kept).
fn apsides(run: &Run) -> (Q<AstronomicalUnit>, Q<AstronomicalUnit>) {
    let (r0, s) = (run.q(R0), run.q(S).value());
    let other = r0 * (s * s / (2. - s * s));
    (r0.min(other), r0.max(other))
}

/// Half the long axis apart: halfway between the orbit's ends.
fn law_semi_major(run: &Run) -> Q<AstronomicalUnit> {
    let (n, f) = apsides(run);
    (n + f) * 0.5
}

/// Kepler's third law, T = 2π √(a³ / GM), computed from the long axis.
fn kepler(a: Q<AstronomicalUnit>) -> Q<Year> {
    ((a * a * a / GM_SUN).sqrt().to::<Year>()) * (2. * PI)
}

/// A year in about three seconds.
fn pace(_: &Run) -> f64 {
    0.35
}

/// The longest run before it starts again.
const LONGEST: Q<Year> = Q::new(30.);

fn after(run: &mut Run) {
    if let Some(t) = period(run) {
        let a = semi_major(run).value();
        run.log.retain(|q| (q[0] - a).abs() > 0.02);
        run.log.push([a, t.value()]);
    }
    if time::<Year>(run) > LONGEST {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (near, far) = reach(run);
    let (law_near, law_far) = apsides(run);
    // Once it has flown a whole turn by Kepler's time, its nearest and farthest are the
    // orbit's ends.
    let round = time::<Year>(run) >= kepler(law_semi_major(run));
    let (near, far) = (Row::new("nearest", near), Row::new("farthest", far));
    let mut out = if round {
        vec![near.against(law_near).row(), far.against(law_far).row()]
    } else {
        vec![near.row(), far.row()]
    };
    // Not round once yet: a period is two upward crossings, which come within two periods of
    // any start, so its period is past half the time flown (judged once Kepler's for the
    // orbit as set is passed).
    out.push(match period(run) {
        Some(t) => Row::new("period", t).against(kepler(semi_major(run))).row(),
        None => Row::new("period", time::<Year>(run) * 0.5)
            .against(kepler(law_semi_major(run)))
            .row()
            .not_by(),
    });
    out.push(Row::new("time flown", time::<Year>(run)).row());
    out.extend(kept_by_laws(run));
    // With a part taken away a law may have no number to give (at the sun itself): no row.
    out.retain(|o| o.value().is_finite());
    out
}

/// The step Euler's method is asked to take, a year's sixtieth.
const STEP: f64 = 1. / 60.;

/// What the laws say the orbit keeps and is: its angular momentum and its energy a kilogram
/// (by angular momentum's and the gravitational potential's own laws), its distance as the
/// conic's r(θ) at its polar angle (the conic's and polar coordinates'), and its speed a step
/// on (Euler's method's).
fn kept_by_laws(run: &Run) -> Vec<Observable> {
    let (r0, s) = (run.q(R0), run.q(S).value());
    let v0: Q<AuPerYear> = (GM_SUN / r0).sqrt().to::<AuPerYear>() * s;
    let kg: Q<Kilogram> = Q::new(1.);
    let place = QV::of([run.q(X).to::<Metre>(), run.q(Y).to::<Metre>(), Q::new(0.)]);
    let going = QV::of([
        (kg * run.q(VX)).to::<KilogramMetrePerSecond>(),
        (kg * run.q(VY)).to::<KilogramMetrePerSecond>(),
        Q::new(0.),
    ]);
    let spin = angular_momentum(place, going).get(2);
    let spin0: Q<KilogramSquareMetrePerSecond> =
        (kg * r0.to::<Metre>() * v0.to::<MetrePerSecond>()).to();
    let speed2 = run.q(VX) * run.q(VX) + run.q(VY) * run.q(VY);
    let energy = (speed2 * 0.5).to::<JoulePerKilogram>() + potential_of(GM_SUN, run.q(R));
    let energy0 = (v0 * v0 * 0.5).to::<JoulePerKilogram>() + potential_of(GM_SUN, r0);
    let worked0: Q<JoulePerKilogram> =
        (v0 * v0 * 0.5).to::<JoulePerKilogram>() - (GM_SUN / r0).to();
    let [far, theta] = to_polar(run.q(X).value(), run.q(Y).value());
    let au: Q<AstronomicalUnit> = Q::new(1.);
    let conic = au * conic_r(r0.value() * s * s, s * s - 1., theta);
    let per_year: Q<AuPerYear> = Q::new(1.);
    let next = per_year * euler_step(run.q(VX).value(), run.q(AX).value(), STEP);
    vec![
        Row::new("L a kilogram, r × v", spin).against(spin0).row(),
        Row::new("E a kilogram, ½v² + Φ", energy)
            .against(worked0)
            .row(),
        Row::new("E at the start", energy0).against(worked0).row(),
        Row::new("r, the conic's r(θ)", conic)
            .against(run.q(R))
            .row(),
        Row::new("r, polar", au * far).against(run.q(R)).row(),
        Row::new("vx a step on, Euler's", next)
            .against(run.q(VX) + (run.q(AX) * Q::<Year>::new(STEP)).to())
            .row(),
    ]
}

/// Each formula where it is at work: the pull and its factors along the line to the sun,
/// the place and the speeds at the planet.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let far = reach(run).1.value();
    let k = 0.44 / (far.max(run.get_param(0)) * 1.15).max(0.5);
    let at = |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 - p[1] * k) as f32];
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let p = at([x, y]);
    let mid = at([x / 2., y / 2.]);
    algebra::places(
        run,
        &[
            GM.at([0.8, 0.5]),
            R.at(mid),
            G.at([(p[0] + mid[0]) / 2., (p[1] + mid[1]) / 2.]),
            X.at([p[0], 0.5]),
            Y.at([0.8, p[1]]),
            VX.at([p[0] + 0.04, p[1]]),
            VY.at([p[0], p[1] - 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    let (near, far) = reach(run);
    let (near, far) = (near.value(), far.value());
    let start = run.q(R0).value();
    // The sun, and a faint ring at 1 AU for scale; the path the planet has flown; the
    // planet where the model has it, its velocity (gold) and the sun's pull on it (red,
    // as strong as the model's pull against the pull where it started).
    let reach = (far.max(start) * 1.15).max(0.5);
    let k = 0.44 / reach;
    let at = |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 - p[1] * k) as f32];
    stage.ring([0.8, 0.5], k as f32, kit::pen::HAIR, ink::DIM, 0.8, 0.);
    stage.tag(
        [0.8 + k as f32 * 0.71 + 0.02, 0.5 - k as f32 * 0.71],
        "1 AU",
        ink::DIM,
        Anchor::Start,
    );
    let pts: Vec<[f32; 2]> = run.paired_history(X, Y).into_iter().map(at).collect();
    kit::glow_path(stage, &pts, 0.0012, ink::COOL, 0.5);
    kit::ball(stage, [0.8, 0.5], 0.035, ink::GOLD, 1.6);
    let [x, y] = [run.q(X).value(), run.q(Y).value()];
    let [vx, vy] = [run.q(VX).value(), run.q(VY).value()];
    let p = at([x, y]);
    let r = run.q(R).value().max(1e-6);
    // The pull the form computes, against the pull where it started.
    let pull = run.q(G).value();
    let gm = GM_SUN.value();
    let at_start = gm / (start * start);
    let len = (0.07 * pull / at_start).min(0.25);
    kit::push(stage, p, [-x, y].map(|u| (u / r * len) as f32), ink::HOT);
    let v0 = (gm / start).sqrt();
    let vk = 0.08 / v0;
    kit::push(stage, p, [vx, -vy].map(|u| (u * vk) as f32), ink::GOLD);
    kit::ball(stage, p, 0.014, ink::COOL, 0.4);
    if near.is_finite() && far > 0. {
        stage.tag(
            [0.06, 0.14],
            format!(
                "nearest {near} AU, farthest {far} AU",
                near = crate::short(near),
                far = crate::short(far)
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    stage.tag(
        [0.06, 0.07],
        format!("{} years", crate::short(run.t())),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [1.54, 0.07],
        "gold: velocity; red: the sun's pull",
        ink::MUTED,
        Anchor::End,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<AstronomicalUnit, Year>::new(
        Axis::new("half the long axis, a", 0., 3.5),
        Axis::new("period", 0., 6.5),
    )
    .law(kepler)
    .measured(
        "orbits",
        Trace::Dots,
        logged::<AstronomicalUnit, Year>(run),
        ink::COOL,
    )
    .done()
}

pub static ORBIT_SPEC: Spec = Spec {
    h: crate::step!(5e-4),
    pace,
    after: Some(after),
    ..Spec::new(orbit_form, rows, draw, plot, places)
};

pub const ORBIT: Lens = Lens {
    scale: Some(11),
    formula: Some("kepler-third"),
    params: ORBIT_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::phys::spine::lens_of("orbit", "4A", |_| {
        Box::new(Algebra::new(&ORBIT_SPEC, ORBIT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn flown(start: f64, speed: f64, square: bool, years: f64) -> Algebra {
        let mut o = Algebra::new(&ORBIT_SPEC, ORBIT_PARAMS);
        o.set(&[start, speed]);
        if let Some(k) =
            crate::phys::kinematics::measure::switch_of(&orbit_form(), "universal-gravitation")
        {
            o.switch(k, square);
        }
        let n = (years / 0.35 * 60.) as usize;
        for _ in 0..n {
            o.step(crate::dt!(1. / 60.));
        }
        o
    }

    #[test]
    fn the_period_squared_is_the_long_axis_cubed_and_not_without_the_suns_pull() {
        for (start, speed) in [(1., 1.), (1., 0.85), (2., 1.1)] {
            let o = flown(start, speed, true, 9.);
            let (t, a) = (
                period(&o.run).map_or(0., Q::value),
                semi_major(&o.run).value(),
            );
            assert!(
                (t / a.powf(1.5) - 1.).abs() < 0.01,
                "{start} {speed}: {t} {a}"
            );
        }
        let circle = flown(1., 1., true, 3.);
        let (n, f) = reach(&circle.run);
        assert!((f - n).value() < 0.01);
        // Without universal gravitation's pull it goes off in a straight line: no orbit.
        let free = flown(1., 0.85, false, 9.);
        assert!(period(&free.run).is_none() && free.run.q(R).value() > 1.5);
    }
}
