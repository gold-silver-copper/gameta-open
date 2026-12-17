//! The Lorentz transformation: the place and time of an event as the ship measures them,
//! x′ = γ(x − vt), t′ = γ(t − vx/c²), a linear map of the Earth's (x, t). Two events are
//! carried through it as they happen: the ship itself (always at x′ = 0, its clock t′ = t/γ)
//! and a flash sent ahead from the Earth as the ship passes (x = ct), which the ship too finds
//! going at c. The map keeps areas: its determinant is 1.

use super::kernel::{elapsed, metres, seconds, with_numbers};
use crate::algebra::{self, Algebra, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{acting, det_of_form, map_of};
use crate::phys::constants::LIGHT;
use crate::phys::relativity::spacetime::Diagram;
use crate::phys::relativity::{contracted_length, law};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The ship's speed, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("ship's speed, share of light's", 0., 0.9, 0.6),
);

pub const LORENTZ_PARAMS: &[Param] = &[SPEED.param];

const C: Letter<MetrePerSecond> = Letter::new("c");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const GAMMA: Letter<Pure> = Letter::new("γ");
const X: Letter<Metre> = Letter::new("x");
const S: Letter<Metre> = Letter::new("s");
const X_P: Letter<Metre> = Letter::new("x′");
const T_P: Letter<Second> = Letter::new("t′");
const T_SHIP: Letter<Second> = Letter::new("τ");
const DET: Letter<Pure> = Letter::new("det");

const ONE: Q<Pure> = Q::new(1.);

/// How long a run lasts before it is let go again.
const RUN: Q<Second> = Q::new(2.);

/// γ, how many times a rod at rest is longer than moving at `v`: one over its contraction.
fn factor<'b, T: Unit>(b: &'b Build<T>, v: N<'b, Velocity>) -> N<'b, One> {
    let one = b.number(1.);
    one / contracted_length(b, one, v)
}

/// The map of the frame moving at `v` on (x, ct), γ given: [[γ, −γβ], [−γβ, γ]], β = v/c.
fn boost<'b, T: Unit>(
    b: &'b Build<T>,
    gamma: N<'b, One>,
    v: N<'b, Velocity>,
    c: N<'b, Velocity>,
) -> Matrix<'b, One, 2, 2> {
    let gb = -b.mul(gamma, v / c);
    Matrix::new(b, [[gamma, gb], [gb, gamma]])
}

/// The event (`x`, `t`) carried by the map `m` (as (x, ct)): its place x′ and its time t′ in the
/// moving frame, light's speed `c` given.
fn carried<'b, T: Unit>(
    b: &'b Build<T>,
    m: Matrix<'b, One, 2, 2>,
    c: N<'b, Velocity>,
    (x, t): (N<'b, Length>, N<'b, Time>),
) -> (N<'b, Length>, N<'b, Time>) {
    let [xp, ctp] = acting(b, m, Vector::new(b, [x, b.mul(c, t)])).xs;
    (xp, ctp / c)
}

/// The Lorentz transformation's own law, as a part of another lens's form: the event (`x`,
/// `t`) of one frame, its place and time (x′, t′) in a frame moving at `v` through it, marked
/// there as this lens (one part, both of them).
pub fn boosted<'b, T: Unit>(
    b: &'b Build<T>,
    v: N<'b, Velocity>,
    event: (N<'b, Length>, N<'b, Time>),
) -> (N<'b, Length>, N<'b, Time>) {
    b.entry("lorentz", || {
        let c = b.constant::<MetrePerSecond>(LIGHT.value(), "c");
        let (xp, tp) = carried(b, boost(b, factor(b, v), v, c), c, event);
        b.mark(
            xp,
            "the event's place, the moving frame's",
            0.,
            Some("lorentz"),
        );
        b.mark(
            tp,
            "the event's time, the moving frame's",
            0.,
            Some("lorentz"),
        );
        b.join(tp, xp);
        (xp, tp)
    })
}

/// The Lorentz transformation's own law for an event's time alone, as a part of another lens's
/// form: the time t′ = γ(t − βx/c) the event (`x`, `t`) of one frame has in a frame moving at
/// `v` through it, β = v/c, marked there as this lens (for a lens that reads no place x′).
pub fn boosted_time<'b, T: Unit>(
    b: &'b Build<T>,
    v: N<'b, Velocity>,
    (x, t): (N<'b, Length>, N<'b, Time>),
) -> N<'b, Time> {
    b.entry("lorentz", || {
        let c = b.constant::<MetrePerSecond>(LIGHT.value(), "c");
        let tp = b.mul(factor(b, v), t - b.mul(v / c, x / c));
        b.mark(
            tp,
            "the event's time, the moving frame's",
            0.,
            Some("lorentz"),
        );
        tp
    })
}

