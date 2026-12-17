//! Two equal charged balls hanging from one point, made of their formulas: Coulomb's push
//! F = k·q²/r² across the gap r = 2·L·sin θ turns each thread out, its weight turns it back,
//! and two integrals move the angle on until the turnings balance (tan θ = F/mg).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::{added, along_axis, dot, toward};
use crate::math::number::squared;
use crate::math::trigonometry::sine;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::{accel, weight_part};
use crate::phys::electricity::charge_of;
use crate::phys::law;
use crate::units::count::Electrons;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};
use std::f64::consts::FRAC_PI_2;

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge on each", 0., 200., 80.));
const THREAD: Slider<Metre> = Slider::new(1, Range::new("thread", 0.1, 0.5, 0.3));
const MASS: Slider<Gram> = Slider::new(2, Range::new("mass of each", 1., 20., 5.));

pub const CHARGE_PARAMS: &[Param] = &[CHARGE.param, THREAD.param, MASS.param];

/// How fast the swing dies away, 1/s.
pub const DAMP: f64 = 3.;

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("q_1");
const L: Letter<Metre> = Letter::new("L");
const MG: Letter<Gram> = Letter::new("m");
const Q1: Letter<Coulomb> = Letter::new("q");
const NE: Letter<Electrons> = Letter::new("n");
const E: Letter<Coulomb> = Letter::new("e");
/// The mass read on in kilograms.
const M: Letter<Kilogram> = Letter::new("m");
const G: Letter<MetrePerSecondSquared> = Letter::new("g");
const K: Letter<NewtonMetreSquaredPerCoulombSquared> = Letter::new("k");
const D: Letter<PerSecond> = Letter::new("D");
const TH: Letter<Radian> = Letter::new("θ");
const W: Letter<RadianPerSecond> = Letter::new("ω");
const R: Letter<Metre> = Letter::new("r");
const R2: Letter<SquareMetre> = Letter::new("r²");
const F: Letter<Newton> = Letter::new("F");
const WT: Letter<Newton> = Letter::new("w");
const FT: Letter<Newton> = Letter::new("F along");
const AT: Letter<MetrePerSecondSquared> = Letter::new("a along");
const OUT: Letter<RadianPerSecondSquared> = Letter::new("α forces");
const SLOW: Letter<RadianPerSecondSquared> = Letter::new("α slow");
const ALPHA: Letter<RadianPerSecondSquared> = Letter::new("α");

/// θ = ∫ω dt, ω = ∫α dt; the right ball's weight w = m·g straight down and Coulomb's push
/// F = k·q·q/r² straight out, r = 2·L·sin θ, added head to tail; the sum along the way the ball
/// swings, (cos θ, sin θ), over the mass is its acceleration along its circle, α = a/L − D·ω.
/// The root is θ (rad, from the vertical).
pub fn charges_form() -> Form {
    let b = Build::<Second>::new();
    let q_nc = b.slider(CHARGE, QN);
    let l = b.slider(THREAD, L);
    let m_g = b.slider(MASS, MG);
    let nano = b.convert(1e-9);
    // The charge set is so many electrons' worth, each carrying e: the charge they carry is
    // electric charge's own law, n·e.
    let e = b.constant_as(crate::phys::constants::ELEMENTARY.value(), E);
    b.hush(e);
    let n = b.named(b.scaled(q_nc, &[nano]) / e, NE);
    // Shown as a row: the board has no room for two more cards.
    b.hush(n);
    let q = b.named(charge_of(&b, n, e), Q1);
    let milli = b.convert(1e-3);
    let m = b.scaled(m_g, &[milli]);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let k = b.constant_as(crate::phys::constants::COULOMB.value(), K);
    let damp = b.constant_as(DAMP, D);
    let start = b.number(0.05);
    let th = b.integral::<Radian>(Some(start));
    b.named(th, TH);
    let w = b.integral_as(W);
    let sin = sine(&b, th);
    let two = b.number(2.);
    let r = b.named(b.mul3(two, l, sin), R);
    // The gap squared: the push falls off as its square.
    let (rr, push) = coulomb_law(&b, b.mul(k, b.mul(q, q)), r);
    b.named(rr, R2);
    let push = b.named(push, F);
    b.term(push, "charge");
    // The forces on the right ball as arrows, added head to tail.
    let weight = weight_part(&b, m, g, WT, "the right ball's weight");
    // The weight straight down, the push straight out: arrows along the axes, exactly.
    let w_arrow = along_axis::<_, _, 2>(&b, -weight, 1);
    let f_arrow = along_axis::<_, _, 2>(&b, push, 0);
    let sum = added(&b, w_arrow, &[f_arrow]);
    // Along the ball's swing.
    let way = toward(&b, b.number(1.), th);
    // The vector is one part, however many arrows it makes: one switch.
    let ([_, wy], [fx, _]) = (w_arrow.xs, f_arrow.xs);
    b.join(fx, wy);
    for n in way.xs {
        b.join(n, wy);
    }
    let along = b.named(dot(&b, sum, way), FT);
    let a = b.named(accel(&b, along, m), AT);
    b.hush(along);
    b.hush(a);
    let turn = b.named(a / l, OUT);
    b.hush(turn);
    let dw = b.mul(damp, w);
    let slow = b.named(-dw, SLOW);
    let alpha = b.named(turn + slow, ALPHA);
    b.feed(w, alpha);
    b.feed(th, w);
    b.root(th);
    b.finish()
}

