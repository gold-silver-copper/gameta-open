//! A thrown ball made of its formulas: two places moved on by two speeds (x = ∫vx dt,
//! y = ∫vy dt), the speeds started by the launch's cosine and sine and moved on by gravity and
//! the air's drag; it lands where the range formula says, and without gravity it never comes
//! down.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::real_roots_of;
use crate::math::linear::toward;
use crate::math::trigonometry::{cos, hypotenuse, sin};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::kinematics::measure::{crossing, kept, pairs, time, when};
use crate::phys::kinematics::{ground_velocity, height_after};
use crate::phys::letters::{AX, AY, DOWN, G, TO_RAD, VX, VY, X, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed", 5., 30., 20.));
const ANGLE: Slider<Degree> = Slider::new(1, Range::new("angle", 5., 85., 40.));
const DRAG: Slider<PerMetre> = Slider::new(2, Range::new("air drag", 0., 0.05, 0.));

pub const PROJ_PARAMS: &[Param] = &[SPEED.param, ANGLE.param, DRAG.param];

const V0: Letter<MetrePerSecond> = Letter::new("v_0");
const TH: Letter<Degree> = Letter::new("θ_0");
const K: Letter<PerMetre> = Letter::new("k");
const VX0: Letter<MetrePerSecond> = Letter::new("vx₀");
const VY0: Letter<MetrePerSecond> = Letter::new("vy₀");
const SPEED_NOW: Letter<MetrePerSecond> = Letter::new("|v|");

/// The range of a ball thrown at `v` at `angle` over level ground under `g`, no air.
pub fn range(v: Q<MetrePerSecond>, angle: Q<Degree>, g: Q<MetrePerSecondSquared>) -> Q<Metre> {
    (v * v * (angle * 2.).sin() / g).to()
}

/// x = ∫vx dt, y = ∫vy dt, vx = ∫ax dt from vx₀, vy = ∫ay dt from vy₀, the launch an arrow
/// of length v₀ at θ (the vector's own law); ax = −k·|v|·vx, ay = −g − k·|v|·vy,
/// |v| = √(vx² + vy²) by Pythagoras's.
pub fn projectile_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(SPEED, V0);
    let deg = b.slider(ANGLE, TH);
    let k = b.slider(DRAG, K);
    let rad = b.constant_as(std::f64::consts::PI / 180., TO_RAD);
    b.hush(rad);
    let th = b.mul(deg, rad);
    // The launch's two parts: across and up.
    let [vx0, vy0] = toward(&b, v0, th).xs;
    let vx0 = b.named(vx0, VX0);
    let vy0 = b.named(vy0, VY0);
    let x = b.integral_as(X);
    let y = b.integral_as(Y);
    let vx = b.named(b.integral::<MetrePerSecond>(Some(vx0)), VX);
    let vy = b.named(b.integral::<MetrePerSecond>(Some(vy0)), VY);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let down = b.named(-g, DOWN);
    b.term(down, "gravity");
    let v = b.named(hypotenuse(&b, vx, vy), SPEED_NOW);
    let kv = b.mul(k, v);
    let ax = b.named(-b.mul(kv, vx), AX);
    let ay = b.named(b.sum(&[down, -b.mul(kv, vy)]), AY);
    b.feed(vx, ax);
    b.feed(vy, ay);
    b.feed(x, vx);
    b.feed(y, vy);
    b.root(y);
    b.finish()
}

/// Where the ball came down (across), and when, from the path kept.
fn landing(run: &Run) -> Option<(Q<Metre>, Q<Second>)> {
    let t = crossing(&kept(run, Y), Q::new(0.), false)?;
    Some((when(&kept(run, X), t)?, t))
}

/// The speed and the drag the kept flights were thrown at: the log's first entry.
fn settings(run: &Run) -> [f64; 2] {
    [run.q(V0).value(), run.q(K).value()]
}

/// The kept flights, when they were thrown at the speed and drag set now (none otherwise):
/// the last flight's [time in the air, angle], then each angle's [angle, range].
fn flights(run: &Run) -> &[[f64; 2]] {
    match run.log.split_first() {
        Some((at, rest)) if *at == settings(run) => rest,
        _ => &[],
    }
}

/// The last flight's time in the air and the angle it was thrown at.
fn last_flight(run: &Run) -> Option<(Q<Second>, Q<Degree>)> {
    pairs(flights(run).get(..1).unwrap_or_default())
        .first()
        .copied()
}

