//! A network of three branches between two junctions, made of its formulas: two batteries
//! with their resistors and a third resistor alone. Each branch carries I = (ε − V)/R from
//! the bottom junction to the top one, at V; the top junction's small capacitance fills with
//! what flows in, C·dV/dt = I₁ + I₂ + I₃, until the currents into it add to none (the
//! junction rule) and each loop's voltages add to none (the loop rule).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::solve_pair;
use crate::math::linear::{eliminate_of, inverse_of};
use crate::phys::electricity::{in_parallel, in_series, ohm_current, terminal_of};
use crate::phys::kinematics::measure::kept;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const E1: Slider<Volt> = Slider::new(0, Range::new("left battery", 0., 12., 12.));
const E2: Slider<Volt> = Slider::new(1, Range::new("middle battery", 0., 12., 6.));
const R1: Slider<Ohm> = Slider::new(2, Range::new("left resistor", 1., 10., 2.));
const R2: Slider<Ohm> = Slider::new(3, Range::new("middle resistor", 1., 10., 4.));
const R3: Slider<Ohm> = Slider::new(4, Range::new("right resistor", 1., 10., 3.));

pub const KIRCHHOFF_PARAMS: &[Param] = &[E1.param, E2.param, R1.param, R2.param, R3.param];

/// The top junction's small capacitance, which lets it settle.
const NODE: Q<Farad> = Q::new(0.05);
/// The time the slowest network of the sliders' range takes to settle, s.
const SETTLED_BY: f64 = 2.;

/// The letters of the form, each with the unit it is read in.
const EPS1: Letter<Volt> = Letter::new("ε₁");
const EPS2: Letter<Volt> = Letter::new("ε₂");
const RES1: Letter<Ohm> = Letter::new("R₁");
const RES2: Letter<Ohm> = Letter::new("R₂");
const RES3: Letter<Ohm> = Letter::new("R₃");
const V: Letter<Volt> = Letter::new("V");
const I1: Letter<Ampere> = Letter::new("I₁");
const I2: Letter<Ampere> = Letter::new("I₂");
const I3: Letter<Ampere> = Letter::new("I₃");
const IN: Letter<Ampere> = Letter::new("I₁ + I₂ + I₃");
const C: Letter<Farad> = Letter::new("C");

/// I₁ = (ε₁ − V)/R₁, I₂ = (ε₂ − V)/R₂, I₃ = −V/R₃ (Ohm's law), V = ∫ (I₁ + I₂ + I₃)/C dt.
pub fn kirchhoff_form() -> Form {
    let b = Build::<Second>::new();
    let e1 = b.slider(E1, EPS1);
    let e2 = b.slider(E2, EPS2);
    let r1 = b.slider(R1, RES1);
    let r2 = b.slider(R2, RES2);
    let r3 = b.slider(R3, RES3);
    let v = b.integral_as(V);
    // Each branch's current, the voltage across its resistor over it (Ohm's law).
    let i1 = b.named(ohm_current(&b, e1 - v, r1), I1);
    let i2 = b.named(ohm_current(&b, e2 - v, r2), I2);
    let i3 = b.named(ohm_current(&b, -v, r3), I3);
    b.join(i2, i1);
    b.join(i3, i1);
    let inflow = b.named(b.sum(&[i1, i2, i3]), IN);
    let c = b.constant_as(NODE.value(), C);
    b.feed(v, inflow / c);
    b.root(v);
    b.finish()
}

/// The network solved by the junction and loop rules, from the sliders alone: the top
/// junction at V = (ε₁/R₁ + ε₂/R₂)/(1/R₁ + 1/R₂ + 1/R₃), and each branch's current from it.
fn solved(values: &[f64]) -> (Q<Volt>, [Q<Ampere>; 3]) {
    let (e1, e2) = (E1.read(values), E2.read(values));
    let (r1, r2, r3) = (R1.read(values), R2.read(values), R3.read(values));
    let one: Q<Pure> = Q::new(1.);
    let (g1, g2, g3) = (one / r1, one / r2, one / r3);
    let v: Q<Volt> = ((e1 * g1 + e2 * g2) / (g1 + g2 + g3)).to();
    (
        v,
        [((e1 - v) / r1).to(), ((e2 - v) / r2).to(), (-v / r3).to()],
    )
}

/// The currents by the loops, by elimination, by the inverse, and the top junction.
type Ways = ([f64; 2], [f64; 3], [f64; 3], Q<Volt>);

