//! A rod's mass cut into n beads along it, spun about one end, made of its formulas: each bead
//! k carries M/n at r = (k − ½)·L/n, its share of the turning's resistance m·r², and the body's
//! I = Σ m·r² bead by bead; turning at ω, each bead goes at v·r/L (v the tip's speed, r·ω) and
//! the body's energy is Σ ½·m·v². As the beads fill the rod, I comes to the whole rod's.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::summed;
use crate::math::calculus::volume_by_slices;
use crate::math::number::squared;
use crate::math::vector_calculus::double_integral;
use crate::phys::energy::kinetic;
use crate::phys::letters::{I, L, TH, V, W};
use crate::phys::rotation::on_rim_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The most beads the rod is cut into.
const MOST: usize = 24;

/// The sliders, each in its unit.
const MASS: Slider<Kilogram> = Slider::new(0, Range::new("rod's mass", 0.5, 5., 2.));
const LENGTH: Slider<Metre> = Slider::new(1, Range::new("rod's length", 0.2, 2., 1.));
const PIECES: Slider<count::Pieces> =
    Slider::new(2, Range::new("beads", 1., MOST as f64, 3.).whole());
const SPIN: Slider<RadianPerSecond> = Slider::new(3, Range::new("spin", 0.2, 3., 1.));

pub const MOMENT_PARAMS: &[Param] = &[MASS.param, LENGTH.param, PIECES.param, SPIN.param];

/// The letters of the form, each with the unit it is read in.
const M: Letter<Kilogram> = Letter::new("M");
const N: Letter<count::Pieces> = Letter::new("n");
const DM: Letter<Kilogram> = Letter::new("m");
const K: Letter<Joule> = Letter::new("K");
const IP: Letter<KilogramSquareMetre> = Letter::new("ML²/12 + M(L/2)²");

/// A body's resistance to turning about an axis: `k`·m·r² of a mass `m` at the reach `r`
/// (k = 1 for a point, ½ for a disc about its middle, 1/12 for a rod about its middle), the
/// reach squared by the power's own law.
fn shape_inertia<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, One>,
    m: N<'b, <Kilogram as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <KilogramSquareMetre as Unit>::D> {
    b.mul3(k, m, squared(b, r))
}

/// The same body turned about an axis `d` from the one through its centre: its own `i_cm`
/// and its mass `m` as a point at `d` (the parallel axes).
fn shifted_axis<'b, T: Unit>(
    b: &'b Build<T>,
    i_cm: N<'b, <KilogramSquareMetre as Unit>::D>,
    m: N<'b, <Kilogram as Unit>::D>,
    d: N<'b, <Metre as Unit>::D>,
) -> N<'b, <KilogramSquareMetre as Unit>::D> {
    i_cm + shape_inertia(b, b.number(1.), m, d)
}

/// The moment of inertia's own law, as a part of another lens's form: `k`·m·r² of a mass `m`
/// at the reach `r` (k = 1 a point, ½ a disc about its middle, 1/12 a rod about its middle),
/// marked there as this lens.
pub fn inertia_of<'b, T: Unit>(
    b: &'b Build<T>,
    k: N<'b, One>,
    m: N<'b, <Kilogram as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <KilogramSquareMetre as Unit>::D> {
    b.part(
        "moment-of-inertia",
        "the resistance to turning, k·m·r²",
        0.,
        || shape_inertia(b, k, m, r),
    )
}

/// The same law about another axis, as a part of another lens's form: a body of mass `m`
/// whose own is `i_cm` about its centre, turned about an axis `d` from it, I_cm + m·d²,
/// marked there as this lens.
pub fn about_axis<'b, T: Unit>(
    b: &'b Build<T>,
    i_cm: N<'b, <KilogramSquareMetre as Unit>::D>,
    m: N<'b, <Kilogram as Unit>::D>,
    d: N<'b, <Metre as Unit>::D>,
) -> N<'b, <KilogramSquareMetre as Unit>::D> {
    b.part(
        "moment-of-inertia",
        "about the axis, I + m·d²",
        0.,
        || shifted_axis(b, i_cm, m, d),
    )
}

static LAW: crate::law::Law = crate::law::Law::new("moment-of-inertia");

/// The moment of inertia's own law, as a law called: `k`·m·r².
pub fn inertia(k: f64, m: Q<Kilogram>, r: Q<Metre>) -> Q<KilogramSquareMetre> {
    LAW.gives((m * r * r).to::<KilogramSquareMetre>() * k)
}

/// [`inertia_of`] and [`about_axis`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant::<Kilogram>(2., "m");
    let r = b.constant::<Metre>(0.5, "r");
    let i = inertia_of(&b, b.number(0.5), m, r);
    about_axis(&b, i, m, r);
    b.finish()
}

