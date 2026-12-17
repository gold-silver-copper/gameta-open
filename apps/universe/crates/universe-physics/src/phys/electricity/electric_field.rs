//! The field of two charges at a probe, made of its formulas: each charge's field is
//! Coulomb's, E = k·q/r², along the line from it to the probe, and the two add as arrows.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{added, toward};
use crate::math::trigonometry::{angle_to, hypotenuse};
use crate::phys::electricity::coulomb_field;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CHARGE_1: Slider<Nanocoulomb> = Slider::new(0, Range::new("left charge", -20., 20., 10.));
const CHARGE_2: Slider<Nanocoulomb> = Slider::new(1, Range::new("right charge", -20., 20., -10.));
const ACROSS: Slider<Centimetre> = Slider::new(2, Range::new("probe across", -6., 6., 1.));
const UP: Slider<Centimetre> = Slider::new(3, Range::new("probe up", 1., 4., 2.));

pub const ELECTRIC_FIELD_PARAMS: &[Param] =
    &[CHARGE_1.param, CHARGE_2.param, ACROSS.param, UP.param];

/// The charges sit this far either side of the middle.
const APART: Q<Centimetre> = Q::new(3.);

/// The letters of the form, each with the unit it is read in.
const Q1N: Letter<Nanocoulomb> = Letter::new("q₁ in nC");
const Q2N: Letter<Nanocoulomb> = Letter::new("q₂ in nC");
const Q1: Letter<Coulomb> = Letter::new("q₁");
const Q2: Letter<Coulomb> = Letter::new("q₂");
/// The test charge the field pushes at the probe.
const TEST: Q<Nanocoulomb> = Q::new(1.);
const QT: Letter<Coulomb> = Letter::new("q test");
const FT: Letter<Newton> = Letter::new("F on q test");
const X: Letter<Centimetre> = Letter::new("x");
const CM: Q<Centimetre> = Q::new(1.);
const Y: Letter<Centimetre> = Letter::new("y");
const R1: Letter<Metre> = Letter::new("r₁");
const R2: Letter<Metre> = Letter::new("r₂");
const E1: Letter<VoltPerMetre> = Letter::new("E₁");
const E2: Letter<VoltPerMetre> = Letter::new("E₂");
const EX: Letter<VoltPerMetre> = Letter::new("Ex");
const EY: Letter<VoltPerMetre> = Letter::new("Ey");
const E: Letter<VoltPerMetre> = Letter::new("E");

type Ld = <Metre as Unit>::D;
type Ed = <VoltPerMetre as Unit>::D;

/// The field of the charge `q` at a point `dx` across and `dy` up from it: Coulomb's field
/// k·q/r² at the distance r = √(dx² + dy²) (Pythagoras), pointing along the line from the
/// charge, at the angle the inverse tangent gives back; the distance, the field's size, the
/// angle and the arrow.
fn of_charge<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    dx: N<'b, Ld>,
    dy: N<'b, Ld>,
) -> (N<'b, Ld>, N<'b, Ed>, N<'b, One>, Vector<'b, Ed, 2>) {
    let r = hypotenuse(b, dx, dy);
    let e = coulomb_field(b, q, r);
    let way = angle_to(b, dy, dx);
    (r, e, way, toward(b, e, way))
}

/// The push F = q·E of the field `e` on the charge `q`: what the field is, for each coulomb.
fn push_on<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    e: N<'b, Ed>,
) -> N<'b, <Newton as Unit>::D> {
    b.mul(q, e)
}

/// The electric field's own law, as a part of another lens's form: the field arrow of the
/// charge `q` at a point `dx` across and `dy` up from it, marked there as this lens.
pub fn field_at<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    dx: N<'b, Ld>,
    dy: N<'b, Ld>,
) -> Vector<'b, Ed, 2> {
    b.entry("electric-field", || {
        let (.., arrow) = of_charge(b, q, dx, dy);
        let [x, y] = arrow.xs;
        b.mark(x, "the charge's field", 0., Some("electric-field"));
        b.join(y, x);
        b.hush(y);
        arrow
    })
}

