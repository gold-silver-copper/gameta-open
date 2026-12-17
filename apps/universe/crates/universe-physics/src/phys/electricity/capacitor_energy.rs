use super::rc_circuit::{
    BATTERY, C, CAPACITOR, CU, EPS, I, Q_, R, RESISTANCE, RK, V, VR, draw_circuit, tau,
};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::number::squared;
use crate::phys::electricity::{charging, ohm_current, voltage_of};
use crate::phys::kinematics::measure::{kept, time};
use crate::units::*;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Row, Stage, Trace, ink};

/// A capacitor filled through a resistor: whatever the resistor, as much energy is lost
/// in it as ends up kept in the capacitor. The sliders are the circuit's own.
pub const STORED_PARAMS: &[Param] = &[RESISTANCE.param, CAPACITOR.param, BATTERY.param];

/// The letters the heat adds to the circuit's form.
const KEPT: Letter<Joule> = Letter::new("U_C");
const P: Letter<Watt> = Letter::new("P");
const HEAT: Letter<Joule> = Letter::new("Q_R");
const HEAT_MJ: Letter<Millijoule> = Letter::new("Q_R");

/// The law: when it is full, ½ C V², in the capacitor and as much again as heat.
fn full(run: &Run) -> Q<Millijoule> {
    let e = BATTERY.read(&run.params);
    (CAPACITOR.read(&run.params) * e * e * 0.5).to()
}

/// The law: the heat by time t, ½ C V² (1 − e^(−2t/τ)).
fn law_heat(run: &Run, t: Q<Second>) -> Q<Millijoule> {
    full(run) * (1. - (-2. * (t / tau(run)).value()).exp())
}

/// The filling as a form: the capacitor filling (the RC circuit's own law) from the battery ε
/// through R, its charge q; its voltage v = q/C (capacitance); the current through the
/// resistor I = (ε − v)/R (Ohm's law); the heat Q = ∫ P dt of the power P = I²·R; and the
/// energy it keeps, U_C = ∫₀^q v dq′, each bit of charge pushed on against the voltage the
/// charge before it makes.
pub fn stored_form() -> Form {
    let b = Build::<Second>::new();
    let rk = b.slider(RESISTANCE, RK);
    let cu = b.slider(CAPACITOR, CU);
    let e = b.slider(BATTERY, EPS);
    let r = b.scaled(rk, &[b.convert(1e3)]);
    let c = b.scaled(cu, &[b.convert(1e-6)]);
    let q = b.named(charging(&b, e, r, c), Q_);
    let v = b.named(voltage_of(&b, q, c), V);
    let vr = b.named(e - v, VR);
    let i = b.named(ohm_current(&b, vr, r), I);
    // The current squared: the heat grows as its power.
    let p = b.named(b.mul(squared(&b, i), r), P);
    let heat = b.integral_as(HEAT);
    b.feed(heat, p);
    // Each bit of charge dq′ pushed on against the voltage q′/C: the area under it to q.
    let dq = b.axis::<Coulomb>(0);
    let pushed = voltage_of(&b, dq, c);
    b.join(pushed, v);
    b.hush(pushed);
    let none = b.constant::<Coulomb>(0., "0");
    b.hush(none);
    b.named(area_under(&b, pushed, dq, none, q), KEPT);
    b.root(v);
    b.finish()
}

fn stored_tau(run: &Run) -> f64 {
    (run.q(R) * run.q(C)).to::<Second>().value()
}

/// Six of its filling times in nine seconds; a short rest when full, then empty again.
fn stored_pace(run: &Run) -> f64 {
    stored_tau(run) / 1.5
}
fn stored_after(run: &mut Run) {
    let tau = stored_tau(run);
    run.steps.h = crate::Step::new((tau / 400.).clamp(1e-6, 1e-2)).unwrap_or(run.steps.h);
    if run.t() > 6. * tau + 2. * tau / 1.5 {
        run.restart();
    }
}

fn stored_rows(run: &Run) -> Vec<Observable> {
    let (kept, heat) = (
        run.q(KEPT).to::<Millijoule>(),
        run.q(HEAT).to::<Millijoule>(),
    );
    let t: Q<Second> = time(run);
    let k = Row::new("kept in the capacitor", kept);
    vec![
        Row::new("heat in the resistor", heat)
            .against(law_heat(run, t))
            .row(),
        if (t / tau(run)).value() >= 5. {
            k.against(full(run))
        } else {
            k
        }
        .row(),
        Row::new("the battery has given", kept + heat).row(),
        Row::new("voltage across the capacitor", run.q(V)).row(),
    ]
}

fn stored_draw(run: &Run, stage: &mut Stage) {
    // The same circuit, smaller, at the left; at the right three columns to one scale:
    // what the battery has given, the heat the resistor has made, what the capacitor
    // keeps (½ C v²), each with a gold mark at the law's (½ C V² each when full).
    draw_circuit(run, stage, [0.0, 0.08], 0.72);
    let law = full(run).value();
    let top = 2.2 * law;
    let t = time(run);
    let filled = 1. - (-(t / tau(run)).value()).exp();
    let v = run.q(V);
    let kept = (CAPACITOR.read(&run.params) * v * v * 0.5).to::<Millijoule>();
    let (kept, heat) = (kept.value(), run.q(HEAT).to::<Millijoule>().value());
    let bars = [
        (kept + heat, 2. * law * filled, ink::GOLD, "battery gave"),
        (heat, law_heat(run, t).value(), ink::HOT, "heat"),
        (kept, law * filled * filled, ink::COOL, "kept"),
    ];
    let (base, height) = (0.86f32, 0.66f32);
    for (i, (e, law, c, name)) in bars.into_iter().enumerate() {
        let x = 1.12 + 0.14 * i as f32;
        let h = height * (e / top.max(1e-12)) as f32;
        kit::glass(stage, [x - 0.005, base - height], [x + 0.095, base]);
        kit::liquid(stage, [x, base - h], [x + 0.09, base], c, 0.9);
        let y = base - height * (law / top.max(1e-12)) as f32;
        stage.line(
            [x - 0.01, y],
            [x + 0.1, y],
            kit::pen::LINE,
            ink::GOLD,
            0.9,
            0.3,
        );
        stage.tag([x + 0.045, base - height - 0.035], name, c, Anchor::Middle);
        stage.tag(
            [x + 0.045, base - h - 0.03],
            crate::short(e),
            c,
            Anchor::Middle,
        );
    }
    stage.tag([1.32, 0.12], "mJ", ink::MUTED, Anchor::Middle);
    kit::note(
        stage,
        format!(
            "{} s; RC {} s",
            crate::short(t.value()),
            crate::short(tau(run).value())
        ),
    );
}

