//! The second law, made of its formulas: a hot block and a cold one joined by a bar, heat
//! flowing through it as the bar conducts, P = G·(Th − Tc). Each block's entropy changes by
//! the heat it takes over its temperature, dS = dQ/T: the hot loses P/Th, the cold gains
//! P/Tc, more, so together they gain. Settled at the middle temperature Tf, together they
//! have gained C·ln(Tf/Th₀) + C·ln(Tf/Tc₀) > 0.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::ln_by_area;
use crate::phys::thermal::{carnot_share, through_bar};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const HOT: Slider<Kelvin> = Slider::new(0, Range::new("hot block starts at", 350., 600., 450.));
const COLD: Slider<Kelvin> = Slider::new(1, Range::new("cold block starts at", 250., 350., 300.));
const CAPACITY: Slider<JoulePerKelvin> = Slider::new(
    2,
    Range::new("each block's heat capacity", 100., 1000., 400.).log(),
);

pub const SECOND_LAW_PARAMS: &[Param] = &[HOT.param, COLD.param, CAPACITY.param];

/// How long the blocks take to come together, s: C/(2G).
const SETTLE: f64 = 2.;
const SETTLING: Q<Second> = Q::new(SETTLE);

/// The letters of the form, each with the unit it is read in.
const TH0: Letter<Kelvin> = Letter::new("Th₀");
const TC0: Letter<Kelvin> = Letter::new("Tc₀");
const C: Letter<JoulePerKelvin> = Letter::new("C");
const TH: Letter<Kelvin> = Letter::new("Th");
const TC: Letter<Kelvin> = Letter::new("Tc");
const P: Letter<Watt> = Letter::new("P");
const SH: Letter<JoulePerKelvin> = Letter::new("ΔSh");
const SC: Letter<JoulePerKelvin> = Letter::new("ΔSc");
const S: Letter<JoulePerKelvin> = Letter::new("ΔS");

static LAW: crate::law::Law = crate::law::Law::new("second-law");

/// The second law's own law, as a law called: the entropy (J/K) a body gains taking in the
/// heat `heat` (J) at the temperature `t` (K), Q/T.
pub fn entropy_taken(heat: f64, t: f64) -> f64 {
    LAW.gives(heat / t)
}

/// The entropy a body of heat capacity `c` gains going from `t0` to `t1`: C·ln(T₁/T₀).
pub fn entropy_change(c: Q<JoulePerKelvin>, t0: Q<Kelvin>, t1: Q<Kelvin>) -> Q<JoulePerKelvin> {
    c * (t1 / t0).to::<Pure>().value().ln()
}

pub fn second_law_form() -> Form {
    let b = Build::<Second>::new();
    let th0 = b.slider(HOT, TH0);
    let tc0 = b.slider(COLD, TC0);
    let c = b.slider(CAPACITY, C);
    let th = b.integral::<Kelvin>(Some(th0));
    let th = b.named(th, TH);
    let tc = b.integral::<Kelvin>(Some(tc0));
    let tc = b.named(tc, TC);
    // The bar's conductance, C/(2·settle).
    let settle = b.constant::<Second>(SETTLE, "settle");
    b.hush(settle);
    let g = c / b.mul(b.number(2.), settle);
    let p = b.named(through_bar(&b, g, th - tc), P);
    b.feed(th, -(p / c));
    b.feed(tc, p / c);
    let sh = b.integral_as(SH);
    b.feed(sh, -(p / th));
    let gained = p / tc;
    let sc = b.integral_as(SC);
    b.feed(sc, gained);
    let s = b.named(b.sum(&[sh, sc]), S);
    b.root(s);
    b.finish()
}

/// Where the two blocks come to: the middle, their heat capacities being equal.
fn settled(run: &Run) -> Q<Kelvin> {
    (run.q(TH0) + run.q(TC0)) / 2.
}

