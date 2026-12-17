//! A capacitor filling through a resistor from a battery, made of its formulas: the voltage
//! across the resistor is the battery's less the capacitor's, the current is that over R,
//! and the capacitor's voltage is the current gathered over C (v = ∫ I/C dt).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::grow;
use crate::math::differential::solved_first_order;
use crate::phys::electricity::{ohm_current, voltage_of};
use crate::phys::kinematics::measure::{kept, time};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
pub(super) const RESISTANCE: Slider<Kiloohm> =
    Slider::new(0, Range::new("resistance", 1., 100., 20.).log());
pub(super) const CAPACITOR: Slider<Microfarad> =
    Slider::new(1, Range::new("capacitance", 10., 200., 50.).log());
pub(super) const BATTERY: Slider<Volt> = Slider::new(2, Range::new("battery", 1., 12., 9.));

pub const RC_PARAMS: &[Param] = &[RESISTANCE.param, CAPACITOR.param, BATTERY.param];

/// The letters of the form, each with the unit it is read in.
pub(super) const RK: Letter<Kiloohm> = Letter::new("R");
pub(super) const CU: Letter<Microfarad> = Letter::new("C");
pub(super) const EPS: Letter<Volt> = Letter::new("ε");
/// R and C as the form reads them on, in ohms and farads.
pub(super) const R: Letter<Ohm> = Letter::new("R");
pub(super) const C: Letter<Farad> = Letter::new("C");
pub(super) const V: Letter<Volt> = Letter::new("v");
const BACK: Letter<Volt> = Letter::new("−v");
pub(super) const VR: Letter<Volt> = Letter::new("V_R");
pub(super) const I: Letter<Ampere> = Letter::new("I");
pub(super) const Q_: Letter<Coulomb> = Letter::new("q");
const COULOMB: Q<Coulomb> = Q::new(1.);
const VOLT: Q<Volt> = Q::new(1.);
const MILLIAMPERE: Q<Milliampere> = Q::new(1.);

/// v = ∫ I/C dt, I = V_R/R, V_R = ε − v; R and C in ohms and farads.
pub fn rc_form() -> Form {
    let b = Build::<Second>::new();
    let rk = b.slider(RESISTANCE, RK);
    let cu = b.slider(CAPACITOR, CU);
    let e = b.slider(BATTERY, EPS);
    b.term(e, "the battery");
    let kilo = b.convert(1e3);
    let micro = b.convert(1e-6);
    let r = b.scaled(rk, &[kilo]);
    let c = b.scaled(cu, &[micro]);
    let (q, v, back, vr, i) = filling(&b, e, r, c);
    b.named(q, Q_);
    b.named(v, V);
    b.named(back, BACK);
    b.named(vr, VR);
    b.named(i, I);
    b.root(v);
    b.finish()
}

/// R·C, worked apart from the filling's law it checks.
pub(super) fn tau(run: &Run) -> Q<Second> {
    (run.q(R) * run.q(C)).to()
}

static LAW: crate::law::Law = crate::law::Law::new("rc-circuit");

/// The capacitor filling's own law, as a law called: the time a resistor `r` takes to fill
/// a capacitor `c` but the share 1/e, RC.
pub fn time_constant(r: Q<Ohm>, c: Q<Farad>) -> Q<Second> {
    LAW.gives((r * c).to())
}

type Vd = <Volt as Unit>::D;

/// The capacitor filling from the battery `e` through `r`: its charge q = ∫ I dt, its voltage
/// v = q/C (capacitance's own law), the drive left for the resistor ε − v, and the current
/// that drives through it (Ohm's law): q, v, −v, V_R, I.
#[allow(clippy::type_complexity)]
fn filling<'b>(
    b: &'b Build<Second>,
    e: N<'b, Vd>,
    r: N<'b, <Ohm as Unit>::D>,
    c: N<'b, <Farad as Unit>::D>,
) -> (
    N<'b, <Coulomb as Unit>::D>,
    N<'b, Vd>,
    N<'b, Vd>,
    N<'b, Vd>,
    N<'b, <Ampere as Unit>::D>,
) {
    let q = b.integral::<Coulomb>(None);
    let v = voltage_of(b, q, c);
    // The voltage it has holds back its own filling.
    let back = -v;
    let vr = b.sum(&[e, back]);
    let i = ohm_current(b, vr, r);
    b.feed(q, i);
    (q, v, back, vr, i)
}

/// The capacitor filling's own law, as a part of another lens's form: the charge on a
/// capacitor `c` filling from the battery `e` through the resistance `r`, marked there as
/// this lens.
pub fn charging<'b>(
    b: &'b Build<Second>,
    e: N<'b, Vd>,
    r: N<'b, <Ohm as Unit>::D>,
    c: N<'b, <Farad as Unit>::D>,
) -> N<'b, <Coulomb as Unit>::D> {
    b.entry("rc-circuit", || {
        let (q, ..) = filling(b, e, r, c);
        b.mark(q, "the capacitor filling", 0., Some("rc-circuit"));
        q
    })
}

