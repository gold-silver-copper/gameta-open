//! A block warmed by a heater for ten seconds, made of its formulas: the heat put in is
//! Q = ∫P dt, the block's temperature climbs by it over its heat capacity, dT/dt = P/(m·c),
//! and a thermometer in the block comes to the block's temperature, dTth/dt = (T − Tth)/τ.
//! So Q = m·c·ΔT.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::solve;
use crate::phys::energy::work_done;
use crate::phys::letters::{HEAT, M, P, T, TIME};
use crate::phys::thermal::toward;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const POWER: Slider<Watt> = Slider::new(0, Range::new("heater", 50., 500., 200.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("block's mass", 0.1, 2., 0.5));
const SPECIFIC: Slider<JoulePerKilogramKelvin> =
    Slider::new(2, Range::new("specific heat", 100., 4200., 900.).log());

pub const HEAT_CAPACITY_PARAMS: &[Param] = &[POWER.param, MASS.param, SPECIFIC.param];

/// How long the heater is on, s; the block's start, K; how long the thermometer takes, s.
const ON: f64 = 10.;
const START: f64 = 293.15;
const LAG: f64 = 0.5;
const LAGS: Q<Second> = Q::new(LAG);

/// The letters of the form, each with the unit it is read in.
const SC: Letter<JoulePerKilogramKelvin> = Letter::new("c");
const CAP: Letter<JoulePerKelvin> = Letter::new("m·c");
const READ: Letter<Kelvin> = Letter::new("Tth");
const GAP: Letter<Kelvin> = Letter::new("T − Tth");
const ON_FOR: Letter<Second> = Letter::new("heater on for");

/// A body of mass `m` and specific heat `c` given heat `q` warms by Q/(m·c).
pub fn warming(q: Q<Joule>, m: Q<Kilogram>, c: Q<JoulePerKilogramKelvin>) -> Q<Kelvin> {
    (q / (m * c)).to()
}

/// The heat a body of mass `m` and specific heat `c` takes to warm a kelvin: C = m·c.
fn capacity_in<'b, T: Unit, A, C>(b: &'b Build<T>, m: N<'b, A>, c: N<'b, C>) -> N<'b, Entropy>
where
    A: Times<C, Out = Entropy>,
{
    b.mul(m, c)
}

/// Heat capacity's own law, as a part of another lens's form: the heat a body of mass `m` and
/// specific heat `c` takes to warm a kelvin, C = m·c (or an amount in moles times a heat a
/// mole), marked there as this lens.
pub fn capacity_of<'b, T: Unit, A, C>(b: &'b Build<T>, m: N<'b, A>, c: N<'b, C>) -> N<'b, Entropy>
where
    A: Times<C, Out = Entropy>,
{
    b.part("heat-capacity", "the heat a kelvin takes, m·c", 1., || {
        capacity_in(b, m, c)
    })
}

/// [`capacity_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant::<JoulePerKilogramKelvin>(900., "c");
    capacity_of(&b, b.constant::<Kilogram>(1., "m"), c);
    b.finish()
}

static LAW: Law = Law::new("heat-capacity");

/// Heat capacity's own law, as a law called: the heat (J) a body of mass `m` (kg) and specific
/// heat `c` (J/(kg·K)) holds `dt` (K) warmer, m·c·ΔT.
pub fn heat_held(m: f64, c: f64, dt: f64) -> f64 {
    LAW.gives(m * c * dt)
}

/// Q = ∫P·[t < 10 s] dt; T = START + ∫P·[t < 10 s]/(m·c) dt; Tth = START + ∫(T − Tth)/τ dt.
pub fn heat_capacity_form() -> Form {
    let b = Build::<Second>::new();
    let p = b.slider(POWER, P);
    let m = b.slider(MASS, M);
    let c = b.slider(SPECIFIC, SC);
    let on_for = b.constant_as(ON, ON_FOR);
    let on = b.less(b.t(), on_for);
    let heater = b.mul(p, on);
    b.term(heater, "the heater");
    // The heat put in, the heater's work, its power added up (work's own).
    b.named(work_done(&b, heater), HEAT);
    let cap = b.named(capacity_in(&b, m, c), CAP);
    let start = b.constant::<Kelvin>(START, "T₀");
    b.hush(start);
    let t = b.integral::<Kelvin>(Some(start));
    let t = b.named(t, T);
    // The warming a second: the x with C·x = P (the linear equation's own).
    b.feed(t, solve(&b, cap, b.zero(), heater));
    let read = b.integral::<Kelvin>(Some(start));
    let read = b.named(read, READ);
    b.named(t - read, GAP);
    let lag = b.constant_as(LAG, TIME);
    b.feed(read, toward(&b, t, read, lag));
    b.root(read);
    b.finish()
}

/// The heat the heater has given by now: P for the first ten seconds.
fn given(run: &Run) -> Q<Joule> {
    given_in(run, run.t().min(ON))
}

