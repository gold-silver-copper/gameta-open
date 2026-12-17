//! The first law, made of its formulas: a gas under a lid held at one pressure, warmed by a
//! heater for ten seconds. The lid rises to where the gas's pressure is the lid's,
//! V → n·R·T/p, and the gas does the work p·dV on it; what is left of the heat warms the
//! gas, Cv·dT/dt = P − p·dV/dt with Cv = (3/2)·n·R. So ΔU = Q − W, and for this gas W = (2/5)·Q.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_of;
use crate::math::vector_calculus::along_path;
use crate::phys::constants::GAS;
use crate::phys::energy::{energy_kept, work_done};
use crate::phys::law;
use crate::phys::letters::{HEAT, P, T};
use crate::phys::thermal::{capacity_of, ideal_volume};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const POWER: Slider<Watt> = Slider::new(0, Range::new("heater", 5., 40., 20.));
const LID: Slider<Kilopascal> = Slider::new(1, Range::new("lid's pressure", 50., 200., 100.));
const AMOUNT: Slider<Mole> = Slider::new(2, Range::new("gas's amount", 0.02, 0.08, 0.04));

pub const FIRST_LAW_PARAMS: &[Param] = &[POWER.param, LID.param, AMOUNT.param];

/// How long the heater is on, s; the gas's start, K; how quickly the lid follows, s; the
/// volume under the lid resting on the cylinder's floor, L.
const ON: f64 = 10.;
const START: f64 = 300.;
const LAG: f64 = 0.02;
const FLOOR_VOLUME: f64 = 0.1;

/// The letters of the form, each with the unit it is read in.
const PL: Letter<Kilopascal> = Letter::new("p");
const N: Letter<Mole> = Letter::new("n");
const R: Letter<JoulePerMoleKelvin> = Letter::new("R");
const V: Letter<Litre> = Letter::new("V");
const VEQ: Letter<Litre> = Letter::new("nRT/p");
const CV: Letter<JoulePerKelvin> = Letter::new("Cv");
const WORK: Letter<Joule> = Letter::new("W");
const TIME: Letter<Second> = Letter::new("heater on for");
const E_INT: Letter<Joule> = Letter::new("E_int");

/// For a gas of three motions warmed at one pressure, the share of the heat that goes out
/// as work: n·R·ΔT of (5/2)·n·R·ΔT.
pub fn isobaric_work(q: Q<Joule>) -> Q<Joule> {
    q * 0.4
}

/// How fast a body warms that takes in `heat` and does `work` (both as powers) and warms a
/// kelvin for `cv`: what the heat leaves after the work is its internal energy's (energy
/// conserved's own), over Cv.
fn warming_in<'b, T: Unit>(
    b: &'b Build<T>,
    heat: N<'b, Power>,
    work: N<'b, Power>,
    cv: N<'b, Entropy>,
) -> N<'b, <Temperature as Per<Time>>::Out> {
    energy_kept(b, &[heat], &[work]) / cv
}

/// The first law's own law, as a part of another lens's form: how fast a body warms that
/// takes in `heat` and does `work` (both as powers) and warms a kelvin for `cv`,
/// dT/dt = (Q̇ − Ẇ)/Cv, marked there as this lens.
pub fn heat_less_work<'b, T: Unit>(
    b: &'b Build<T>,
    heat: N<'b, Power>,
    work: N<'b, Power>,
    cv: N<'b, Entropy>,
) -> N<'b, <Temperature as Per<Time>>::Out> {
    b.part(
        "first-law",
        "the heat left after the work, warming it",
        0.,
        || warming_in(b, heat, work, cv),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("first-law");

/// The first law's own law, as a law called: how much a body warms (K) that takes in `heat`
/// and does `work` (both J) and warms a kelvin for `cv` (J/K), (Q − W)/Cv.
pub fn heat_less_work_by(heat: f64, work: f64, cv: f64) -> f64 {
    LAW.gives((heat - work) / cv)
}

/// [`heat_less_work`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let (q, w) = (b.constant::<Watt>(20., "Q̇"), b.constant::<Watt>(8., "Ẇ"));
    heat_less_work(&b, q, w, b.constant::<JoulePerKelvin>(1., "Cv"));
    b.finish()
}

