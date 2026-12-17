//! A plate dragged over a layer of liquid on a still floor, made of its formulas: the liquid
//! sticks to both, so its speed climbs across the gap from 0 to the plate's, its slope
//! ∂v/∂y = u/d; each layer drags the next with the stress τ = η·∂v/∂y, and the plate must be
//! pulled with F = τ·A. A line of dye drawn across the gap leans as the layers carry it.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::ratio_of;
use crate::math::vector_calculus::partial_of;
use crate::phys::letters::{F, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const ETA: Slider<MilliPascalSecond> =
    Slider::new(0, Range::new("liquid's viscosity", 1., 1500., 300.));
const PLATE: Slider<CentimetrePerSecond> = Slider::new(1, Range::new("plate's speed", 1., 20., 5.));
const GAP: Slider<Millimetre> = Slider::new(2, Range::new("gap", 0.5, 10., 4.));

pub const VISCOSITY_PARAMS: &[Param] = &[ETA.param, PLATE.param, GAP.param];

/// The letters of the form, each with the unit it is read in.
const ETA_M: Letter<MilliPascalSecond> = Letter::new("η");
const U_CM: Letter<CentimetrePerSecond> = Letter::new("v");
const D_MM: Letter<Millimetre> = Letter::new("L");
const SLOPE: Letter<PerSecond> = Letter::new("∂v/∂y");
const STRESS: Letter<Pascal> = Letter::new("τ");
const AREA: Letter<SquareMetre> = Letter::new("A");
const ACROSS_V: Letter<MetrePerSecond> = Letter::new("v(y)");

/// The plate's area, m² (10 cm by 10 cm); how long the dye is carried before it is drawn
/// again, s.
const PLATE_AREA: f64 = 0.01;
const RUN: f64 = 4.;

/// The stress a liquid of viscosity `eta` carries where its speed changes across it at
/// `slope`: τ = η·∂v/∂y.
fn stress_in<'b>(
    b: &'b Build<Second>,
    eta: N<'b, Viscosity>,
    slope: N<'b, Frequency>,
) -> N<'b, Pressure> {
    b.mul(eta, slope)
}

/// Viscosity's own law, as a part of another lens's form: the stress layers of a liquid of
/// viscosity `eta` drag each other with where its speed changes across them at `slope`,
/// τ = η·∂v/∂y, marked there as this lens.
pub fn stress_of<'b>(
    b: &'b Build<Second>,
    eta: N<'b, Viscosity>,
    slope: N<'b, Frequency>,
) -> N<'b, Pressure> {
    b.part(
        "viscosity",
        "the stress between layers, η·∂v/∂y",
        0.,
        || stress_in(b, eta, slope),
    )
}

/// Viscosity's own law, as a part of another lens's form: how fast a liquid of viscosity `eta`
/// and density `rho` spreads a change of speed across it, ν = η/ρ (m²/s), marked there as this
/// lens.
pub fn spreading<'b>(
    b: &'b Build<Second>,
    eta: N<'b, Viscosity>,
    rho: N<'b, Density>,
) -> N<'b, <Viscosity as Per<Density>>::Out> {
    b.part(
        "viscosity",
        "the viscosity a unit of mass, η/ρ",
        0.,
        || eta / rho,
    )
}

/// [`stress_of`] and [`spreading`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let eta = b.constant::<MilliPascalSecond>(1., "η");
    stress_of(&b, eta, b.constant::<PerSecond>(10., "∂v/∂y"));
    spreading(&b, eta, b.constant::<KilogramPerCubicMetre>(1000., "ρ"));
    b.finish()
}

static LAW: Law = Law::new("viscosity");

/// Viscosity's own law, as a law called: the stress (Pa) between layers of a liquid of
/// viscosity `eta` (Pa·s) whose speed changes across them at `slope` (1/s), η·∂v/∂y.
pub fn stress(eta: f64, slope: f64) -> f64 {
    LAW.gives(eta * slope)
}

/// Viscosity's law on a sphere (Stokes): the drag 6πηrv on a ball of radius `r` moving at `v`
/// slowly through a liquid of viscosity `eta`.
pub fn stokes_drag(eta: Q<PascalSecond>, r: Q<Metre>, v: Q<MetrePerSecond>) -> Q<Newton> {
    LAW.gives((eta * r * v * (6. * std::f64::consts::PI)).to())
}

