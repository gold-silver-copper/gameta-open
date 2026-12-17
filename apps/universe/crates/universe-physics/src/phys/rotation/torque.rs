//! A door seen from above, pushed at a place along it, made of its formulas: the push's parts
//! along the door and across it, Fx = F·cos φ and Fy = F·sin φ, and the turning it gives about
//! the hinge, the cross product τ = x·Fy − y·Fx of the place r⃗ = (x, y) and the push (the
//! place along the door, y = 0).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{cross, cross_in_plane, toward};
use crate::math::trigonometry::sin;
use crate::phys::dynamics::net_force;
use crate::phys::kinematics::displacement;
use crate::phys::letters::{F, FX, FY, TAU};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const FORCE: Slider<Newton> = Slider::new(0, Range::new("push", 5., 60., 30.));
const ARM: Slider<Metre> = Slider::new(
    1,
    Range::new("pushed this far from the hinge", 0.1, 0.9, 0.7),
);
const ANGLE: Slider<Degree> = Slider::new(
    2,
    Range::new("push's angle to the door", 0., 180., 60.).sym("φ"),
);

pub const TORQUE_PARAMS: &[Param] = &[FORCE.param, ARM.param, ANGLE.param];

/// The letters of the form, each with the unit it is read in.
const RX: Letter<Metre> = Letter::new("r");
const PHI_DEG: Letter<Degree> = Letter::new("φ in °");
const PHI: Letter<Radian> = Letter::new("φ");

/// The door's width, m, and where it lies on the stage: its hinge, and the stage units a metre.
const DOOR: f64 = 1.;
const HINGE: [f32; 2] = [0.3, 0.62];
const SCALE: f32 = 0.95;

/// The turning a push `f` gives about a point, pushing at the place `r` from it: the cross
/// product r × F, by its own law.
fn r_cross_f<'b, T: Unit>(
    b: &'b Build<T>,
    r: Vector<'b, <Metre as Unit>::D, 3>,
    f: Vector<'b, <Newton as Unit>::D, 3>,
) -> Vector<'b, <NewtonMetre as Unit>::D, 3> {
    cross(b, r, f)
}

/// Torque's own law, as a part of another lens's form: the turning r × F a push `f` gives
/// about a point, pushing at the place `r` from it, marked there as this lens on its part
/// about the third axis (its components taken away together).
pub fn torque_of<'b, T: Unit>(
    b: &'b Build<T>,
    r: Vector<'b, <Metre as Unit>::D, 3>,
    f: Vector<'b, <Newton as Unit>::D, 3>,
) -> Vector<'b, <NewtonMetre as Unit>::D, 3> {
    b.entry("torque", || {
        let t = r_cross_f(b, r, f);
        let [x, y, z] = t.xs;
        b.mark(z, "the turning, r × F", 0., Some("torque"));
        for o in [x, y] {
            b.join(o, z);
            b.hush(o);
        }
        t
    })
}

/// Torque's own law in a plane, as a part of another lens's form: the turning a push `f`
/// gives about a point, pushing at the place `r` from it, both in the x-y plane, about the
/// third axis alone (r × F of two arrows in a plane is along it), marked there as this lens.
pub fn torque_in_plane<'b, T: Unit>(
    b: &'b Build<T>,
    r: Vector<'b, <Metre as Unit>::D, 2>,
    f: Vector<'b, <Newton as Unit>::D, 2>,
) -> N<'b, <NewtonMetre as Unit>::D> {
    b.part("torque", "the turning, r × F", 0., || {
        cross_in_plane(b, r, f)
    })
}

/// [`torque_of`] and [`torque_in_plane`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let z = b.zero();
    let r = Vector::new(&b, [b.constant::<Metre>(0.5, "x"), z, z]);
    let n = b.zero();
    torque_of(
        &b,
        r,
        Vector::new(&b, [n, b.constant::<Newton>(2., "F"), n]),
    );
    let flat = |x: f64, y: f64| {
        Vector::new(
            &b,
            [b.constant::<Metre>(x, "x"), b.constant::<Metre>(y, "y")],
        )
    };
    let push = Vector::new(&b, [n, b.constant::<Newton>(2., "F")]);
    torque_in_plane(&b, flat(0.5, 0.), push);
    b.finish()
}

