//! A gyroscope, a spinning wheel on a level axle resting on a post at one end, made of its
//! formulas: its spin's angular momentum L⃗ along the axle; the weight m·g at the wheel, d out
//! along the axle, turns it with τ⃗ = r⃗ × F⃗, level and across the axle; stepped, dL⃗/dt = τ⃗
//! swings L⃗ round without changing its size, so the axle turns about the post at
//! Ω = m·g·d/L instead of falling.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::cross_with_upright;
use crate::math::trigonometry::hypotenuse;
use crate::phys::kinematics::measure::{angle_of, kept, time};
use crate::phys::letters::{G, HALF, I, M};
use crate::phys::rotation::{inertia_of, spin_of};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const SPIN: Slider<RadianPerSecond> = Slider::new(0, Range::new("wheel's spin", 100., 600., 300.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("wheel's mass", 0.2, 2., 0.5));
const REACH: Slider<Centimetre> = Slider::new(
    2,
    Range::new("wheel out from the post", 5., 20., 10.).sym("d"),
);

pub const PRECESSION_PARAMS: &[Param] = &[SPIN.param, MASS.param, REACH.param];

/// The letters of the form, each with the unit it is read in.
const WS: Letter<RadianPerSecond> = Letter::new("ω_s");
const D_CM: Letter<Centimetre> = Letter::new("d in cm");
const D: Letter<Metre> = Letter::new("d");
const RADIUS: Letter<Metre> = Letter::new("R");
const L0: Letter<KilogramSquareMetrePerSecond> = Letter::new("I·ω_s");
const LX: Letter<KilogramSquareMetrePerSecond> = Letter::new("Lx");
const LY: Letter<KilogramSquareMetrePerSecond> = Letter::new("Ly");
const L: Letter<KilogramSquareMetrePerSecond> = Letter::new("L");
const MGD: Letter<NewtonMetre> = Letter::new("m·g·d");
const TX: Letter<NewtonMetre> = Letter::new("τx");
const TY: Letter<NewtonMetre> = Letter::new("τy");
const OMEGA: Letter<RadianPerSecond> = Letter::new("Ω");

/// The wheel's radius, m.
const WHEEL: f64 = 0.06;
/// The wheel's radius, as a length; a whole turn.
const WHEEL_R: Q<Metre> = Q::new(WHEEL);
const FULL_TURN: Q<Radian> = Q::new(std::f64::consts::TAU);

/// An angle from 0 to a whole turn.
fn round(a: Q<Radian>) -> Q<Radian> {
    if a.value() < 0. { a + FULL_TURN } else { a }
}

/// I = ½·m·R², L⃗ = ∫τ⃗ dt from (I·ω_s, 0); |L|; the weight's turning about the post,
/// |r⃗ × F⃗| = m·g·d, across the axle: τx = −m·g·d·Ly/L, τy = m·g·d·Lx/L; Ω = m·g·d/L.
/// The root is Ly.
pub fn precession_form() -> Form {
    let b = Build::<Second>::new();
    let ws = b.slider(SPIN, WS);
    let m = b.slider(MASS, M);
    let dcm = b.slider(REACH, D_CM);
    let d = b.named(b.scaled(dcm, &[b.convert(1e-2)]), D);
    let r = b.constant_as(WHEEL, RADIUS);
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let half = b.constant_as(0.5, HALF);
    b.hush(half);
    let inertia = b.named(inertia_of(&b, half, m, r), I);
    let l0 = b.named(spin_of(&b, inertia, ws), L0);
    let lx = b.named(b.integral::<KilogramSquareMetrePerSecond>(Some(l0)), LX);
    let ly = b.integral_as(LY);
    let l = b.named(hypotenuse(&b, lx, ly), L);
    // The wheel d out along the axle, its weight down; the turning r × F.
    // The axle lies level and the weight hangs upright: the turning lies level too.
    let out = Vector::new(&b, [b.mul(d, lx) / l, b.mul(d, ly) / l]);
    let down = -b.mul(m, g);
    let [tx, ty] = cross_with_upright(&b, out, down).xs;
    let tx = b.named(tx, TX);
    let ty = b.named(ty, TY);
    b.feed(lx, tx);
    b.feed(ly, ty);
    let mgd = b.named(b.mul3(m, g, d), MGD);
    b.named(mgd / l, OMEGA);
    b.root(ly);
    b.finish()
}

/// The turning rate apart: m·g·d/(½·m·R²·ω_s) = 2·g·d/(R²·ω_s).
fn rate(run: &Run) -> Q<RadianPerSecond> {
    let g = crate::phys::constants::STANDARD_GRAVITY;
    (g * run.q(D) * 2. / (WHEEL_R * WHEEL_R * run.q(WS))).to()
}

/// The axle's bearing about the post, from L⃗'s parts, from 0 to a turn.
fn bearing(run: &Run) -> Q<Radian> {
    round(angle_of(run.q(LY), run.q(LX)))
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    vec![
        Row::new("axle's bearing", bearing(run).to::<Degree>())
            .against((rate(run) * t).to::<Radian>().to())
            .row(),
        // τ/L as the form makes it: the law's own term, shown, not scored.
        Row::new("turning rate", run.q(OMEGA)).row(),
        // L keeps its size: ½·m·R²·ω_s, worked apart.
        Row::new("angular momentum's size", run.q(L))
            .against(
                (run.q(M) * WHEEL_R * WHEEL_R * run.q(WS)).to::<KilogramSquareMetrePerSecond>()
                    * 0.5,
            )
            .row(),
        Row::new("time", t).row(),
    ]
}

/// How long a run lasts: just under one turn about the post (so the bearing is not wrapped),
/// at most a minute.
fn after(run: &mut Run) {
    let turn = std::f64::consts::TAU / rate(run).value();
    if run.t() > (0.98 * turn).min(60.) {
        run.restart();
    }
}

/// The post's top on the stage, stage units a metre, how far the view looks down.
const POST: [f32; 2] = [0.5, 0.45];
const SCALE: f32 = 2.4;
const TILT: f64 = 0.45;

/// A point (x, y, z) metres from the post's top, on the stage (seen from a little above).
fn view(p: [f64; 3]) -> [f32; 2] {
    let (c, s) = (TILT.cos(), TILT.sin());
    [
        POST[0] + SCALE * p[0] as f32,
        POST[1] - SCALE * (p[2] * c + p[1] * s) as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let phi = bearing(run).value();
    let d = run.q(D).value();
    let (c, s) = (phi.cos(), phi.sin());
    let wheel = view([d * c, d * s, 0.]);
    algebra::places(
        run,
        &[
            WS.at([wheel[0] + 0.05, wheel[1] - 0.12]),
            M.at(wheel),
            RADIUS.at([wheel[0], wheel[1] - 0.08]),
            I.at([wheel[0] - 0.05, wheel[1] - 0.1]),
            D_CM.at(view([d * c / 2., d * s / 2., 0.02])),
            D.at(view([d * c / 2., d * s / 2., -0.02])),
            G.at([wheel[0], wheel[1] + 0.16]),
            MGD.at([wheel[0] + 0.06, wheel[1] + 0.12]),
            L0.at([POST[0] - 0.15, POST[1] - 0.15]),
            LX.at([POST[0] + 0.2, POST[1] - 0.2]),
            LY.at([POST[0] + 0.26, POST[1] - 0.16]),
            L.at([POST[0] + 0.32, POST[1] - 0.2]),
            TX.at([POST[0] - 0.2, POST[1] + 0.2]),
            TY.at([POST[0] - 0.14, POST[1] + 0.24]),
            OMEGA.at([POST[0], POST[1] - 0.06]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Seen from a little above: the post; the level axle at the model's bearing out to the
    // wheel, d along it; the wheel upright across the axle;
    // the weight down at the wheel; L⃗ along the axle and τ⃗ level across it, each as
    // long as its size against the start's; the circle the wheel goes round. The spin itself,
    // hundreds of radians a second, is not drawn turning: a frame would only alias it.
    let phi = bearing(run).value();
    let d = run.q(D).value();
    let (c, s) = (phi.cos(), phi.sin());
    stage.line(
        view([0., 0., -0.2]),
        view([0., 0., 0.]),
        kit::pen::BOLD,
        ink::WALL,
        1.,
        0.,
    );
    kit::support(
        stage,
        [view([0., 0., -0.2])[0] - 0.06, view([0., 0., -0.2])[1]],
        [view([0., 0., -0.2])[0] + 0.06, view([0., 0., -0.2])[1]],
        1.,
    );
    let ring: Vec<[f32; 2]> = (0..=60)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 60.;
            view([d * a.cos(), d * a.sin(), 0.])
        })
        .collect();
    stage.path(&ring, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    stage.line(
        view([0., 0., 0.]),
        view([d * c, d * s, 0.]),
        kit::pen::LINE,
        ink::INK,
        1.,
        0.,
    );
    // The wheel in the plane across the axle: across = (−sin φ, cos φ, 0), up = (0, 0, 1).
    let rim: Vec<[f32; 2]> = (0..=48)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 48.;
            let (u, w) = (WHEEL * a.cos(), WHEEL * a.sin());
            view([d * c - u * s, d * s + u * c, w])
        })
        .collect();
    stage.path(&rim, kit::pen::BOLD, ink::GOLD, 1., 0.2);
    let wheel = view([d * c, d * s, 0.]);
    kit::push(stage, wheel, [0., 0.12], ink::HOT);
    let given = run.q(L0).value().max(1e-12);
    let (lx, ly) = (run.q(LX).value() / given, run.q(LY).value() / given);
    stage.arrow(
        view([0., 0., 0.]),
        view([0.12 * lx, 0.12 * ly, 0.]),
        kit::pen::BOLD,
        ink::VIOLET,
        1.,
        0.5,
    );
    let most = run.q(MGD).value().max(1e-12);
    let (tx, ty) = (run.q(TX).value() / most, run.q(TY).value() / most);
    stage.arrow(
        view([0., 0., 0.]),
        view([0.08 * tx, 0.08 * ty, 0.]),
        kit::pen::LINE,
        ink::COOL,
        1.,
        0.4,
    );
    stage.tag(
        [POST[0], POST[1] + 0.32],
        "violet: L along the axle; blue: τ, level and across it; red: the weight",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let w = rate(run);
    let turn = (std::f64::consts::TAU / w.value()).min(60.);
    let points: Vec<(Q<Second>, Q<Degree>)> = kept::<Second, KilogramSquareMetrePerSecond>(run, LX)
        .into_iter()
        .zip(kept::<Second, KilogramSquareMetrePerSecond>(run, LY))
        .map(|((t, x), (_, y))| (t, round(angle_of(y, x)).to()))
        .collect();
    Graph::<Second, Degree>::new(
        Axis::new("time", 0., turn),
        Axis::new("axle's bearing", 0., 360.),
    )
    .law(move |t| (w * t).to::<Radian>().to())
    .measured("stepped", Trace::Dots, points, ink::VIOLET)
    .done()
}

pub static PRECESSION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(precession_form, rows, draw, plot, places)
};

pub const PRECESSION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: PRECESSION_PARAMS,
    // Judged 9 s in, while the axle swings round.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(9.)],
    poke: Some("Start again"),
    ..crate::phys::spine::lens_of("precession", "4A", |_| {
        Box::new(Algebra::new(&PRECESSION_SPEC, PRECESSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&PRECESSION_SPEC, PRECESSION_PARAMS);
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
    fn the_axle_turns_at_m_g_d_over_l_and_l_keeps_its_size() {
        for (ws, mass, cm) in [(300., 0.5, 10.), (600., 2., 5.), (100., 0.2, 20.)] {
            // Apart: I = ½mR², R = 0.06 m; Ω = mgd/(Iω_s); the bearing Ωt.
            let i = 0.5 * mass * 0.06 * 0.06;
            let w = mass * 9.806_65 * cm / 100. / (i * ws);
            // Under a turn, so the run has not started again.
            let frames = ((0.8 * std::f64::consts::TAU / w * 60.) as usize).clamp(1, 600);
            let m = spun(&[ws, mass, cm], None, frames);
            let t = m.run.t();
            let phi = bearing(&m.run).value();
            let want = w * t;
            assert!((phi - want).abs() < 1e-3, "{ws} {mass} {cm}: {phi} {want}");
            assert!((m.run.q(L).value() / (i * ws) - 1.).abs() < 1e-4);
            assert!((m.run.q(OMEGA).value() / w - 1.).abs() < 1e-4);
        }
    }

    #[test]
    fn taking_away_the_turning_leaves_the_axle_still() {
        let k = crate::phys::kinematics::measure::switch_of(&precession_form(), "cross-product");
        let m = spun(&[300., 0.5, 10.], k, 120);
        assert!(
            k.is_some()
                && row(&m, "axle's bearing")
                    .and_then(|o| o.off())
                    .is_some_and(|x| x > 0.5)
        );
    }
}