/// [`boosted`] and [`boosted_time`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = b.constant::<MetrePerSecond>(1e8, "v");
    let event = (b.constant::<Metre>(1e8, "x"), b.constant::<Second>(1., "t"));
    boosted(&b, v, event);
    boosted_time(&b, v, event);
    b.finish()
}

/// v = β·c, γ = 1/(the contraction of 1); the flash x = ∫c dt, the ship s = ∫v dt; the map
/// [[γ, −γβ], [−γβ, γ]] acting on the flash's (x, ct) gives its (x′, ct′) in the ship's frame;
/// the ship's own clock τ = γ(t − βs/c), its event's time alone; the map's determinant.
pub fn lorentz_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    let gamma = b.named(factor(&b, v), GAMMA);
    let x = b.integral_as(X);
    let s = b.integral_as(S);
    b.feed(x, c);
    b.feed(s, v);
    let t = b.t();
    let m = boost(&b, gamma, v, c);
    let (xp, tp) = carried(&b, m, c, (x, t));
    b.named(xp, X_P);
    b.named(tp, T_P);
    // The ship's own clock: the time alone of its event, γ(t − βs/c) (its place there is 0 by
    // construction).
    let ship = b.mul(gamma, t - b.mul(v / c, s / c));
    b.named(ship, T_SHIP);
    b.named(det_of_form(&b, m), DET);
    b.root(xp);
    b.finish()
}

/// The boost as a linear map, a shear, two stretches and a turn (worked out apart from β: the
/// turn −atan β, the stretches γ√(1 + β²) and its inverse, the shear −2β/(1 + β²)), made by
/// the linear map's own law: its entry across the top, −γβ.
fn as_a_map(beta: f64) -> f64 {
    let g = 1. / (1. - beta * beta).max(1e-12).sqrt();
    let s1 = g * (1. + beta * beta).sqrt();
    let [[_, top], _] = map_of(-beta.atan(), s1, 1. / s1, -2. * beta / (1. + beta * beta));
    top
}

/// The rows that have a number (see [`with_numbers`]).
fn rows(run: &Run) -> Vec<Observable> {
    let t = elapsed(run);
    let v = run.q(V);
    let beta = run.q(BETA).value();
    let mut out = vec![
        Row::new(
            "the map's top right, a shear, stretches and a turn",
            ONE * as_a_map(beta),
        )
        .against(-(ONE * beta) * law::gamma(v).value())
        .row(),
        Row::new("ship's clock, in its frame", run.q(T_SHIP))
            .against(law::dilated(t, v))
            .row(),
        Row::new("determinant of the map", run.q(DET))
            .against(Q::new(1.))
            .row(),
        // The flash at x = c·t, carried: x′ = γ(x − v·t) = γ·c·t·(1 − β), worked apart.
        Row::new("flash's place, ship's frame", run.q(X_P))
            .against((LIGHT * t).to::<Metre>() * (law::gamma(v).value() * (1. - beta)))
            .row(),
        Row::new("flash's time, ship's frame", run.q(T_P)).row(),
    ];
    if t.value() > 0.05 {
        out.insert(
            0,
            Row::new(
                "flash's speed, ship's frame",
                (run.q(X_P) / run.q(T_P)).to(),
            )
            .against(LIGHT)
            .row(),
        );
    }
    with_numbers(out)
}

fn after(run: &mut Run) {
    if run.t() >= RUN.value() {
        run.again();
    }
}