/// The push an arrow of size F at φ to the door (Fx along it, Fy across), by the vector's own
/// law, the force the door feels by force's; the place pushed, r along the door from the
/// hinge, by position's; τ = x·Fy − y·Fx of r⃗ = (r, 0) and the push, the cross product's in
/// the plane. The root is τ.
pub fn torque_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(FORCE, F);
    let x = b.slider(ARM, RX);
    let deg = b.slider(ANGLE, PHI_DEG);
    let phi = b.named(
        b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]),
        PHI,
    );
    let [fx, fy] = net_force(&b, toward(&b, f, phi), &[]).xs;
    let fx = b.named(fx, FX);
    let fy = b.named(fy, FY);
    let hinge = Vector::new(&b, [b.zero()]);
    let [along] = displacement(&b, hinge, Vector::new(&b, [x])).xs;
    let r = Vector::new(&b, [along, b.zero()]);
    let tau = b.named(cross_in_plane(&b, r, Vector::new(&b, [fx, fy])), TAU);
    b.root(tau);
    b.finish()
}

/// The law apart: |τ| = r F sin φ.
fn law(r: Q<Metre>, f: Q<Newton>, phi: Q<Degree>) -> Q<NewtonMetre> {
    (r * f).to::<NewtonMetre>() * phi.sin()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (r, f, phi) = (run.q(RX), run.q(F), run.q(PHI_DEG));
    let tau = run.q(TAU);
    // The lever arm: how far the push's line passes from the hinge, |τ| / F.
    let arm: Q<Metre> = (tau.abs() / f.max(Q::new(1e-9))).to();
    vec![
        Row::new("turning about the hinge", tau)
            .against(law(r, f, phi))
            .row(),
        // F sin φ by the sine's own law, against the push's part across.
        Row::new("push across the door, F sin φ", f * sin(run.q(PHI).value()))
            .against(run.q(FY))
            .row(),
        // F cos φ, worked apart, against the push's part along (it turns nothing about the hinge).
        Row::new("push along the door", run.q(FX))
            .against(f * phi.cos())
            .row(),
        // |τ|/F is r sin φ by the cross product itself: shown, not scored.
        Row::new("lever arm", arm).row(),
    ]
}

/// A place along the door (x, y in metres from the hinge) on the stage.
fn at(p: [f64; 2]) -> [f32; 2] {
    [
        HINGE[0] + SCALE * p[0] as f32,
        HINGE[1] - SCALE * p[1] as f32,
    ]
}