/// Where the throws landed, each at its angle.
fn ranges(run: &Run) -> Vec<(Q<Degree>, Q<Metre>)> {
    pairs(flights(run).get(1..).unwrap_or_default())
}

/// Keep `last` as the last flight, and `range` (when it landed) as its angle's, beside the
/// other angles' flights at the same speed and drag.
fn keep(run: &mut Run, last: [f64; 2], range: Option<[f64; 2]>) {
    let angle = last[1];
    let others: Vec<[f64; 2]> = flights(run)
        .iter()
        .skip(1)
        .filter(|l| l[0] != angle)
        .copied()
        .collect();
    run.log = [settings(run), last]
        .into_iter()
        .chain(others)
        .chain(range)
        .collect();
}

/// After a landing: its time in the air and its range kept (by the angle thrown at), and
/// the ball thrown again at once (below the ground there is no more flight). Far out of
/// sight it is thrown again too.
fn after(run: &mut Run) {
    match landing(run) {
        Some((x, t)) => {
            let angle = run.q(TH).value();
            keep(run, [t.value(), angle], Some([angle, x.value()]));
            run.restart();
        }
        None if run.q(X) > FAR || run.q(Y) > FAR => {
            // Out of sight without landing: the time it flew is kept as this flight's (it was
            // still up), and no range is kept for its angle.
            let angle = run.q(TH).value();
            keep(run, [time::<Second>(run).value(), angle], None);
            run.restart();
        }
        None => {}
    }
}

/// Farther than the picture shows.
const FAR: Q<Metre> = Q::new(100.);

/// The range the law gives for the throw as set, with no air.
fn law_range(run: &Run) -> Q<Metre> {
    range(run.q(V0), run.q(TH), run.q(G))
}

/// The time in the air the law gives for the throw as set, with no air: 2 v₀ sin θ / g.
fn law_flight(run: &Run) -> Q<Second> {
    (run.q(V0) * run.q(TH).sin() * 2. / run.q(G)).to()
}

/// Once it has landed at this angle: its range and its time in the air, against the
/// airless laws only with no air.
fn rows(run: &Run) -> Vec<Observable> {
    let angle = run.q(TH);
    let airless = run.q(K).value() == 0.;
    let law = |row: Row<Metre>, q: Q<Metre>| if airless { row.against(q) } else { row };
    let mut out = vec![
        Row::new("ball's way across", run.q(X)).row(),
        Row::new("ball's height", run.q(Y).max(Q::new(0.))).row(),
    ];
    let (v0, th) = (run.q(V0), run.q(TH).to::<Radian>().value());
    // Its speed, by Pythagoras's own law, against its parts' length worked apart.
    out.push(
        Row::new("speed now", run.q(SPEED_NOW))
            .against(QV::of([run.q(VX), run.q(VY)]).norm())
            .row(),
    );
    // The launch's parts by the cosine's and the sine's own laws.
    out.push(
        Row::new("launched across, v₀·cos θ", v0 * cos(th))
            .against(run.q(VX0))
            .row(),
    );
    out.push(
        Row::new("launched up, v₀·sin θ", v0 * sin(th))
            .against(run.q(VY0))
            .row(),
    );
    if airless && run.q(Y).value() >= 0. {
        let (t, g) = (time::<Second>(run), run.q(G));
        // Up, as free fall: y = vy₀·t − ½·g·t², by free fall's own law.
        out.push(
            Row::new(
                "height as free fall's",
                height_after(Q::new(0.), run.q(VY0), g, t),
            )
            .against(run.q(Y))
            .row(),
        );
        // Its velocity: the launch's, seen from a frame falling freely, plus the frame's.
        let fall: Q<MetrePerSecond> = (g * t).to();
        let [_, up] = ground_velocity(
            [run.q(VX0).value(), run.q(VY0).value()],
            [0., -fall.value()],
        );
        let metre_per_second: Q<MetrePerSecond> = Q::new(1.);
        out.push(
            Row::new(
                "speed up, launch's plus a falling frame's",
                metre_per_second * up,
            )
            .against(run.q(VY))
            .row(),
        );
    }
    // Not landed yet at this angle: its range is past where it is across now, its time in the
    // air past now; a flight that went out of sight without landing found no range, and was
    // up at least as long as it flew (judged once the law's are passed: a ball that never
    // comes down leaves them).
    let now = time::<Second>(run);
    let landed = ranges(run).into_iter().rev().find(|(a, _)| *a == angle);
    let last = last_flight(run).filter(|(_, a)| *a == angle);
    let range = |x: Q<Metre>| law(Row::new("range", x), law_range(run)).row();
    let flight = |t: Q<Second>| {
        let row = Row::new("time in the air", t);
        if airless {
            row.against(law_flight(run)).row()
        } else {
            row.row()
        }
    };
    let (range, flight) = match (landed, last) {
        (Some((_, x)), Some((t, _))) => (range(x), flight(t)),
        (None, Some((t, _))) => (range(Q::new(0.)).found_none(), flight(t.max(now)).not_by()),
        (_, None) => (range(run.q(X)).not_by(), flight(now).not_by()),
    };
    out.insert(0, range);
    out.insert(1, flight);
    // Airless, vy₀·t − ½g·t² = 0: its larger root by the quadratic's own law, the time in the
    // air.
    if airless {
        let (g, up) = (run.q(G).value(), run.q(VY0).value());
        if let Some(roots) = real_roots_of(-0.5 * g, up, 0.) {
            let second: Q<Second> = Q::new(1.);
            let t = law_flight(run);
            out.push(
                Row::new(
                    "the quadratic's root, vy₀t − ½gt² = 0",
                    second * roots[0].max(roots[1]),
                )
                .against(t)
                .row(),
            );
        }
    }
    out
}