pub fn first_law_form() -> Form {
    let b = Build::<Second>::new();
    let p = b.slider(POWER, P);
    let lid = b.slider(LID, PL);
    let n = b.slider(AMOUNT, N);
    let r = b.constant_as(GAS.value(), R);
    let on_for = b.constant_as(ON, TIME);
    let heater = b.mul(p, b.less(b.t(), on_for));
    let q = b.integral_as(HEAT);
    b.feed(q, heater);
    let start = b.constant::<Kelvin>(START, "T₀");
    b.hush(start);
    let t = b.integral::<Kelvin>(Some(start));
    let t = b.named(t, T);
    // Where the lid comes to rest: the ideal gas law at the lid's pressure (pressure's own),
    // or on the cylinder's floor should nothing hold it up.
    let floor = b.constant::<Litre>(FLOOR_VOLUME, "V_floor");
    b.hush(floor);
    let on_floor = |x| b.sum(&[x, b.mul(b.less(x, floor), floor - x)]);
    let rest = b.named(ideal_volume(&b, n, t, lid), VEQ);
    let rest_held = on_floor(rest);
    // The lid starts at rest: n·R·T₀/p.
    let v0 = ideal_volume(&b, n, start, lid);
    b.join(v0, rest);
    b.hush(v0);
    let v = b.integral::<Litre>(Some(on_floor(v0)));
    let v = b.named(v, V);
    let lag = b.constant::<Second>(LAG, "τ");
    b.hush(lag);
    let rises = (rest_held - v) / lag;
    b.feed(v, rises);
    // The work on the lid, p·dV: the lid's pressure along its path in volume, a line integral's
    // own, added up as work's own.
    let push = along_path(&b, Vector::new(&b, [lid]), Vector::new(&b, [rises]));
    b.named(work_done(&b, push), WORK);
    let one_and_half = b.number(1.5);
    let cv = b.named(capacity_of(&b, n, b.mul(one_and_half, r)), CV);
    // What the heat leaves after the work is the internal energy's (energy conserved's own).
    b.feed(t, warming_in(&b, heater, push, cv));
    // The gas's internal energy, its three motions' share: E_int = Cv·T.
    b.named(b.mul(cv, t), E_INT);
    b.root(v);
    b.finish()
}

/// The heat the heater has given by now.
fn given(run: &Run) -> Q<Joule> {
    (run.q(P) * Q::<Second>::from_si(run.t().min(ON))).to()
}

/// The internal energy gained: (3/2)·n·R·ΔT, from the gas's temperature.
fn gained(run: &Run) -> Q<Joule> {
    (run.q(N) * GAS * (run.q(T) - Q::new(START)) * 1.5).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let q = given(run);
    // The lid trails where the gas would hold it by its lag, so the work it has taken trails
    // the law by about the heat of one lag, a share τ/t of all given: the shares are read once
    // that is under 4 %.
    let trailing = run.t() < LAG / 0.04;
    vec![
        Row::new("work on the lid", run.q(WORK))
            .against(isobaric_work(q))
            .row()
            .waiting_if(trailing),
        Row::new("internal energy gained", gained(run))
            .against(q - isobaric_work(q))
            .row()
            .waiting_if(trailing),
        Row::new(
            "gas's pressure",
            law::ideal_gas(run.q(N), run.q(T), run.q(V)).to::<Kilopascal>(),
        )
        .against(run.q(PL))
        .row(),
        // ∫p dV from where the lid began to where it is (the integral's own), against the
        // work the form added up on the lid.
        Row::new("∫p dV, the lid's pressure over its sweep", swept(run))
            .against(run.q(WORK))
            .row(),
        Row::new("heat in", run.q(HEAT)).row(),
    ]
}

