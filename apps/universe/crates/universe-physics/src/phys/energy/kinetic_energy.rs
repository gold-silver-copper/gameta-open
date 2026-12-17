//! A cart shot along a track by a stretched band, made of its formulas: the band pulls less as
//! it slackens, F = F₀·(1 − x/L), until it lets go; the work it does, W = ∫F·v dt, is the
//! energy of the cart's motion, K = ½·m·v², however heavy the cart.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::{of_power, slope_of_composite};
use crate::math::number::squared;
use crate::phys::dynamics::accel;
use crate::phys::energy::work_done;
use crate::phys::kinematics::measure::time;
use crate::phys::letters::{A, F, FV, L, M, V, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const PULL: Slider<Newton> = Slider::new(0, Range::new("band's first pull", 2., 20., 10.));
const MASS: Slider<Kilogram> = Slider::new(1, Range::new("mass", 0.2, 3., 1.));

pub const KINETIC_ENERGY_PARAMS: &[Param] = &[PULL.param, MASS.param];

const F0: Letter<Newton> = Letter::new("F₀");
const W: Letter<Joule> = Letter::new("W");
const K: Letter<Joule> = Letter::new("K");

/// How far the band pulls before it is slack; the track.
const BAND: f64 = 0.5;
const TRACK: f64 = 4.;

/// K = ½·m·v², the speed squared by the power's own law.
fn of_motion<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.mul3(b.number(0.5), m, squared(b, v))
}

/// Kinetic energy's own law, as a part of another lens's form: ½·m·v² of the mass `m` at the
/// speed `v`, marked there as this lens.
pub fn kinetic<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
) -> N<'b, <Joule as Unit>::D> {
    b.part("kinetic-energy", "the energy of motion", 0., || {
        of_motion(b, m, v)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("kinetic-energy");

/// Kinetic energy's own law, as a law called: ½·m·v² of a mass `m` at the speed `v`.
pub fn kinetic_of(m: Q<Kilogram>, v: Q<MetrePerSecond>) -> Q<Joule> {
    LAW.gives((m * v * v).to::<Joule>() * 0.5)
}

/// Kinetic energy's own law read the other way, as a law called: the speed at which a mass `m`
/// carries the energy of motion `k`, v = √(2K/m).
pub fn speed_carrying(m: Q<Kilogram>, k: Q<Joule>) -> Q<MetrePerSecond> {
    LAW.gives((k * 2. / m).sqrt().to())
}

/// [`kinetic`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(1., "m");
    kinetic(&b, m, b.constant::<MetrePerSecond>(2., "v"));
    b.finish()
}

/// F = F₀·(1 − x/L) while x < L, a = F/m by the second law's own law, v = ∫a dt, x = ∫v dt,
/// W = ∫F·v dt by work's, K = ½·m·v².
pub fn kinetic_energy_form() -> Form {
    let b = Build::<Second>::new();
    let f0 = b.slider(PULL, F0);
    let m = b.slider(MASS, M);
    let l = b.constant_as(BAND, L);
    let x = b.integral_as(X);
    let v = b.integral_as(V);
    let one = b.number(1.);
    let slack = one - x / l;
    let pulling = b.less(x, l);
    let f = b.named(b.scaled(f0, &[slack, pulling]), F);
    let a = b.named(accel(&b, f, m), A);
    let fv = b.named(b.mul(f, v), FV);
    b.named(work_done(&b, fv), W);
    let k = b.named(of_motion(&b, m, v), K);
    b.feed(v, a);
    b.feed(x, v);
    b.root(k);
    b.finish()
}

fn after(run: &mut Run) {
    if run.q(X).value() > TRACK || run.t() > 8. {
        run.restart();
    }
}

/// The energy the band has given by time t, worked apart: the cart swings as on a spring,
/// x = L(1 − cos ωt) with ω = √(F₀/(m L)), so ½ m v² = ½ F₀ L sin² ωt until the band is slack
/// at ωt = π/2, then ½ F₀ L.
fn law(run: &Run, t: Q<Second>) -> Q<Joule> {
    let (f0, m) = (PULL.read(&run.params), MASS.read(&run.params));
    let l = Q::<Metre>::new(BAND);
    let w: Q<RadianPerSecond> = (f0 / (m * l)).sqrt().to();
    let turn = (w * t)
        .to::<Radian>()
        .value()
        .min(std::f64::consts::FRAC_PI_2);
    (f0 * l * (0.5 * turn.sin().powi(2))).to()
}

/// The cart's speed at time t, worked apart: √(F₀L/m)·sin ωt until the band is slack.
fn speed_law(run: &Run, t: f64) -> f64 {
    let (f0, m) = (
        PULL.read(&run.params).value(),
        MASS.read(&run.params).value(),
    );
    let w = (f0 / (m * BAND)).sqrt();
    (f0 * BAND / m).sqrt() * (w * t).min(std::f64::consts::FRAC_PI_2).sin()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let now = law(run, t);
    let m = MASS.read(&run.params);
    let joule: Q<Joule> = Q::new(1.);
    let watt: Q<Watt> = Q::new(1.);
    // ½·m·v², the area ∫m·v dv by the antiderivatives' own law (of v¹).
    let by_area = joule * (m.value() * of_power(1., run.q(V).value()));
    // K's rate along the speed's way, by the chain rule's own law: m·v·dv/dt.
    let half_mass = 0.5 * m.value();
    let rate = watt * slope_of_composite(|u| half_mass * u * u, |s| speed_law(run, s), t.value());
    // K's slope against the speed, through the momentum p = m·v: dK/dp·dp/dv = m·v.
    let mass = m.value();
    let per_speed: Q<KilogramMetrePerSecond> = Q::new(1.);
    let slope =
        per_speed * slope_of_composite(|p| p * p / (2. * mass), |u| mass * u, run.q(V).value());
    vec![
        Row::new("energy of motion", run.q(K)).against(now).row(),
        Row::new("work done", run.q(W)).against(now).row(),
        Row::new("speed", run.q(V)).row(),
        Row::new("½·m·v², as other lenses call it", kinetic_of(m, run.q(V)))
            .against(run.q(K))
            .row(),
        Row::new("½·m·v², the area under m·v", by_area)
            .against(run.q(K))
            .row(),
        Row::new("K's rate, by the chain rule", rate)
            .against(run.q(FV))
            .row(),
        Row::new("K's slope against the speed, by the chain rule", slope)
            .against((m * run.q(V)).to())
            .row(),
    ]
}

const RAIL: f32 = 0.65;
const LEFT: f32 = 0.25;
const SCALE: f32 = 0.3;

fn draw(run: &Run, stage: &mut Stage) {
    kit::block(stage, [0.05, RAIL], [1.55, RAIL + 0.03], ink::WALL, 0.);
    crate::phys::metre_ticks(stage, 0..=4, |m| LEFT + m as f32 * SCALE, RAIL + 0.03);
    // The band's two posts behind the start, and the band to the cart while it pulls.
    let x = run.q(X).value() as f32;
    let at = LEFT + x * SCALE;
    let post = LEFT + BAND as f32 * SCALE;
    stage.line(
        [post, RAIL - 0.12],
        [post, RAIL],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    if x < BAND as f32 {
        stage.line(
            [post, RAIL - 0.1],
            [at - 0.06, RAIL - 0.03],
            kit::pen::FINE,
            ink::WARM,
            1.,
            0.2,
        );
    }
    kit::block(
        stage,
        [at - 0.06, RAIL - 0.06],
        [at, RAIL - 0.005],
        ink::COOL,
        0.,
    );
    // Two bars: the work done and the energy of motion, to one scale.
    let full = (PULL.max() * Q::<Metre>::new(BAND) * 0.5).to::<Joule>();
    let bars = [
        (run.q(W), ink::GOLD, "work done"),
        (run.q(K), ink::COOL, "motion"),
    ];
    crate::phys::energy::columns(stage, (1.2, 0.1, 0.45), full, &bars);
    kit::note(stage, "the band pulls the cart until it is slack");
}

/// The energy of motion against the mass: the same for every cart.
fn plot(run: &Run) -> Plot {
    let w = (PULL.read(&run.params) * Q::<Metre>::new(BAND) * 0.5).to::<Joule>();
    Graph::<Kilogram, Joule>::new(
        Axis::new("mass", 0., MASS.max().value()),
        Axis::new(
            "energy of motion, once let go",
            0.,
            (PULL.max() * Q::<Metre>::new(BAND) * 0.5)
                .to::<Joule>()
                .value()
                * 1.1,
        ),
    )
    .law(|_| w)
    .measured("now", Trace::Dots, [(run.q(M), run.q(K))], ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let at = LEFT + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            F0.at([LEFT + BAND as f32 * SCALE, RAIL - 0.15]),
            L.at([LEFT + BAND as f32 * SCALE / 2., RAIL + 0.1]),
            F.at([at - 0.1, RAIL - 0.08]),
            M.at([at - 0.03, RAIL - 0.03]),
            A.at([at + 0.04, RAIL - 0.08]),
            V.at([at + 0.04, RAIL - 0.03]),
            X.at([at - 0.03, RAIL + 0.02]),
            FV.at([1.25, 0.6]),
            W.at([1.25, 0.3]),
            K.at([1.4, 0.3]),
        ],
    )
}

pub static KINETIC_ENERGY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(kinetic_energy_form, rows, draw, plot, places)
};

