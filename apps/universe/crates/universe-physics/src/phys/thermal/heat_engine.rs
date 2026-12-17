//! A heat engine, made of its formulas: a gas in a cylinder taken round Carnot's cycle, four
//! strokes a cycle. It swells at the hot side's temperature, drawing heat from it; swells on,
//! sealed from both, cooling as it works (by the adiabat's squeeze, (Th/Tc)^(3/2)); is pressed
//! at the cold side's temperature, giving heat to it; and is pressed sealed back to where it
//! began. Its temperature follows the first law, Cv·dT/dt = q − p·dV/dt; the work a cycle
//! over the heat drawn is the engine's efficiency, 1 − Tc/Th.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::area_of;
use crate::math::functions::{exp_of, ln_of};
use crate::math::number::{floor_of, ratio as ratio_law, remainder_of};
use crate::phys::constants::GAS;
use crate::phys::thermal::{heat_less_work, squeeze_between};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const HOT: Slider<Kelvin> = Slider::new(0, Range::new("hot side", 400., 800., 500.));
const COLD: Slider<Kelvin> = Slider::new(1, Range::new("cold side", 250., 350., 300.));
const RATIO: Slider<Pure> = Slider::new(2, Range::new("swells by", 1.5, 4., 2.));

pub const ENGINE_PARAMS: &[Param] = &[HOT.param, COLD.param, RATIO.param];

/// The gas (mol), its volume at the cycle's start (L), the cycle's time (s), how quickly
/// the gas comes to a side it touches (s).
const AMOUNT: f64 = 0.04;
const START: f64 = 1.;
const CYCLE: f64 = 4.;
const TOUCH: f64 = 0.004;

/// The letters of the form, each with the unit it is read in.
const TH: Letter<Kelvin> = Letter::new("T_h");
const TC: Letter<Kelvin> = Letter::new("T_c");
const R_V: Letter<Pure> = Letter::new("V₂/V₁");
const SQUEEZE: Letter<Pure> = Letter::new("(T_h/T_c)^(3/2)");
const N: Letter<Mole> = Letter::new("n");
const R: Letter<JoulePerMoleKelvin> = Letter::new("R");
const CV: Letter<JoulePerKelvin> = Letter::new("Cv");
const T: Letter<Kelvin> = Letter::new("T");
const V: Letter<Litre> = Letter::new("V");
const P: Letter<Kilopascal> = Letter::new("p");
const PDV: Letter<Watt> = Letter::new("p·dV/dt");
const QH: Letter<Watt> = Letter::new("from the hot side");
const QC: Letter<Watt> = Letter::new("from the cold side");
const WORK: Letter<Joule> = Letter::new("W");
const DRAWN: Letter<Joule> = Letter::new("Qh");

static LAW: crate::law::Law = crate::law::Law::new("heat-engine");

/// Carnot's own law, as a law called: the most of the heat drawn at `th` (K) an engine
/// giving the rest at `tc` (K) can turn into work, 1 − Tc/Th.
pub fn carnot_share(th: f64, tc: f64) -> f64 {
    LAW.gives(1. - tc / th)
}

/// Carnot's efficiency: 1 − Tc/Th.
pub fn carnot(th: Q<Kelvin>, tc: Q<Kelvin>) -> Q<Pure> {
    Q::new(1.) - (tc / th).to()
}

/// The heat a gas of `n` moles draws swelling by `ratio` at `t`: n·R·T·ln ratio.
pub fn isothermal_heat(n: Q<Mole>, t: Q<Kelvin>, ratio: Q<Pure>) -> Q<Joule> {
    (n * GAS * t * ratio.value().ln()).to()
}

