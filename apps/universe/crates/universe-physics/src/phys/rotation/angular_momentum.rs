//! A puck on a smooth table tied by an elastic cord to a pin, made of its formulas: the cord's
//! pull −k·r⃗, turned by a tilt ψ off the pin's line; the puck's speed and place moved on by
//! integrals; its angular momentum about the pin, the cross product L = m(x·vy − y·vx), and
//! the pull's turning τ = x·Fy − y·Fx. Pulled straight at the pin, L stays what it was; tilted,
//! L changes by the turning's integral ∫τ dt.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{cross_in_plane, toward};
use crate::math::trigonometry::{angle_to, hypotenuse};
use crate::phys::dynamics::accel;
use crate::phys::energy::momentum_of;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{AX, AY, FX, FY, K, M, TAU, TH, V0, VX, VY, X, Y};
use crate::phys::rotation::{spun_up, torque_in_plane};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("puck's mass", 0.1, 2., 0.5));
const STIFFNESS: Slider<NewtonPerMetre> =
    Slider::new(1, Range::new("cord's stiffness", 0.5, 20., 4.));
const SPEED: Slider<MetrePerSecond> =
    Slider::new(2, Range::new("speed at the start", 0.1, 2., 0.6));
const TILT: Slider<Degree> = Slider::new(3, Range::new("pull's tilt", -30., 30., 10.).sym("ψ"));

pub const ANGULAR_MOMENTUM_PARAMS: &[Param] =
    &[MASS.param, STIFFNESS.param, SPEED.param, TILT.param];

/// The letters of the form, each with the unit it is read in.
const PSI_DEG: Letter<Degree> = Letter::new("ψ in °");
const PSI: Letter<Radian> = Letter::new("ψ");
const R0: Letter<Metre> = Letter::new("r₀");
const L: Letter<KilogramSquareMetrePerSecond> = Letter::new("l");
const RR: Letter<Metre> = Letter::new("r");
const L0: Letter<KilogramSquareMetrePerSecond> = Letter::new("m·r₀·v₀");
const J: Letter<KilogramSquareMetrePerSecond> = Letter::new("L₀ + ∫τ dt");
const IW: Letter<KilogramSquareMetrePerSecond> = Letter::new("I·ω");

/// Where the puck starts from the pin, m; how long a run lasts, s.
const START: f64 = 0.5;
const RUN: f64 = 12.;

/// The angular momentum of a body at the place `r` with the momentum `p`, both in the x-y
/// plane: r × p about the third axis, by the cross product's own law in a plane.
fn r_cross_p<'b, T: Unit>(
    b: &'b Build<T>,
    r: Vector<'b, <Metre as Unit>::D, 2>,
    p: Vector<'b, <KilogramMetrePerSecond as Unit>::D, 2>,
) -> N<'b, <KilogramSquareMetrePerSecond as Unit>::D> {
    cross_in_plane(b, r, p)
}

/// Angular momentum's own law, as a part of another lens's form: r × p of a body at the place
/// `r` with the momentum `p`, both in the x-y plane, about the third axis, marked there as this
/// lens.
pub fn angular_momentum_of<'b, T: Unit>(
    b: &'b Build<T>,
    r: Vector<'b, <Metre as Unit>::D, 2>,
    p: Vector<'b, <KilogramMetrePerSecond as Unit>::D, 2>,
) -> N<'b, <KilogramSquareMetrePerSecond as Unit>::D> {
    b.part(
        "angular-momentum",
        "the angular momentum, r × p",
        0.,
        || r_cross_p(b, r, p),
    )
}

/// The angular momentum of a body of moment of inertia `i` turning at `w`: I·ω.
fn i_omega<'b, T: Unit>(
    b: &'b Build<T>,
    i: N<'b, <KilogramSquareMetre as Unit>::D>,
    w: N<'b, <RadianPerSecond as Unit>::D>,
) -> N<'b, <KilogramSquareMetrePerSecond as Unit>::D> {
    b.mul(i, w)
}