type Ld = <Metre as Unit>::D;
type Ad = <SquareMetre as Unit>::D;

/// Coulomb's law: `kq`, k times the charges' product (or one charge, for its field), over
/// the gap `r` squared, the square by power's own law; the gap squared and the law.
fn coulomb_law<'b, T: Unit, D: Per<Ad>>(
    b: &'b Build<T>,
    kq: N<'b, D>,
    r: N<'b, Ld>,
) -> (N<'b, Ad>, N<'b, <D as Per<Ad>>::Out>) {
    let rr = squared(b, r);
    (rr, kq / rr)
}

/// Coulomb's law, as a part of another lens's form: the push k·q₁·q₂/r² between the
/// charges `q1` and `q2` the gap `r` apart, marked there as this lens.
pub fn coulomb_push<'b, T: Unit>(
    b: &'b Build<T>,
    q1: N<'b, <Coulomb as Unit>::D>,
    q2: N<'b, <Coulomb as Unit>::D>,
    r: N<'b, Ld>,
) -> N<'b, <Newton as Unit>::D> {
    b.entry("charges", || {
        let k = b.constant_as(crate::phys::constants::COULOMB.value(), K);
        let (_, f) = coulomb_law(b, b.mul(k, b.mul(q1, q2)), r);
        b.mark(f, "Coulomb's push", 0., Some("charges"));
        f
    })
}

/// Coulomb's law for one charge, as a part of another lens's form: its field k·q/r², the
/// push on each coulomb the gap `r` from the charge `q`, marked there as this lens.
pub fn coulomb_field<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, <Coulomb as Unit>::D>,
    r: N<'b, Ld>,
) -> N<'b, <VoltPerMetre as Unit>::D> {
    b.entry("charges", || {
        let k = b.constant_as(crate::phys::constants::COULOMB.value(), K);
        let (_, e) = coulomb_law(b, b.mul(k, q), r);
        b.mark(e, "Coulomb's field", 0., Some("charges"));
        e
    })
}

/// [`coulomb_push`] and [`coulomb_field`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let q = b.constant::<Coulomb>(1e-9, "q");
    let r = b.constant::<Metre>(0.1, "r");
    coulomb_push(&b, q, q, r);
    coulomb_field(&b, q, r);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("charges");

/// Coulomb's law, as a law called: the push between the charges `q1` and `q2` the gap `r`
/// apart (positive apart).
pub fn push(q1: Q<Coulomb>, q2: Q<Coulomb>, r: Q<Metre>) -> Q<Newton> {
    let k = crate::phys::constants::COULOMB;
    LAW.gives((k * q1 * q2 / (r * r)).to())
}

/// Coulomb's push between the balls at angle `theta`.
fn push_at(q: Q<Coulomb>, thread: Q<Metre>, theta: Q<Radian>) -> Q<Newton> {
    let gap: Q<Metre> = (thread * 2. * theta.sin()).to();
    law::coulomb(q, q, gap.max(Q::new(1e-3)))
}