pub fn engine_form() -> Form {
    let b = Build::<Second>::new();
    let th = b.slider(HOT, TH);
    let tc = b.slider(COLD, TC);
    let ratio = b.slider(RATIO, R_V);
    let n = b.constant_as(AMOUNT, N);
    let r = b.constant_as(GAS.value(), R);
    let cv = b.named(b.mul3(b.number(1.5), n, r), CV);
    // The adiabats' squeeze: sealed, T·V^(2/3) is kept, so the volume grows by (Th/Tc)^(3/2).
    let squeeze = b.named(squeeze_between(&b, th, tc), SQUEEZE);
    // Where in the cycle: s from 0 to 4, its stroke and how far through it.
    let cycle = b.constant::<Second>(CYCLE, "cycle");
    b.hush(cycle);
    let quarter = cycle / b.number(4.);
    // Where in the cycle, by division's own: what is left of the time over a cycle, in
    // quarters, and how far through this quarter.
    let left = remainder_of(&b, b.t(), cycle);
    let s = left / quarter;
    let whole = floor_of(&b, s);
    b.join(whole, left);
    b.hush(whole);
    b.hush(left);
    let f = s - whole;
    let one = b.number(1.);
    let below = |k: f64| b.less(s, b.number(k));
    let (b1, b2, b3) = (below(1.), below(2.), below(3.));
    let strokes = [b1, b2 - b1, b3 - b2, one - b3];
    // Each stroke's log of the volume's growth, and the log of the volume at its start.
    let (lr, la) = (ln_of(&b, ratio), ln_of(&b, squeeze));
    b.join(la, lr);
    b.hush(lr);
    b.hush(la);
    let zero = b.number(0.);
    let grows = [lr, la, zero - lr, zero - la];
    let starts = [zero, lr, b.sum(&[lr, la]), la];
    let log_v = b.sum(
        &strokes
            .iter()
            .zip(starts.iter().zip(grows.iter()))
            .map(|(on, (a, g))| b.mul(*on, b.sum(&[*a, b.mul(f, *g)])))
            .collect::<Vec<_>>(),
    );
    let growing = b.sum(
        &strokes
            .iter()
            .zip(grows.iter())
            .map(|(on, g)| b.mul(*on, *g))
            .collect::<Vec<_>>(),
    );
    let v1 = b.constant::<Litre>(START, "V₁");
    b.hush(v1);
    // The volume from its log, the exponential function's own.
    let v = b.named(b.mul(v1, exp_of(&b, log_v)), V);
    let dv = b.mul(v, growing) / quarter;
    let start = b.slider(HOT, Letter::<Kelvin>::new("T₀"));
    b.hush(start);
    let t = b.integral::<Kelvin>(Some(start));
    let t = b.named(t, T);
    let p = b.named(b.mul3(n, r, t) / v, P);
    let pdv = b.named(b.mul(p, dv), PDV);
    let touch = b.constant::<Second>(TOUCH, "touch");
    b.hush(touch);
    let g = cv / touch;
    let [hot_on, _, cold_on, _] = strokes;
    let qh = b.named(b.mul3(g, th - t, hot_on), QH);
    let qc = b.named(b.mul3(g, tc - t, cold_on), QC);
    // The first law's own: the heat let in less the work done warms the gas.
    b.feed(t, heat_less_work(&b, b.sum(&[qh, qc]), pdv, cv));
    let w = b.integral_as(WORK);
    b.feed(w, pdv);
    let drawn = b.integral_as(DRAWN);
    b.feed(drawn, qh);
    b.root(v);
    b.finish()
}

/// The gas's volume now by the cycle's strokes, worked apart: swelling hot by the ratio,
/// swelling sealed by the squeeze, pressed cold and pressed sealed back, each stroke's growth
/// taken a share `f` of the way through it.
fn volume_now(run: &Run) -> Q<Litre> {
    let (th, tc, ratio) = (run.q(TH).value(), run.q(TC).value(), run.q(R_V).value());
    let squeeze = (th / tc).powf(1.5);
    let s = (run.t() % CYCLE) / (CYCLE / 4.);
    let f = s.fract();
    let v = match stroke(run) {
        0 => ratio.powf(f),
        1 => ratio * squeeze.powf(f),
        2 => ratio * squeeze * ratio.powf(-f),
        _ => squeeze * squeeze.powf(-f),
    };
    Q::<Litre>::new(START) * v
}

