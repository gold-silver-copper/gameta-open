//! A rod carrying a current across two rails in a magnetic field, made of its formulas: each
//! bit of the rod dl feels the magnetic force on its moving charge, dF = I dl × B, along the
//! rails (the field into the page); the whole rod F = ∫₀¹ I·L·B du (over its share u of the
//! length, dl = L du), and it speeds along the rails as a = F/m.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::area_under;
use crate::math::linear::along_axis;
use crate::math::vector_calculus::line_integral_of;
use crate::phys::constants::ELEMENTARY;
use crate::phys::dynamics::accel;
use crate::phys::electricity::current_of;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::{magnetic_push, push_across};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("current", 1., 20., 10.));
const FIELD: Slider<Millitesla> = Slider::new(1, Range::new("field", 50., 500., 200.));
const APART: Slider<Centimetre> = Slider::new(2, Range::new("rails apart", 5., 20., 10.));

pub const FORCE_ON_WIRE_PARAMS: &[Param] = &[CURRENT.param, FIELD.param, APART.param];

/// The rod's mass, and the rails' length.
const MASS: Q<Kilogram> = Q::new(0.2);
const RAILS: Q<Metre> = Q::new(1.);
/// The rod's copper: its free electrons a cubic metre, and its cross-section.
const COPPER: Q<PerCubicMetre> = Q::new(8.5e28);
const SECTION: Q<SquareMetre> = Q::new(1e-5);

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
/// The current the rod's electrons carry, by the current's own law.
const CARRIED: Letter<Ampere> = Letter::new("n·v·A·e");
const NE: Letter<PerCubicMetre> = Letter::new("n");
const SA: Letter<SquareMetre> = Letter::new("A");
const E: Letter<Coulomb> = Letter::new("e");
const VD: Letter<MetrePerSecond> = Letter::new("v_d");
const BM: Letter<Millitesla> = Letter::new("B");
const LC: Letter<Centimetre> = Letter::new("l");
const DF: Letter<Newton> = Letter::new("dF/du");
const F: Letter<Newton> = Letter::new("F");
const M: Letter<Kilogram> = Letter::new("m");
const A: Letter<MetrePerSecondSquared> = Letter::new("a");
const V: Letter<MetrePerSecond> = Letter::new("v");
const X: Letter<Metre> = Letter::new("x");

/// dF/dl = I·B, F = ∫₀ᴸ dF/dl dl, a = F/m, v = ∫a dt, x = ∫v dt.
type Fd = <Newton as Unit>::D;

/// The force on a straight stretch `dl` of wire carrying the current `i` across the field
/// `field`: the magnetic force on its moving charge, I·dl × B.
fn on_bit<'b, T: Unit>(
    b: &'b Build<T>,
    i: N<'b, <Ampere as Unit>::D>,
    dl: Vector<'b, <Metre as Unit>::D, 3>,
    field: Vector<'b, <Tesla as Unit>::D, 3>,
) -> Vector<'b, Fd, 3> {
    let moving = Vector::new(b, dl.xs.map(|x| b.mul(i, x)));
    magnetic_push(b, moving, field)
}

/// The force on a current's own law, as a part of another lens's form: the force I·L × B on
/// a straight wire `l` (its length and way) carrying the current `i` across the field
/// `field`, marked there as this lens.
pub fn force_on<'b, T: Unit>(
    b: &'b Build<T>,
    i: N<'b, <Ampere as Unit>::D>,
    l: Vector<'b, <Metre as Unit>::D, 3>,
    field: Vector<'b, <Tesla as Unit>::D, 3>,
) -> Vector<'b, Fd, 3> {
    b.entry("force-on-wire", || {
        let f = on_bit(b, i, l, field);
        let [x, y, z] = f.xs;
        b.mark(x, "the force on the current", 0., Some("force-on-wire"));
        for o in [y, z] {
            b.join(o, x);
        }
        f
    })
}

/// The force on a current's own law, as a part of another lens's form, for a straight wire
/// `l` square across the field `field`, both in one plane (by their parts in it): the force
/// I·L × B, square to that plane, marked there as this lens.
pub fn force_across<'b, T: Unit>(
    b: &'b Build<T>,
    i: N<'b, <Ampere as Unit>::D>,
    l: Vector<'b, <Metre as Unit>::D, 2>,
    field: Vector<'b, <Tesla as Unit>::D, 2>,
) -> N<'b, Fd> {
    b.entry("force-on-wire", || {
        let moving = Vector::new(b, l.xs.map(|x| b.mul(i, x)));
        let f = push_across(b, moving, field);
        b.mark(f, "the force on the current", 0., Some("force-on-wire"));
        f
    })
}