/// The network solved four ways, each by a lower lens's own law, from the sliders: the two
/// loop rules as a pair of equations in I₁ and I₂ (the linear system; the left loop's and the
/// middle loop's resistors end to end with the right one, series wires); the junction rule
/// and both loop rules as three equations in I₁, I₂, I₃ (elimination, and the inverse of
/// their matrix); and the top junction as the batteries' short-circuit currents through all
/// three resistors side by side (parallel wires). None where a network has no one answer.
fn solved_ways(values: &[f64]) -> Option<Ways> {
    let (e1, e2) = (E1.read(values), E2.read(values));
    let (r1, r2, r3) = (R1.read(values), R2.read(values), R3.read(values));
    let left = in_series(r1, r3).value();
    let middle = in_series(r2, r3).value();
    let (e1v, e2v, r1v, r2v, r3v) = (e1.value(), e2.value(), r1.value(), r2.value(), r3.value());
    // The loops: ε₁ = I₁R₁ − I₃R₃ = I₁(R₁ + R₃) + I₂R₃, ε₂ = I₁R₃ + I₂(R₂ + R₃).
    let pair = solve_pair([[left, r3v], [r3v, middle]], [e1v, e2v])?;
    let m = [[1., 1., 1.], [r1v, 0., -r3v], [0., r2v, -r3v]];
    let rhs = [0., e1v, e2v];
    let eliminated = eliminate_of(m, rhs)?;
    let inv = inverse_of(m)?;
    let by_inverse = inv.map(|row| row[0] * rhs[0] + row[1] * rhs[1] + row[2] * rhs[2]);
    let side_by_side = in_parallel(in_parallel(r1, r2), r3);
    let shorted: Q<Ampere> = (e1 / r1 + e2 / r2).to();
    Some((pair, eliminated, by_inverse, (shorted * side_by_side).to()))
}

fn rows(run: &Run) -> Vec<Observable> {
    let (v, [i1, i2, i3]) = solved(&run.params);
    // The top junction has settled once the currents into it add to under a thousandth of
    // their sizes (the junction rule holds), or once it has had `SETTLED_BY` (with a part
    // taken away it may never): until then it still fills toward the law.
    let sizes = run.q(I1).value().abs() + run.q(I2).value().abs() + run.q(I3).value().abs();
    let settling = run.t() < SETTLED_BY && run.q(IN).value().abs() > 1e-3 * sizes.max(1e-9);
    let row = |name, got, law| Row::new(name, got).against(law).row().waiting_if(settling);
    let mut out = vec![
        row("left current, up", run.q(I1), i1),
        row("middle current, up", run.q(I2), i2),
        row("right current, up", run.q(I3), i3),
        Row::new("top junction", run.q(V))
            .against(v)
            .row()
            .waiting_if(settling),
    ];
    if let Some(([p1, _], [_, _, e3], [_, n2, _], parallel)) = solved_ways(&run.params) {
        out.extend([
            Row::new("left current, the loops solved", AMPERE * p1)
                .against(run.q(I1))
                .row()
                .waiting_if(settling),
            Row::new("right current, by elimination", AMPERE * e3)
                .against(run.q(I3))
                .row()
                .waiting_if(settling),
            Row::new("middle current, by the inverse", AMPERE * n2)
                .against(run.q(I2))
                .row()
                .waiting_if(settling),
            Row::new("top junction, resistors side by side", parallel)
                .against(run.q(V))
                .row()
                .waiting_if(settling),
            // The left battery, its resistor its own: what its terminals give is the top
            // junction's voltage.
            Row::new(
                "left battery's terminals",
                terminal_of(E1.read(&run.params), run.q(I1), R1.read(&run.params)),
            )
            .against(run.q(V))
            .row(),
        ]);
    }
    out
}

/// An ampere: the unit a current solved for is read in.
const AMPERE: Q<Ampere> = Q::new(1.);

/// The three branches' places across, and the two junctions' heights.
const XS: [f32; 3] = [0.35, 0.8, 1.25];
const TOP: f32 = 0.2;
const BOTTOM: f32 = 0.82;

/// A resistor's zigzag from `a` down to `b`.
fn zigzag(a: [f32; 2], b: [f32; 2]) -> Vec<[f32; 2]> {
    (0..=8)
        .map(|k| {
            let f = k as f32 / 8.;
            let side = match k {
                0 | 8 => 0.,
                k if k % 2 == 0 => -0.025,
                _ => 0.025,
            };
            [a[0] + side, a[1] + (b[1] - a[1]) * f]
        })
        .collect()
}