/// The work and the heat drawn over the last whole cycle: from the log of their running
/// totals at each cycle's end.
fn last_cycle(run: &Run) -> Option<(Q<Joule>, Q<Joule>)> {
    match run.log.as_slice() {
        // The log holds the running totals in joules.
        [.., a, b] => Some((Q::from_si(b[0] - a[0]), Q::from_si(b[1] - a[1]))),
        _ => None,
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (th, tc, ratio) = (run.q(TH), run.q(TC), run.q(R_V));
    let n = Q::<Mole>::new(AMOUNT);
    let mut out = Vec::new();
    if let Some((w, q)) = last_cycle(run) {
        let drawn = isothermal_heat(n, th, ratio);
        out.push(
            // The work over the heat drawn, the ratio's own.
            Row::new(
                "efficiency",
                Q::<Pure>::from_si(ratio_law(w.value(), q.value())),
            )
            .against(carnot(th, tc))
            .row(),
        );
        out.push(
            Row::new("work a cycle", w)
                .against(drawn - isothermal_heat(n, tc, ratio))
                .row(),
        );
        out.push(Row::new("heat drawn a cycle", q).against(drawn).row());
    }
    // The work so far over the heat drawn so far, the ratio's own (shown, not scored: a cycle
    // under way is not a whole one).
    let (w, q) = (run.q(WORK).value(), run.q(DRAWN).value());
    out.push(
        // The law's number, a pure number (SI by construction).
        Row::new(
            "work over heat, so far",
            Q::<Pure>::from_si(ratio_law(w, q.max(1e-12))),
        )
        .row(),
    );
    out.push(Row::new("gas's temperature", run.q(T)).row());
    out.push(
        Row::new("gas's volume", run.q(V))
            .against(volume_now(run))
            .row(),
    );
    // The work of the hot swell, ∫p dV with p = n·R·T_h/V from V₁ to its ratio times V₁ (the
    // integral's own), against the heat it draws, n·R·T_h·ln(V₂/V₁), worked apart.
    let swell = AMOUNT * GAS.value() * th.value();
    let litre = 1e-3;
    out.push(
        Row::new(
            "the hot swell's work, ∫p dV",
            // The integral's number, in joules (SI by construction).
            Q::<Joule>::from_si(area_of(
                |v| swell / v,
                START * litre,
                START * ratio.value() * litre,
                64,
            )),
        )
        .against(isothermal_heat(n, th, ratio))
        .row(),
    );
    out
}

/// The running totals of work and heat drawn at each cycle's end; the restart clears them.
fn after(run: &mut Run) {
    let t = run.t();
    let done = (t / CYCLE).floor() as usize;
    if t < CYCLE * 0.5 {
        run.log.clear();
    }
    if done > run.log.len() {
        let (w, q) = (run.q(WORK).value(), run.q(DRAWN).value());
        run.log.push([w, q]);
    }
}

/// The cylinder on the stage: its floor and walls, a litre's height.
const FLOOR: f32 = 0.84;
const WALLS: (f32, f32) = (0.6, 1.0);
const LITRE: f32 = 0.05;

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
            TH.at([0.25, FLOOR + 0.05]),
            QH.at([0.4, FLOOR - 0.02]),
            TC.at([1.35, FLOOR + 0.05]),
            QC.at([1.2, FLOOR - 0.02]),
            T.at([mid, (y + FLOOR) / 2.]),
            N.at([mid - 0.12, (y + FLOOR) / 2.]),
            R.at([mid + 0.12, (y + FLOOR) / 2.]),
            CV.at([mid, FLOOR - 0.04]),
            P.at([mid, y + 0.04]),
            V.at([x1 + 0.08, (y + FLOOR) / 2.]),
            R_V.at([x1 + 0.08, y + 0.05]),
            SQUEEZE.at([x1 + 0.16, y + 0.1]),
            PDV.at([mid, y - 0.05]),
            WORK.at([mid + 0.15, y - 0.1]),
            DRAWN.at([0.4, FLOOR + 0.06]),
        ],
    )
}

/// Which stroke the cycle is in: 0 swelling hot, 1 swelling sealed, 2 pressed cold, 3
/// pressed sealed.
fn stroke(run: &Run) -> usize {
    ((run.t() % CYCLE) / (CYCLE / 4.)) as usize
}

fn draw(run: &Run, stage: &mut Stage) {
    // The cylinder on a slide: the hot side under it while it swells hot, the cold side while
    // it is pressed cold, a pad between otherwise; the gas tinted by its temperature; the lid
    // where the form has it.
    let (x0, x1) = WALLS;
    let (th, tc, t) = (run.q(TH).value(), run.q(TC).value(), run.q(T).value());
    let y = lid_at(run);
    let warm = ((t - 250.) / 550.).clamp(0., 1.) as f32;
    kit::wash(
        stage,
        [x0, y],
        [x1, FLOOR],
        ink::mix(ink::COOL, ink::HOT, warm),
        0.3,
    );
    kit::glass(stage, [x0 - 0.01, 0.05], [x1 + 0.01, FLOOR]);
    kit::block(stage, [x0, y - 0.03], [x1, y], ink::MUTED, 0.);
    let mid = (x0 + x1) / 2.;
    stage.line(
        [mid, y - 0.03],
        [mid, 0.03],
        kit::pen::BOLD,
        ink::MUTED,
        0.9,
        0.,
    );
    let k = stroke(run);
    let (hot_x, cold_x) = match k {
        0 => (x0, 1.15),
        2 => (0.05, x0),
        _ => (0.05, 1.15),
    };
    kit::block(
        stage,
        [hot_x, FLOOR + 0.01],
        [hot_x + 0.4, FLOOR + 0.08],
        ink::HOT,
        0.6,
    );
    kit::block(
        stage,
        [cold_x, FLOOR + 0.01],
        [cold_x + 0.4, FLOOR + 0.08],
        ink::COOL,
        0.4,
    );
    if k % 2 == 1 {
        kit::block(stage, [x0, FLOOR + 0.01], [x1, FLOOR + 0.04], ink::WALL, 0.);
    }
    stage.tag(
        [0.25, FLOOR + 0.12],
        format!("{th} K", th = crate::short(th)),
        ink::HOT,
        Anchor::Middle,
    );
    stage.tag(
        [1.35, FLOOR + 0.12],
        format!("{tc} K", tc = crate::short(tc)),
        ink::COOL,
        Anchor::Middle,
    );
    kit::readout(
        stage,
        [mid, (y + FLOOR) / 2. + 0.06],
        format!("{t} K", t = crate::short(t)),
        ink::INK,
    );
    kit::note(
        stage,
        [
            "swelling at the hot side",
            "swelling, sealed",
            "pressed at the cold side",
            "pressed, sealed",
        ]
        .get(k)
        .copied()
        .unwrap_or(""),
    );
}