/// What the thermometer reads by now, worked apart: the block climbs at r = P/(m·c) for ten
/// seconds, and a thermometer τ slow follows a climb r·t at r·(t − τ(1 − e^(−t/τ))); once the
/// heater is off it closes the rest of the gap as e^(−(t − 10 s)/τ).
fn read_apart(run: &Run) -> Q<Kelvin> {
    let a_second = warming(given_in(run, 1.), run.q(M), run.q(SC));
    let (t, tau) = (run.t(), LAG);
    let on = t.min(ON);
    let at_off = a_second * (on - tau * (1. - (-on / tau).exp()));
    let full = a_second * ON;
    full + (at_off - full) * (-(t - on) / tau).exp()
}

/// The heat the heater gives in `seconds` while on.
fn given_in(run: &Run, seconds: f64) -> Q<Joule> {
    (run.q(P) * Q::<Second>::from_si(seconds)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let warmed = run.q(READ) - Q::new(START);
    let mut out = vec![
        // The thermometer lags the block by τ: scored against that lag, worked apart.
        Row::new("warmed by, read", warmed)
            .against(read_apart(run))
            .row(),
        Row::new("heat put in", run.q(HEAT))
            .against(given(run))
            .row(),
        Row::new("heat capacity m·c", run.q(CAP)).row(),
    ];
    // A thermometer τ slow, following a steady climb r, reads τ of it behind (r·τ): once it
    // has had five times τ to settle into following (within e⁻⁵), while the heater is on.
    let t = run.t();
    if (5. * LAG..ON).contains(&t) {
        let a_second = warming(given_in(run, 1.), run.q(M), run.q(SC));
        out.push(
            Row::new("the thermometer behind the block", run.q(GAP))
                .against(a_second * LAG)
                .row(),
        );
    }
    // Once the heater is off, the block holds still and the thermometer closes the rest of
    // the gap as e^(−(t − 10 s)/τ): half of it after τ·ln 2.
    // Not half closed yet once it stopped: past the time since (judged once the law's is
    // passed).
    let half = |s: f64| {
        // The run's time, in seconds (SI by construction).
        Row::new(
            "half the gap closed after the heater stopped",
            Q::<Second>::from_si(s),
        )
        .against(LAGS * std::f64::consts::LN_2)
        .row()
    };
    match super::halfway(&run.history_of(GAP), ON) {
        Some(s) => out.push(half(s)),
        None if t > ON => out.push(half(t - ON).not_by()),
        None => {}
    }
    out
}

/// The reading since the heater came on, a point a tenth of a second.
fn after(run: &mut Run) {
    let (t, warmed) = (run.t(), run.q(READ).value() - START);
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| t - p[0] >= 0.1) && t <= 30. {
        run.log.push([t, warmed]);
    }
}

/// The block on the stage, its heater under it, the thermometer in it.
const BLOCK: ([f32; 2], [f32; 2]) = ([0.45, 0.42], [1.0, 0.78]);
const STEM: f32 = 0.88;