fn stored_plot(run: &Run) -> Plot {
    let law = full(run);
    Graph::<Second, Millijoule>::new(
        Axis::new("time", 0., 6. * tau(run).value()),
        Axis::new("energy", 0., law.value() * 1.25),
    )
    .law(|t| law_heat(run, t))
    .measured(
        "heat, added up",
        Trace::Line,
        kept::<Second, Millijoule>(run, HEAT_MJ),
        ink::HOT,
    )
    .level("half of what the battery gives", law)
    .done()
}

/// Each formula where it works in the smaller circuit at the left (drawn at 0.72 of its
/// size), the heat and the power by the resistor and the heat's column.
fn stored_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = |x: f32, y: f32| [x * 0.72, 0.08 + y * 0.72];
    algebra::places(
        run,
        &[
            EPS.at(p(0.3, 0.5)),
            R.at(p(0.75, 0.25)),
            VR.at(p(0.62, 0.21)),
            I.at(p(0.6, 0.75)),
            C.at(p(1.2, 0.46)),
            V.at(p(1.2, 0.54)),
            Q_.at(p(1.26, 0.5)),
            P.at(p(0.9, 0.25)),
            HEAT.at([1.31, 0.6]),
        ],
    )
}

pub static STORED_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace: stored_pace,
    after: Some(stored_after),
    // The small steps at the heat's column.
    spots: |_| vec![Some([0.55, 0.15])],
    ..Spec::new(
        stored_form,
        stored_rows,
        stored_draw,
        stored_plot,
        stored_places,
    )
};

pub const STORED_ENERGY: Lens = Lens {
    scale: Some(-2),
    formula: Some("capacitor-energy"),
    params: STORED_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Empty it"),
    ..crate::phys::spine::lens_of("capacitor-energy", "4C", |_| {
        Box::new(Algebra::new(&STORED_SPEC, STORED_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn half_of_what_the_battery_gives_is_lost_whatever_the_resistor() {
        for r in [2., 20., 90.] {
            let mut m = Algebra::new(&STORED_SPEC, STORED_PARAMS);
            m.set(&[r, 50., 9.]);
            let tau = stored_tau(&m.run);
            m.run.steps.h = crate::Step::new(tau / 400.).unwrap_or(m.run.steps.h);
            m.run.step(crate::Dt::new(8. * tau).unwrap());
            // Closed form: ½ C V² = ½ · 50 µF · (9 V)² = 2.025 mJ, as heat and as kept.
            let half = 0.5 * 50e-6 * 81. * 1e3;
            let heat = m.run.q(HEAT).to::<Millijoule>().value();
            assert!((heat / half - 1.).abs() < 0.02, "{r}: {heat}");
            let kept = m.run.q(KEPT).to::<Millijoule>().value();
            assert!((kept / half - 1.).abs() < 0.01, "{r}: {kept}");
            assert!((full(&m.run).value() - half).abs() < 1e-9);
        }
    }

    #[test]
    fn the_formed_filling_loses_the_law_s_heat_and_without_filling_heats_on() {
        let mut m = Algebra::new(&STORED_SPEC, STORED_PARAMS);
        let tau = tau(&m.run).value();
        let full = full(&m.run).value();
        for _ in 0..(8 * 60) {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            if t > 6. * tau {
                break;
            }
            let heat = m.run.get("Q_R") * 1e3;
            // ½ C V² (1 − e^(−2t/RC)), RC = 1 s.
            let want = full * (1. - (-2. * t / tau).exp());
            assert!((heat - want).abs() < 1e-3 * full, "{t}");
        }
        let kept = m.run.q(KEPT).to::<Millijoule>().value();
        assert!((kept / full - 1.).abs() < 0.01);
        // Without the filling the current stays V/R and the heat grows as V²/R t.
        m.switch(0, false);
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        let (t, i0) = (m.run.t(), 9. / 20e3);
        assert!((m.run.get("Q_R") / (i0 * i0 * 20e3 * t) - 1.).abs() < 1e-6);
        assert!(!run_has(&m.run, Q_));
        // Without Ohm's law, or without the square of the current, the heat misses the law.
        for k in [2, 3] {
            let mut m = Algebra::new(&STORED_SPEC, STORED_PARAMS);
            m.switch(k, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            let t = m.run.t();
            let want = full * (1. - (-2. * t / tau).exp());
            assert!((m.run.get("Q_R") * 1e3 / want - 1.).abs() > 0.5, "{k}");
        }
    }

    fn run_has<U: Unit>(run: &Run, l: Letter<U>) -> bool {
        run.form.named(l.name).is_some_and(|i| run.present(i))
    }
}