/// The electric field's own law, as a part of another lens's form: the field of the charge
/// `q` at the distance `r` along the line out from it, Coulomb's k·q/r² pointing that way (a
/// point on that line has no field across it), marked there as this lens.
pub fn field_along<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    r: N<'b, Ld>,
) -> N<'b, Ed> {
    b.entry("electric-field", || {
        let e = coulomb_field(b, q, r);
        b.mark(
            e,
            "the charge's field along its line",
            0.,
            Some("electric-field"),
        );
        e
    })
}

/// The electric field's own law, as a part of another lens's form: its push q·E on the
/// charge `q` where the field is `e`, marked there as this lens.
pub fn push_in<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    e: N<'b, Ed>,
) -> N<'b, <Newton as Unit>::D> {
    b.entry("electric-field", || {
        let f = push_on(b, q, e);
        b.mark(f, "the field's push", 0., Some("electric-field"));
        f
    })
}

/// [`field_at`], [`field_along`] and [`push_in`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let q = b.constant::<Coulomb>(1e-9, "q");
    let d = b.constant::<Metre>(0.1, "d");
    field_at(&b, q, d, d);
    field_along(&b, q, d);
    push_in(&b, q, b.constant::<VoltPerMetre>(100., "E"));
    b.finish()
}

/// E₁ and E₂, each Coulomb's field of its charge along its line to the probe, added head to
/// tail; E the length of the sum, and the push F = q·E on a test charge there.
pub fn electric_field_form() -> Form {
    let b = Build::<Second>::new();
    let nano = b.convert(1e-9);
    let q1 = b.named(b.scaled(b.slider(CHARGE_1, Q1N), &[nano]), Q1);
    let nano = b.convert(1e-9);
    let q2 = b.named(b.scaled(b.slider(CHARGE_2, Q2N), &[nano]), Q2);
    let centi = b.convert(1e-2);
    let x = b.scaled(b.slider(ACROSS, X), &[centi]);
    let centi = b.convert(1e-2);
    let y = b.scaled(b.slider(UP, Y), &[centi]);
    let half = b.constant::<Metre>(APART.to::<Metre>().value(), "d");
    b.hush(half);
    // From each charge to the probe.
    let (dx1, dx2) = (x + half, x - half);
    let (r1, e1, w1, a1) = of_charge(&b, q1, dx1, y);
    let (r2, e2, w2, a2) = of_charge(&b, q2, dx2, y);
    b.named(r1, R1);
    b.named(r2, R2);
    b.named(e1, E1);
    b.named(e2, E2);
    let sum = added(&b, a1, &[a2]);
    let [ex, ey] = sum.xs;
    b.named(ex, EX);
    b.named(ey, EY);
    let e = b.named(hypotenuse(&b, ex, ey), E);
    // Each part is one switch, however many times it is used.
    b.join(r2, r1);
    b.join(e, r1);
    b.join(e2, e1);
    b.join(w2, w1);
    let [x1, _] = a1.xs;
    for n in a2.xs {
        b.join(n, x1);
    }
    let test = b.constant_as(TEST.to::<Coulomb>().value(), QT);
    b.named(push_on(&b, test, e), FT);
    b.root(e);
    b.finish()
}

/// The field by the law at the probe moved `across`, from the other sliders alone: Coulomb's
/// field of each charge, along the line from it to the probe, the two added as arrows.
fn law_field(values: &[f64], across: Q<Centimetre>) -> QV<VoltPerMetre, 2> {
    let probe = QV::<Metre, 2>::of([across.to(), UP.read(values).to()]);
    let d = APART.to::<Metre>();
    [(CHARGE_1, -d), (CHARGE_2, d)]
        .into_iter()
        .map(|(charge, at)| {
            let r = probe - QV::of([at, Q::new(0.)]);
            let dist = r.norm();
            let q = charge.read(values).to::<Coulomb>();
            let e: Q<VoltPerMetre> = (crate::phys::constants::COULOMB * q / (dist * dist)).to();
            QV::along(e, r.direction())
        })
        .sum()
}