/// The most this lens warms a block, K: the heater's most for ten seconds into the least
/// heat capacity.
fn most() -> f64 {
    warming(
        (POWER.max() * Q::<Second>::new(ON)).to(),
        MASS.min(),
        SPECIFIC.min(),
    )
    .value()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([x0, y0], [x1, y1]) = BLOCK;
    let mid = (x0 + x1) / 2.;
    algebra::places(
        run,
        &[
            P.at([mid, y1 + 0.08]),
            ON_FOR.at([mid + 0.2, y1 + 0.08]),
            HEAT.at([mid, y1 - 0.04]),
            M.at([x0 + 0.08, y0 + 0.08]),
            SC.at([x0 + 0.08, y0 + 0.16]),
            CAP.at([x0 + 0.12, (y0 + y1) / 2.]),
            T.at([mid, (y0 + y1) / 2.]),
            GAP.at([STEM, y1 - 0.06]),
            TIME.at([STEM + 0.05, y1 - 0.02]),
            READ.at([STEM, y0 - 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A block as big as its mass, glowing as warm as the form holds it, on a heater lit while
    // it is on; a thermometer in it whose column climbs with its reading (full at the most
    // this lens can warm a block).
    let ([x0, y0], [x1, y1]) = BLOCK;
    let side = 0.5 + 0.5 * (run.q(M).value() / 2.).cbrt() as f32;
    let (cx, w, h) = ((x0 + x1) / 2., (x1 - x0) * side, (y1 - y0) * side);
    let warm = ((run.q(T).value() - START) / most()).clamp(0., 1.) as f32;
    kit::block(
        stage,
        [cx - w / 2., y1 - h],
        [cx + w / 2., y1],
        ink::mix(ink::MUTED, ink::HOT, warm),
        0.5 * warm,
    );
    let lit = run.t() < ON;
    kit::block(
        stage,
        [x0 - 0.05, y1 + 0.01],
        [x1 + 0.05, y1 + 0.05],
        if lit { ink::HOT } else { ink::WALL },
        if lit { 0.8 } else { 0. },
    );
    // The thermometer, its bulb in the block.
    let (top, bulb) = (0.1f32, y1 - 0.08);
    stage.rect(
        [STEM - 0.01, top],
        [STEM + 0.01, bulb],
        0.004,
        ink::WALL,
        0.9,
        0.,
    );
    let warmed = run.q(READ).value() - START;
    let f = (warmed / most()).clamp(0., 1.) as f32;
    stage.rect(
        [STEM - 0.005, bulb - (bulb - top) * f],
        [STEM + 0.005, bulb],
        0.,
        ink::HOT,
        0.95,
        0.4,
    );
    kit::ball(stage, [STEM, bulb], 0.018, ink::HOT, 0.4);
    stage.tag(
        [STEM + 0.03, bulb - (bulb - top) * f],
        format!("+{warmed} K", warmed = crate::short(warmed)),
        ink::HOT,
        Anchor::Start,
    );
    kit::note(
        stage,
        if lit {
            format!("heater on, {} s", crate::short(run.t()))
        } else {
            "heater off".to_owned()
        },
    );
    kit::readout(
        stage,
        [cx, y1 + 0.13],
        format!("{} J in", crate::short(run.q(HEAT).value())),
        ink::GOLD,
    );
}

fn plot(run: &Run) -> Plot {
    let (p, m, c) = (run.q(P), run.q(M), run.q(SC));
    let top = warming((p * Q::<Second>::new(ON)).to(), m, c).value();
    Graph::<Second, Kelvin>::new(
        Axis::new("time", 0., 30.),
        Axis::new("warmed by", 0., top * 1.2),
    )
    .law(|t| warming((p * t.min(Q::new(ON))).to(), m, c))
    .measured(
        "thermometer",
        Trace::Line,
        // The log holds seconds and kelvin.
        crate::phys::kinematics::measure::logged(run),
        ink::HOT,
    )
    .done()
}

pub static HEAT_CAPACITY_SPEC: Spec = Spec {
    h: crate::step!(0.005),
    after: Some(after),
    ..Spec::new(heat_capacity_form, rows, draw, plot, places)
};

pub const HEAT_CAPACITY: crate::Lens = crate::Lens {
    scale: Some(-1),
    offer: Some(offered),
    formula: Some("specific-heat"),
    params: HEAT_CAPACITY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Cool it and heat again"),
    ..crate::phys::spine::lens_of("heat-capacity", "5E", |_| {
        Box::new(Algebra::new(&HEAT_CAPACITY_SPEC, HEAT_CAPACITY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&HEAT_CAPACITY_SPEC, HEAT_CAPACITY_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(25 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn ten_seconds_of_heat_warm_a_block_by_q_over_mc() {
        for v in [[200., 0.5, 900.], [500., 2., 4200.], [50., 0.1, 100.]] {
            let a = run(&v, None);
            let [p, m, c] = v;
            // Closed form: 10 s of P, over m c.
            let want = p * 10. / (m * c);
            let got = a.run.q(READ).value() - START;
            assert!((got / want - 1.).abs() < 2e-3, "{v:?}: {got} {want}");
            assert!((a.run.q(HEAT).value() - p * 10.).abs() < p * 0.02);
        }
    }

    /// The reading is scored against the thermometer's lag, worked apart: while the block
    /// climbs, the reading is τ behind it and on its law (within 2% at 5 s, where Q/(m·c) is
    /// 10% above it).
    #[test]
    fn the_reading_is_scored_against_the_thermometers_lag() {
        for secs in [5., 10.] {
            let mut a = Algebra::new(&HEAT_CAPACITY_SPEC, HEAT_CAPACITY_PARAMS);
            a.set(&[200., 0.5, 900.]);
            for _ in 0..(secs * 60.) as usize {
                a.step(crate::dt!(1. / 60.));
            }
            let row = a
                .observables()
                .into_iter()
                .find(|r| r.name() == "warmed by, read");
            assert!(
                row.is_some_and(|r| r.off().is_some_and(|d| d < 0.02)),
                "{secs}: {row:?}"
            );
        }
    }

    #[test]
    fn taking_each_part_away_breaks_the_warming_row() {
        let off = |i: Option<usize>| {
            let a = run(&[200., 0.5, 900.], i);
            let o = a.observables();
            o.iter()
                .find(|r| r.name() == "warmed by, read")
                .and_then(|r| r.off())
                .unwrap_or(0.)
        };
        assert!(off(None) < 0.01);
        // The heater, the heat a kelvin takes, the thermometer: each gone, the reading misses
        // (the work, part 1, is the heat put in).
        for i in [0, 2, 3] {
            assert!(off(Some(i)) > 0.5, "{i}: {}", off(Some(i)));
        }
    }
}
