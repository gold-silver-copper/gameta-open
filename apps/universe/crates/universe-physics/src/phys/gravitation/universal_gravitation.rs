//! Two lead balls of Cavendish's balance, seen from above, made of their formulas: the large
//! ball's place from the small one r⃗ = (x, y) = r·(cos φ, sin φ); the pull F = G·M·m/r²,
//! a power of the distance in a rational function; its parts along x and y, F·x/r and F·y/r,
//! pointing from the small ball to the large. The large ball is pulled back as hard.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::functions::rational_at;
use crate::math::linear::toward;
use crate::math::number::squared;
use crate::phys::constants::GRAVITATION;
use crate::phys::dynamics::{accel, centripetal_of};
use crate::phys::letters::{F, FX, FY, R, X, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const BIG: Slider<Kilogram> = Slider::new(0, Range::new("large ball's mass", 10., 200., 158.));
const SMALL: Slider<Kilogram> = Slider::new(1, Range::new("small ball's mass", 0.1, 2., 0.73));
const APART: Slider<Centimetre> =
    Slider::new(2, Range::new("centres apart", 20., 60., 23.).sym("r"));
const BEARING: Slider<Degree> = Slider::new(
    3,
    Range::new("large ball's bearing", -90., 180., 30.).sym("φ"),
);

pub const GRAVITATION_PARAMS: &[Param] = &[BIG.param, SMALL.param, APART.param, BEARING.param];

/// The letters of the form, each with the unit it is read in.
const BM: Letter<Kilogram> = Letter::new("m_1");
const SM: Letter<Kilogram> = Letter::new("m_2");
const R_CM: Letter<Centimetre> = Letter::new("r in cm");
const PHI_DEG: Letter<Degree> = Letter::new("φ in °");
const PHI: Letter<Radian> = Letter::new("φ");
const GC: Letter<NewtonMetreSquaredPerKilogramSquared> = Letter::new("G");
const R2: Letter<SquareMetre> = Letter::new("r²");
const AS: Letter<MetrePerSecondSquared> = Letter::new("a_2");

/// Lead's density, kg/m³, for the balls' drawn sizes.
const LEAD: f64 = 11_340.;

/// A node of a distance squared, and of what pulls over it.
type Squared<'b, L> = N<'b, <L as Times<L>>::Out>;
type OverSquare<'b, D, L> = N<'b, <D as Per<<L as Times<L>>::Out>>::Out>;

/// The inverse square, as this lens makes its pull: what pulls, over the distance squared,
/// `top / r²` (the square by the power's own law); the distance squared and the pull. A lens
/// pulled by gravity is made of this.
pub fn inverse_square<'b, T: Unit, D, L>(
    b: &'b Build<T>,
    top: N<'b, D>,
    r: N<'b, L>,
) -> (Squared<'b, L>, OverSquare<'b, D, L>)
where
    L: Times<L>,
    D: Per<<L as Times<L>>::Out>,
{
    let r2 = squared(b, r);
    (r2, top / r2)
}

/// [`inverse_square`] as a part of another lens, its pull marked there as this lens: its own
/// law, run.
pub fn inverse_square_part<'b, T: Unit, D, L>(
    b: &'b Build<T>,
    top: N<'b, D>,
    r: N<'b, L>,
    name: &'static str,
) -> (Squared<'b, L>, OverSquare<'b, D, L>)
where
    L: Times<L>,
    D: Per<<L as Times<L>>::Out>,
{
    b.entry("universal-gravitation", || {
        let (r2, f) = inverse_square(b, top, r);
        b.mark(f, name, 0., Some("universal-gravitation"));
        (r2, f)
    })
}

/// r = r in cm · 1/100, φ = φ in ° · π/180; the large ball's place, the arrow of length r at
/// φ (the vector's own law); F = G·M·m/r²; the pull, the arrow of length F at φ; the small
/// ball's acceleration, F/m, by the second law's. The root is F.
pub fn gravitation_form() -> Form {
    let b = Build::<Second>::new();
    let big = b.slider(BIG, BM);
    let small = b.slider(SMALL, SM);
    let rcm = b.slider(APART, R_CM);
    let r = b.named(b.scaled(rcm, &[b.convert(1e-2)]), R);
    let deg = b.slider(BEARING, PHI_DEG);
    let phi = b.named(
        b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]),
        PHI,
    );
    let [x, y] = toward(&b, r, phi).xs;
    b.named(x, X);
    b.named(y, Y);
    let g = b.constant_as(GRAVITATION.value(), GC);
    let (r2, f) = inverse_square(&b, b.mul3(g, big, small), r);
    b.named(r2, R2);
    let f = b.named(f, F);
    let [fx, fy] = toward(&b, f, phi).xs;
    // One part, the vector's own law, however often it is used: the ball's place and the
    // pull along the line between are taken away together.
    b.join(x, fx);
    b.join(y, fx);
    b.named(fx, FX);
    b.named(fy, FY);
    b.named(accel(&b, f, small), AS);
    b.root(f);
    b.finish()
}