/// The way an arrow in the plane points, from across.
fn way(e: QV<VoltPerMetre, 2>) -> Q<Degree> {
    Q::<Radian>::from_si(e.angle()).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = law_field(&run.params, ACROSS.read(&run.params));
    let measured = QV::of([run.q(EX), run.q(EY)]);
    vec![
        Row::new("field at the probe", run.q(E).to::<VoltPerMetre>())
            .against(law.norm())
            .row(),
        Row::new("its direction, from across", way(measured))
            .against(way(law))
            .row(),
        Row::new("from the left charge", run.q(E1).to::<VoltPerMetre>()).row(),
        Row::new("from the right charge", run.q(E2).to::<VoltPerMetre>()).row(),
        Row::new("push on 1 nC there", run.q(FT).to::<Millinewton>()).row(),
    ]
}

/// Stage units a metre, and where the middle between the charges is.
const SCALE: f32 = 10.;
const MIDDLE: [f32; 2] = [0.8, 0.62];

fn stage_at(x: f64, y: f64) -> [f32; 2] {
    [MIDDLE[0] + x as f32 * SCALE, MIDDLE[1] - y as f32 * SCALE]
}

/// The two charges and the probe on the stage.
fn geometry(run: &Run) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let d = APART.to::<Metre>().value();
    let (x, y) = (
        ACROSS.read(&run.params).to::<Metre>().value(),
        UP.read(&run.params).to::<Metre>().value(),
    );
    (stage_at(-d, 0.), stage_at(d, 0.), stage_at(x, y))
}

fn draw(run: &Run, stage: &mut Stage) {
    let (a, b, p) = geometry(run);
    let (q1, q2) = (run.q(Q1N).value(), run.q(Q2N).value());
    let charges: Vec<([f32; 2], f64)> = [(a, q1), (b, q2)]
        .into_iter()
        .filter(|(_, q)| q.abs() > 1e-9)
        .collect();
    if !charges.is_empty() {
        kit::FieldLines {
            charges,
            per: 12,
            color: ink::mix(ink::VIOLET, ink::COOL, 0.4),
            arrows: false,
        }
        .draw(stage);
    }
    for (at, charge) in [(a, run.q(Q1N)), (b, run.q(Q2N))] {
        let q = charge.value();
        let c = if q >= 0. { ink::HOT } else { ink::COOL };
        kit::ball(stage, at, 0.03, c, 0.2 + (q.abs() / 40.) as f32);
        if q != 0. {
            kit::sign(stage, at, 0.022, q > 0., ink::INK);
        }
        kit::readout(
            stage,
            [at[0], at[1] + 0.07],
            super::quantity_text(charge),
            c,
        );
    }
    // At the probe: each charge's field and their sum, as the form has them, to one scale
    // (the longest drawn 0.2 across); y up in the form is up on the stage.
    let e1 = [
        run.q(E1).value() * f64::from(p[0] - a[0]),
        -run.q(E1).value() * f64::from(p[1] - a[1]),
    ];
    let e2 = [
        run.q(E2).value() * f64::from(p[0] - b[0]),
        -run.q(E2).value() * f64::from(p[1] - b[1]),
    ];
    let unit = |v: [f64; 2], d: [f32; 2]| {
        let r = f64::from(d[0].hypot(d[1])).max(1e-9);
        [v[0] / r, v[1] / r]
    };
    let e1 = unit(e1, [p[0] - a[0], p[1] - a[1]]);
    let e2 = unit(e2, [p[0] - b[0], p[1] - b[1]]);
    let sum = [run.q(EX).value(), run.q(EY).value()];
    let top = [e1, e2, sum]
        .iter()
        .map(|v| v[0].hypot(v[1]))
        .fold(1e-12, f64::max);
    let tip = |v: [f64; 2]| {
        [
            p[0] + (v[0] / top * 0.2) as f32,
            p[1] - (v[1] / top * 0.2) as f32,
        ]
    };
    for (v, c) in [(e1, ink::HOT), (e2, ink::COOL)] {
        if v[0].hypot(v[1]) > 0. {
            stage.arrow(p, tip(v), kit::pen::FINE, c, 0.6, 0.2);
        }
    }
    if sum[0].hypot(sum[1]) > 0. {
        stage.arrow(p, tip(sum), kit::pen::LINE, ink::GOLD, 0.95, 0.5);
    }
    stage.ring(p, 0.014, kit::pen::FINE, ink::INK, 0.9, 0.);
    kit::readout(
        stage,
        [p[0], p[1] - 0.05],
        super::quantity_text(run.q(E)),
        ink::GOLD,
    );
    kit::note(
        stage,
        "at the probe: each charge's field (thin) and their sum (gold)",
    );
}

