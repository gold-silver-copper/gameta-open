//! A puck on an air table tied to a peg by a stiff cord and sent off sideways, made of its
//! formulas: the cord, stretched a little, pulls it toward the peg, T = k·(r − L); that pull
//! over the mass bends its path round, and it goes round at the pull m·v²/r.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::toward;
use crate::math::number::{square_root, squared};
use crate::math::trigonometry::{angle_to, arc_angle, hypotenuse};
use crate::phys::dynamics::accel;
use crate::phys::kinematics::toward_centre;
use crate::phys::letters::{AX, AY, K, L, M, OMEGA, R, TH, V, VX, VY, X, Y};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const SPEED: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed", 0.5, 4., 2.));
const CORD: Slider<Metre> = Slider::new(1, Range::new("cord's length", 0.3, 1.2, 0.8));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("mass", 0.1, 1., 0.4));

pub const CENTRIPETAL_FORCE_PARAMS: &[Param] = &[SPEED.param, CORD.param, MASS.param];

const V0: Letter<MetrePerSecond> = Letter::new("v");
const T: Letter<Newton> = Letter::new("T");
const FC: Letter<Newton> = Letter::new("F_c");
const AR: Letter<MetrePerSecondSquared> = Letter::new("F_c/m");

/// The cord's stiffness: stiff, so it stretches by a millimetre or so.
const STIFF: f64 = 5000.;

/// The pull that keeps a mass `m` going round at the speed `v` on a circle of radius `r`: the
/// mass times its acceleration toward the middle, by circular motion's own law.
fn round_pull<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.mul(m, toward_centre(b, v, r))
}

/// The centripetal force's own law, as a part of another lens's form: the pull m·v²/r that
/// keeps a mass `m` going round at the speed `v` on a circle of radius `r`, marked there as
/// this lens.
pub fn centripetal<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <Newton as Unit>::D> {
    b.part(
        "centripetal-force",
        "the pull that bends the path round",
        0.,
        || round_pull(b, m, v, r),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("centripetal-force");

/// The centripetal force's own law, as a law called: the pull m·v²/r.
pub fn centripetal_of(m: Q<Kilogram>, v: Q<MetrePerSecond>, r: Q<Metre>) -> Q<Newton> {
    LAW.gives((m * v * v / r).to())
}

/// [`centripetal`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(0.5, "m");
    let v = b.constant::<MetrePerSecond>(2., "v");
    centripetal(&b, m, v, b.constant::<Metre>(1., "r"));
    b.finish()
}

/// r = √(x² + y²) by Pythagoras's own law, T = k·(r − L), a = T/m by the second law's,
/// toward the peg: the arrow of length a at the angle θ of (x, y), by the inverse tangent's
/// and the vector's, turned back; v = ∫a dt, x = ∫v dt; it starts at the cord's length
/// stretched as far as going round at v₀ needs, moving across it at v₀. Beside it the pull
/// going round needs, m·v²/r, by this lens's own law.
pub fn centripetal_force_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(SPEED, V0);
    let l = b.slider(CORD, L);
    let m = b.slider(MASS, M);
    let k = b.constant_as(STIFF, K);
    // Stretched so that the cord pulls as hard as going round needs, k(r₀ − L) = m v₀²/r₀:
    // r₀ = (L + √(L² + 4 m v₀²/k))/2.
    let four = b.number(4.);
    let half = b.number(0.5);
    let l2 = squared(&b, l);
    let v2 = squared(&b, v0);
    b.join(v2, l2);
    let need = b.mul(four, b.mul(m, v2) / k);
    let r0 = b.scaled(l + square_root(&b, l2 + need), &[half]);
    let x = b.named(b.integral::<Metre>(Some(r0)), X);
    let y = b.integral_as(Y);
    let vx = b.integral_as(VX);
    let vy = b.named(b.integral::<MetrePerSecond>(Some(v0)), VY);
    let r = b.named(hypotenuse(&b, x, y), R);
    let t = b.named(b.mul(k, b.sum(&[r, -l])), T);
    b.term(t, "the cord");
    // Going round at v on the cord's length, it turns at ω = v/L (the radians' own law).
    b.named(arc_angle(&b, v0, l), OMEGA);
    let ar = b.named(accel(&b, t, m), AR);
    let th = b.named(angle_to(&b, y, x), TH);
    b.hush(th);
    let [ax, ay] = toward(&b, ar, th).xs;
    let ax = b.named(-ax, AX);
    let ay = b.named(-ay, AY);
    // The arrow's card stands for its components turned back.
    b.hush(ax);
    b.hush(ay);
    b.feed(vx, ax);
    b.feed(vy, ay);
    b.feed(x, vx);
    b.feed(y, vy);
    let v = b.named(hypotenuse(&b, vx, vy), V);
    b.join(v, r);
    b.hush(v);
    b.named(round_pull(&b, m, v, r), FC);
    b.root(x);
    b.finish()
}