/// Where the push is applied, its direction on the stage, and its drawn length.
fn push(run: &Run) -> ([f32; 2], [f32; 2], f32) {
    let r = run.q(RX).value();
    let phi = run.q(PHI).value();
    let base = at([r, 0.]);
    let len = 0.3 * (run.q(F) / FORCE.max()).to::<Pure>().value() as f32;
    (base, [phi.cos() as f32, -(phi.sin() as f32)], len)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (base, dir, len) = push(run);
    let tip = [base[0] + dir[0] * len, base[1] + dir[1] * len];
    algebra::places(
        run,
        &[
            F.at(tip),
            RX.at([(HINGE[0] + base[0]) / 2., HINGE[1] + 0.04]),
            PHI_DEG.at([base[0] + 0.06, base[1] - 0.02]),
            PHI.at([base[0] + 0.08, base[1] - 0.05]),
            FX.at([base[0] + dir[0] * len, base[1] + 0.05]),
            FY.at([base[0] - 0.03, base[1] + dir[1] * len]),
            TAU.at([HINGE[0], HINGE[1] - 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The wall and the door from above, its hinge a pin; the push where it is applied, as long
    // as it is strong, with its parts along and across the door; the lever arm from the hinge
    // to the push's line, dashed; round the hinge, an arc as long as the turning, its arrow the
    // way the model's τ turns (anticlockwise for τ > 0).
    kit::support(stage, [0.08, HINGE[1]], [HINGE[0] - 0.01, HINGE[1]], 1.);
    kit::block(
        stage,
        [HINGE[0], HINGE[1] - 0.012],
        [at([DOOR, 0.])[0], HINGE[1] + 0.012],
        ink::GOLD,
        0.,
    );
    stage.disc(HINGE, 0.014, ink::INK, 1., 0.);
    for k in 1..10 {
        let p = at([0.1 * f64::from(k), 0.]);
        stage.line(
            [p[0], p[1] + 0.012],
            [p[0], p[1] + 0.022],
            kit::pen::HAIR,
            ink::MUTED,
            0.8,
            0.,
        );
    }
    let (base, dir, len) = push(run);
    let tip = [base[0] + dir[0] * len, base[1] + dir[1] * len];
    // The push arrives at the door: drawn coming in to the place it acts on.
    let from = [base[0] - dir[0] * len, base[1] - dir[1] * len];
    stage.arrow(from, base, kit::pen::BOLD, ink::HOT, 1., 0.6);
    let fx = (run.q(FX) / FORCE.max()).to::<Pure>().value() as f32 * 0.3;
    let fy = (run.q(FY) / FORCE.max()).to::<Pure>().value() as f32 * 0.3;
    if fx.abs() > 1e-3 {
        stage.arrow(
            [base[0] - fx, base[1]],
            base,
            kit::pen::LINE,
            ink::MUTED,
            0.8,
            0.2,
        );
    }
    if fy.abs() > 1e-3 {
        stage.arrow(
            [base[0], base[1] + fy],
            base,
            kit::pen::LINE,
            ink::COOL,
            0.9,
            0.3,
        );
    }
    // The push's line through the door, out to the foot of the lever arm from the hinge.
    let d = [f64::from(dir[0]), f64::from(dir[1])];
    let rel = [f64::from(HINGE[0] - base[0]), f64::from(HINGE[1] - base[1])];
    let along = rel[0] * d[0] + rel[1] * d[1];
    let foot = [
        base[0] + (d[0] * along) as f32,
        base[1] + (d[1] * along) as f32,
    ];
    stage.line(foot, tip, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    stage.line(foot, from, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    kit::dashed(stage, HINGE, foot, 10, kit::pen::FINE, ink::VIOLET, 0.9);
    // The turning: an arc round the hinge as long as τ against the most there can be.
    let tau = run.q(TAU).value();
    let most = (FORCE.max() * ARM.max()).to::<NewtonMetre>().value();
    let sweep = 1.5 * std::f64::consts::PI * tau / most;
    kit::turning(stage, HINGE, 0.08, 0.3, sweep, ink::WARM);
    stage.tag(
        [HINGE[0] - 0.04, HINGE[1] - 0.05],
        format!("τ = {} N·m", crate::short(tau)),
        ink::WARM,
        Anchor::End,
    );
    stage.tag(
        [0.1, 0.97],
        "red: the push; blue: its part across the door; violet: the lever arm",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let (r, f) = (run.q(RX), run.q(F));
    let most = (FORCE.max() * ARM.max()).to::<NewtonMetre>().value();
    Graph::<Degree, NewtonMetre>::new(
        Axis::new("push's angle to the door", 0., 180.),
        Axis::new("turning", 0., most * 1.05),
    )
    .law(|phi| law(r, f, phi))
    .now((run.q(PHI_DEG), run.q(TAU)), ink::WARM)
    .done()
}

/// A turning as this lens makes it: a push `f` at `r` from the pivot, at `angle` to the arm,
/// its τ = r × F. A lens that turns by pushes holds these.
pub fn torque_at(f: Q<Newton>, r: Q<Metre>, angle: Q<Degree>) -> Algebra {
    let mut a = Algebra::new(&TORQUE_SPEC, TORQUE_PARAMS);
    push_at(&mut a, f, r, angle);
    a
}

/// Set a held turning to a push `f` at `r`, at `angle` to the arm.
pub fn push_at(a: &mut Algebra, f: Q<Newton>, r: Q<Metre>, angle: Q<Degree>) {
    crate::Model::set(a, &[f.value(), r.value(), angle.value()]);
}

/// The turning a held torque gives: its τ.
pub fn turning(a: &Algebra) -> Q<NewtonMetre> {
    a.run.q(TAU)
}

pub static TORQUE_SPEC: Spec = Spec::new(torque_form, rows, draw, plot, places);

pub const TORQUE: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("torque"),
    params: TORQUE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("torque", "4A", |_| {
        Box::new(Algebra::new(&TORQUE_SPEC, TORQUE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn door(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&TORQUE_SPEC, TORQUE_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        m.step(crate::dt!(1. / 60.));
        m
    }

    #[test]
    fn the_turning_is_r_f_sin_phi_and_widest_square_on() {
        for (f, r, deg) in [
            (30., 0.7, 60.),
            (60., 0.9, 90.),
            (5., 0.1, 150.),
            (40., 0.5, 0.),
        ] {
            let m = door(&[f, r, deg], None);
            // Computed apart: τ = r F sin φ; the lever arm r sin φ.
            let rad = f64::to_radians(deg);
            let tau = r * f * rad.sin();
            assert!((m.run.q(TAU).value() - tau).abs() < 1e-9, "{deg}: {tau}");
            let arm = m
                .observables()
                .into_iter()
                .find(|o| o.name() == "lever arm");
            assert!(arm.is_some_and(|o| (o.value() - r * rad.sin()).abs() < 1e-9));
        }
        let square = door(&[30., 0.7, 90.], None).run.q(TAU).value();
        let slant = door(&[30., 0.7, 30.], None).run.q(TAU).value();
        assert!((slant / square - 0.5).abs() < 1e-9);
    }

    #[test]
    fn taking_away_the_push_its_place_or_the_cross_product_leaves_no_turning() {
        for i in 0..4 {
            let m = door(&[30., 0.7, 60.], Some(i));
            let row = m.observables().into_iter().next();
            assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.5), "{i}");
        }
    }
}