fn to_stage(p: [f64; 2]) -> [f32; 2] {
    [(0.1 + p[0] * 0.03) as f32, (0.9 - p[1] * 0.03) as f32]
}

/// Each formula where it is at work: the places and speeds at the ball, gravity beneath it,
/// the launch angle and speed at the launcher.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let at = to_stage([run.q(X).value(), run.q(Y).value().max(0.)]);
    let base = to_stage([0., 0.]);
    algebra::places(
        run,
        &[
            TH.at([base[0] + 0.05, base[1] - 0.03]),
            V0.at([base[0] + 0.02, base[1] - 0.06]),
            VX0.at([base[0] + 0.07, base[1] - 0.01]),
            VY0.at([base[0] + 0.01, base[1] - 0.09]),
            X.at([at[0], base[1]]),
            Y.at([at[0] - 0.03, at[1]]),
            VX.at([at[0] + 0.05, at[1]]),
            VY.at([at[0], at[1] - 0.05]),
            DOWN.at([at[0], at[1] + 0.05]),
            AY.at([at[0] + 0.02, at[1] + 0.03]),
            SPEED_NOW.at([at[0] + 0.04, at[1] - 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The ground with a rule every 10 m, the launcher aimed at the angle, the ball where
    // the model has it with its velocity and the velocity's two parts (as the model has
    // them; 0.15 s of travel), the path it has flown, a flag at the law's range and a
    // mark where it landed.
    let ground = to_stage([0., 0.]);
    kit::wash(stage, [0.0, ground[1]], [1.6, 1.0], ink::GREEN, 0.18);
    stage.line(
        [0.0, ground[1]],
        [1.6, ground[1]],
        kit::pen::LINE,
        kit::shade(ink::GREEN, 0.3),
        1.,
        0.,
    );
    let x = |m: f64| to_stage([m, 0.])[0];
    crate::phys::metre_ticks(stage, (10..=50).step_by(10), x, ground[1]);
    let mark = to_stage([law_range(run).value(), 0.]);
    if mark[0] < 1.58 {
        stage.line(
            [mark[0], ground[1]],
            [mark[0], ground[1] - 0.09],
            kit::pen::FINE,
            ink::INK,
            0.9,
            0.,
        );
        stage.path(
            &[
                [mark[0], ground[1] - 0.09],
                [mark[0] + 0.04, ground[1] - 0.075],
                [mark[0], ground[1] - 0.06],
            ],
            kit::pen::FINE,
            ink::GOLD,
            1.,
            0.3,
        );
        stage.tag(
            [mark[0], ground[1] - 0.11],
            "the law's range",
            ink::GOLD,
            Anchor::Middle,
        );
    }
    let pts: Vec<[f32; 2]> = run
        .paired_history(X, Y)
        .into_iter()
        .filter(|p| p[1] >= 0.)
        .map(to_stage)
        .collect();
    kit::glow_path(stage, &pts, 0.0015, ink::COOL, 0.6);
    // The launcher: a barrel along the angle on its base.
    let a = run.q(TH);
    let (c, s) = (a.cos() as f32, a.sin() as f32);
    let tip = [ground[0] + 0.07 * c, ground[1] - 0.07 * s];
    stage.line(
        [ground[0] - 0.01 * c, ground[1] + 0.01 * s],
        tip,
        0.012,
        kit::shade(ink::MUTED, 0.3),
        1.,
        0.,
    );
    stage.line(
        [ground[0] - 0.01 * c, ground[1] + 0.01 * s],
        tip,
        0.007,
        ink::MUTED,
        1.,
        0.,
    );
    kit::block(
        stage,
        [ground[0] - 0.04, ground[1] - 0.012],
        [ground[0] + 0.04, ground[1]],
        ink::WALL,
        0.,
    );
    // Where the last throw at this angle landed.
    let angle = run.q(TH);
    if let Some(x) = ranges(run)
        .into_iter()
        .rev()
        .find(|(a, _)| *a == angle)
        .map(|(_, x)| x.value())
    {
        let at = to_stage([x, 0.]);
        stage.ring(at, 0.012, kit::pen::FINE, ink::COOL, 1., 0.4);
        stage.tag(
            [at[0], ground[1] + 0.085],
            format!("landed {x} m", x = crate::short(x)),
            ink::COOL,
            Anchor::Middle,
        );
    }
    let [x, y] = [X, Y].map(|l| run.q(l).value());
    let [vx, vy] = [VX, VY].map(|l| run.q(l).value());
    {
        let (x, y) = (&x, &y.max(0.));
        let (vx, vy) = (&vx, &vy);
        let at = to_stage([*x, *y]);
        let end = |dx: f64, dy: f64| to_stage([x + dx * 0.15, y + dy * 0.15]);
        stage.arrow(at, end(*vx, 0.), kit::pen::FINE, ink::VIOLET, 0.8, 0.);
        stage.arrow(at, end(0., *vy), kit::pen::FINE, ink::VIOLET, 0.8, 0.);
        stage.arrow(at, end(*vx, *vy), kit::pen::LINE, ink::GOLD, 1., 0.3);
        kit::ball(stage, at, 0.018, ink::COOL, 0.3);
    }
    kit::note(stage, "gold: its velocity; violet: across and up");
}

fn plot(run: &Run) -> Plot {
    let (v, g) = (run.q(V0), run.q(G));
    let top = range(SPEED.max(), Q::new(45.), g);
    Graph::<Degree, Metre>::new(
        Axis::new("angle", 0., 90.),
        Axis::new("range", 0., top.value() * 1.1),
    )
    .law(|a| range(v, a, g))
    .measured("landed", Trace::Dots, ranges(run), ink::COOL)
    .done()
}

/// The pace of the throw: as it is.
pub static PROJECTILE_SPEC: Spec = Spec {
    h: crate::step!(0.002),
    after: Some(after),
    ..Spec::new(projectile_form, rows, draw, plot, places)
};

pub const PROJECTILE: crate::Lens = crate::Lens {
    scale: Some(1),
    formula: Some("projectile-range"),
    params: PROJ_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Throw again"),
    ..crate::phys::spine::lens_of("projectile", "4A", |_| {
        Box::new(Algebra::new(&PROJECTILE_SPEC, PROJ_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The parts, in the form's order.
    const LAUNCH: usize = 0;
    const GRAVITY: usize = 1;

    fn thrown(values: &[f64], off: Option<usize>) -> Algebra {
        let mut p = Algebra::new(&PROJECTILE_SPEC, PROJ_PARAMS);
        p.set(values);
        if let Some(k) = off {
            p.switch(k, false);
        }
        for _ in 0..240 {
            p.step(crate::dt!(1. / 60.));
        }
        p
    }

    /// Where it landed last, or how far across it has come before a landing.
    fn landed(p: &Algebra) -> f64 {
        let angle = p.run.q(TH);
        ranges(&p.run)
            .into_iter()
            .rev()
            .find(|(a, _)| *a == angle)
            .map_or(p.run.q(X).value(), |(_, x)| x.value())
    }

    #[test]
    fn a_ball_lands_where_the_range_formula_says_and_flies_off_without_gravity() {
        // The closed form R = v² sin 2θ / g, worked here apart from the model.
        let law = 20f64.powi(2) * 60f64.to_radians().sin() / 9.806_65;
        let x = landed(&thrown(&[20., 30., 0.], None));
        assert!((x - law).abs() < 0.05, "{x} {law}");
        let air = landed(&thrown(&[20., 30., 0.03], None));
        assert!(air > 0. && air < x * 0.9, "{air}");
        let free = thrown(&[20., 30., 0.], Some(GRAVITY));
        assert!(landing(&free.run).is_none() && free.run.q(Y).value() > 20.);
    }

    #[test]
    fn without_the_launch_the_range_is_lost() {
        let law = 20f64.powi(2) * 60f64.to_radians().sin() / 9.806_65;
        let x = landed(&thrown(&[20., 30., 0.], Some(LAUNCH)));
        assert!(x.abs() < 0.5 && (x - law).abs() > 0.5 * law, "{x}");
    }

    #[test]
    fn the_composed_ball_is_the_closed_form_of_free_fall() {
        // r = r₀ + v₀t + ½gt², with no air.
        let mut p = Algebra::new(&PROJECTILE_SPEC, PROJ_PARAMS);
        let g = 9.806_65;
        for _ in 0..90 {
            p.step(crate::dt!(1. / 60.));
            let t = p.run.t();
            let a = 40f64.to_radians();
            let (x, y) = (20. * a.cos() * t, 20. * a.sin() * t - g * t * t / 2.);
            assert!(
                (p.run.q(X).value() - x).abs() < 1e-6 && (p.run.q(Y).value() - y).abs() < 1e-6,
                "{t}"
            );
        }
    }

    /// Before it lands there is no range: half a second after a throw at 20 m/s, 40° it is
    /// 20 cos 40° × 0.5 = 7.66 m across, not at a range of 40.17 m; and its time in the air
    /// is the whole flight's, 2 × 20 sin 40° / g = 2.622 s, once it has landed.
    #[test]
    fn the_range_and_the_time_in_the_air_are_a_landed_flights() {
        let mut p = Algebra::new(&PROJECTILE_SPEC, PROJ_PARAMS);
        for _ in 0..30 {
            p.step(crate::dt!(1. / 60.));
        }
        let rows = p.observables();
        let range = rows.iter().find(|o| o.name() == "range");
        assert!(
            range.is_some_and(|o| o.seen() == crate::Seen::NotBy && o.is_waiting()),
            "{rows:?}"
        );
        for _ in 0..170 {
            p.step(crate::dt!(1. / 60.));
        }
        let flight = 2. * 20. * 40f64.to_radians().sin() / 9.806_65;
        let t = p
            .observables()
            .into_iter()
            .find(|o| o.name() == "time in the air")
            .map_or(0., |o| o.value());
        assert!((t - flight).abs() < 1e-3, "{t} {flight}");
    }

    /// A flight landed at one speed is not scored against the law at another: thrown at
    /// 20 m/s and 40° it lands at 400·sin 80°/g = 40.17 m after 2.622 s; set to 30 m/s, the law
    /// says 90.38 m and 3.933 s, and the old flight is no longer shown as this throw's, in a
    /// row or as a dot on the plot.
    #[test]
    fn a_flight_landed_at_other_settings_is_not_this_throws() {
        let mut p = Algebra::new(&PROJECTILE_SPEC, PROJ_PARAMS);
        for _ in 0..200 {
            p.step(crate::dt!(1. / 60.));
        }
        assert!(!ranges(&p.run).is_empty(), "it landed");
        for set in [[30., 40., 0.], [20., 40., 0.02]] {
            let mut q = p.clone();
            q.set(&set);
            for o in q.observables() {
                assert!(
                    o.off().is_none_or(|off| off <= 0.05),
                    "{set:?}: {} {} against {:?}",
                    o.name(),
                    o.value(),
                    o.predicted()
                );
            }
            let rows = q.observables();
            assert!(
                rows.iter()
                    .filter(|o| o.name() == "range" || o.name() == "time in the air")
                    .all(|o| o.seen() == crate::Seen::NotBy && o.is_waiting()),
                "{set:?}: {rows:?}"
            );
            assert!(ranges(&q.run).is_empty(), "{set:?}: a dot of another speed");
        }
    }

    /// With the air's drag on, the range is not scored against the airless law: at k =
    /// 0.05 /m the ball's terminal speed √(g/k) = 14 m/s is under its launch's 20 m/s.
    #[test]
    fn with_drag_the_airless_range_is_not_its_law() {
        let p = thrown(&[20., 40., 0.05], None);
        let rows = p.observables();
        let range = rows.iter().find(|o| o.name() == "range");
        assert!(range.is_some_and(|o| o.predicted().is_none()), "{rows:?}");
    }
}