/// m = M/n; bead k at r = (k − ½)·L/n, its 1·m·r²; I = Σ m·r² by the sum's own law; v = L·ω
/// at the tip by angular motion's, K = Σ ½·m·(v·r/L)² by kinetic energy's; beside it the
/// rod as one body, ML²/12 about its middle turned about its end, + M(L/2)²; the rod turned
/// θ = ω·t. The root is I.
pub fn moment_form() -> Form {
    let b = Build::<Second>::new();
    let mass = b.slider(MASS, M);
    let len = b.slider(LENGTH, L);
    let n = b.slider(PIECES, N);
    let w = b.slider(SPIN, W);
    let dm = b.named(mass / n, DM);
    let v = b.named(on_rim_of(&b, len, w), V);
    let half = b.number(0.5);
    let one = b.number(1.);
    let at = b.index() - half;
    let r = b.mul(at, len) / n;
    let share = shape_inertia(&b, one, dm, r);
    let inertia = b.named(summed(&b, n, share), I);
    let speed = b.mul(v, r) / len;
    let k = summed(&b, n, kinetic(&b, dm, speed));
    b.join(k, inertia);
    b.named(k, K);
    let whole = shape_inertia(&b, b.number(1. / 12.), mass, len);
    b.named(shifted_axis(&b, whole, mass, len * half), IP);
    b.named(b.mul(w, b.t()), TH);
    b.root(inertia);
    b.finish()
}

/// The whole rod's, turned about its end: ML²/3 (the integral of r² dm along it).
fn rod(m: Q<Kilogram>, l: Q<Metre>) -> Q<KilogramSquareMetre> {
    (m * l * l).to::<KilogramSquareMetre>() / 3.
}

/// n beads' sum in closed form: ML²(1/3 − 1/(12n²)).
fn beads(m: Q<Kilogram>, l: Q<Metre>, n: f64) -> Q<KilogramSquareMetre> {
    (m * l * l).to::<KilogramSquareMetre>() * (1. / 3. - 1. / (12. * n * n))
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = rod(run.q(M), run.q(L));
    let (m, l) = (run.q(M).value(), run.q(L).value());
    let per = m / l;
    let unit: Q<KilogramSquareMetre> = Q::new(1.);
    // The rod as one body: r² dm added along it in slices, by areas and volumes' own law, and
    // over its length and its (thin, unit) width, by the double integral's.
    let by_slices = unit * volume_by_slices(|r| per * r * r, 0., l);
    let by_double = unit * double_integral(|r, _| per * r * r, [0., l], [0., 1.], 64);
    let w = run.q(W);
    vec![
        Row::new("I, Σ m·r²", run.q(I)).against(law).row(),
        Row::new("energy turning, Σ ½·m·v²", run.q(K))
            .against((law * w * w * 0.5).to())
            .row(),
        Row::new("tip's speed", run.q(V)).row(),
        Row::new("I, ∫r² dm in slices", by_slices)
            .against(law)
            .row(),
        Row::new("I, ∬r² dm", by_double).against(law).row(),
        Row::new("I as one rod, by the parallel axes", run.q(IP))
            .against(law)
            .row(),
    ]
}

/// The axle on the stage, and stage units a metre (the longest rod 0.38 long).
const AXLE: [f32; 2] = [0.62, 0.5];
fn scale() -> f32 {
    0.38 / LENGTH.max().value() as f32
}