pub const KINETIC_ENERGY: crate::Lens = crate::Lens {
    scale: Some(0),
    params: KINETIC_ENERGY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    formula: Some("kinetic-energy"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("kinetic-energy", "4A", |_| {
        Box::new(Algebra::new(&KINETIC_ENERGY_SPEC, KINETIC_ENERGY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn shot(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&KINETIC_ENERGY_SPEC, KINETIC_ENERGY_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..90 {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_energy_of_motion_is_the_bands_work_whatever_the_mass() {
        for (f, m) in [(10., 1.), (20., 0.2), (2., 3.)] {
            let r = shot(&[f, m], None);
            let (k, t) = (r.run.q(K).value(), r.run.t());
            // ½ F₀ L sin² ωt, ω = √(F₀/mL), then F₀ L/2 once slack: worked here.
            let w = f * BAND / 2.;
            let turn = ((f / (m * BAND)).sqrt() * t).min(std::f64::consts::FRAC_PI_2);
            let want = w * turn.sin().powi(2);
            assert!((k - want).abs() < 2e-3 * w, "{f} {m}: {k} {want}");
            assert!((r.run.q(W).value() - k).abs() < 2e-3 * w);
        }
    }

    #[test]
    fn without_the_second_law_or_the_work_a_row_breaks() {
        let r = shot(&[10., 1.], Some(0));
        assert!(r.run.q(K).value().abs() < 1e-12);
        let r = shot(&[10., 1.], Some(1));
        assert!(r.run.q(W).value().abs() < 1e-12 && r.run.q(K).value() > 1.);
    }
}