fn rows(run: &Run) -> Vec<Observable> {
    // Each block's entropy against C·ln(T_f/T₀), the gain once settled: read only after five
    // times the settling time, when the blocks are within e⁻⁵ of the middle (before, the
    // entropies grow on the stage and the plot).
    let (c, tf) = (run.q(C), settled(run));
    let (hot, cold) = (
        entropy_change(c, run.q(TH0), tf),
        entropy_change(c, run.q(TC0), tf),
    );
    let mut out = Vec::new();
    // The kernel's number, in seconds (SI by construction).
    if Q::<Second>::from_si(run.t()) >= SETTLING * 5. {
        out.extend([
            Row::new("entropy, both together", run.q(S))
                .against(hot + cold)
                .row(),
            Row::new("hot block's entropy", run.q(SH))
                .against(hot)
                .row(),
            Row::new("cold block's entropy", run.q(SC))
                .against(cold)
                .row(),
        ]);
    }
    // The blocks' gap closes as e^(−t/settle), each giving the other as much as it takes
    // (worked apart): half of it after settle·ln 2.
    let gap: Vec<[f64; 2]> = run
        .history_of(TH)
        .iter()
        .zip(run.history_of(TC))
        .map(|([t, h], [_, c])| [*t, h - c])
        .collect();
    if let Some(half) = super::halfway(&gap, 0.) {
        out.push(
            Row::new(
                "half the blocks' gap closed after",
                // The run's time, in seconds (SI by construction).
                Q::<Second>::from_si(half),
            )
            .against(SETTLING * std::f64::consts::LN_2)
            .row(),
        );
    }
    // The cold block's entropy by the logarithm, C·ln(Tc/Tc₀) (the logarithm's own law, an area
    // under 1/t added up by the integral's), against the heat over temperature added up.
    let ln = ln_by_area((run.q(TC) / run.q(TC0)).to::<Pure>().value());
    out.push(
        Row::new("cold block's entropy, C·ln(Tc/Tc₀)", c * ln)
            .against(run.q(SC))
            .row(),
    );
    // What an engine between the blocks could make of the heat flowing now, P·(1 − Tc/Th)
    // (Carnot's own share), against the entropy made a second times the cold block's
    // temperature, Tc·(P/Tc − P/Th): the work the flow throws away.
    let (th, tc, p) = (run.q(TH).value(), run.q(TC).value(), run.q(P).value());
    out.push(
        // The law's number, in watts (SI by construction).
        Row::new(
            "work an engine could take, a second",
            Q::<Watt>::from_si(p * carnot_share(th, tc)),
        )
        .against(Q::<Watt>::from_si(tc * (p / tc - p / th)))
        .row(),
    );
    out.push(Row::new("hot block", run.q(TH)).row());
    out.push(Row::new("cold block", run.q(TC)).row());
    out
}
/// The entropy together over time, a point a tenth of a second.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| t - p[0] >= 0.1) && t <= 15. {
        run.log.push([t, run.q(S).value()]);
    }
}

