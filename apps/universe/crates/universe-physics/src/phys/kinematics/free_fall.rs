//! A ball thrown straight up from a ledge, made of its formulas: its height y = ∫v dt from
//! h, its speed v = ∫−g dt from v₀: a steady acceleration, down. It rises, stops at the top
//! and falls, and lands when the quadratic's root says.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::real_roots_of;
use crate::math::number::square_root_of;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::kinematics::constant_acceleration::steady_part;
use crate::phys::kinematics::measure::{crossing, kept, logged, marks, most, time, when};
use crate::phys::letters::{DOWN, G, V, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SECOND: Q<Second> = Q::new(1.);
const LEDGE: Slider<Metre> = Slider::new(0, Range::new("ledge's height", 0., 10., 2.));
const THROW: Slider<MetrePerSecond> = Slider::new(1, Range::new("thrown up at", 0., 15., 8.));

pub const FREE_FALL_PARAMS: &[Param] = &[LEDGE.param, THROW.param];

const H: Letter<Metre> = Letter::new("y_0");
const V0: Letter<MetrePerSecond> = Letter::new("v_0");

/// A body thrown up at `v0` from the height `h` where things fall at `g`: constant
/// acceleration's motion at −g, its speed and its height (named by `letters`).
fn fall<'b>(
    b: &'b Build<Second>,
    h: N<'b, <Metre as Unit>::D>,
    v0: N<'b, <MetrePerSecond as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    letters: (Letter<MetrePerSecond>, Letter<Metre>),
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <Metre as Unit>::D>,
) {
    let down = b.named(-g, DOWN);
    steady_part(b, v0, down, Some(h), letters, "a steady acceleration, down")
}