fn plot(run: &Run) -> Plot {
    // The field along the probe's line across, by the law, and the probe's point.
    let field = |x: Q<Centimetre>| law_field(&run.params, x).norm();
    let top = (-6..=6)
        .map(|c| field(CM * f64::from(c)).value())
        .fold(1., f64::max);
    Graph::<Centimetre, VoltPerMetre>::new(
        Axis::new("probe across", -6., 6.),
        Axis::new("field", 0., top * 1.1),
    )
    .law(field)
    .measured(
        "the probe",
        Trace::Dots,
        [(run.q(X), run.q(E).to())],
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work: each charge's field by its charge, the sum at the probe.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b, p) = geometry(run);
    algebra::places(
        run,
        &[
            Q1.at([a[0], a[1] + 0.12]),
            Q2.at([b[0], b[1] + 0.12]),
            R1.at([(a[0] + p[0]) / 2., (a[1] + p[1]) / 2.]),
            R2.at([(b[0] + p[0]) / 2., (b[1] + p[1]) / 2.]),
            E1.at([p[0] - 0.06, p[1] - 0.03]),
            E2.at([p[0] + 0.06, p[1] - 0.03]),
            EX.at([p[0] + 0.05, p[1] + 0.04]),
            EY.at([p[0] - 0.05, p[1] + 0.04]),
            E.at([p[0], p[1] - 0.05]),
            FT.at([p[0], p[1] + 0.09]),
        ],
    )
}

pub static ELECTRIC_FIELD_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(electric_field_form, rows, draw, plot, places)
};

pub const ELECTRIC_FIELD: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: ELECTRIC_FIELD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("electric-field", "4C", |_| {
        Box::new(Algebra::new(&ELECTRIC_FIELD_SPEC, ELECTRIC_FIELD_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_field_is_coulombs_from_each_charge_added_as_arrows() {
        let mut m = Algebra::new(&ELECTRIC_FIELD_SPEC, ELECTRIC_FIELD_PARAMS);
        for (q1, q2, x, y) in [(10., -10., 1., 2.), (20., 5., -4., 3.), (-7., 0., 6., 1.)] {
            m.set(&[q1, q2, x, y]);
            m.step(crate::dt!(1. / 60.));
            // Closed form: k q / r² from each, along its own line, added by components.
            let k = 8.987_551_786_2e9;
            let mut want = [0f64; 2];
            for (q, at) in [(q1 * 1e-9, -0.03), (q2 * 1e-9, 0.03)] {
                let (dx, dy) = (x / 100. - at, y / 100.);
                let r = dx.hypot(dy);
                want[0] += k * q / (r * r) * dx / r;
                want[1] += k * q / (r * r) * dy / r;
            }
            let e = m.run.q(E).value();
            assert!((e / want[0].hypot(want[1]) - 1.).abs() < 1e-9, "{e}");
            assert!((m.run.q(EX).value() - want[0]).abs() < 1e-6 * e);
            assert!((m.run.q(EY).value() - want[1]).abs() < 1e-6 * e);
        }
        // Midway above two equal and opposite charges the field points straight across,
        // from the positive toward the negative.
        m.set(&[10., -10., 0., 2.]);
        m.step(crate::dt!(1. / 60.));
        assert!(m.run.q(EX).value() > 0. && m.run.q(EY).value().abs() < 1e-6);
        // Without Coulomb's field, or without the arrows added, the sum misses.
        for part in [1, 4] {
            let mut m = Algebra::new(&ELECTRIC_FIELD_SPEC, ELECTRIC_FIELD_PARAMS);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let law = law_field(&m.run.params, ACROSS.read(&m.run.params));
            let law = law.norm().value();
            assert!((m.run.q(E).value() / law - 1.).abs() > 0.1, "{part}");
        }
    }
}