/// [`charging`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    charging(
        &b,
        b.constant_as(9., EPS),
        b.constant_as(2e4, R),
        b.constant_as(5e-5, C),
    );
    b.finish()
}

/// The law: ε(1 − e^(−t/RC)), the sourced charging law, the battery as set.
pub(super) fn law(run: &Run, t: Q<Second>) -> Q<Volt> {
    let e = BATTERY.read(&run.params);
    crate::phys::law::rc_charging(e, t, tau(run).max(Q::new(1e-12)))
}

/// The circuit, moved by `at` and scaled by `k` on the stage: the battery at the left,
/// the resistor along the top glowing with the heat the current makes, the capacitor at
/// the right with as many charges on its plates as it holds; an ammeter in the bottom
/// wire reading the current (a gold tick at the law's), a voltmeter across the capacitor
/// (a gold tick at V(1 − e^(−t/RC))); the charge that has gone round shown as beads on
/// the wire, moved along by it.
pub(crate) fn draw_circuit(run: &Run, stage: &mut Stage, at: [f32; 2], k: f32) {
    let p = |x: f32, y: f32| [at[0] + x * k, at[1] + y * k];
    let (volts, kilohms) = (BATTERY.read(&run.params), RESISTANCE.read(&run.params));
    let current = run.q(I).to::<Milliampere>();
    let vc = run.q(V).value();
    let e = volts.value();
    let full = (vc / e.max(1e-9)) as f32;
    let i0: Q<Milliampere> = (volts / kilohms).to();
    let flow = (current.value() / i0.value().max(1e-12)) as f32;
    let (l, r, t, b) = (0.3f32, 1.2f32, 0.25f32, 0.75f32);
    let wire = [p(l, 0.42), p(l, t), p(r, t), p(r, 0.41)];
    let back = [p(r, 0.59), p(r, b), p(l, b), p(l, 0.58)];
    for path in [&wire[..], &back[..]] {
        stage.path(path, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
        kit::glow_path(stage, path, kit::pen::FINE, ink::GOLD, 0.6 * flow);
    }
    // Beads on the wire, moved on as charge goes round: as far as C v has gone.
    let gone = (vc / e.max(1e-9)) as f32 * 0.6;
    let length = 2. * (r - l) + 2. * (b - t);
    for j in 0..16 {
        let s = ((j as f32 / 16. + gone).fract()) * length;
        let q = if s < b - t {
            [l, b - s]
        } else if s < b - t + (r - l) {
            [l + s - (b - t), t]
        } else if s < 2. * (b - t) + (r - l) {
            [r, t + s - (b - t) - (r - l)]
        } else {
            [r - (s - 2. * (b - t) - (r - l)), b]
        };
        let near_part = (q[1] - 0.5).abs() < 0.1 && (q[0] - l).abs() < 0.01
            || (q[1] - 0.5).abs() < 0.1 && (q[0] - r).abs() < 0.01;
        if !near_part {
            stage.disc(
                p(q[0], q[1]),
                0.006 * k,
                ink::GOLD,
                0.5 + 0.5 * flow,
                0.4 * flow,
            );
        }
    }
    kit::Battery {
        from: p(l, 0.6),
        to: p(l, 0.4),
        volts: e,
    }
    .draw(stage);
    kit::Resistor {
        from: p(0.55, t),
        to: p(0.95, t),
        heat: flow * flow,
    }
    .draw(stage);
    kit::readout(
        stage,
        p(0.75, t - 0.07),
        format!("{} kΩ", crate::short(kilohms.value())),
        ink::MUTED,
    );
    kit::Capacitor {
        from: p(r, 0.41),
        to: p(r, 0.59),
        charge: full,
    }
    .draw(stage);
    stage.tag(
        p(r + 0.1, 0.5),
        format!("{} µF", crate::short(CAPACITOR.read(&run.params).value())),
        ink::MUTED,
        Anchor::Start,
    );
    let t_now = time(run);
    let fall = (-(t_now / tau(run)).value()).exp();
    kit::Dial::of(
        (p(0.75, b), 0.085 * k),
        MILLIAMPERE * crate::phys::nice(i0.value()),
        current,
        Some(i0 * fall),
        ink::GOLD,
    )
    .named("mA")
    .below()
    .draw(stage);
    let law = law(run, t_now);
    let volt = kit::Dial::of(
        (p(0.9, 0.5), 0.085 * k),
        VOLT * crate::phys::nice(e),
        run.q(V),
        Some(law),
        ink::COOL,
    )
    .named("V");
    for y in [0.42, 0.58] {
        stage.line(
            p(r, y),
            [volt.at[0], volt.at[1] - volt.radius],
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
    }
    volt.draw(stage);
}

/// Five time constants in about four seconds of the viewer's.
fn pace(run: &Run) -> f64 {
    tau(run).value() * 1.25
}

/// A step of a four-hundredth of the time constant.
fn step(run: &Run) -> f64 {
    (tau(run).value() / 400.).clamp(1e-6, 1e-2)
}

/// Empty again after six time constants.
fn after(run: &mut Run) {
    run.steps.h = crate::Step::new(step(run)).unwrap_or(run.steps.h);
    if run.t() > 6. * tau(run).value() {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let (e, rc) = (BATTERY.read(&run.params), tau(run).max(Q::new(1e-12)));
    let c = run.q(C);
    // Its charge solves a first-order linear equation, q′ = ε/R − q/(RC): that equation's own
    // law from empty, against the run's charge.
    let rate = 1. / rc.value();
    let solved = solved_first_order(rate, (c * e).value() * rate, 0., t.value());
    // What is left to fill shrinks as a growth of rate −1/RC: growth's own law from ε.
    let left = grow(e.value(), -rate, t.value());
    vec![
        Row::new("voltage across the capacitor", run.q(V))
            .against(law(run, t))
            .row(),
        Row::new("charge, the linear equation's", COULOMB * solved)
            .against(run.q(Q_))
            .row(),
        Row::new("left to fill, by growth", VOLT * left)
            .against(e - run.q(V))
            .row(),
        Row::new("current", run.q(I).to::<Milliampere>()).row(),
        Row::new("time", t).row(),
        Row::new("RC", tau(run)).row(),
    ]
}

fn draw(run: &Run, stage: &mut Stage) {
    draw_circuit(run, stage, [0.0, 0.0], 1.);
    kit::note(
        stage,
        format!(
            "{} s; RC {} s",
            crate::short(run.t()),
            crate::short(tau(run).value())
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let end = 6. * tau(run).value();
    let top = BATTERY.read(&run.params).value() * 1.1;
    Graph::<Second, Volt>::new(
        Axis::new("time", 0., end),
        Axis::new("voltage across", 0., top),
    )
    .law(|t| law(run, t))
    .measured(
        "steps",
        Trace::Line,
        kept::<Second, Volt>(run, V),
        ink::VIOLET,
    )
    .done()
}

/// Each formula where it is at work in the circuit.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            EPS.at([0.3, 0.5]),
            R.at([0.75, 0.25]),
            I.at([0.6, 0.75]),
            VR.at([0.62, 0.21]),
            C.at([1.2, 0.46]),
            V.at([1.2, 0.54]),
            BACK.at([1.12, 0.5]),
            Q_.at([1.26, 0.5]),
        ],
    )
}

pub static RC_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    pace,
    after: Some(after),
    // The small step at the capacitor; the equation where its voltage holds the filling back;
    // Ohm's law in the wire.
    spots: |_| vec![Some([1.2, 0.5])],
    ..Spec::new(rc_form, rows, draw, plot, places)
};

pub const RC: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("rc-charging"),
    params: RC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Empty it"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("rc-circuit", "4C", |_| {
        Box::new(Algebra::new(&RC_SPEC, RC_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_capacitor_fills_as_one_minus_the_exponential() {
        // Closed form: v = ε(1 − e^(−t/RC)), RC = 20 kΩ · 50 µF = 1 s.
        let mut c = Algebra::new(&RC_SPEC, RC_PARAMS);
        assert!((tau(&c.run).value() - 1.).abs() < 1e-12);
        c.run.step(crate::dt!(1.));
        assert!((c.run.q(V).value() / 9. - (1. - (-1f64).exp())).abs() < 0.01);
        c.run.step(crate::dt!(9.));
        assert!((c.run.q(V).value() - 9.).abs() < 0.01);
        // Without the capacitor's voltage the current never falls: a straight line.
        // The parts in the form's order: the battery, the charge's voltage (capacitance),
        // Ohm's law.
        let mut c = Algebra::new(&RC_SPEC, RC_PARAMS);
        c.switch(1, false);
        c.run.step(crate::dt!(1.));
        // Its charge climbs at ε/R all the way: 9 V/20 kΩ for a second, as much as 9 V fills.
        let q = c.run.q(Q_).value();
        assert!((q / (9. * 50e-6) - 1.).abs() < 0.01, "{q}");
        // Without Ohm's law no current flows and it never fills.
        let mut c = Algebra::new(&RC_SPEC, RC_PARAMS);
        c.switch(2, false);
        c.run.step(crate::dt!(1.));
        assert!(c.run.q(V).value().abs() < 1e-12);
    }
}