/// [`force_on`] and [`force_across`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let l = Vector::new(&b, [b.constant::<Metre>(0.1, "L"), b.zero(), b.zero()]);
    let field = Vector::new(&b, [b.zero(), b.zero(), b.constant::<Tesla>(0.1, "B")]);
    let i = b.constant::<Ampere>(2., "I");
    force_on(&b, i, l, field);
    let [lx, ..] = l.xs;
    let [.., bz] = field.xs;
    force_across(
        &b,
        i,
        Vector::new(&b, [lx, b.zero()]),
        Vector::new(&b, [b.zero(), bz]),
    );
    b.finish()
}

pub fn force_on_wire_form() -> Form {
    let b = Build::<Second>::new();
    // The current set is the rod's free electrons drifting: at v = I/(n·A·e), and the charge
    // a second they carry through its section is the current's own law, n·v·A·e.
    let set = b.slider(CURRENT, I);
    let n = b.constant_as(COPPER.value(), NE);
    let area = b.constant_as(SECTION.value(), SA);
    let e = b.constant_as(ELEMENTARY.value(), E);
    b.hush(n);
    b.hush(area);
    b.hush(e);
    let drift = b.named(set / (n * area * e), VD);
    // Shown as a row: no room for another card.
    b.hush(drift);
    let i = b.named(current_of(&b, n, drift, area, e), CARRIED);
    let milli = b.convert(1e-3);
    let field = b.scaled(b.slider(FIELD, BM), &[milli]);
    let centi = b.convert(1e-2);
    let length = b.scaled(b.slider(APART, LC), &[centi]);
    let u = b.axis::<Pure>(0);
    let zero = b.constant::<Pure>(0., "0");
    let whole = b.constant::<Pure>(1., "1");
    b.hush(whole);
    b.hush(zero);
    // Each bit of the rod, dl = L·du across the rails (−y), carries the current: I·dl; the
    // field is into the page (−z). The magnetic force on the bit's moving charge, I·dl × B,
    // square to both, points along the rails (+x): the cross product in their plane (y, z).
    // Each an arrow of one part, the other nothing.
    let [by] = along_axis::<_, _, 1>(&b, -length, 0).xs;
    let [bz] = along_axis::<_, _, 1>(&b, -field, 0).xs;
    b.join(bz, by);
    let moving = Vector::new(&b, [b.mul(i, by), b.zero()]);
    let into = Vector::new(&b, [b.zero(), bz]);
    let per = b.named(push_across(&b, moving, into), DF);
    // The bits along the rod added over its share u from one rail to the other.
    let force = b.named(area_under(&b, per, u, zero, whole), F);
    let m = b.constant_as(MASS.value(), M);
    let a = b.named(accel(&b, force, m), A);
    let v = b.integral_as(V);
    let x = b.integral_as(X);
    b.feed(v, a);
    b.feed(x, v);
    b.root(x);
    b.finish()
}

/// The law's force on the rod, from the sliders alone: I·L·B.
fn law_force(values: &[f64]) -> Q<Newton> {
    (CURRENT.read(values) * APART.read(values).to::<Metre>() * FIELD.read(values).to::<Tesla>())
        .to()
}

/// From the start again when the rod leaves the rails.
fn after(run: &mut Run) {
    if run.q(X) > RAILS {
        run.restart();
    }
}

/// The push's work on the rod so far: ∫ F·dx along the rails from where it started.
fn work_done(run: &Run) -> f64 {
    let (f, x) = (run.q(F).value(), run.q(X).value());
    line_integral_of(|_| [f, 0.], |u| [u * x, 0.], 0., 1., 8)
}

/// A joule: the unit work is read in.
const JOULE: Q<Joule> = Q::new(1.);

fn rows(run: &Run) -> Vec<Observable> {
    let f = law_force(&run.params);
    let t: Q<Second> = time(run);
    vec![
        Row::new("speeding up by", run.q(A))
            .against((f / MASS).to())
            .row(),
        Row::new("force on the rod", run.q(F)).against(f).row(),
        Row::new("electrons' drift", run.q(VD).to::<MillimetrePerSecond>()).row(),
        Row::new("speed", run.q(V))
            .against((f / MASS * t).to())
            .row(),
        Row::new("along the rails", run.q(X)).row(),
        // The work the push has done on the rod, F added along its path (the line integral's
        // own law), against the energy of its motion.
        Row::new("work done on the rod", JOULE * work_done(run))
            .against((MASS * run.q(V) * run.q(V) * 0.5).to())
            .row(),
    ]
}

/// The rails on the stage: from x0 to x1, around the middle height.
const X0: f32 = 0.2;
const X1: f32 = 1.35;
const MID: f32 = 0.5;