/// Angular momentum's own law for a turning body, as a part of another lens's form: I·ω of a
/// body of moment of inertia `i` turning at `w`, marked there as this lens.
pub fn spin_of<'b, T: Unit>(
    b: &'b Build<T>,
    i: N<'b, <KilogramSquareMetre as Unit>::D>,
    w: N<'b, <RadianPerSecond as Unit>::D>,
) -> N<'b, <KilogramSquareMetrePerSecond as Unit>::D> {
    b.part(
        "angular-momentum",
        "the angular momentum, I·ω",
        0.,
        || i_omega(b, i, w),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("angular-momentum");

/// Angular momentum's own law, as a law called: r × p.
pub fn angular_momentum(
    r: QV<Metre, 3>,
    p: QV<KilogramMetrePerSecond, 3>,
) -> QV<KilogramSquareMetrePerSecond, 3> {
    LAW.gives(r.cross(p).to())
}

/// [`angular_momentum_of`] and [`spin_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let r = Vector::new(&b, [b.constant::<Metre>(0.5, "x"), b.zero()]);
    let p = Vector::new(
        &b,
        [b.zero(), b.constant::<KilogramMetrePerSecond>(1., "p")],
    );
    angular_momentum_of(&b, r, p);
    let i = b.constant::<KilogramSquareMetre>(0.5, "I");
    spin_of(&b, i, b.constant::<RadianPerSecond>(2., "ω"));
    b.finish()
}

/// The cord's pull −k·r turned by ψ: the arrow of length k·r (r by Pythagoras's own law) at
/// the angle θ + ψ of (x, y) (by the inverse tangent's and the vector's), turned back;
/// a = F/m by the second law's; vx = ∫ax dt, vy = ∫ay dt from v₀, x = ∫vx dt from r₀,
/// y = ∫vy dt; p = m·v by momentum's, L = r × p by the cross product's, τ = r × F by
/// torque's, and L built from m·r₀·v₀ by the turning, L′ = τ, by the second law for turning's.
/// The root is L.
pub fn angular_momentum_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let k = b.slider(STIFFNESS, K);
    let v0 = b.slider(SPEED, V0);
    let deg = b.slider(TILT, PSI_DEG);
    let psi = b.named(
        b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]),
        PSI,
    );
    let r0 = b.constant_as(START, R0);
    let x = b.named(b.integral::<Metre>(Some(r0)), X);
    let y = b.integral_as(Y);
    let vx = b.integral_as(VX);
    let vy = b.named(b.integral::<MetrePerSecond>(Some(v0)), VY);
    let r = b.named(hypotenuse(&b, x, y), RR);
    let th = b.named(angle_to(&b, y, x), TH);
    b.hush(th);
    let [fx, fy] = toward(&b, b.mul(k, r), th + psi).xs;
    let fx = b.named(-fx, FX);
    let fy = b.named(-fy, FY);
    // The arrow's card stands for its components turned back.
    b.hush(fx);
    b.hush(fy);
    let ax = b.named(accel(&b, fx, m), AX);
    let ay = b.named(accel(&b, fy, m), AY);
    b.join(ay, ax);
    b.feed(vx, ax);
    b.feed(vy, ay);
    b.feed(x, vx);
    b.feed(y, vy);
    let place = Vector::new(&b, [x, y]);
    let p = momentum_of(&b, m, Vector::new(&b, [vx, vy]));
    let l = b.named(r_cross_p(&b, place, p), L);
    // The same as a turning body's: I = m·r² turning about the pin at ω = (x·vy − y·vx)/r².
    let r2 = b.mul(r, r);
    let turning = (b.mul(x, vy) - b.mul(y, vx)) / r2;
    b.named(i_omega(&b, b.mul(m, r2), turning), IW);
    let tau = b.named(torque_in_plane(&b, place, Vector::new(&b, [fx, fy])), TAU);
    let l0 = b.named(b.mul3(m, r0, v0), L0);
    b.hush(l0);
    let (_, built) = spun_up(&b, Some(l0), tau);
    b.named(built, J);
    b.root(l);
    b.finish()
}