fn diagram() -> Diagram {
    Diagram {
        origin: [0.25, 0.88],
        size: 0.78,
        reach: (LIGHT * RUN).to(),
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let d = diagram();
    let t = elapsed(run);
    let flash = d.at(run.q(X), t);
    let ship = d.at(run.q(S), t);
    algebra::places(
        run,
        &[
            X.at([flash[0] + 0.04, flash[1]]),
            X_P.at([flash[0] + 0.08, flash[1]]),
            T_P.at([flash[0] + 0.12, flash[1]]),
            S.at([ship[0] - 0.04, ship[1]]),
            T_SHIP.at([ship[0] - 0.08, ship[1]]),
            V.at([ship[0] - 0.04, ship[1] + 0.04]),
            BETA.at([ship[0] - 0.08, ship[1] + 0.04]),
            GAMMA.at([1.25, 0.3]),
            DET.at([1.25, 0.4]),
            C.at([d.origin[0] + 0.1, d.origin[1] - 0.06]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The Earth's axes and the ship's, leaning in by β; the paths of the flash and of the ship
    // so far, each from the form's integrals; the flash's event now, with the lines of the
    // ship's frame through it (where its x′ and its t′ are read).
    let d = diagram();
    d.axes(stage, Q::new(1e8));
    let beta = run.q(BETA).value();
    d.moving_axes(stage, beta, ink::GOLD);
    let path = |h: Vec<[f64; 2]>| -> Vec<[f32; 2]> {
        h.iter()
            .map(|p| d.at(metres(p[1]), seconds(p[0])))
            .collect()
    };
    stage.path(&path(run.history_of(X)), kit::pen::LINE, ink::GOLD, 1., 0.6);
    stage.path(&path(run.history_of(S)), kit::pen::LINE, ink::INK, 0.9, 0.);
    let t = elapsed(run);
    let flash = d.at(run.q(X), t);
    let ship = d.at(run.q(S), t);
    kit::ball(stage, flash, 0.012, ink::GOLD, 1.);
    kit::ball(stage, ship, 0.01, ink::INK, 0.5);
    // Through the flash: the line of the ship's "now" (ct − βx kept) and of its "here"
    // (x − βct kept), back to where they meet the ship's axes.
    let (x, ct) = (run.q(X).value(), (LIGHT * t).to::<Metre>().value());
    let k = (1. - beta * beta).max(1e-9);
    // Where each meets the other axis: on the place axis (u, βu), on the time axis (βw, w).
    let on_place = {
        let u = (x - beta * ct) / k;
        [u, beta * u]
    };
    let on_time = {
        let w = (ct - beta * x) / k;
        [beta * w, w]
    };
    let to = |p: [f64; 2]| d.at(metres(p[0]), (metres(p[1]) / LIGHT).to());
    for p in [on_place, on_time] {
        stage.line(flash, to(p), kit::pen::HAIR, ink::GOLD, 0.7, 0.);
    }
    kit::note(
        stage,
        "gold: the ship's axes and the flash; ink: the ship's path",
    );
}

fn plot(run: &Run) -> Plot {
    // The ship's clock in its frame against the Earth's: the law t/γ.
    let v = run.q(V);
    let pts = run.history_of(T_SHIP);
    Graph::<Second, Second>::new(
        Axis::new("Earth's time", 0., RUN.value()),
        Axis::new("ship's clock, in its frame", 0., RUN.value()),
    )
    .law(|t| law::dilated(t, v))
    .measured(
        "measured",
        Trace::Line,
        pts.iter().map(|p| (seconds(p[0]), seconds(p[1]))),
        ink::COOL,
    )
    .done()
}

pub static LORENTZ_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace: |_| 0.5,
    after: Some(after),
    ..Spec::new(lorentz_form, rows, draw, plot, places)
};

pub const LORENTZ: crate::Lens = crate::Lens {
    scale: Some(8),
    formula: Some("lorentz-transformation"),
    params: LORENTZ_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("lorentz", "4E", |_| {
        Box::new(Algebra::new(&LORENTZ_SPEC, LORENTZ_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_map_keeps_lights_speed_and_area_and_slows_the_ships_clock() {
        for beta in [0., 0.6, 0.9] {
            let mut m = Algebra::new(&LORENTZ_SPEC, LORENTZ_PARAMS);
            m.set(&[beta]);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let c = 299_792_458.;
            let t = m.run.t();
            // Closed forms apart: x′ = γ(1 − β)ct, t′ = γ(1 − β)t for the flash.
            let g = 1. / (1. - beta * beta).sqrt();
            let xp = m.run.q(X_P).value();
            assert!(
                (xp - g * (1. - beta) * c * t).abs() < 1e-6 * c * t,
                "{beta}"
            );
            let tp = m.run.q(T_P).value();
            assert!((tp - g * (1. - beta) * t).abs() < 1e-6 * t, "{beta}");
            assert!((m.run.q(DET).value() - 1.).abs() < 1e-9);
            let ts = m.run.q(T_SHIP).value();
            assert!((ts - t / g).abs() < 1e-6 * t, "{beta}");
        }
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        // A row breaks, or loses its number and is not shown.
        let whole = {
            let mut m = Algebra::new(&LORENTZ_SPEC, LORENTZ_PARAMS);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            m.observables().len()
        };
        // The determinant taken away is 1, the boost's own: it is proven by its law asked wrong.
        let wrong = crate::law::wrong("determinant", || {
            let mut m = Algebra::new(&LORENTZ_SPEC, LORENTZ_PARAMS);
            m.step(crate::dt!(1. / 60.));
            m.observables()
        });
        assert!(wrong.iter().any(|o| o.off().is_some_and(|off| off > 0.05)));
        // Parts in order: the contraction (γ), the map acting on the flash, the determinant.
        for part in 0..2 {
            let mut m = Algebra::new(&LORENTZ_SPEC, LORENTZ_PARAMS);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            let rows = m.observables();
            let broken =
                rows.len() < whole || rows.iter().any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