/// η = η in mPa·s · 1/1000, u = u in cm/s · 1/100, d = d in mm · 1/1000; the speed across
/// the gap v(y) = u·y/d and its slope ∂v/∂y (the partial derivative's own), τ = η·∂v/∂y
/// (viscosity's own), F = τ·A; x = ∫u dt, how far the plate has gone. The root is F.
pub fn viscosity_form() -> Form {
    let b = Build::<Second>::new();
    let eta_m = b.slider(ETA, ETA_M);
    let u_cm = b.slider(PLATE, U_CM);
    let d_mm = b.slider(GAP, D_MM);
    let milli = b.convert(1e-3);
    // The same quantities in SI, for the formulas.
    let eta = b.scaled(eta_m, &[milli]);
    let u = b.scaled(u_cm, &[b.convert(1e-2)]);
    let d = b.scaled(d_mm, &[milli]);
    let y = b.axis::<Metre>(0);
    // How far across the gap, y over d (like over like: the ratio's own law).
    let across = b.named(b.mul(u, ratio_of(&b, y, d)), ACROSS_V);
    b.hush(across);
    let slope = b.named(partial_of(&b, across, y), SLOPE);
    let stress = b.named(stress_in(&b, eta, slope), STRESS);
    let area = b.constant_as(PLATE_AREA, AREA);
    let f = b.named(b.mul(stress, area), F);
    let x = b.integral_as(X);
    b.feed(x, u);
    b.root(f);
    b.finish()
}

/// The pull on the plate apart: η·A·u/d.
fn pull(eta: Q<MilliPascalSecond>, u: Q<CentimetrePerSecond>, d: Q<Millimetre>) -> Q<Newton> {
    (eta * Q::<SquareMetre>::new(PLATE_AREA) * u / d).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (eta, u, d) = (run.q(ETA_M), run.q(U_CM), run.q(D_MM));
    vec![
        Row::new("pull on the plate", run.q(F).to::<Millinewton>())
            .against(pull(eta, u, d).to())
            .row(),
        Row::new("stress between layers", run.q(STRESS))
            .against((eta * u / d).to())
            .row(),
        Row::new("slope of the speed", run.q(SLOPE))
            .against((u / d).to())
            .row(),
        // The layer halfway across moves at half the plate's speed (Couette's line).
        Row::new(
            "speed halfway across",
            halfway(run).to::<CentimetrePerSecond>(),
        )
        .against(u * 0.5)
        .row(),
        // The kernel's number, in seconds (SI by construction).
        Row::new("time", Q::<Second>::from_si(run.t())).row(),
    ]
}