/// The two blocks and the bar on the stage.
const HOT_AT: [f32; 2] = [0.35, 0.5];
const COLD_AT: [f32; 2] = [1.25, 0.5];

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let mid = (HOT_AT[0] + COLD_AT[0]) / 2.;
    algebra::places(
        run,
        &[
            TH0.at([HOT_AT[0], HOT_AT[1] - 0.2]),
            TH.at([HOT_AT[0], HOT_AT[1]]),
            SH.at([HOT_AT[0], HOT_AT[1] + 0.2]),
            TC0.at([COLD_AT[0], COLD_AT[1] - 0.2]),
            TC.at([COLD_AT[0], COLD_AT[1]]),
            SC.at([COLD_AT[0], COLD_AT[1] + 0.2]),
            C.at([HOT_AT[0] + 0.1, HOT_AT[1] + 0.1]),
            P.at([mid, 0.45]),
            S.at([mid, 0.75]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Two blocks tinted by their temperatures, the bar between them carrying the heat (an
    // arrow as big as it); under each, the entropy it has lost or gained as a bar from a
    // middle line; under them both, the two together.
    let (th, tc) = (run.q(TH).value(), run.q(TC).value());
    let warm = |t: f64| ((t - 250.) / 350.).clamp(0., 1.) as f32;
    for (at, t) in [(HOT_AT, th), (COLD_AT, tc)] {
        kit::block(
            stage,
            [at[0] - 0.12, at[1] - 0.12],
            [at[0] + 0.12, at[1] + 0.12],
            ink::mix(ink::COOL, ink::HOT, warm(t)),
            0.4 * warm(t),
        );
        kit::readout(
            stage,
            [at[0], at[1] - 0.16],
            format!("{t} K", t = crate::short(t)),
            ink::INK,
        );
    }
    kit::block(
        stage,
        [HOT_AT[0] + 0.12, 0.49],
        [COLD_AT[0] - 0.12, 0.51],
        ink::MUTED,
        0.,
    );
    let p = run.q(P).value();
    let most = run.q(C).value() / (2. * SETTLE) * 350.;
    let len = (0.25 * (p / most).abs().sqrt()) as f32;
    let mid = (HOT_AT[0] + COLD_AT[0]) / 2.;
    kit::push(stage, [mid - len / 2., 0.45], [len, 0.], ink::GOLD);
    // The entropies: a bar each, a J/K a 0.1 of the stage's height scaled to the most.
    let scale = 0.12
        / entropy_change(CAPACITY.max(), HOT.max(), (HOT.max() + COLD.min()) / 2.)
            .value()
            .abs();
    let base = 0.82;
    for (x, s, c) in [
        (HOT_AT[0], run.q(SH).value(), ink::HOT),
        (COLD_AT[0], run.q(SC).value(), ink::COOL),
        (mid, run.q(S).value(), ink::GOLD),
    ] {
        let h = (s * scale) as f32;
        let (top, bottom) = if h > 0. {
            (base - h, base)
        } else {
            (base, base - h)
        };
        stage.rect([x - 0.04, top], [x + 0.04, bottom], 0., c, 0.85, 0.2);
        stage.tag(
            [x, base + 0.07],
            format!("{s} J/K", s = crate::signed(s)),
            c,
            Anchor::Middle,
        );
    }
    stage.line([0.15, base], [1.45, base], kit::pen::HAIR, ink::DIM, 1., 0.);
}

fn plot(run: &Run) -> Plot {
    let (c, tf) = (run.q(C), settled(run));
    let law = entropy_change(c, run.q(TH0), tf) + entropy_change(c, run.q(TC0), tf);
    Graph::<Second, JoulePerKelvin>::new(
        Axis::new("time", 0., 15.),
        // Blocks started alike gain none: the axis still has a height.
        Axis::new(
            "entropy, both together",
            0.,
            (law.value() * 1.3).max(1e-3 * c.value()),
        ),
    )
    .level("settled", law)
    .measured(
        "the blocks",
        Trace::Line,
        // The log holds seconds and joules a kelvin.
        crate::phys::kinematics::measure::logged(run),
        ink::GOLD,
    )
    .done()
}

pub static SECOND_LAW_SPEC: Spec = Spec {
    h: crate::step!(0.005),
    after: Some(after),
    ..Spec::new(second_law_form, rows, draw, plot, places)
};

pub const SECOND_LAW: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: SECOND_LAW_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Hot and cold again"),
    ..crate::phys::spine::lens_of("second-law", "5E", |_| {
        Box::new(Algebra::new(&SECOND_LAW_SPEC, SECOND_LAW_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&SECOND_LAW_SPEC, SECOND_LAW_PARAMS);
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
    fn together_the_blocks_gain_c_ln_tf_squared_over_th_tc() {
        for v in [[450., 300., 400.], [600., 250., 1000.], [350., 350., 100.]] {
            let a = run(&v, None);
            let [h, c0, c] = v;
            let tf = (h + c0) / 2.;
            let want = c * (tf * tf / (h * c0)).ln();
            let got = a.run.q(S).value();
            assert!(
                (got - want).abs() < 1e-3 * want.max(1e-3),
                "{v:?}: {got} {want}"
            );
            assert!(got >= -1e-12);
        }
    }

    /// The rows' laws are the gains once settled (450 K and 300 K blocks of 400 J/K come to
    /// 375 K: the hot loses 400 ln(375/450) = −72.93 J/K, the cold gains 400 ln(375/300) =
    /// +89.26 J/K, +16.33 J/K together), so they are scored only once the blocks have settled
    /// (after 5τ = 10 s): at t = 0 the gain so far is 0, which was scored red against +16.33.
    #[test]
    fn the_entropy_rows_are_scored_once_the_blocks_have_settled() {
        let mut a = Algebra::new(&SECOND_LAW_SPEC, SECOND_LAW_PARAMS);
        a.set(&[450., 300., 400.]);
        let names = [
            "entropy, both together",
            "hot block's entropy",
            "cold block's entropy",
        ];
        let row = |a: &Algebra, name: &str| a.observables().into_iter().find(|o| o.name() == name);
        a.step(crate::dt!(1. / 60.));
        for name in names {
            assert!(row(&a, name).is_none(), "{name} read at the start");
        }
        for _ in 0..(11 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        let law = |name: &str| row(&a, name).and_then(|o| o.predicted()).unwrap_or(0.);
        assert!((law("hot block's entropy") + 72.929).abs() < 1e-3);
        assert!((law("cold block's entropy") - 89.257).abs() < 1e-3);
        assert!((law("entropy, both together") - 16.329).abs() < 1e-3);
        for name in names {
            let off = row(&a, name).and_then(|o| o.off()).unwrap_or(1.);
            assert!(off < 0.01, "{name} settled: {off}");
        }
    }

    #[test]
    fn without_the_bar_the_entropy_misses() {
        let off = |i: Option<usize>| {
            let a = run(&[450., 300., 400.], i);
            a.observables()
                .into_iter()
                .find(|o| o.name() == "entropy, both together")
                .and_then(|o| o.off())
                .unwrap_or(0.)
        };
        assert!(off(None) < 1e-3);
        // The one part: conduction's heat through the bar.
        assert!(off(Some(0)) > 0.5);
    }
}