/// Bead k's place on the stage at the rod's angle.
fn bead(run: &Run, k: f64) -> [f32; 2] {
    let (l, n, th) = (run.q(L).value(), run.q(N).value(), run.q(TH).value());
    let r = (k - 0.5) * l / n.max(1.);
    [
        AXLE[0] + scale() * (r * th.cos()) as f32,
        AXLE[1] - scale() * (r * th.sin()) as f32,
    ]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = run.q(N).value();
    let end = bead(run, n + 0.5);
    algebra::places(
        run,
        &[
            I.at([AXLE[0] - 0.06, AXLE[1] + 0.08]),
            K.at([AXLE[0] - 0.06, AXLE[1] - 0.08]),
            W.at([AXLE[0] + 0.05, AXLE[1] + 0.05]),
            TH.at([AXLE[0] + 0.07, AXLE[1] - 0.03]),
            M.at(bead(run, n / 2. + 0.5)),
            L.at(end),
            V.at([end[0] + 0.03, end[1] - 0.03]),
            N.at(bead(run, 1.)),
            DM.at(bead(run, n.min(2.))),
            IP.at([AXLE[0] - 0.06, AXLE[1] + 0.16]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // From above: the axle on its plate, the light rod at the model's angle, its beads where
    // the form puts them (as large as their mass), each with its velocity, as long as its
    // speed; the circle the tip goes round.
    let (l, n, th) = (run.q(L).value(), run.q(N).value(), run.q(TH).value());
    let k = scale();
    stage.ring(AXLE, k * l as f32, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    let tip = [
        AXLE[0] + k * (l * th.cos()) as f32,
        AXLE[1] - k * (l * th.sin()) as f32,
    ];
    stage.line(AXLE, tip, kit::pen::LINE, ink::MUTED, 0.9, 0.);
    stage.disc(AXLE, 0.02, ink::WALL, 1., 0.);
    stage.disc(AXLE, 0.008, ink::INK, 1., 0.);
    let m = run.q(DM).value() as f32;
    let size = 0.008 + 0.03 * (m / MASS.max().value() as f32).sqrt();
    let v = run.q(V).value();
    let along = [-(th.sin() as f32), -(th.cos() as f32)];
    for j in 1..=(n as usize).min(MOST) {
        let p = bead(run, j as f64);
        let speed = v * (j as f64 - 0.5) / n.max(1.);
        let len = (0.05 * speed) as f32;
        if len > 1e-3 {
            stage.arrow(
                p,
                [p[0] + along[0] * len, p[1] + along[1] * len],
                kit::pen::FINE,
                ink::COOL,
                0.85,
                0.3,
            );
        }
        kit::ball(stage, p, size, ink::GOLD, 0.3);
    }
    let reach = k * l as f32;
    stage.tag(
        [AXLE[0], AXLE[1] - reach - 0.05],
        format!(
            "{} beads of {} kg: I = {} kg·m², the rod's {} kg·m²",
            n as usize,
            crate::short(run.q(DM).value()),
            crate::short(run.q(I).value()),
            crate::short(rod(run.q(M), run.q(L)).value())
        ),
        ink::INK,
        Anchor::Middle,
    );
    stage.tag(
        [AXLE[0], AXLE[1] + reach + 0.06],
        "blue: each bead's velocity",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (m, l) = (run.q(M), run.q(L));
    let whole = rod(m, l).value();
    Graph::<count::Pieces, KilogramSquareMetre>::new(
        Axis::new("beads", 0., MOST as f64 + 1.),
        Axis::new("I", 0., whole * 1.2),
    )
    .level("the whole rod, ML²/3", rod(m, l))
    .law_named("n beads, ML²(1/3 − 1/12n²)", |n| {
        beads(m, l, n.value().max(1.))
    })
    .now((run.q(N), run.q(I)), ink::GOLD)
    .done()
}

pub static MOMENT_SPEC: Spec = Spec::new(moment_form, rows, draw, plot, places);

pub const MOMENT_OF_INERTIA: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("moment-of-inertia"),
    params: MOMENT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("moment-of-inertia", "4A", |_| {
        Box::new(Algebra::new(&MOMENT_SPEC, MOMENT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&MOMENT_SPEC, MOMENT_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_beads_sum_comes_to_the_rods_ml2_over_3() {
        for (mass, l, n, w) in [(2., 1., 3., 1.), (5., 2., 24., 3.), (0.5, 0.2, 1., 0.2)] {
            let m = spun(&[mass, l, n, w], None);
            // The midpoint sum apart: Σ (M/n)((k − ½)L/n)², k = 1 … n.
            let sum: f64 = (1..=n as usize)
                .map(|k| mass / n * ((k as f64 - 0.5) * l / n).powi(2))
                .sum();
            assert!((m.run.q(I).value() - sum).abs() < 1e-12, "{n}: {sum}");
            assert!((m.run.q(K).value() - 0.5 * sum * w * w).abs() < 1e-12);
        }
        // Many beads: within 0.1% of the whole rod's ML²/3; one bead, a quarter low.
        let many = spun(&[2., 1., 24., 1.], None).run.q(I).value();
        assert!((many / (2. / 3.) - 1.).abs() < 1e-3);
        let one = spun(&[2., 1., 1., 1.], None).run.q(I).value();
        assert!((one / (2. / 3.) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn taking_away_the_tips_speed_or_the_sum_breaks_its_row() {
        let form = moment_form();
        let at = |key| crate::phys::kinematics::measure::switch_of(&form, key);
        let m = spun(&[2., 1., 12., 1.], at("angular-motion"));
        let rows = m.observables();
        assert!(rows[1].off().is_some_and(|x| x > 0.5) && rows[0].off().is_some_and(|x| x < 0.01));
        let m = spun(&[2., 1., 12., 1.], at("sums"));
        assert!(m.observables()[0].off().is_some_and(|x| x > 0.5));
    }
}
