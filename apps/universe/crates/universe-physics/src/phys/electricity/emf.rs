//! A battery with its inner resistance driving a load, made of its formulas: the current
//! round the whole loop is I = ε/(R + r) (Ohm's law), and what the battery's terminals give
//! the load is less than its EMF by the drop inside it: V = ε − I·r, a straight line in I.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::solve;
use crate::phys::electricity::ohm_drop;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const PUSH: Slider<Volt> = Slider::new(0, Range::new("EMF", 1.5, 12., 9.));
const INNER: Slider<Ohm> = Slider::new(1, Range::new("inner resistance", 0.1, 3., 1.));
const LOAD: Slider<Ohm> = Slider::new(2, Range::new("load", 0.5, 20., 4.));

pub const EMF_PARAMS: &[Param] = &[PUSH.param, INNER.param, LOAD.param];

/// The letters of the form, each with the unit it is read in.
const E: Letter<Volt> = Letter::new("ε");
const SMALL_R: Letter<Ohm> = Letter::new("r");
const BIG_R: Letter<Ohm> = Letter::new("R");
const I: Letter<Ampere> = Letter::new("I");
const DROP: Letter<Volt> = Letter::new("I·r");
const V: Letter<Volt> = Letter::new("V_terminal");
const P: Letter<Watt> = Letter::new("P");

/// (R + r)·I = ε solved for I (a linear equation), the drop inside I·r (Ohm's law), V = ε − I·r,
/// P = I·V.
pub fn emf_form() -> Form {
    let b = Build::<Second>::new();
    let e = b.slider(PUSH, E);
    let r = b.slider(INNER, SMALL_R);
    let load = b.slider(LOAD, BIG_R);
    // Round the whole loop the drops add to the EMF, (R + r)·I = ε: a linear equation in I.
    let i = b.named(solve(&b, b.sum(&[load, r]), b.zero(), e), I);
    // What the battery's own resistance drops of it: Ohm's law.
    let drop = b.named(ohm_drop(&b, i, r), DROP);
    let v = b.named(e - drop, V);
    b.named(b.mul(i, v), P);
    b.root(v);
    b.finish()
}

/// The law's current and terminal voltage, from the sliders alone: ε/(R + r) and ε·R/(R + r).
fn law(values: &[f64]) -> (Q<Ampere>, Q<Volt>) {
    let (e, r, load) = (PUSH.read(values), INNER.read(values), LOAD.read(values));
    let whole = load + r;
    ((e / whole).to(), (e * load / whole).to())
}

fn rows(run: &Run) -> Vec<Observable> {
    let (i, v) = law(&run.params);
    vec![
        Row::new("terminal voltage", run.q(V)).against(v).row(),
        Row::new("current", run.q(I)).against(i).row(),
        Row::new("to the load", run.q(P))
            .against((i * v).to())
            .row(),
    ]
}

/// The battery drawn as a box holding its EMF and its inner resistor; the load to the right.
const BOX: ([f32; 2], [f32; 2]) = ([0.12, 0.25], [0.58, 0.75]);
const LOAD_X: f32 = 1.25;

/// A resistor's zigzag from `a` down to `b`.
fn zigzag(a: [f32; 2], b: [f32; 2], turns: usize) -> Vec<[f32; 2]> {
    (0..=turns * 2)
        .map(|k| {
            let f = k as f32 / (turns * 2) as f32;
            let side = match k % 2 {
                0 if k == 0 || k == turns * 2 => 0.,
                0 => -0.03,
                _ => 0.03,
            };
            [a[0] + (b[0] - a[0]) * f + side, a[1] + (b[1] - a[1]) * f]
        })
        .collect()
}

