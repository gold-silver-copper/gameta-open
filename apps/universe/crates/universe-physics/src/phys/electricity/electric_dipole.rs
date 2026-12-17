//! A dipole on a pivot in an even field, made of its formulas: the field pushes its two
//! charges, F = q·E, one each way; their turning is τ = −d·F·sin θ (the cross product of
//! the rod and the push), and two integrals turn it until it lies along the field. It swings
//! about the field with the period 2π√(I/(p·E)) of small swings, p = q·d.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::linear::{along_axis, cross_of, toward};
use crate::math::series::taylor_sum;
use crate::phys::electricity::push_in;
use crate::phys::rotation::torque_in_plane;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CHARGE: Slider<Nanocoulomb> = Slider::new(0, Range::new("charge at each end", 2., 20., 10.));
const FIELD: Slider<VoltPerMetre> =
    Slider::new(1, Range::new("electric field", 2000., 20000., 10000.));
const RELEASE: Slider<Degree> = Slider::new(2, Range::new("let go at", 5., 30., 20.));

pub const ELECTRIC_DIPOLE_PARAMS: &[Param] = &[CHARGE.param, FIELD.param, RELEASE.param];

/// The rod's length, and the mass of each charged ball at its ends.
const LENGTH: Q<Metre> = Q::new(0.02);
const BALL: Q<Kilogram> = Q::new(1e-3);
/// How fast the swing dies away.
const DAMP: Q<PerSecond> = Q::new(0.15);

/// The letters of the form, each with the unit it is read in.
const QN: Letter<Nanocoulomb> = Letter::new("q");
const E: Letter<VoltPerMetre> = Letter::new("E");
const GO: Letter<Degree> = Letter::new("θ₀");
const D: Letter<Metre> = Letter::new("d");
const I: Letter<KilogramSquareMetre> = Letter::new("I");
const B: Letter<PerSecond> = Letter::new("b");
const TH: Letter<Radian> = Letter::new("θ");
const W: Letter<RadianPerSecond> = Letter::new("ω");
const F: Letter<Newton> = Letter::new("F");
const P: Letter<CoulombMetre> = Letter::new("p");
const TAU: Letter<NewtonMetre> = Letter::new("τ");
const RX: Letter<Metre> = Letter::new("d_x");
const RY: Letter<Metre> = Letter::new("d_y");
const ALPHA: Letter<RadianPerSecondSquared> = Letter::new("α");
const NEWTON_METRE: Q<NewtonMetre> = Q::new(1.);

type Qd = <Coulomb as Unit>::D;
type Ld = <Metre as Unit>::D;

/// A dipole's moment: its charge `q` times the stretch `d` between its two ends, p = q·d.
fn moment_in<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, Qd>,
    d: N<'b, Ld>,
) -> N<'b, <CoulombMetre as Unit>::D> {
    b.mul(q, d)
}

/// The dipole's own law, as a part of another lens's form: the moment p = q·d of the charges
/// ±`q` the stretch `d` apart, marked there as this lens.
pub fn moment_of<'b, T: Unit>(
    b: &'b Build<T>,
    q: N<'b, Qd>,
    d: N<'b, Ld>,
) -> N<'b, <CoulombMetre as Unit>::D> {
    b.entry("electric-dipole", || {
        let p = moment_in(b, q, d);
        b.mark(p, "the dipole's moment", 0., Some("electric-dipole"));
        p
    })
}

static LAW: Law = Law::new("electric-dipole");

/// The dipole's own law, called: the moment p = q·d of the charges ±`q` the stretch `d` apart.
pub fn dipole_moment(q: Q<Coulomb>, d: Q<Metre>) -> Q<CoulombMetre> {
    LAW.gives((q * d).to())
}

/// [`moment_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    moment_of(
        &b,
        b.constant::<Coulomb>(1e-9, "q"),
        b.constant_as(LENGTH.value(), D),
    );
    b.finish()
}

/// θ = ∫ω dt from θ₀, ω = ∫α dt, α = τ/I − b·ω; τ = r × F, the torque of the push F = q·E
/// along the field on the rod d at θ; p = q·d.
pub fn electric_dipole_form() -> Form {
    let b = Build::<Second>::new();
    let nano = b.convert(1e-9);
    let q = b.scaled(b.slider(CHARGE, QN), &[nano]);
    let e = b.slider(FIELD, E);
    let go = b.slider(RELEASE, GO);
    let rad = b.convert(std::f64::consts::PI / 180.);
    let start = b.scaled(go, &[rad]);
    let d = b.constant_as(LENGTH.value(), D);
    let inertia = b.constant_as((BALL * LENGTH * LENGTH * 0.5).value(), I);
    let damp = b.constant_as(DAMP.value(), B);
    let th = b.integral::<Radian>(Some(start));
    b.named(th, TH);
    let w = b.integral_as(W);
    let push = b.named(push_in(&b, q, e), F);
    b.named(moment_in(&b, q, d), P);
    // The turning is the cross product of the rod and the push on its + end.
    let [rx, ry] = toward(&b, d, th).xs;
    b.hush(b.named(rx, RX));
    b.hush(b.named(ry, RY));
    let rod = Vector::new(&b, [rx, ry]);
    let tau = torque_in_plane(&b, rod, along_axis::<_, _, 2>(&b, push, 0));
    let tau = b.named(tau, TAU);
    let turn = b.named(tau / inertia - b.mul(damp, w), ALPHA);
    b.feed(w, turn);
    b.feed(th, w);
    b.root(th);
    b.finish()
}