fn draw(run: &Run, stage: &mut Stage) {
    let half = 0.1 + 0.015 * run.q(LC).value() as f32;
    let (top, bottom) = (MID - half, MID + half);
    // The field into the page, ⊗ over the magnet's pole face.
    crate::phys::field_into_page(stage, [X0 - 0.06, 0.04], [X1 + 0.06, 0.96], 0.12);
    for y in [top, bottom] {
        stage.line(
            [X0, y],
            [X1, y],
            kit::pen::LINE,
            kit::shade(ink::GOLD, 0.25),
            1.,
            0.,
        );
    }
    // The supply across the rails' left ends; the rod where the form has it.
    stage.line(
        [X0, top],
        [X0, bottom],
        kit::pen::LINE,
        kit::shade(ink::GOLD, 0.25),
        1.,
        0.,
    );
    kit::readout(
        stage,
        [X0 - 0.06, MID],
        format!(
            "I = {}",
            crate::phys::electricity::quantity_text(run.q(CARRIED))
        ),
        ink::GOLD,
    );
    let x = X0 + 0.05 + (run.q(X) / RAILS).value() as f32 * (X1 - X0 - 0.1);
    stage.line(
        [x, top - 0.02],
        [x, bottom + 0.02],
        0.008,
        ink::WALL,
        1.,
        0.,
    );
    kit::glow_path(
        stage,
        &[[x, bottom], [x, top]],
        kit::pen::FINE,
        ink::GOLD,
        0.6,
    );
    // The current up the rod, and the force along the rails as long as it is.
    stage.arrow(
        [x - 0.03, bottom - 0.03],
        [x - 0.03, top + 0.06],
        kit::pen::FINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    let most = law_force(&[
        CURRENT.max().value(),
        FIELD.max().value(),
        APART.max().value(),
    ])
    .value();
    let len = 0.04 + 0.2 * (run.q(F).value() / most) as f32;
    if run.q(F).value() > 0. {
        kit::push(stage, [x, MID], [len, 0.], ink::HOT);
    }
    kit::readout(
        stage,
        [x + len + 0.1, MID - 0.03],
        format!("F = {}", crate::phys::electricity::quantity_text(run.q(F))),
        ink::HOT,
    );
    kit::note(
        stage,
        "seen from above: the field into the page (⊗), the rod on two rails",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let f = law_force(&values);
    let end: Q<Second> = (RAILS * MASS * 2. / f).sqrt().to();
    let speeds = kept::<Second, MetrePerSecond>(run, V);
    let most = law_force(&[
        CURRENT.max().value(),
        FIELD.max().value(),
        APART.max().value(),
    ]);
    let top: Q<MetrePerSecond> = (RAILS * most * 2. / MASS).sqrt().to();
    Graph::<Second, MetrePerSecond>::new(
        Axis::new("time", 0., end.value().max(0.1)),
        Axis::new("speed", 0., top.value()),
    )
    .law(move |t| (f / MASS * t).to())
    .measured("the rod", Trace::Line, speeds, ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = X0 + 0.05 + (run.q(X) / RAILS).value() as f32 * (X1 - X0 - 0.1);
    algebra::places(
        run,
        &[
            I.at([X0 - 0.06, MID + 0.08]),
            CARRIED.at([x - 0.03, MID + 0.08]),
            BM.at([X1 - 0.1, 0.12]),
            LC.at([x + 0.02, MID - 0.12]),
            DF.at([x, MID + 0.05]),
            F.at([x + 0.08, MID]),
            M.at([x, MID - 0.05]),
            A.at([x + 0.12, MID + 0.04]),
            V.at([x + 0.16, MID]),
            X.at([X0 + 0.2, MID]),
        ],
    )
}

/// The small step that carries the rod along.
fn spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    let x = X0 + 0.05 + (run.q(X) / RAILS).value() as f32 * (X1 - X0 - 0.1);
    vec![Some([x, MID])]
}

pub static FORCE_ON_WIRE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    spots,
    ..Spec::new(force_on_wire_form, rows, draw, plot, places)
};

pub const FORCE_ON_WIRE: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("force-on-wire"),
    params: FORCE_ON_WIRE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("force-on-wire", "4C", |_| {
        Box::new(Algebra::new(&FORCE_ON_WIRE_SPEC, FORCE_ON_WIRE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_rod_is_pushed_by_i_l_b_and_speeds_up_as_f_over_m() {
        let mut m = Algebra::new(&FORCE_ON_WIRE_SPEC, FORCE_ON_WIRE_PARAMS);
        m.set(&[10., 200., 10.]);
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        // Closed form: 10 A × 0.1 m × 0.2 T = 0.2 N; on 0.2 kg, 1 m/s², so v = t.
        let t = m.run.t();
        assert!((m.run.q(F).value() - 0.2).abs() < 1e-9);
        assert!((m.run.q(V).value() - t).abs() < 1e-3 * t.max(1.));
        assert!((m.run.q(X).value() - 0.5 * t * t).abs() < 1e-3);
        // Without the force on each bit, or without adding it along the rod, it stays.
        for part in [1, 2] {
            let mut m = Algebra::new(&FORCE_ON_WIRE_SPEC, FORCE_ON_WIRE_PARAMS);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!(m.run.q(X).value().abs() < 1e-12, "{part}");
        }
    }
}