fn draw(run: &Run, stage: &mut Stage) {
    let currents = [run.q(I1), run.q(I2), run.q(I3)];
    let most = E1.max().value() / R1.min().value();
    // The two junctions' copper.
    for y in [TOP, BOTTOM] {
        stage.line(
            [XS[0], y],
            [XS[2], y],
            kit::pen::LINE,
            kit::shade(ink::GOLD, 0.25),
            1.,
            0.,
        );
    }
    for (k, (x, i)) in XS.iter().zip(currents).enumerate() {
        let flow = (i.abs().value() / most).clamp(0., 1.) as f32;
        let (r_top, r_bottom) = (TOP + 0.08, TOP + 0.3);
        let wire = [
            vec![[*x, TOP], [*x, r_top]],
            vec![[*x, r_bottom], [*x, BOTTOM]],
        ];
        for w in &wire {
            stage.path(w, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
            if flow > 0.01 {
                kit::glow_path(stage, w, kit::pen::FINE, ink::GOLD, 0.2 + 0.6 * flow);
            }
        }
        stage.path(
            &zigzag([*x, r_top], [*x, r_bottom]),
            kit::pen::LINE,
            ink::HOT,
            0.9,
            0.,
        );
        // A battery in the first two branches, its + end up.
        let volts = match k {
            0 => Some(run.q(EPS1).value()),
            1 => Some(run.q(EPS2).value()),
            _ => None,
        };
        if let Some(volts) = volts {
            kit::Battery {
                from: [*x, BOTTOM - 0.06],
                to: [*x, BOTTOM - 0.2],
                volts,
            }
            .draw(stage);
        }
        // The current's way along the branch, as its sign gives: up is into the top junction.
        if i.abs() > Q::new(1e-3) {
            let a = 0.06f32.copysign(i.value() as f32);
            kit::push(stage, [x + 0.06, TOP + 0.42 + a], [0., -2. * a], ink::COOL);
        }
        let q = i.abs();
        kit::readout(
            stage,
            [x + 0.14, TOP + 0.42],
            super::quantity_text(q),
            ink::COOL,
        );
    }
    for x in [XS[0], XS[1], XS[2]] {
        kit::ball(stage, [x, TOP], 0.01, ink::GOLD, 0.2);
        kit::ball(stage, [x, BOTTOM], 0.01, ink::GOLD, 0.2);
    }
    kit::readout(
        stage,
        [XS[1], TOP - 0.06],
        format!("V = {}", super::quantity_text(run.q(V))),
        ink::GOLD,
    );
    kit::note(
        stage,
        "three branches between two junctions; the bottom one at 0 V",
    );
}

fn plot(run: &Run) -> Plot {
    let (v, _) = solved(&run.params);
    let history = kept::<Second, Volt>(run, V);
    let end = run.t().max(1.);
    Graph::<Second, Volt>::new(
        Axis::new("time", 0., end),
        Axis::new("top junction", 0., E1.max().value()),
    )
    .law(move |_| v)
    .measured("settling", Trace::Line, history, ink::GOLD)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            EPS1.at([XS[0], BOTTOM - 0.13]),
            EPS2.at([XS[1], BOTTOM - 0.13]),
            RES1.at([XS[0], TOP + 0.19]),
            RES2.at([XS[1], TOP + 0.19]),
            RES3.at([XS[2], TOP + 0.19]),
            I1.at([XS[0], TOP + 0.42]),
            I2.at([XS[1], TOP + 0.42]),
            I3.at([XS[2], TOP + 0.42]),
            IN.at([XS[1] + 0.2, TOP]),
            V.at([XS[1], TOP]),
            C.at([XS[2] - 0.2, TOP]),
        ],
    )
}

pub static KIRCHHOFF_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small step at the top junction.
    spots: |_| vec![Some([XS[1], TOP])],
    ..Spec::new(kirchhoff_form, rows, draw, plot, places)
};

pub const KIRCHHOFF: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: KIRCHHOFF_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("kirchhoff", "4C", |_| {
        Box::new(Algebra::new(&KIRCHHOFF_SPEC, KIRCHHOFF_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_network_settles_where_both_rules_hold() {
        let mut m = Algebra::new(&KIRCHHOFF_SPEC, KIRCHHOFF_PARAMS);
        m.set(&[12., 6., 2., 4., 3.]);
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
        }
        // Closed form, the loop equations 12 = 2 I₁ − 3 I₃ and 6 = 4 I₂ − 3 I₃ with
        // I₁ + I₂ + I₃ = 0 solved by hand: I₁ = 33/13 A, I₂ = −3/13 A, I₃ = −30/13 A.
        let (i1, i2, i3) = (
            m.run.q(I1).value(),
            m.run.q(I2).value(),
            m.run.q(I3).value(),
        );
        let want = [33. / 13., -3. / 13., -30. / 13.];
        for (got, want) in [i1, i2, i3].into_iter().zip(want) {
            assert!((got - want).abs() < 1e-6, "{got} {want}");
        }
        assert!((m.run.q(V).value() - 90. / 13.).abs() < 1e-6);
        // Each loop's voltages add to none, and nothing piles up at the junction.
        assert!((12. - 2. * i1 + 3. * i3).abs() < 1e-5);
        assert!((6. - 4. * i2 + 3. * i3).abs() < 1e-5);
        assert!((i1 + i2 + i3).abs() < 1e-6);
        // Without Ohm's law in its branches the currents are not the network's.
        for part in [0] {
            let mut m = Algebra::new(&KIRCHHOFF_SPEC, KIRCHHOFF_PARAMS);
            m.set(&[12., 6., 2., 4., 3.]);
            m.switch(part, false);
            for _ in 0..240 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!((m.run.q(I1).value() - 33. / 13.).abs() > 0.5, "{part}");
        }
    }
}