fn plot(run: &Run) -> Plot {
    // The cycle in pressure and volume: its two isotherms and two adiabats, and the gas now.
    let (th, tc, ratio) = (run.q(TH), run.q(TC), run.q(R_V).value());
    let n = Q::<Mole>::new(AMOUNT);
    let p = |t: Q<Kelvin>, v: Q<Litre>| -> Q<Kilopascal> { (n * GAS * t / v).to() };
    let squeeze = (th.value() / tc.value()).powf(1.5);
    let top = p(th, Q::new(START)).value() * 1.1;
    // Along an adiabat p·V^(5/3) is kept, from the hot isotherm at V.
    let adiabat = move |v0: Q<Litre>| {
        move |v: Q<Litre>| {
            let squeezed: Q<Pure> = (v0 / v.max(Q::new(1e-3))).to();
            p(th, v0) * squeezed.value().powf(5. / 3.)
        }
    };
    let start = Q::<Litre>::new(START);
    Graph::<Litre, Kilopascal>::new(
        Axis::new("volume", 0., START * ratio * squeeze * 1.1),
        Axis::new("pressure", 0., top),
    )
    .law_named("at Th", move |v| p(th, v.max(Q::new(1e-3))))
    .law_named("at Tc", move |v| p(tc, v.max(Q::new(1e-3))))
    .law_named("sealed", adiabat(start))
    .law_named("sealed", adiabat(start * ratio))
    .measured("the gas", Trace::Dots, [(run.q(V), run.q(P))], ink::GOLD)
    .done()
}

pub static ENGINE_SPEC: Spec = Spec {
    h: crate::step!(0.0005),
    after: Some(after),
    ..Spec::new(engine_form, rows, draw, plot, places)
};

pub const HEAT_ENGINE: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("carnot-efficiency"),
    params: ENGINE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start the cycle again"),
    ..crate::phys::spine::lens_of("heat-engine", "5E", |_| {
        Box::new(Algebra::new(&ENGINE_SPEC, ENGINE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&ENGINE_SPEC, ENGINE_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(18 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn round_carnots_cycle_the_work_over_the_heat_drawn_is_one_less_tc_over_th() {
        for v in [[500., 300., 2.], [800., 250., 4.], [400., 350., 1.5]] {
            let a = run(&v, None);
            let [th, tc, r] = v;
            let (w, q) = last_cycle(&a.run).unwrap_or((Q::new(0.), Q::new(1.)));
            // Closed forms: n R Th ln r drawn, n R (Th − Tc) ln r done.
            let drawn = AMOUNT * 8.314_462_618 * th * r.ln();
            let done = AMOUNT * 8.314_462_618 * (th - tc) * r.ln();
            assert!(
                (q.value() / drawn - 1.).abs() < 0.02,
                "{v:?}: {q:?} {drawn}"
            );
            assert!((w.value() / done - 1.).abs() < 0.03, "{v:?}: {w:?} {done}");
            let eff = w.value() / q.value();
            assert!((eff - (1. - tc / th)).abs() < 0.02, "{v:?}: {eff}");
        }
    }

    #[test]
    fn without_the_sealed_strokes_or_the_gass_work_the_efficiency_misses() {
        let off = |i: Option<usize>| {
            let a = run(&[500., 300., 2.], i);
            a.observables()
                .into_iter()
                .find(|o| o.name() == "efficiency")
                .and_then(|o| o.off())
                .unwrap_or(1.)
        };
        assert!(off(None) < 0.03);
        // The parts in order: the adiabat's squeeze, division (where in the cycle), the
        // logarithm, the first law (taken away the gas does not warm at all: asked wrong).
        for i in 0..3 {
            assert!(off(Some(i)) > 0.2, "{i}: {}", off(Some(i)));
        }
        let wrong = crate::law::wrong("first-law", || run(&[500., 300., 2.], None));
        let missed = ["work a cycle", "heat drawn a cycle"].iter().any(|name| {
            wrong
                .observables()
                .into_iter()
                .find(|o| o.name() == *name)
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.05)
        });
        assert!(missed);
    }
}
