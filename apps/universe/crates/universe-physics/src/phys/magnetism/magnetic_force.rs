//! A charge moving across a magnetic field, made of its formulas: its velocity turns round in
//! the plane of the page, v = (v cos θ, v sin θ, 0), the field points along the page, B =
//! (B, 0, 0), and the force on it is the cross product F = q v × B, whose only part, F_z =
//! −q·v_y·B, stands out of the page or into it, as large as q·v·B·sin θ.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::linear::{along_axis, cross, cross_in_plane, cross_of, toward};
use crate::phys::electricity::push_in;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge", -20., 20., 10.));
const SPEED: Slider<KilometrePerSecond> = Slider::new(1, Range::new("speed", 5., 100., 50.));
const FIELD: Slider<Millitesla> = Slider::new(2, Range::new("field", 50., 500., 200.));

pub const MAGNETIC_FORCE_PARAMS: &[Param] = &[CHARGE.param, SPEED.param, FIELD.param];

/// The velocity's turn: once round in this long.
const TURN: Q<Second> = Q::new(12.);

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("q");
const E: Letter<VoltPerMetre> = Letter::new("E");
const VK: Letter<KilometrePerSecond> = Letter::new("v");
const BM: Letter<Millitesla> = Letter::new("B");
const TH: Letter<Radian> = Letter::new("θ");
const VX: Letter<MetrePerSecond> = Letter::new("vx");
const VY: Letter<MetrePerSecond> = Letter::new("vy");
const FZ: Letter<Millinewton> = Letter::new("F");
const ACROSS: Letter<VoltPerMetre> = Letter::new("(v × B)z");

type Td = <Tesla as Unit>::D;

/// What moves (a charge's velocity, or a current's bit of wire, I·dl) crossed with the
/// magnetic field: the push's way and size, for each unit of what moves.
fn across_field<'b, T: Unit, D: Dimension + Times<Td>>(
    b: &'b Build<T>,
    moving: Vector<'b, D, 3>,
    field: Vector<'b, Td, 3>,
) -> Vector<'b, <D as Times<Td>>::Out, 3> {
    cross(b, moving, field)
}

static LAW: Law = Law::new("magnetic-force");

/// The magnetic force's own law, called: the push q·v × B on a charge `q` moving at `v`
/// across the field `b` (the cross product's own law).
pub fn push_on(q: Q<Coulomb>, v: QV<MetrePerSecond, 3>, b: QV<Tesla, 3>) -> QV<Newton, 3> {
    let across = cross_of(v.si(), b.si());
    LAW.gives(QV::from_si(across.map(|c| c * q.value())))
}

/// The magnetic force's own law, as a part of another lens's form: the push on what moves
/// (a charge times its velocity, q·v, or a current times its bit of wire, I·dl) across the
/// field `field`, q·v × B, marked there as this lens.
pub fn magnetic_push<'b, T: Unit, D: Dimension + Times<Td>>(
    b: &'b Build<T>,
    moving: Vector<'b, D, 3>,
    field: Vector<'b, Td, 3>,
) -> Vector<'b, <D as Times<Td>>::Out, 3> {
    b.entry("magnetic-force", || {
        let f = across_field(b, moving, field);
        let [x, y, z] = f.xs;
        b.mark(x, "the magnetic force", 0., Some("magnetic-force"));
        for o in [y, z] {
            b.join(o, x);
        }
        f
    })
}

/// The magnetic force's own law, as a part of another lens's form, for what moves in a plane
/// square to the field `field` (out of the plane): the push q·v × B, in that plane, (v_y·B,
/// −v_x·B), each part the cross product of the two parts of v and B it is made of; marked
/// there as this lens.
pub fn push_in_plane<'b, T: Unit, D: Dimension + Times<Td>>(
    b: &'b Build<T>,
    moving: Vector<'b, D, 2>,
    field: N<'b, Td>,
) -> Vector<'b, <D as Times<Td>>::Out, 2> {
    b.entry("magnetic-force", || {
        let [vx, vy] = moving.xs;
        let x = cross_in_plane(
            b,
            Vector::new(b, [vy, b.zero()]),
            Vector::new(b, [b.zero(), field]),
        );
        let y = cross_in_plane(
            b,
            Vector::new(b, [b.zero(), vx]),
            Vector::new(b, [field, b.zero()]),
        );
        b.mark(x, "the magnetic force", 0., Some("magnetic-force"));
        b.join(y, x);
        Vector::new(b, [x, y])
    })
}

/// The magnetic force's own law, as a part of another lens's form, for what moves square
/// across the field, both in one plane (`moving` and `field` by their parts in it): the push
/// q·v × B, square to that plane, the cross product in it; marked there as this lens.
pub fn push_across<'b, T: Unit, D: Dimension + Times<Td>>(
    b: &'b Build<T>,
    moving: Vector<'b, D, 2>,
    field: Vector<'b, Td, 2>,
) -> N<'b, <D as Times<Td>>::Out> {
    b.entry("magnetic-force", || {
        let f = cross_in_plane(b, moving, field);
        b.mark(f, "the magnetic force", 0., Some("magnetic-force"));
        f
    })
}