/// The dipole moment set: q·d.
fn moment(values: &[f64]) -> Q<CoulombMetre> {
    (CHARGE.read(values).to::<Coulomb>() * LENGTH).to()
}

/// The law's turning at angle `th`: −p·E·sin θ.
fn law_torque(values: &[f64], th: Q<Radian>) -> Q<NewtonMetre> {
    (moment(values) * FIELD.read(values) * -th.sin()).to()
}

/// The law's period of small swings: 2π√(I/(p·E)).
fn law_period(values: &[f64]) -> Q<Second> {
    let i: Q<KilogramSquareMetre> = (BALL * LENGTH * LENGTH * 0.5).to();
    let pe: Q<NewtonMetre> = (moment(values) * FIELD.read(values)).to();
    ((i / pe).sqrt() * std::f64::consts::TAU).to()
}

/// The rod's length from its two parts, √(d_x² + d_y²).
fn rod_of_parts(run: &Run) -> Q<Metre> {
    let (x, y) = (run.q(RX), run.q(RY));
    (x * x + y * y).sqrt().to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let th = run.q(TH);
    let law = law_torque(&run.params, th);
    // The dipole's moment crossed with the field, p × E: the turning by the cross product.
    let p = moment(&run.params).value();
    let e = FIELD.read(&run.params).value();
    let (c, s) = (th.value().cos(), th.value().sin());
    let [.., pe] = cross_of([p * c, p * s, 0.], [e, 0., 0.]);
    // −p·E·sin θ by its Taylor sum about 0: the turning's derivatives there, 0, −pE, 0, pE, …
    let pe0 = p * e;
    let taylor = taylor_sum(&[0., -pe0, 0., pe0, 0., -pe0, 0., pe0], th.value());
    let mut out = vec![
        Row::new("turning now", run.q(TAU)).against(law).row(),
        Row::new("p × E", NEWTON_METRE * pe)
            .against(run.q(TAU))
            .row(),
        Row::new("turning, its Taylor sum", NEWTON_METRE * taylor)
            .against(law)
            .row(),
        Row::new("angle from the field", th.to::<Degree>()).row(),
        Row::new("dipole moment", run.q(P)).row(),
        // The rod from its two parts, the one along the field (which the push does not
        // turn) with the one across it.
        Row::new("rod, from its two parts", rod_of_parts(run))
            .against(LENGTH)
            .row(),
    ];
    if let Some(s) = run.swing(run.form.root) {
        out.insert(
            1,
            Row::new("period", Q::<Second>::from_si(s.period))
                .against(law_period(&run.params))
                .row(),
        );
    }
    out
}

/// The pivot on the stage, and the rod's half length drawn.
const PIVOT: [f32; 2] = [0.8, 0.52];
const HALF: f32 = 0.22;

/// The positive end's and the negative end's places at the run's angle (the field points
/// right; θ from it, counterclockwise as seen).
fn ends(run: &Run) -> ([f32; 2], [f32; 2]) {
    let th = run.q(TH).value() as f32;
    let (c, s) = (th.cos() * HALF, th.sin() * HALF);
    ([PIVOT[0] + c, PIVOT[1] - s], [PIVOT[0] - c, PIVOT[1] + s])
}