/// The layers' speed halfway across the gap, read from the form at y = d/2.
fn halfway(run: &Run) -> Q<MetrePerSecond> {
    let half = run.q(D_MM).to::<Metre>().value() / 2.;
    // The kernel's number, in metres a second (SI by construction).
    Q::from_si(
        run.form
            .named(ACROSS_V.name)
            .map_or(0., |i| run.value_at(i, [half, 0., 0.])),
    )
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The floor, the stage units a millimetre of the gap, the plate's drawn width and where the
/// dye starts; stage units a metre along.
const FLOOR: f32 = 0.75;
const ACROSS: f32 = 0.045;
const START: f32 = 0.3;
const PLATE_W: f32 = 0.24;
const ALONG: f32 = 0.6;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let top = FLOOR - ACROSS * run.q(D_MM).value() as f32;
    let x = START + ALONG * run.q(X).value() as f32;
    algebra::places(
        run,
        &[
            ETA_M.at([0.15, (top + FLOOR) / 2.]),
            U_CM.at([x + PLATE_W / 2. + 0.06, top - 0.05]),
            D_MM.at([0.08, (top + FLOOR) / 2.]),
            SLOPE.at([START + 0.05, (top + FLOOR) / 2.]),
            STRESS.at([x, top + 0.02]),
            AREA.at([x, top - 0.05]),
            F.at([x + PLATE_W / 2. + 0.1, top - 0.03]),
            X.at([(START + x) / 2., top - 0.07]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The floor; the liquid in the gap as deep as the model's d; the plate on it, moved on by
    // the model's x; the dye line drawn at the start, each layer of it carried as far as its
    // speed, a share y/d of the plate's; the pull on the plate, as long as the model's F
    // against the most the sliders allow (on a square-root scale).
    let gap = ACROSS * run.q(D_MM).value() as f32;
    let top = FLOOR - gap;
    let x = START + ALONG * run.q(X).value() as f32;
    kit::support(stage, [0.05, FLOOR], [0.95, FLOOR], 1.);
    kit::block(stage, [0.05, top], [0.95, FLOOR], ink::GOLD, 0.);
    kit::block(
        stage,
        [x - PLATE_W / 2., top - 0.02],
        [x + PLATE_W / 2., top],
        ink::MUTED,
        0.,
    );
    let dye: Vec<[f32; 2]> = (0..=20)
        .map(|i| {
            let share = i as f32 / 20.;
            [START + (x - START) * share, FLOOR - gap * share]
        })
        .collect();
    kit::glow_path(stage, &dye, 0.003, ink::VIOLET, 0.9);
    stage.line(
        [START, FLOOR],
        [START, top],
        kit::pen::HAIR,
        ink::DIM,
        0.7,
        0.,
    );
    for i in 1..5 {
        let share = i as f32 / 5.;
        let y = FLOOR - gap * share;
        let len = 0.1 * share * (run.q(U_CM) / PLATE.max()).to::<Pure>().value() as f32;
        if len > 1e-3 {
            stage.arrow(
                [0.75, y],
                [0.75 + len, y],
                kit::pen::FINE,
                ink::COOL,
                0.85,
                0.2,
            );
        }
    }
    let most = pull(ETA.max(), PLATE.max(), GAP.min()).value();
    let f = run.q(F).value();
    let len = 0.03 + 0.12 * (f / most).max(0.).sqrt() as f32;
    stage.arrow(
        [x + PLATE_W / 2., top - 0.01],
        [x + PLATE_W / 2. + len, top - 0.01],
        kit::pen::BOLD,
        ink::HOT,
        1.,
        0.5,
    );
    stage.tag(
        [0.5, FLOOR + 0.08],
        "violet: the dye line; blue: the layers' speeds; red: the pull",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (eta, u) = (run.q(ETA_M), run.q(U_CM));
    let top = pull(eta, u, GAP.min()).to::<Millinewton>().value();
    Graph::<Millimetre, Millinewton>::new(
        Axis::new("gap", 0., 10.),
        Axis::new("pull on the plate", 0., top),
    )
    .law(move |d| pull(eta, u, d).to())
    .now((run.q(D_MM), run.q(F).to()), ink::HOT)
    .done()
}

pub static VISCOSITY_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(viscosity_form, rows, draw, plot, places)
};

pub const VISCOSITY: crate::Lens = crate::Lens {
    scale: Some(-3),
    offer: Some(offered),
    formula: Some("viscosity"),
    params: VISCOSITY_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Draw the dye again"),
    ..crate::phys::spine::lens_of("viscosity", "4B", |_| {
        Box::new(Algebra::new(&VISCOSITY_SPEC, VISCOSITY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn dragged(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&VISCOSITY_SPEC, VISCOSITY_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        m.step(crate::dt!(1. / 60.));
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_pull_is_eta_a_u_over_d() {
        for (mpas, cms, mm) in [(300., 5., 4.), (1., 20., 0.5), (1500., 1., 10.)] {
            let m = dragged(&[mpas, cms, mm], None);
            // Apart, in SI: F = η·A·u/d with A = 0.01 m².
            let f = mpas * 1e-3 * 0.01 * (cms / 100.) / (mm / 1000.);
            assert!((m.run.q(F).value() / f - 1.).abs() < 1e-12, "{f}");
            for o in m.observables() {
                assert!(o.off().is_none_or(|x| x < 1e-9), "{}", o.name());
            }
        }
        // Half the gap, twice the pull.
        let wide = dragged(&[300., 5., 4.], None).run.q(F).value();
        let thin = dragged(&[300., 5., 2.], None).run.q(F).value();
        assert!((thin / wide - 2.).abs() < 1e-12);
    }

    #[test]
    fn taking_away_the_slope_leaves_no_pull() {
        // The one part: the partial derivative's slope across the gap.
        let m = dragged(&[300., 5., 4.], Some(1));
        assert!(
            row(&m, "pull on the plate")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
    }
}