/// The lid's pressure added up over the volume it swept, from where it began (n·R·T₀/p, or
/// the floor) to where it is now: ∫p dV, the integral's own.
fn swept(run: &Run) -> Q<Joule> {
    let p = run.q(PL).to::<Pascal>().value();
    // Litres as cubic metres.
    let litre = 1e-3;
    let began = (run.q(N).value() * GAS.value() * START / p.max(1e-9)).max(FLOOR_VOLUME * litre);
    let now = run.q(V).value() * litre;
    // The integral's number, in joules (SI by construction).
    Q::from_si(area_of(|_| p, began, now, 16))
}

/// The heat in, the work out and the energy kept, a point a tenth of a second.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| t - p[0] >= 0.1) && t <= 20. {
        run.log.push([t, run.q(WORK).value()]);
    }
}

/// The cylinder on the stage: its floor, its walls, a litre's height.
const FLOOR: f32 = 0.86;
const WALLS: (f32, f32) = (0.55, 1.05);
const LITRE: f32 = 0.18;

fn lid_at(run: &Run) -> f32 {
    FLOOR - LITRE * run.q(V).value() as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x0, x1) = WALLS;
    let mid = (x0 + x1) / 2.;
    let y = lid_at(run);
    algebra::places(
        run,
        &[
            P.at([mid, FLOOR + 0.06]),
            TIME.at([mid + 0.2, FLOOR + 0.06]),
            HEAT.at([mid - 0.15, FLOOR - 0.04]),
            T.at([mid, (y + FLOOR) / 2.]),
            N.at([mid - 0.15, (y + FLOOR) / 2.]),
            R.at([mid + 0.15, (y + FLOOR) / 2.]),
            CV.at([mid - 0.1, FLOOR - 0.1]),
            V.at([x1 + 0.08, (y + FLOOR) / 2.]),
            VEQ.at([x1 + 0.08, y]),
            PL.at([mid, y - 0.08]),
            WORK.at([mid + 0.15, y - 0.04]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A glass cylinder on a heater lit while it is on; the gas tinted as warm as the form
    // holds it; the lid where the form has it, a weight on it as heavy as its pressure.
    let (x0, x1) = WALLS;
    let y = lid_at(run);
    let warm = ((run.q(T).value() - START) / 400.).clamp(0., 1.) as f32;
    kit::wash(
        stage,
        [x0, y],
        [x1, FLOOR],
        ink::mix(ink::COOL, ink::HOT, warm),
        0.25,
    );
    kit::glass(stage, [x0 - 0.01, 0.08], [x1 + 0.01, FLOOR]);
    kit::block(stage, [x0, y - 0.03], [x1, y], ink::MUTED, 0.);
    let weight = 0.04 + 0.08 * (run.q(PL).value() / 200.) as f32;
    let mid = (x0 + x1) / 2.;
    kit::block(
        stage,
        [mid - 0.08, y - 0.03 - weight],
        [mid + 0.08, y - 0.03],
        ink::GOLD,
        0.,
    );
    let lit = run.t() < ON;
    kit::block(
        stage,
        [x0 - 0.05, FLOOR + 0.01],
        [x1 + 0.05, FLOOR + 0.05],
        if lit { ink::HOT } else { ink::WALL },
        if lit { 0.8 } else { 0. },
    );
    // A rule of litres beside the cylinder.
    for l in 0..=4 {
        let yy = FLOOR - LITRE * l as f32;
        stage.line(
            [x1 + 0.02, yy],
            [x1 + 0.05, yy],
            kit::pen::HAIR,
            ink::DIM,
            1.,
            0.,
        );
        stage.tag(
            [x1 + 0.06, yy + 0.01],
            format!("{l} L"),
            ink::DIM,
            Anchor::Start,
        );
    }
    stage.tag(
        [0.06, 0.07],
        format!(
            "Q {} J in, W {} J out, ΔU {} J kept",
            crate::short(run.q(HEAT).value()),
            crate::short(run.q(WORK).value()),
            crate::short(gained(run).value())
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let p = run.q(P);
    let top: Q<Joule> = (POWER.max() * Q::<Second>::new(ON)).to();
    Graph::<Second, Joule>::new(
        Axis::new("time", 0., 20.),
        Axis::new("work on the lid", 0., isobaric_work(top).value() * 1.1),
    )
    .law(|t| isobaric_work((p * t.min(Q::new(ON))).to()))
    .measured(
        "the lid",
        Trace::Line,
        // The log holds seconds and joules.
        crate::phys::kinematics::measure::logged(run),
        ink::GOLD,
    )
    .done()
}

pub static FIRST_LAW_SPEC: Spec = Spec {
    h: crate::step!(0.002),
    after: Some(after),
    ..Spec::new(first_law_form, rows, draw, plot, places)
};

pub const FIRST_LAW: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("first-law"),
    offer: Some(offered),
    params: FIRST_LAW_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Cool it and heat again"),
    ..crate::phys::spine::lens_of("first-law", "5E", |_| {
        Box::new(Algebra::new(&FIRST_LAW_SPEC, FIRST_LAW_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&FIRST_LAW_SPEC, FIRST_LAW_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(20 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn heat_goes_two_fifths_to_work_and_three_fifths_to_the_gas() {
        for v in [[20., 100., 0.04], [40., 50., 0.02], [5., 200., 0.08]] {
            let a = run(&v, None);
            let [p, lid, n] = v;
            // Closed forms at one pressure: ΔT = Q / ((5/2) n R), W = n R ΔT = p ΔV.
            let q = p * 10.;
            let dt = q / (2.5 * n * 8.314_462_618);
            let w = a.run.q(WORK).value();
            assert!(
                (w / (n * 8.314_462_618 * dt) - 1.).abs() < 0.01,
                "{v:?}: {w}"
            );
            let got = a.run.q(T).value() - START;
            assert!((got / dt - 1.).abs() < 0.01, "{v:?}: {got} {dt}");
            // The lid has risen by n R ΔT / p, in litres (kPa·L = J).
            let dv = a.run.q(V).value() - n * 8.314_462_618 * START / lid;
            assert!(
                (dv / (n * 8.314_462_618 * dt / lid) - 1.).abs() < 0.01,
                "{v:?}: {dv}"
            );
        }
    }

    #[test]
    fn each_part_taken_away_breaks_a_row() {
        let off = |i: Option<usize>, name: &str| {
            let a = run(&[20., 100., 0.04], i);
            a.observables()
                .into_iter()
                .find(|o| o.name() == name)
                .and_then(|o| o.off())
                .unwrap_or(1.)
        };
        for name in [
            "work on the lid",
            "internal energy gained",
            "gas's pressure",
        ] {
            assert!(off(None, name) < 0.02, "{name}");
        }
        // The gas's pressure on the lid, the line integral along its path, the work, the heat
        // a kelvin takes, the energy kept.
        assert!(off(Some(0), "work on the lid") > 0.5);
        assert!(off(Some(1), "internal energy gained") > 0.3);
        assert!(off(Some(2), "work on the lid") > 0.5);
        assert!(off(Some(3), "internal energy gained") > 0.3);
        assert!(off(Some(4), "internal energy gained") > 0.3);
    }

    /// Taken away, each part but the gas's pressure (without which the lid has nothing under it)
    /// leaves every row a finite number.
    #[test]
    fn every_row_stays_finite_with_any_part_but_the_pressure_taken_away() {
        for i in 1..5 {
            for o in run(&[20., 100., 0.04], Some(i)).observables() {
                assert!(o.value().is_finite(), "part {i}: {}", o.name());
                assert!(o.off().is_none_or(f64::is_finite), "part {i}: {}", o.name());
            }
        }
    }
}