fn draw(run: &Run, stage: &mut Stage) {
    // The even field between two plates: lines from the positive plate at the left to the
    // negative at the right.
    let field = run.q(E).value();
    let strength = (field / FIELD.max().value()) as f32;
    for (x, positive) in [(0.2f32, true), (1.4, false)] {
        kit::block(stage, [x - 0.015, 0.12], [x + 0.015, 0.92], ink::MUTED, 0.);
        for k in 0..8 {
            let y = 0.16 + 0.1 * k as f32;
            kit::sign(
                stage,
                [x + if positive { -0.035 } else { 0.035 }, y],
                0.016,
                positive,
                ink::INK,
            );
        }
    }
    for k in 0..8 {
        let y = 0.16 + 0.1 * k as f32;
        stage.arrow(
            [0.24, y],
            [1.36, y],
            kit::pen::HAIR,
            ink::VIOLET,
            0.25 + 0.5 * strength,
            0.,
        );
    }
    let (plus, minus) = ends(run);
    stage.line(minus, plus, kit::pen::BOLD, ink::MUTED, 1., 0.);
    stage.disc(PIVOT, 0.008, ink::INK, 1., 0.);
    kit::ball(stage, plus, 0.025, ink::HOT, 0.3);
    kit::sign(stage, plus, 0.018, true, ink::INK);
    kit::ball(stage, minus, 0.025, ink::COOL, 0.3);
    kit::sign(stage, minus, 0.018, false, ink::INK);
    // The pushes on the two ends, as the form has them, one with the field, one against.
    let f = run.q(F).value();
    let len = (f / (CHARGE.max().to::<Coulomb>() * FIELD.max()).value()) as f32 * 0.16;
    kit::push(stage, plus, [len, 0.], ink::GOLD);
    kit::push(stage, minus, [-len, 0.], ink::GOLD);
    // Where it was let go from.
    let go = RELEASE.read(&run.params).to::<Radian>().value() as f32;
    stage.line(
        PIVOT,
        [
            PIVOT[0] + go.cos() * HALF * 1.2,
            PIVOT[1] - go.sin() * HALF * 1.2,
        ],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    kit::note(
        stage,
        "a dipole on a pivot between two plates; gold: the field's push on each end",
    );
}

fn plot(run: &Run) -> Plot {
    // The torque against the angle by the law, and the dipole's point now.
    let values = run.params.clone();
    let top = (moment(&values) * FIELD.read(&values))
        .to::<NewtonMetre>()
        .value();
    Graph::<Degree, NewtonMetre>::new(
        Axis::new("angle from the field", -35., 35.),
        Axis::new("turning", -top * 0.6, top * 0.6),
    )
    .law(move |a| law_torque(&values, a.to()))
    .measured(
        "now",
        Trace::Dots,
        [(run.q(TH).to::<Degree>(), run.q(TAU))],
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (plus, minus) = ends(run);
    algebra::places(
        run,
        &[
            F.at([plus[0] + 0.05, plus[1] - 0.03]),
            QN.at([plus[0], plus[1] + 0.05]),
            P.at([minus[0], minus[1] + 0.05]),
            D.at([(plus[0] + PIVOT[0]) / 2., (plus[1] + PIVOT[1]) / 2. - 0.03]),
            TAU.at([PIVOT[0], PIVOT[1] + 0.06]),
            ALPHA.at([PIVOT[0] - 0.05, PIVOT[1] + 0.06]),
            W.at([PIVOT[0] + 0.05, PIVOT[1] + 0.06]),
            TH.at([PIVOT[0] + 0.1, PIVOT[1] + 0.02]),
            I.at([PIVOT[0], PIVOT[1] - 0.06]),
            E.at([0.8, 0.95]),
        ],
    )
}

pub static ELECTRIC_DIPOLE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small step where the dipole turns.
    spots: |_| vec![Some(PIVOT)],
    ..Spec::new(electric_dipole_form, rows, draw, plot, places)
};

pub const ELECTRIC_DIPOLE: crate::Lens = crate::Lens {
    scale: Some(-2),
    formula: Some("dipole-torque"),
    params: ELECTRIC_DIPOLE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("electric-dipole", "4C", |_| {
        Box::new(Algebra::new(&ELECTRIC_DIPOLE_SPEC, ELECTRIC_DIPOLE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn it_turns_by_p_e_sin_theta_and_swings_with_the_small_swing_period() {
        let mut m = Algebra::new(&ELECTRIC_DIPOLE_SPEC, ELECTRIC_DIPOLE_PARAMS);
        m.set(&[10., 10000., 10.]);
        // Closed forms: p = q d = 2 × 10⁻¹⁰ C·m; I = m d²/2 = 2 × 10⁻⁷ kg·m²;
        // T = 2π √(I/(pE)) = 2π/√10 s.
        let (p, e) = (10e-9 * 0.02, 10000.);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
            let th = m.run.q(TH).value();
            assert!((m.run.q(TAU).value() + p * e * th.sin()).abs() < 1e-12);
        }
        let t = m.run.swing(m.run.form.root).map_or(0., |s| s.period);
        let want = std::f64::consts::TAU / 10f64.sqrt();
        assert!((t / want - 1.).abs() < 0.01, "{t} {want}");
        // Without the field's push, or without the cross product that turns the push into
        // a turning, it keeps the angle it was let go at and nothing turns it.
        for part in [0, 2] {
            let mut m = Algebra::new(&ELECTRIC_DIPOLE_SPEC, ELECTRIC_DIPOLE_PARAMS);
            m.switch(part, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            let th = m.run.q(TH);
            let law = law_torque(&m.run.params, th).value();
            assert!((m.run.q(TAU).value() / law - 1.).abs() > 0.5, "{part}");
        }
    }
}