/// [`magnetic_push`], [`push_in_plane`] and [`push_across`], called once each
/// ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = Vector::new(
        &b,
        [b.constant::<MetrePerSecond>(1., "v"), b.zero(), b.zero()],
    );
    let field = Vector::new(&b, [b.zero(), b.zero(), b.constant::<Tesla>(0.1, "B")]);
    magnetic_push(&b, v, field);
    let v = Vector::new(&b, [b.constant::<MetrePerSecond>(1., "v"), b.zero()]);
    let tesla = b.constant::<Tesla>(0.1, "B");
    push_in_plane(&b, v, tesla);
    push_across(&b, v, Vector::new(&b, [b.zero(), tesla]));
    b.finish()
}

/// θ = 2π t/T, v = (v cos θ, v sin θ, 0), B = (B, 0, 0); v × B is the field the moving charge
/// feels, its part out of the page (v × B)z = −vy·B, and the force on it F = q·(E + (v × B)z),
/// the field's push, with no electric field E.
pub fn magnetic_force_form() -> Form {
    let b = Build::<Second>::new();
    let nano = b.convert(1e-9);
    let q = b.scaled(b.slider(CHARGE, QN), &[nano]);
    let kilo = b.convert(1e3);
    let v = b.scaled(b.slider(SPEED, VK), &[kilo]);
    let milli = b.convert(1e-3);
    let field = b.scaled(b.slider(FIELD, BM), &[milli]);
    let rate = b.constant::<RadianPerSecond>(TAU / TURN.value(), "ω");
    b.hush(rate);
    let th = b.named(b.mul(rate, b.t()), TH);
    let [vx, vy] = toward(&b, v, th).xs;
    b.hush(b.named(vx, VX));
    let vy = b.named(vy, VY);
    b.with(|f| f.quiet.retain(|&i| i != vy.id));
    // The field an arrow along the page (x), its one part.
    let [bx] = along_axis::<_, _, 1>(&b, field, 0).xs;
    b.join(bx, vx);
    let along_b = Vector::new(&b, [bx, b.zero()]);
    // In the page's plane, the cross product's one part, out of it.
    let velocity = Vector::new(&b, [vx, vy]);
    let across = b.named(cross_in_plane(&b, velocity, along_b), ACROSS);
    b.with(|f| f.quiet.retain(|&i| i != across.id));
    // No electric field here: the Lorentz force q·(E + v × B) is the magnetic part alone.
    let none = b.constant_as(0., E);
    b.hush(none);
    let milli = b.convert(1e3);
    let fz = b.named(b.scaled(push_in(&b, q, none + across), &[milli]), FZ);
    b.root(fz);
    b.finish()
}

/// The law's force out of the page at angle `th`: −q·v·B·sin θ, from the sliders alone.
fn law_force(values: &[f64], th: Q<Radian>) -> Q<Millinewton> {
    let q = CHARGE.read(values).to::<Coulomb>();
    let v = SPEED.read(values).to::<MetrePerSecond>();
    let b = FIELD.read(values).to::<Tesla>();
    (q * v * b * -th.sin()).to()
}

/// The speed from the velocity's two parts in the page, √(vx² + vy²).
fn speed_of_parts(run: &Run) -> Q<MetrePerSecond> {
    let (x, y) = (run.q(VX), run.q(VY));
    (x * x + y * y).sqrt().to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let th = run.q(TH);
    let turned = crate::phys::electricity::once_round(th);
    let v = SPEED.read(&run.params).to::<MetrePerSecond>();
    vec![
        Row::new("force out of the page", run.q(FZ))
            .against(law_force(&run.params, th))
            .row(),
        // The speed from the velocity's two parts, the one along the field (which the push
        // does not feel) with the one across it.
        Row::new("speed, from its two parts", speed_of_parts(run))
            .against(v)
            .row(),
        Row::new("velocity from the field", turned).row(),
    ]
}

/// The charge's place on the stage.
const AT: [f32; 2] = [0.75, 0.5];