/// Far off the table: back to the peg.
fn after(run: &mut Run) {
    if run.q(R).value() > 1.6 || run.t() > 20. {
        run.restart();
    }
}

/// The pull going round needs, worked apart from the cord: m v²/r, with the speed and the
/// distance from the peg it has.
fn needed(run: &Run) -> Q<Newton> {
    let v = QV::of([run.q(VX), run.q(VY)]).norm();
    (MASS.read(&run.params) * v * v / run.q(R).max(Q::new(1e-6))).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = QV::of([run.q(VX), run.q(VY)]).norm();
    let mut out = vec![
        Row::new("the cord's pull", run.q(T))
            .against(needed(run))
            .row(),
        Row::new("the pull going round needs", run.q(FC))
            .against(needed(run))
            .row(),
        Row::new("from the peg", run.q(R))
            .against(CORD.read(&run.params))
            .row(),
        Row::new("speed", v).row(),
        // The turning rate it has, its speed over its distance from the peg, worked apart.
        Row::new("turns at", run.q(OMEGA))
            .against((v / run.q(R).max(Q::new(1e-6))).to())
            .row(),
    ];
    // With a part taken away a law may have no number to give (at the peg itself): no row.
    out.retain(|o| o.value().is_finite());
    out
}

const PEG: [f32; 2] = [0.6, 0.5];
const SCALE: f32 = 0.28;

fn at(x: f64, y: f64) -> [f32; 2] {
    [PEG[0] + x as f32 * SCALE, PEG[1] - y as f32 * SCALE]
}

fn draw(run: &Run, stage: &mut Stage) {
    stage.disc(PEG, 0.5, kit::shade(ink::WALL, 0.08), 0.6, 0.);
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let p = at(x, y);
    if run.form.named(T.name).is_some_and(|i| run.present(i)) {
        stage.line(PEG, p, kit::pen::FINE, ink::MUTED, 1., 0.);
    }
    stage.disc(PEG, 0.01, ink::INK, 1., 0.);
    // Its path so far, the puck, and the cord's pull on it, toward the peg.
    let pts: Vec<[f32; 2]> = run
        .paired_history(X, Y)
        .iter()
        .map(|&[x, y]| at(x, y))
        .collect();
    kit::glow_path(stage, &pts, 0.0012, ink::COOL, 0.5);
    let (ax, ay) = (run.q(AX).value(), run.q(AY).value());
    let m = run.q(M).value();
    let per = 0.004;
    kit::push(stage, p, [ax, -ay].map(|a| (a * m * per) as f32), ink::HOT);
    stage.disc(p, 0.025, kit::shade(ink::INK, 0.4), 1., 0.);
    stage.ring(p, 0.025, kit::pen::FINE, ink::MUTED, 1., 0.);
    kit::note(stage, "red: the cord's pull, toward the peg");
}