fn draw(run: &Run, stage: &mut Stage) {
    kit::wash(stage, BOX.0, BOX.1, ink::WALL, 0.25);
    kit::outline(stage, BOX.0, BOX.1, kit::pen::HAIR, ink::MUTED, 0.8);
    let x = (BOX.0[0] + BOX.1[0]) / 2.;
    kit::Battery {
        from: [x, 0.62],
        to: [x, 0.42],
        volts: run.q(E).value(),
    }
    .draw(stage);
    let inner = zigzag([x, 0.4], [x, 0.3], 3);
    stage.path(&inner, kit::pen::LINE, ink::HOT, 0.9, 0.);
    let load = zigzag([LOAD_X, 0.35], [LOAD_X, 0.65], 5);
    stage.path(&load, kit::pen::LINE, ink::HOT, 0.9, 0.);
    // The copper: from the battery's terminals, at the box's edge, to the load.
    let (top, bottom) = (0.18, 0.82);
    let wires = [
        vec![[x, 0.3], [x, top], [LOAD_X, top], [LOAD_X, 0.35]],
        vec![[x, 0.62], [x, bottom], [LOAD_X, bottom], [LOAD_X, 0.65]],
    ];
    let most = PUSH.max().value() / (LOAD.min().value() + INNER.min().value());
    let flow = (run.q(I).value() / most).clamp(0., 1.) as f32;
    for w in &wires {
        stage.path(w, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
        if flow > 0.01 {
            kit::glow_path(stage, w, kit::pen::FINE, ink::GOLD, 0.2 + 0.6 * flow);
        }
    }
    // The terminals where the voltmeter reads V, on the box's edge.
    for y in [top, bottom] {
        kit::ball(stage, [BOX.1[0], y], 0.012, ink::GOLD, 0.2);
    }
    kit::readout(
        stage,
        [BOX.1[0] + 0.12, 0.5],
        format!("V = {}", super::quantity_text(run.q(V))),
        ink::GOLD,
    );
    kit::readout(
        stage,
        [x + 0.12, 0.35],
        format!("I·r = {}", super::quantity_text(run.q(DROP))),
        ink::HOT,
    );
    kit::readout(
        stage,
        [x + 0.12, 0.55],
        format!("ε = {}", super::quantity_text(run.q(E))),
        ink::GOLD,
    );
    kit::readout(
        stage,
        [LOAD_X + 0.1, 0.5],
        format!("I = {}", super::quantity_text(run.q(I))),
        ink::COOL,
    );
    kit::note(stage, "a battery (in the box) and the load it drives");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = PUSH.max().value() / INNER.min().value();
    let e = PUSH.read(&values);
    let r = INNER.read(&values);
    let short: Q<Ampere> = (e / r).to();
    Graph::<Ampere, Volt>::new(
        Axis::new("current", 0., short.value().min(most)),
        Axis::new("terminal voltage", 0., PUSH.max().value()),
    )
    .law(move |i| (e - (i * r).to::<Volt>()).max(Q::new(0.)))
    .measured("now", Trace::Dots, [(run.q(I), run.q(V))], ink::GOLD)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = (BOX.0[0] + BOX.1[0]) / 2.;
    algebra::places(
        run,
        &[
            E.at([x, 0.52]),
            SMALL_R.at([x, 0.35]),
            DROP.at([x - 0.1, 0.35]),
            BIG_R.at([LOAD_X, 0.5]),
            I.at([0.9, 0.18]),
            V.at([BOX.1[0], 0.5]),
            P.at([LOAD_X, 0.65]),
        ],
    )
}

pub static EMF_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(emf_form, rows, draw, plot, places)
};

static LAW: crate::law::Law = crate::law::Law::new("emf");

/// A battery's own law, as a law called: what its terminals give when it drives the current
/// `i`, its EMF `e` less what its own resistance `r` drops, ε − I·r.
pub fn terminal_of(e: Q<Volt>, i: Q<Ampere>, r: Q<Ohm>) -> Q<Volt> {
    LAW.gives(e - (i * r).to())
}

pub const EMF: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("terminal-voltage"),
    params: EMF_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("emf", "4C", |_| {
        Box::new(Algebra::new(&EMF_SPEC, EMF_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_terminals_give_emf_less_the_inner_drop() {
        let mut m = Algebra::new(&EMF_SPEC, EMF_PARAMS);
        for (e, r, load) in [(9., 1., 4.), (1.5, 0.5, 0.5), (12., 3., 20.)] {
            m.set(&[e, r, load]);
            m.step(crate::dt!(1. / 60.));
            // Closed form: a divider of R and r across ε.
            let v = e * load / (load + r);
            assert!((m.run.q(V).value() - v).abs() < 1e-9, "{e} {r} {load}");
            assert!((m.run.q(I).value() - e / (load + r)).abs() < 1e-9);
        }
        // Without the current round the loop, or without the drop inside, the terminals
        // give the whole EMF.
        for part in [0, 1] {
            let mut m = Algebra::new(&EMF_SPEC, EMF_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!((m.run.q(V).value() - 9.).abs() < 1e-9, "{part}");
        }
    }
}