fn draw(run: &Run, stage: &mut Stage) {
    // The field along the page, its lines to the right.
    for k in 0..7 {
        let y = 0.14 + 0.12 * k as f32;
        stage.arrow([0.15, y], [1.35, y], kit::pen::HAIR, ink::VIOLET, 0.5, 0.);
    }
    kit::readout(
        stage,
        [1.3, 0.1],
        format!("B = {}", crate::phys::electricity::quantity_text(run.q(BM))),
        ink::VIOLET,
    );
    // The velocity as the form has it (the page's y is up).
    let (vx, vy) = (run.q(VX).value(), run.q(VY).value());
    let speed = vx.hypot(vy).max(1e-12);
    let len = 0.25;
    let tip = [
        AT[0] + (vx / speed) as f32 * len,
        AT[1] - (vy / speed) as f32 * len,
    ];
    stage.arrow(AT, tip, kit::pen::LINE, ink::COOL, 0.95, 0.3);
    kit::readout(stage, [tip[0], tip[1] - 0.03], "v", ink::COOL);
    // The force: a dot in a ring out of the page, a cross into it, as large as it is.
    let fz = run.q(FZ).value();
    let most = law_force(
        &[
            CHARGE.max().value(),
            SPEED.max().value(),
            FIELD.max().value(),
        ],
        Q::new(-std::f64::consts::FRAC_PI_2),
    )
    .value();
    let size = 0.02 + 0.07 * (fz.abs() / most).sqrt() as f32;
    let place = [AT[0], AT[1] + 0.25];
    if fz.abs() > 1e-6 * most {
        stage.ring(place, size, kit::pen::LINE, ink::HOT, 0.95, 0.3);
        if fz > 0. {
            stage.disc(place, size * 0.25, ink::HOT, 1., 0.3);
        } else {
            let d = size * 0.6;
            stage.line(
                [place[0] - d, place[1] - d],
                [place[0] + d, place[1] + d],
                kit::pen::LINE,
                ink::HOT,
                0.95,
                0.,
            );
            stage.line(
                [place[0] - d, place[1] + d],
                [place[0] + d, place[1] - d],
                kit::pen::LINE,
                ink::HOT,
                0.95,
                0.,
            );
        }
    }
    kit::readout(
        stage,
        [place[0] + 0.16, place[1]],
        format!(
            "F = {}, {}",
            crate::phys::electricity::quantity_text(run.q(FZ).abs()),
            if fz >= 0. { "out" } else { "in" }
        ),
        ink::HOT,
    );
    let q = run.q(QN).value();
    let c = if q >= 0. { ink::HOT } else { ink::COOL };
    kit::ball(stage, AT, 0.03, c, 0.4);
    if q != 0. {
        kit::sign(stage, AT, 0.02, q > 0., ink::INK);
    }
    kit::note(stage, "the field along the page; ⊙ out of it, ⊗ into it");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_force(
        &[
            CHARGE.max().value(),
            SPEED.max().value(),
            FIELD.max().value(),
        ],
        Q::new(-std::f64::consts::FRAC_PI_2),
    )
    .value();
    let th = crate::phys::electricity::once_round(run.q(TH));
    Graph::<Degree, Millinewton>::new(
        Axis::new("velocity from the field", 0., 360.),
        Axis::new("force out of the page", -most, most),
    )
    .law(move |a| law_force(&values, a.to()))
    .measured("now", Trace::Dots, [(th, run.q(FZ))], ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            QN.at([AT[0] - 0.05, AT[1]]),
            TH.at([AT[0] + 0.08, AT[1] - 0.04]),
            VX.at([AT[0] + 0.15, AT[1]]),
            VY.at([AT[0], AT[1] - 0.15]),
            BM.at([1.3, 0.14]),
            ACROSS.at([AT[0], AT[1] + 0.15]),
            FZ.at([AT[0], AT[1] + 0.25]),
        ],
    )
}

pub static MAGNETIC_FORCE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(magnetic_force_form, rows, draw, plot, places)
};

pub const MAGNETIC_FORCE: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("lorentz-force"),
    params: MAGNETIC_FORCE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("magnetic-force", "4C", |_| {
        Box::new(Algebra::new(&MAGNETIC_FORCE_SPEC, MAGNETIC_FORCE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_force_is_q_v_b_sin_theta_out_of_the_page_and_none_along_the_field() {
        let mut m = Algebra::new(&MAGNETIC_FORCE_SPEC, MAGNETIC_FORCE_PARAMS);
        m.set(&[10., 50., 200.]);
        for _ in 0..200 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            // Closed form: 10 nC × 50 km/s × 0.2 T = 0.1 mN, times −sin(2π t/12 s).
            let want = -0.1 * (TAU * t / 12.).sin();
            let got = m.run.q(FZ).value();
            assert!((got - want).abs() < 1e-9, "{t}: {got} {want}");
        }
        // A negative charge is pushed the other way.
        m.set(&[-10., 50., 200.]);
        m.step(crate::dt!(1. / 60.));
        let t = m.run.t();
        assert!((m.run.q(FZ).value() - 0.1 * (TAU * t / 12.).sin()).abs() < 1e-9);
        // Without the cross product (the part after the velocity's arrow) there is no push.
        let mut m = Algebra::new(&MAGNETIC_FORCE_SPEC, MAGNETIC_FORCE_PARAMS);
        m.switch(1, false);
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(m.run.q(FZ).value().abs() < 1e-12);
    }
}