/// The pull going round needs against the speed: it grows as the square.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (l, m) = (CORD.read(v), MASS.read(v));
    let top = (MASS.max() * SPEED.max() * SPEED.max() / CORD.min()).to::<Newton>();
    Graph::<MetrePerSecond, Newton>::new(
        Axis::new("speed", 0., SPEED.max().value()),
        Axis::new("the cord's pull", 0., top.value()),
    )
    .law(|s| (m * s * s / l).to())
    .measured(
        "the cord",
        Trace::Dots,
        [(QV::of([run.q(VX), run.q(VY)]).norm(), run.q(T))],
        ink::HOT,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let p = at(x, y);
    let mid = at(x / 2., y / 2.);
    algebra::places(
        run,
        &[
            T.at(mid),
            FC.at([mid[0], mid[1] + 0.06]),
            R.at([mid[0], mid[1] + 0.03]),
            L.at([mid[0], mid[1] - 0.03]),
            K.at([PEG[0], PEG[1] - 0.03]),
            M.at(p),
            AR.at([p[0] - 0.03, p[1]]),
            AX.at([p[0] - 0.05, p[1] + 0.03]),
            AY.at([p[0] - 0.05, p[1] - 0.03]),
            X.at([p[0], PEG[1] + 0.4]),
            Y.at([PEG[0] - 0.45, p[1]]),
            VX.at([p[0] + 0.05, p[1] + 0.03]),
            VY.at([p[0] + 0.05, p[1] - 0.03]),
            V0.at([PEG[0] + 0.3, PEG[1] - 0.3]),
        ],
    )
}

pub static CENTRIPETAL_FORCE_SPEC: Spec = Spec {
    h: crate::step!(2e-4),
    after: Some(after),
    ..Spec::new(centripetal_force_form, rows, draw, plot, places)
};

pub const CENTRIPETAL_FORCE: crate::Lens = crate::Lens {
    scale: Some(0),
    params: CENTRIPETAL_FORCE_PARAMS,
    // Judged 11 s in, between the 20 s restarts.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(11.)],
    poke: Some("Send it off again"),
    formula: Some("centripetal-force"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("centripetal-force", "4A", |_| {
        Box::new(Algebra::new(
            &CENTRIPETAL_FORCE_SPEC,
            CENTRIPETAL_FORCE_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn sent(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&CENTRIPETAL_FORCE_SPEC, CENTRIPETAL_FORCE_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(3 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn it_goes_round_at_the_cords_length_pulled_with_m_v_squared_over_r() {
        for (v, l, m) in [(2., 0.8, 0.4), (4., 0.3, 1.), (0.5, 1.2, 0.1)] {
            let r = sent(&[v, l, m], None);
            // At the radius where k(r − L) = m v²/r, pulled with m v²/r, worked here; the speed
            // stays v.
            let r0 = (l + (l * l + 4. * m * v * v / STIFF).sqrt()) / 2.;
            let pull = m * v * v / r0;
            let t = r.run.q(T).value();
            assert!((t - pull).abs() < 0.01 * pull, "{v} {l} {m}: {t} {pull}");
            assert!((r.run.q(R).value() - r0).abs() < 1e-3 * l);
            assert!((r0 - l).abs() < 0.05 * l);
            let s = r.run.q(VX).value().hypot(r.run.q(VY).value());
            assert!((s - v).abs() < 0.01 * v);
        }
    }

    #[test]
    fn without_the_second_law_or_the_arrow_it_flies_off_straight() {
        let form = centripetal_force_form();
        for key in ["newton-second", "vector"] {
            let k = crate::phys::kinematics::measure::switch_of(&form, key);
            let r = sent(&[2., 0.8, 0.4], k);
            assert!(
                k.is_some() && (r.run.q(X).value() - 0.8).abs() < 1e-3,
                "{key}"
            );
            assert!((r.run.q(Y).value() - 2. * r.run.t()).abs() < 1e-6, "{key}");
        }
    }
}