/// Free fall's own law, as a part of another lens's form: the speed and the height of a body
/// thrown up at `v0` from `h` where things fall at `g`, its height marked there as this lens.
pub fn falling<'b>(
    b: &'b Build<Second>,
    h: N<'b, <Metre as Unit>::D>,
    v0: N<'b, <MetrePerSecond as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    letters: (Letter<MetrePerSecond>, Letter<Metre>),
) -> (
    N<'b, <MetrePerSecond as Unit>::D>,
    N<'b, <Metre as Unit>::D>,
) {
    b.entry("free-fall", || {
        let (v, y) = fall(b, h, v0, g, letters);
        b.mark(y, "the height, falling", 0., Some("free-fall"));
        (v, y)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("free-fall");

/// Free fall's own law, as a law called: the height y₀ + v₀·t − ½·g·t² of a body thrown up at
/// `v0` from `h` where things fall at `g`, after `t`.
pub fn height_after(
    h: Q<Metre>,
    v0: Q<MetrePerSecond>,
    g: Q<MetrePerSecondSquared>,
    t: Q<Second>,
) -> Q<Metre> {
    LAW.gives(h + (v0 * t).to::<Metre>() - (g * t * t).to::<Metre>() * 0.5)
}

/// [`falling`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let h = b.constant::<Metre>(2., "y₀");
    let v0 = b.constant::<MetrePerSecond>(3., "v₀");
    falling(
        &b,
        h,
        v0,
        b.constant::<MetrePerSecondSquared>(9.8, "g"),
        (V, Y),
    );
    b.finish()
}

/// y = ∫v dt from h, v = ∫−g dt from v₀: constant acceleration's motion at −g.
pub fn free_fall_form() -> Form {
    let b = Build::<Second>::new();
    let h = b.slider(LEDGE, H);
    let v0 = b.slider(THROW, V0);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let (_, y) = fall(&b, h, v0, g, (V, Y));
    b.root(y);
    b.finish()
}

/// The closed forms, worked from the throw apart from the steps: the top h + v₀²/2g, the
/// landing time (v₀ + √(v₀² + 2gh))/g, the landing speed √(v₀² + 2gh).
fn top(h: Q<Metre>, v0: Q<MetrePerSecond>) -> Q<Metre> {
    h + (v0 * v0 / STANDARD_GRAVITY).to::<Metre>() * 0.5
}
/// The landing speed, its square's root by the roots' own law.
fn landing_speed(h: Q<Metre>, v0: Q<MetrePerSecond>) -> Q<MetrePerSecond> {
    let square = v0 * v0 + STANDARD_GRAVITY * h * 2.;
    let speed: Q<MetrePerSecond> = Q::new(1.);
    speed * square_root_of(square.value())
}
fn flight(h: Q<Metre>, v0: Q<MetrePerSecond>) -> Q<Second> {
    ((v0 + landing_speed(h, v0)) / STANDARD_GRAVITY).to()
}

/// When it landed, from the heights kept.
fn landed(run: &Run) -> Option<Q<Second>> {
    let ys: Vec<_> = kept::<Second, Metre>(run, Y)
        .into_iter()
        .filter(|(t, _)| t.value() > 0.)
        .collect();
    crossing(&ys, Q::new(0.), false)
}

/// The highest it has been since thrown.
fn highest(run: &Run) -> Q<Metre> {
    most(kept::<Second, Metre>(run, Y).into_iter().map(|(_, y)| y)).unwrap_or(run.q(Y))
}

/// The speed it landed at: its speed at the landing time, read from the speeds kept.
fn landed_at(run: &Run, t: Q<Second>) -> Q<MetrePerSecond> {
    when(&kept(run, V), t).map_or(Q::new(0.), Q::abs)
}

/// The last throw: its highest, its time and its speed landing, kept with its ledge and
/// speed thrown; this throw's once it has landed.
fn last(run: &Run) -> Option<(Q<Metre>, Q<Second>, Q<MetrePerSecond>)> {
    if let Some(t) = landed(run) {
        return Some((highest(run), t, landed_at(run, t)));
    }
    let (first, second, third) = (
        logged::<Metre, Second>(run),
        logged::<MetrePerSecond, Pure>(run),
        logged::<Metre, MetrePerSecond>(run),
    );
    match (first.first(), second.get(1), third.get(2)) {
        (Some(&(top, t)), Some(&(speed, pulled)), Some(&(h, v0)))
            if run.log.len() == 3
                && h == run.q(H)
                && v0 == run.q(V0)
                && pulled.value() == pull(run) =>
        {
            Some((top, t, speed))
        }
        _ => None,
    }
}

/// 1 while the steady acceleration is there, 0 when it is taken away.
fn pull(run: &Run) -> f64 {
    let there = run.form.named(V.name).is_some_and(|i| run.present(i));
    if there { 1. } else { 0. }
}

/// How long past its landing time a throw that has not landed is thrown again.
const LATE: Q<Second> = Q::new(2.);

/// A second after landing, or long past when it should have, thrown again; what it did
/// kept for the rows.
fn after(run: &mut Run) {
    let due = flight(run.q(H), run.q(V0));
    let landing = landed(run);
    if let (Some(t), Some((top, _, speed))) = (landing, last(run)) {
        run.log = vec![
            [top.value(), t.value()],
            [speed.value(), pull(run)],
            [run.q(H).value(), run.q(V0).value()],
        ];
    }
    // Not down by the law's time and a margin: kept as a throw not down by then (its height
    // and speed beside, so another throw's settings do not take it), and thrown again.
    if landing.is_none() && time::<Second>(run) > due + LATE {
        run.log = vec![
            [time::<Second>(run).value(), pull(run)],
            [run.q(H).value(), run.q(V0).value()],
        ];
    }
    // Landed: from the ledge again at once (below the ground there is no more fall).
    if landing.is_some() || time::<Second>(run) > due + LATE {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (h, v0) = (run.q(H), run.q(V0));
    let mut out = vec![Row::new("height", run.q(Y).max(Q::new(0.))).row()];
    // Its own law, y₀ + v₀t − ½gt², until it lands.
    if run.q(Y).value() >= 0. {
        let law = height_after(h, v0, STANDARD_GRAVITY, time::<Second>(run));
        out.push(Row::new("y₀ + v₀t − ½gt²", law).against(run.q(Y)).row());
    }
    // Rising, the last throw's top; past this one's top, its own.
    let rising = run.q(V).value() > 0.;
    match last(run) {
        Some((high, t, speed)) => {
            let high = if rising || landed(run).is_some() {
                high
            } else {
                highest(run)
            };
            out.push(Row::new("highest", high).against(top(h, v0)).row());
            out.push(Row::new("time in the air", t).against(flight(h, v0)).row());
            out.push(
                Row::new("speed landing", speed)
                    .against(landing_speed(h, v0))
                    .row(),
            );
            // √(v₀² + 2gh) by the roots' own law, against the speed it landed at.
            out.push(
                Row::new("√(v₀² + 2·g·y₀)", landing_speed(h, v0))
                    .against(speed)
                    .row(),
            );
        }
        // Not landed yet. The first throw's top is measured once it has been passed: rising, it
        // is at least as high as it has been. Its time in the air is past now; its speed
        // landing none found once the law's time in the air is passed by a fifth.
        None => {
            let highest = Row::new("highest", highest(run)).against(top(h, v0)).row();
            out.push(if rising { highest.not_by() } else { highest });
            // A throw before this one not down by its time: this one's time in the air is
            // past that too.
            let late = match *run.log.as_slice() {
                [[t, pulled], [h0, v00]]
                    if h0 == h.value() && v00 == v0.value() && pulled == pull(run) =>
                {
                    t
                }
                _ => 0.,
            };
            let now = time::<Second>(run).max(SECOND * late);
            out.push(
                Row::new("time in the air", now)
                    .against(flight(h, v0))
                    .row()
                    .not_by(),
            );
            let (waited, by) = (now.value(), 1.2 * flight(h, v0).value());
            out.push(
                Row::new("speed landing", landing_speed(h, v0) * 0.)
                    .against(landing_speed(h, v0))
                    .row()
                    .none_by(waited, by),
            );
            out.push(
                Row::new("√(v₀² + 2·g·y₀)", landing_speed(h, v0))
                    .against(landing_speed(h, v0))
                    .row()
                    .none_by(waited, by),
            );
        }
    }
    // −½g·t² + v₀·t + y₀ = 0, its larger root by the quadratic's own law, against the time in
    // the air the closed form gives.
    let g = STANDARD_GRAVITY.value();
    if let Some(roots) = real_roots_of(-0.5 * g, v0.value(), h.value()) {
        let second: Q<Second> = Q::new(1.);
        out.push(
            Row::new(
                "the quadratic's root, y₀ + v₀t − ½gt² = 0",
                second * roots[0].max(roots[1]),
            )
            .against(flight(h, v0))
            .row(),
        );
    }
    out
}

/// Stage units a metre: the highest throw and ledge fill the height.
fn scale(run: &Run) -> f32 {
    0.75 / top(run.q(H), run.q(V0)).value().max(2.) as f32
}
const GROUND: f32 = 0.9;
const X: f32 = 0.7;

fn draw(run: &Run, stage: &mut Stage) {
    let k = scale(run);
    let h = run.q(H).value() as f32;
    kit::support(stage, [0.2, GROUND], [1.4, GROUND], 1.);
    if h > 0. {
        kit::block(
            stage,
            [0.3, GROUND - h * k],
            [X - 0.03, GROUND],
            ink::WALL,
            0.,
        );
    }
    let peak = GROUND - top(run.q(H), run.q(V0)).value() as f32 * k;
    stage.line(
        [X - 0.1, peak],
        [X + 0.1, peak],
        kit::pen::HAIR,
        ink::GOLD,
        0.9,
        0.,
    );
    stage.tag(
        [X + 0.12, peak + 0.01],
        "the closed form's top",
        ink::GOLD,
        Anchor::Start,
    );
    // Where it was every tenth of a second.
    for p in marks(run.history_of(Y), 0.1).filter(|p| p[1] >= 0.) {
        stage.disc(
            [X + 0.04, GROUND - p[1] as f32 * k],
            0.004,
            ink::MUTED,
            0.7,
            0.,
        );
    }
    let y = run.q(Y).value().max(0.) as f32;
    let at = [X, GROUND - y * k - 0.015];
    kit::ball(stage, at, 0.015, ink::COOL, 0.3);
    let v = run.q(V).value() as f32;
    kit::push(stage, at, [0., -v * k * 0.1], ink::GOLD);
    kit::note(stage, "gold: its velocity; dots every tenth of a second");
}

/// The height against the time: a parabola from the ledge.
fn plot(run: &Run) -> Plot {
    let (h, v0) = (run.q(H), run.q(V0));
    let end = flight(LEDGE.max(), THROW.max()).value();
    Graph::<Second, Metre>::new(
        Axis::new("time", 0., end),
        Axis::new("height", 0., top(LEDGE.max(), THROW.max()).value()),
    )
    .law(|t| {
        let y = h + (v0 * t).to() - (STANDARD_GRAVITY * t * t).to::<Metre>() * 0.5;
        y.max(Q::new(0.))
    })
    .measured(
        "the ball",
        Trace::Line,
        kept::<Second, Metre>(run, Y)
            .into_iter()
            .filter(|(_, y)| y.value() >= 0.),
        ink::COOL,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let k = scale(run);
    let y = GROUND - run.q(Y).value().max(0.) as f32 * k;
    let h = GROUND - run.q(H).value() as f32 * k;
    algebra::places(
        run,
        &[
            Y.at([X, y]),
            V.at([X + 0.03, y - 0.04]),
            DOWN.at([X - 0.03, y + 0.04]),
            G.at([X - 0.06, y + 0.06]),
            H.at([0.4, h]),
            V0.at([X - 0.05, h]),
        ],
    )
}

pub static FREE_FALL_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(free_fall_form, rows, draw, plot, places)
};

pub const FREE_FALL: crate::Lens = crate::Lens {
    scale: Some(1),
    params: FREE_FALL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Throw again"),
    formula: Some("free-fall"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("free-fall", "4A", |_| {
        Box::new(Algebra::new(&FREE_FALL_SPEC, FREE_FALL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn thrown(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&FREE_FALL_SPEC, FREE_FALL_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn it_tops_out_and_lands_where_the_closed_forms_say() {
        let g = 9.806_65;
        let m = thrown(&[2., 8.], None, 130);
        // Top: 2 + 64/2g; time: (8 + √(64 + 4g))/g; worked here.
        let top = 2. + 64. / (2. * g);
        let t = (8. + (64f64 + 4. * g).sqrt()) / g;
        // Landed and thrown again: the throw's top and time kept.
        let (high, when, _) =
            last(&m.run).map_or((0., 0., 0.), |(h, t, v)| (h.value(), t.value(), v.value()));
        assert!((high - top).abs() < 1e-3, "{high}");
        assert!((when - t).abs() < 1e-3, "{when}");
    }

    #[test]
    fn without_its_steady_acceleration_it_never_comes_back() {
        let m = thrown(&[2., 8.], Some(0), 100);
        assert!(landed(&m.run).is_none());
        assert!((m.run.q(Y).value() - (2. + 8. * m.run.t())).abs() < 1e-9);
    }

    /// The landing speed is the speed at the landing time: thrown up at 8 m/s from 2 m it
    /// lands at √(64 + 2·9.80665·2) = 10.160 m/s; read at the first kept speed after the
    /// landing it read 10.299 m/s, high by g times the time since. Read between the kept
    /// heights the landing time is a little off, so the speed is good to a millimetre a second.
    #[test]
    fn it_lands_at_the_closed_forms_speed() {
        let v = (64f64 + 4. * 9.806_65).sqrt();
        let m = thrown(&[2., 8.], None, 130);
        let speed = last(&m.run).map_or(0., |(_, _, s)| s.value());
        assert!((speed - v).abs() < 1e-3, "{speed} {v}");
    }
}