/// The angular momentum given at the start, apart: m·r₀·v₀.
fn given(run: &Run) -> Q<KilogramSquareMetrePerSecond> {
    (run.q(M) * Q::<Metre>::new(START) * run.q(V0)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let l0 = given(run);
    let r: Q<Metre> = {
        let (x, y) = (run.q(X), run.q(Y));
        (x * x + y * y).sqrt().to()
    };
    vec![
        // r × p, against what the turning has built.
        Row::new("angular momentum, r × p", run.q(L))
            .against(run.q(J))
            .row(),
        // The second law for turning: from L₀, L changes by the turning added up.
        Row::new("L built by the turning, L₀ + ∫τ dt", run.q(J))
            .against(run.q(L))
            .row(),
        Row::new("angular momentum at the start", l0).row(),
        Row::new("as a turning body, I·ω", run.q(IW))
            .against(run.q(L))
            .row(),
        // The tilted pull's turning about the pin, −k·r²·sin ψ, worked apart.
        Row::new("turning", run.q(TAU))
            .against((-(run.q(K) * r * r) * run.q(PSI_DEG).sin()).to())
            .row(),
        Row::new("from the pin", r).row(),
        Row::new("time", t).row(),
    ]
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The pin on the stage and stage units a metre.
const PIN: [f32; 2] = [0.5, 0.5];
const SCALE: f32 = 0.55;

fn at(x: f64, y: f64) -> [f32; 2] {
    [PIN[0] + SCALE * x as f32, PIN[1] - SCALE * y as f32]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = at(run.q(X).value(), run.q(Y).value());
    algebra::places(
        run,
        &[
            M.at(p),
            K.at([(PIN[0] + p[0]) / 2., (PIN[1] + p[1]) / 2.]),
            R0.at(at(START, -0.05)),
            V0.at(at(START + 0.08, 0.1)),
            PSI_DEG.at([PIN[0] - 0.05, PIN[1] + 0.04]),
            PSI.at([PIN[0] - 0.05, PIN[1] + 0.08]),
            X.at([p[0], PIN[1] + 0.04]),
            Y.at([p[0] + 0.04, (p[1] + PIN[1]) / 2.]),
            VX.at([p[0] + 0.05, p[1] - 0.03]),
            VY.at([p[0] + 0.05, p[1] - 0.07]),
            FX.at([p[0] - 0.05, p[1] + 0.03]),
            FY.at([p[0] - 0.05, p[1] + 0.07]),
            AX.at([p[0] - 0.09, p[1] + 0.03]),
            AY.at([p[0] - 0.09, p[1] + 0.07]),
            L.at([PIN[0] + 0.04, PIN[1] - 0.04]),
            TAU.at([PIN[0] - 0.04, PIN[1] - 0.04]),
            J.at([PIN[0] - 0.08, PIN[1] - 0.08]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // From above: the pin, the cord to the puck, the puck's path so far, its velocity and the
    // cord's pull at the model's values; round the pin an arc as long as the model's L against
    // what it was given, its arrow the way L turns (anticlockwise for L > 0).
    let (xs, ys) = (
        run.form.named(X.name).map(|i| run.history(i)),
        run.form.named(Y.name).map(|i| run.history(i)),
    );
    if let (Some(xs), Some(ys)) = (xs, ys) {
        let path: Vec<[f32; 2]> = xs
            .iter()
            .zip(ys.iter())
            .map(|(a, b)| at(a[1], b[1]))
            .collect();
        kit::glow_path(stage, &path, 0.002, ink::GOLD, 0.6);
    }
    let p = at(run.q(X).value(), run.q(Y).value());
    stage.line(PIN, p, kit::pen::FINE, ink::MUTED, 0.9, 0.);
    stage.disc(PIN, 0.01, ink::INK, 1., 0.);
    let (vx, vy) = (run.q(VX).value() as f32, run.q(VY).value() as f32);
    kit::push(stage, p, [0.12 * vx, -0.12 * vy], ink::COOL);
    let (fx, fy) = (run.q(FX).value() as f32, run.q(FY).value() as f32);
    let f = 0.06 / (STIFFNESS.max().value() * START) as f32;
    kit::push(stage, p, [fx * f * 3., -fy * f * 3.], ink::HOT);
    kit::ball(stage, p, 0.018, ink::WARM, 0.3);
    let l0 = given(run).value().max(1e-12);
    let sweep = 1.2 * std::f64::consts::PI * (run.q(L).value() / l0).clamp(-2., 2.);
    kit::turning(stage, PIN, 0.05, 0., sweep, ink::VIOLET);
    stage.tag(
        [PIN[0], PIN[1] + 0.42],
        "blue: the velocity; red: the cord's pull; violet: L about the pin",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let l0 = given(run);
    let top = l0.value() * 3.;
    Graph::<Second, KilogramSquareMetrePerSecond>::new(
        Axis::new("time", 0., RUN),
        Axis::new("angular momentum", -top, top),
    )
    .level("given at the start", l0)
    .measured("stepped", Trace::Line, kept(run, L), ink::VIOLET)
    .done()
}

pub static ANGULAR_MOMENTUM_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(angular_momentum_form, rows, draw, plot, places)
};

pub const ANGULAR_MOMENTUM: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("angular-momentum"),
    params: ANGULAR_MOMENTUM_PARAMS,
    // Judged 8 s into a 12 s run, while the puck swings wide of the pin.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(8.)],
    poke: Some("Start again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("angular-momentum", "4A", |_| {
        Box::new(Algebra::new(
            &ANGULAR_MOMENTUM_SPEC,
            ANGULAR_MOMENTUM_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ANGULAR_MOMENTUM_SPEC, ANGULAR_MOMENTUM_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn pulled_at_the_pin_the_angular_momentum_stays_m_r0_v0() {
        for (mass, k, v0) in [(0.5, 4., 0.6), (2., 20., 2.), (0.1, 0.5, 0.1)] {
            let m = spun(&[mass, k, v0, 0.], None, 300);
            // Apart: L = m·r₀·v₀, r₀ = 0.5 m; and with a linear pull the path is an ellipse
            // about the pin, x = r₀ cos ωt, y = (v₀/ω) sin ωt, ω = √(k/m).
            let l0 = mass * 0.5 * v0;
            assert!((m.run.q(L).value() / l0 - 1.).abs() < 1e-6, "{l0}");
            let (t, w) = (m.run.t(), (k / mass).sqrt());
            assert!((m.run.q(X).value() - 0.5 * (w * t).cos()).abs() < 1e-3);
            assert!((m.run.q(Y).value() - v0 / w * (w * t).sin()).abs() < 1e-3);
            assert!((m.run.q(J).value() - l0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_tilted_pull_turns_it_and_l_changes_by_the_turning_added_up() {
        let m = spun(&[0.5, 4., 0.6, 20.], None, 240);
        let l = m.run.q(L).value();
        let l0 = 0.5 * 0.5 * 0.6;
        // τ = −k r² sin ψ < 0 for ψ > 0: L falls, and falls by ∫τ dt.
        assert!(l < l0);
        assert!((l - m.run.q(J).value()).abs() < 1e-4 * l0);
    }

    #[test]
    fn taking_away_the_cross_product_breaks_the_row() {
        let form = angular_momentum_form();
        let k = crate::phys::kinematics::measure::switch_of(&form, "cross-product");
        let m = spun(&[0.5, 4., 0.6, 0.], k, 240);
        assert!(
            row(&m, "L built by the turning, L₀ + ∫τ dt")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.2)
        );
    }
}