/// The law's resting angle: tan θ = F / mg, F by Coulomb at the separation 2L sin θ (by
/// halving); 0 without charge.
pub fn law_angle(q: Q<Coulomb>, thread: Q<Metre>, mass: Q<Kilogram>) -> Q<Radian> {
    if q.value() <= 0. {
        return Q::new(0.);
    }
    let weight: Q<Newton> = (mass * STANDARD_GRAVITY).to();
    let (mut lo, mut hi): (Q<Radian>, Q<Radian>) = (Q::new(1e-6), Q::new(FRAC_PI_2) - Q::new(1e-6));
    for _ in 0..100 {
        let mid = (lo + hi) / 2.;
        if push_at(q, thread, mid) > weight * (mid.sin() / mid.cos()) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.
}

/// The law's period of the ball's small swings about its resting angle, from the sliders:
/// the push and the weight along the swing, (F cos θ − m·g sin θ)/m, fall off by k a radian
/// about rest (their slope there, worked apart), so it swings at √(k/L − (D/2)²); none
/// without charge.
fn law_period(values: &[f64]) -> Option<Q<Second>> {
    let q: Q<Coulomb> = CHARGE.read(values).to();
    let (l, m): (Q<Metre>, Q<Kilogram>) = (THREAD.read(values), MASS.read(values).to());
    if q.value() <= 0. {
        return None;
    }
    let g = STANDARD_GRAVITY;
    let along = |th: Q<Radian>| -> f64 {
        let push = push_at(q, l, th) * th.cos();
        let weight: Q<Newton> = (m * g * th.sin()).to();
        ((push - weight) / m).to::<MetrePerSecondSquared>().value()
    };
    let rest = law_angle(q, l, m);
    let h: Q<Radian> = Q::new(1e-6);
    let k = -(along(rest + h) - along(rest - h)) / (2. * h.value()) / l.value();
    let w = (k - DAMP * DAMP / 4.).max(0.).sqrt();
    (w > 0.).then(|| SECOND * (std::f64::consts::TAU / w))
}

/// The ball's swing's period measured: the last whole swing kept about where it comes to
/// rest that is small (under a thousandth of a radian, so the forces fall off straight about
/// rest) and yet clear of the step's own error (over a millionth); none while there is none.
/// When the swing last came within a milliradian of where it rests now (the run's time, s):
/// a period is measured only from then.
fn small_since(run: &Run) -> f64 {
    let h = run.history_of(TH);
    let rest = h.last().map_or(0., |p| p[1]);
    h.iter()
        .rev()
        .find(|p| (p[1] - rest).abs() >= 1e-3)
        .or(h.first())
        .map_or(0., |p| p[0])
}

fn measured_period(run: &Run) -> Option<Q<Second>> {
    let h = run.history_of(TH);
    let rest = h.last()?[1];
    let ups: Vec<f64> = h
        .windows(2)
        .filter_map(|w| match w {
            [a, b] if a[1] < rest && b[1] >= rest => {
                Some(a[0] + (b[0] - a[0]) * (rest - a[1]) / (b[1] - a[1]))
            }
            _ => None,
        })
        .collect();
    ups.windows(2)
        .filter(|c| {
            let (Some(&a), Some(&b)) = (c.first(), c.last()) else {
                return false;
            };
            let most = h
                .iter()
                .filter(|p| p[0] >= a && p[0] <= b)
                .fold(0., |m: f64, p| m.max((p[1] - rest).abs()));
            (1e-6..1e-3).contains(&most)
        })
        .filter_map(|c| Some(c.last()? - c.first()?))
        .next_back()
        .map(|p| SECOND * p)
}

/// A second: the unit the run's kept times are in.
const SECOND: Q<Second> = Q::new(1.);

/// Whether Coulomb's push is in the form now.
fn charged(run: &Run) -> bool {
    run.form.named(F.name).is_some_and(|i| run.present(i))
}

/// The law's angle for the run's numbers, with the charge set on the slider (worked apart
/// from the electrons the form counts it in).
fn law(run: &Run) -> Q<Radian> {
    let q = if charged(run) {
        CHARGE.read(&run.params).to()
    } else {
        Q::new(0.)
    };
    law_angle(q, run.q(L), run.q(M))
}

/// The forces on the right ball now (N): weight, Coulomb's push, the thread's pull.
fn vectors(run: &Run) -> [[f64; 2]; 3] {
    let (th, w) = (run.q(TH).value(), run.q(W).value());
    let (m, l) = (run.q(M).value(), run.q(L).value());
    let g = run.q(G).value();
    let f = run.q(F).value();
    // The thread pulls along itself as hard as the other forces press out along it, plus
    // what keeps the ball on its circle.
    let t = m * g * th.cos() + f * th.sin() + m * l * w * w;
    [[0., -m * g], [f, 0.], [-t * th.sin(), t * th.cos()]]
}

/// The balls never pass through each other: the angle stops at touching.
fn after(run: &mut Run) {
    if let Some(t) = run.steps.y.first_mut()
        && *t < 1e-4
    {
        *t = 1e-4;
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let th = run.q(TH);
    let apart: Q<Metre> = (run.q(L) * 2. * th.sin()).to();
    // The swing as it settles: its period, the forces along it over the mass (their sum
    // along the way, by the dot product, and Newton's second law) about rest.
    // No whole small swing yet: a period is two upward crossings of rest while the swing is
    // within a milliradian, which come within two periods of its coming that small, so its
    // period is past half the time swung since (judged once the law's is passed).
    let period = law_period(&run.params).map(|law| match measured_period(run) {
        Some(s) => Row::new("its swing's period", s).against(law).row(),
        // The run's time, in seconds (SI by construction).
        None => Row::new(
            "its swing's period",
            Q::<Second>::from_si((run.t() - small_since(run)).max(0.) / 2.),
        )
        .against(law)
        .row()
        .not_by(),
    });
    // The balls hang still once the threads neither turn (under a thousandth of a radian a
    // second) nor are turned (under a hundredth a second²): until then they still swing.
    let hanging = run.q(W).value().abs() < 1e-3 && run.q(ALPHA).value().abs() < 1e-2;
    let mut out = vec![
        Row::new("angle of each thread", th.to::<Degree>())
            .against(law(run).to())
            .row()
            .waiting_if(!hanging),
        Row::new("apart", apart.to::<Centimetre>()).row(),
        Row::new("electrons' worth on each", run.q(NE)).row(),
        Row::new("Coulomb's push", run.q(F).to::<Millinewton>()).row(),
    ];
    out.extend(period);
    out
}

/// The pivot, and the left and right balls.
fn geometry(run: &Run) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let pivot = [0.8f32, 0.08];
    let th = run.q(TH).value() as f32;
    let l = run.q(L).value() as f32 * 1.7;
    (
        pivot,
        [pivot[0] - l * th.sin(), pivot[1] + l * th.cos()],
        [pivot[0] + l * th.sin(), pivot[1] + l * th.cos()],
    )
}

/// Each formula where it is at work: the angle at the pivot, the gap between the balls,
/// the push across it, the turnings and the swing at the right ball.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (pivot, left, right) = geometry(run);
    let mid = [(left[0] + right[0]) / 2., (left[1] + right[1]) / 2.];
    algebra::places(
        run,
        &[
            TH.at([pivot[0] + 0.02, pivot[1] + 0.08]),
            R.at([mid[0], mid[1] + 0.03]),
            R2.at([mid[0], mid[1] - 0.03]),
            F.at([right[0] + 0.05, right[1]]),
            WT.at([right[0], right[1] + 0.05]),
            SLOW.at([right[0] - 0.03, right[1] + 0.03]),
            ALPHA.at([right[0] + 0.03, right[1] + 0.03]),
            W.at([right[0] + 0.01, right[1] - 0.05]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    let (pivot, left, right) = geometry(run);
    let q = if charged(run) { run.q(QN).value() } else { 0. };
    if q > 0. {
        // The field the two equal charges make together, near them.
        let mid = [(left[0] + right[0]) / 2., (left[1] + right[1]) / 2.];
        let field = kit::FieldLines {
            charges: vec![(left, q), (right, q)],
            per: 10,
            color: ink::mix(ink::VIOLET, ink::COOL, 0.4),
            arrows: false,
        };
        for line in field.lines() {
            let near: Vec<[f32; 2]> = line
                .into_iter()
                .take_while(|p| (p[0] - mid[0]).hypot(p[1] - mid[1]) < 0.3)
                .collect();
            stage.path(&near, kit::pen::HAIR * 1.4, field.color, 0.3, 0.25);
        }
    }
    kit::support(stage, [0.6, 0.08], [1.0, 0.08], -1.);
    for b in [left, right] {
        stage.line(pivot, b, kit::pen::FINE, ink::MUTED, 1., 0.);
        kit::ball(stage, b, 0.025, ink::HOT, 0.2 + (q / 300.) as f32);
    }
    // The forces on the right ball, to scale.
    let f = vectors(run);
    let scale = 0.18 / (run.q(M) * run.q(G)).value().max(1e-9) as f32;
    let colors = [ink::GOLD, ink::HOT, ink::MUTED];
    for (v, c) in f.iter().zip(colors) {
        kit::push(stage, right, [v[0] as f32 * scale, -v[1] as f32 * scale], c);
    }
    stage.tag(
        [0.8, 0.97],
        "on the right ball: weight (gold), the push (red), the thread (grey)",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (l, m) = (run.q(L), run.q(M));
    let on = charged(run);
    Graph::<Nanocoulomb, Degree>::new(
        Axis::new("charge on each", 0., 200.),
        Axis::new("angle of each thread", 0., 60.),
    )
    .law(move |q| {
        let q = if on { q.to() } else { Q::new(0.) };
        law_angle(q, l, m).to()
    })
    .now((run.q(QN), run.q(TH).to()), ink::HOT)
    .done()
}

pub static CHARGES_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(charges_form, rows, draw, plot, places)
};

pub const CHARGES: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some(law::COULOMB.key),
    params: CHARGE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("charges", "4C", |_| {
        Box::new(Algebra::new(&CHARGES_SPEC, CHARGE_PARAMS))
    })
};

#[cfg(test)]
mod charge_tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_balls_rest_where_the_forces_close_and_hang_straight_without_charge() {
        for q in [40., 120.] {
            let mut c = Algebra::new(&CHARGES_SPEC, CHARGE_PARAMS);
            c.set(&[q, 0.3, 5.]);
            for _ in 0..1200 {
                c.step(crate::dt!(1. / 60.));
            }
            let th = c.run.q(TH).value();
            let want = closed_angle(q * 1e-9, 0.3, 5e-3);
            assert!((th - want).abs() < 1e-3, "{q}: {th} {want}");
            // At rest the three forces add to nothing.
            let v = vectors(&c.run);
            let net = [v[0][0] + v[1][0] + v[2][0], v[0][1] + v[1][1] + v[2][1]];
            assert!(net[0].abs() < 1e-6 && net[1].abs() < 1e-6, "{net:?}");
        }
        let mut c = Algebra::new(&CHARGES_SPEC, CHARGE_PARAMS);
        // The parts in the form's order: the sine, the gap squared, then the charge's push.
        c.switch(2, false);
        for _ in 0..1200 {
            c.step(crate::dt!(1. / 60.));
        }
        assert!(c.run.q(TH).value() < 0.01);
    }

    /// tan θ · sin² θ = k q² / (4 L² m g), solved by Newton's method from the small angle.
    fn closed_angle(q: f64, l: f64, m: f64) -> f64 {
        let c = crate::phys::constants::COULOMB.value() * q * q
            / (4. * l * l * m * crate::phys::constants::STANDARD_GRAVITY.value());
        let mut th = c.cbrt();
        for _ in 0..50 {
            let f = th.tan() * th.sin().powi(2) - c;
            let d = th.sin().powi(2) / th.cos().powi(2) + 2. * th.tan() * th.sin() * th.cos();
            th -= f / d;
        }
        th
    }

    #[test]
    fn without_the_square_of_the_gap_the_angle_misses_the_law() {
        let mut c = Algebra::new(&CHARGES_SPEC, CHARGE_PARAMS);
        c.switch(1, false);
        for _ in 0..1200 {
            c.step(crate::dt!(1. / 60.));
        }
        let want = closed_angle(80e-9, 0.3, 5e-3);
        assert!((c.run.q(TH).value() / want - 1.).abs() > 0.2);
    }
}