/// The pull the small ball would need to go round the large one at r, at the speed √(G·M/r),
/// by the centripetal force's own law.
fn circle_pull(run: &Run) -> Q<Newton> {
    let r = run.q(R_CM).to::<Metre>();
    let v: Q<MetrePerSecond> = (GRAVITATION * run.q(BM) / r).sqrt().to();
    centripetal_of(run.q(SM), v, r)
}

/// The pull apart: G·M·m/r².
fn pull(big: Q<Kilogram>, small: Q<Kilogram>, r: Q<Centimetre>) -> Q<Newton> {
    let r = r.to::<Metre>();
    (GRAVITATION * big * small / (r * r)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let f = pull(run.q(BM), run.q(SM), run.q(R_CM));
    let newton: Q<Newton> = Q::new(1.);
    let gmm = (GRAVITATION * run.q(BM) * run.q(SM)).value();
    let rm = run.q(R_CM).to::<Metre>().value();
    let phi = run.q(PHI_DEG);
    let (fx, fy) = (run.q(FX), run.q(FY));
    let size: Q<Newton> = (fx * fx + fy * fy).sqrt().to();
    let r = run.q(R_CM).to::<Metre>();
    vec![
        // The large ball's place, the arrow of length r at φ, worked apart.
        Row::new("large ball along x", run.q(X))
            .against(r * phi.cos())
            .row(),
        Row::new("large ball along y", run.q(Y))
            .against(r * phi.sin())
            .row(),
        Row::new("pull", run.q(F)).against(f).row(),
        Row::new("pull along x", fx).against(f * phi.cos()).row(),
        Row::new("pull along y", fy).against(f * phi.sin()).row(),
        Row::new("size of the pull's arrow", size).against(f).row(),
        Row::new("small ball's acceleration", run.q(AS))
            .against((f / run.q(SM)).to())
            .row(),
        // G·M·m over r², a rational function of r, by its own law.
        Row::new(
            "G·M·m/r², a rational function of r",
            newton * rational_at(&[gmm], &[0., 0., 1.], rm),
        )
        .against(f)
        .row(),
        // Going round the large ball at r, at the speed √(G·M/r), it would need just this pull.
        Row::new("the pull a circle at r needs", circle_pull(run))
            .against(f)
            .row(),
    ]
}

/// The small ball's place on the stage and stage units a metre.
const SMALL_AT: [f32; 2] = [0.5, 0.5];
const SCALE: f32 = 0.7;

/// A lead ball's radius on the stage.
fn radius(m: Q<Kilogram>) -> f32 {
    let r = (3. * m.value() / (4. * std::f64::consts::PI * LEAD)).cbrt();
    SCALE * r as f32
}

/// The large ball's place on the stage.
fn big_at(run: &Run) -> [f32; 2] {
    let (x, y) = (run.q(X).value() as f32, run.q(Y).value() as f32);
    [SMALL_AT[0] + SCALE * x, SMALL_AT[1] - SCALE * y]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = big_at(run);
    let mid = [(p[0] + SMALL_AT[0]) / 2., (p[1] + SMALL_AT[1]) / 2.];
    algebra::places(
        run,
        &[
            BM.at(p),
            SM.at(SMALL_AT),
            R_CM.at([mid[0] + 0.03, mid[1] + 0.03]),
            R.at([mid[0] - 0.03, mid[1] - 0.03]),
            R2.at([mid[0], mid[1] + 0.06]),
            PHI_DEG.at([SMALL_AT[0] + 0.08, SMALL_AT[1] + 0.03]),
            PHI.at([SMALL_AT[0] + 0.1, SMALL_AT[1] - 0.01]),
            X.at([p[0], SMALL_AT[1] + 0.04]),
            Y.at([p[0] + 0.04, (p[1] + SMALL_AT[1]) / 2.]),
            GC.at([SMALL_AT[0] - 0.12, SMALL_AT[1] - 0.12]),
            F.at([SMALL_AT[0] - 0.06, SMALL_AT[1] - 0.06]),
            FX.at([SMALL_AT[0] + 0.04, SMALL_AT[1] + 0.1]),
            FY.at([SMALL_AT[0] - 0.1, SMALL_AT[1] - 0.02]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The two balls from above, each as big as lead of its mass; the line between their
    // centres; on the small ball the model's pull (Fx, Fy), on the large one the same
    // reversed, each as long as the pull against the strongest the sliders allow (on a
    // square-root scale); the pull's parts along x and y, fine, on the small ball.
    let p = big_at(run);
    stage.line(SMALL_AT, p, kit::pen::HAIR, ink::DIM, 0.7, 0.);
    kit::ball(stage, p, radius(run.q(BM)), ink::MUTED, 0.2);
    kit::ball(stage, SMALL_AT, radius(run.q(SM)), ink::MUTED, 0.2);
    let most = pull(BIG.max(), SMALL.max(), APART.min()).value();
    let f = run.q(F).value();
    let k = if f > 0. {
        (0.03 + 0.15 * (f / most).sqrt()) as f32 / f as f32
    } else {
        0.
    };
    let (fx, fy) = (run.q(FX).value() as f32 * k, run.q(FY).value() as f32 * k);
    if fx.abs() + fy.abs() > 1e-3 {
        stage.arrow(
            SMALL_AT,
            [SMALL_AT[0] + fx, SMALL_AT[1] - fy],
            kit::pen::BOLD,
            ink::HOT,
            1.,
            0.5,
        );
        stage.arrow(p, [p[0] - fx, p[1] + fy], kit::pen::BOLD, ink::HOT, 1., 0.5);
    }
    if fx.abs() > 1e-3 {
        stage.arrow(
            SMALL_AT,
            [SMALL_AT[0] + fx, SMALL_AT[1]],
            kit::pen::FINE,
            ink::COOL,
            0.9,
            0.2,
        );
    }
    if fy.abs() > 1e-3 {
        stage.arrow(
            SMALL_AT,
            [SMALL_AT[0], SMALL_AT[1] - fy],
            kit::pen::FINE,
            ink::COOL,
            0.9,
            0.2,
        );
    }
    stage.tag(
        [SMALL_AT[0], SMALL_AT[1] + 0.3],
        "red: the pull on each; blue: its parts along x and y",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (big, small) = (run.q(BM), run.q(SM));
    let top = pull(big, small, APART.min()).value() * 1.1;
    Graph::<Centimetre, Newton>::new(
        Axis::new("centres apart", 0., 60.),
        Axis::new("pull", 0., top),
    )
    .law(move |r| pull(big, small, r))
    .now((run.q(R_CM), run.q(F)), ink::HOT)
    .done()
}

pub static GRAVITATION_SPEC: Spec = Spec::new(gravitation_form, rows, draw, plot, places);

/// Where this lens offers its law as a part of another's form: its one entry point,
/// [`inverse_square_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let top = b.constant_as(1., F);
    let r = b.constant_as(1., R);
    inverse_square_part(&b, top, r, "universal gravitation");
    b.finish()
}
pub const UNIVERSAL_GRAVITATION: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("newton-gravitation"),
    params: GRAVITATION_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("universal-gravitation", "4A", |_| {
        Box::new(Algebra::new(&GRAVITATION_SPEC, GRAVITATION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Every node the power's or the vector's law makes in the form is read by a row (the large ball's place
    /// too, though joined to a node another row reads): asked wrong alone, a row leaves its law.
    #[test]
    fn every_part_made_in_the_form_is_read_by_a_row() {
        let unread = crate::gate::instances_unread(&UNIVERSAL_GRAVITATION);
        assert!(unread.is_empty(), "{unread:?}");
    }

    fn balls(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&GRAVITATION_SPEC, GRAVITATION_PARAMS);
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
    fn the_pull_is_g_m_m_over_r_squared_along_the_line_between() {
        for (big, small, cm, deg) in [
            (158., 0.73, 23., 30.),
            (10., 2., 60., 200.),
            (200., 0.1, 20., 90.),
        ] {
            let m = balls(&[big, small, cm, deg], None);
            // Apart: F = 6.6743e-11·M·m/r², along (cos φ, sin φ).
            let r = cm / 100.;
            let f = 6.674_30e-11 * big * small / (r * r);
            let a = f64::to_radians(deg);
            assert!((m.run.q(F).value() / f - 1.).abs() < 1e-12, "{f}");
            assert!((m.run.q(FX).value() - f * a.cos()).abs() < 1e-12 * f);
            assert!((m.run.q(FY).value() - f * a.sin()).abs() < 1e-12 * f);
        }
        // Twice as far: a quarter of the pull.
        let near = balls(&[158., 0.73, 20., 0.], None).run.q(F).value();
        let far = balls(&[158., 0.73, 40., 0.], None).run.q(F).value();
        assert!((far / near - 0.25).abs() < 1e-12);
    }

    #[test]
    fn taking_away_each_part_breaks_a_row() {
        // The parts in the order marked: r², the arrows (the place's with the pull's), a.
        for (i, name) in [
            (0, "pull"),
            (1, "pull along x"),
            (2, "small ball's acceleration"),
        ] {
            let m = balls(&[158., 0.73, 23., 30.], Some(i));
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.5),
                "{i}"
            );
        }
    }
}
