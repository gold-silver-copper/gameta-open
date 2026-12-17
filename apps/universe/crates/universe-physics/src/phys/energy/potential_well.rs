//! A bead on a wire bent into two wells, made of its formulas: its energy of place is
//! U = E₀·((x/L)² − 1)², lowest at x = ±L; the wire pushes it downhill, F = −dU/dx; let go near
//! a bottom it swings about it, and near the bottom the well is a parabola whose curvature,
//! U″ = 8E₀/L², sets the swing's period, 2π/√(U″/m).

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::calculus::{least_on, tangent_line};
use crate::math::number::{square_root, squared};
use crate::math::series::taylor_sum;
use crate::phys::energy::stored_against;
use crate::phys::kinematics::measure::{crossing, kept, mean};
use crate::phys::letters::{A, F, L, M, OMEGA, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const DEPTH: Slider<Joule> = Slider::new(0, Range::new("well's depth", 0.5, 4., 2.));
const HALF: Slider<Metre> = Slider::new(
    1,
    Range::new("bottom's distance from the middle", 0.3, 0.8, 0.5),
);
const OFF: Slider<Metre> = Slider::new(2, Range::new("let go from the bottom", -0.1, 0.1, 0.05));

pub const POTENTIAL_WELL_PARAMS: &[Param] = &[DEPTH.param, HALF.param, OFF.param];

const E0: Letter<Joule> = Letter::new("E₀");
const U0: Letter<Metre> = Letter::new("u₀");
const Q_: Letter<Pure> = Letter::new("x/L");
const W: Letter<Pure> = Letter::new("(x/L)² − 1");
const U: Letter<Joule> = Letter::new("U");
const CURVE: Letter<NewtonPerMetre> = Letter::new("U″");
const PERIOD: Letter<Second> = Letter::new("T");
const KEPT: Letter<Joule> = Letter::new("−∫F·v dt");

/// The bead's mass.
const MASS: f64 = 1.;

/// x = ∫v dt from L + u₀; U = E₀((x/L)² − 1)²; F = −4E₀(x/L)((x/L)² − 1)/L; a = F/m;
/// U″ = 8E₀/L², ω = √(U″/m), T = 2π/ω.
pub fn potential_well_form() -> Form {
    let b = Build::<Second>::new();
    let e0 = b.slider(DEPTH, E0);
    let l = b.slider(HALF, L);
    let u0 = b.slider(OFF, U0);
    let m = b.constant_as(MASS, M);
    let start = b.sum(&[l, u0]);
    let x = b.named(b.integral::<Metre>(Some(start)), X);
    let v = b.integral_as(V);
    let q = b.named(x / l, Q_);
    let one = b.number(1.);
    let q2 = squared(&b, q);
    let w = b.named(q2 - one, W);
    b.named(b.mul3(e0, w, w), U);
    let four = b.number(-4.);
    let f = b.named(b.mul4(four, e0, q, w) / l, F);
    b.term(f, "the well's slope, downhill");
    let a = b.named(f / m, A);
    let eight = b.number(8.);
    let l2 = squared(&b, l);
    b.join(l2, q2);
    let curve = b.named(b.mul(eight, e0) / l2, CURVE);
    let omega = b.named(square_root(&b, curve / m), OMEGA);
    let tau = b.constant::<Pure>(std::f64::consts::TAU, "2π");
    b.hush(tau);
    b.named(tau / omega, PERIOD);
    b.feed(v, a);
    b.feed(x, v);
    // The energy kept against the wire's push since let go, by potential energy's own law.
    let kept = stored_against(&b, Vector::new(&b, [f]), Vector::new(&b, [v]));
    b.named(kept, KEPT);
    b.root(x);
    b.finish()
}

/// The times the bead crossed the bottom going out, from the places kept.
fn crossings(run: &Run) -> Vec<Q<Second>> {
    let l = HALF.read(&run.params);
    kept::<Second, Metre>(run, X)
        .windows(2)
        .filter_map(|w| crossing(w, l, true))
        .collect()
}

/// The last whole swing: its period, and where its middle was (the mean place over it).
fn swing(run: &Run) -> Option<(Q<Second>, Q<Metre>)> {
    let c = crossings(run);
    let [.., a, b] = c.as_slice() else {
        return None;
    };
    let xs: Vec<Q<Metre>> = kept::<Second, Metre>(run, X)
        .into_iter()
        .filter(|(t, _)| t >= a && t <= b)
        .map(|(_, x)| x)
        .collect();
    Some((*b - *a, mean(&xs)?))
}

/// Where the bead rests on the mean, the last second, from the places kept.
fn middle(run: &Run) -> Option<Q<Metre>> {
    let xs = kept::<Second, Metre>(run, X);
    let (now, _) = xs.last().copied()?;
    let last: Vec<Q<Metre>> = xs
        .into_iter()
        .filter(|(t, _)| *t > now - SECOND)
        .map(|(_, x)| x)
        .collect();
    if now < SECOND {
        return None;
    }
    mean(&last)
}

/// The time the bead's resting place is averaged over.
const SECOND: Q<Second> = Q::new(1.);

fn after(run: &mut Run) {
    if run.t() > 15. {
        run.restart();
    }
}

/// The well's energy of place at x, worked apart: E₀·((x/L)² − 1)².
fn shape_at(run: &Run, x: f64) -> f64 {
    let (e0, l) = (
        DEPTH.read(&run.params).value(),
        HALF.read(&run.params).value(),
    );
    shape(e0, l, x)
}

fn rows(run: &Run) -> Vec<Observable> {
    let l = HALF.read(&run.params);
    let (e0, lv) = (DEPTH.read(&run.params).value(), l.value());
    let x = run.q(X).value();
    let joule: Q<Joule> = Q::new(1.);
    let metre: Q<Metre> = Q::new(1.);
    let newton: Q<Newton> = Q::new(1.);
    // U about the bottom by its Taylor polynomial: U(L) = U′(L) = 0, U″ = 8E₀/L²,
    // U‴ = 24E₀/L³, U⁗ = 24E₀/L⁴ (a quartic: four terms are all of it).
    let derivatives = [
        0.,
        0.,
        8. * e0 / lv.powi(2),
        24. * e0 / lv.powi(3),
        24. * e0 / lv.powi(4),
    ];
    let by_taylor = joule * taylor_sum(&derivatives, x - lv);
    // The bottom, where U is least, by the extrema's own law.
    let bottom = metre * least_on(|s| shape_at(run, s), 0.2 * lv, 2. * lv, 32);
    // Near the bottom the push is the tangent line −U″·(x − L), by linearization's own law.
    let curve = 8. * e0 / lv.powi(2);
    let near = newton * tangent_line(0., -curve, lv, x);
    let at_start = joule * shape_at(run, lv + OFF.read(&run.params).value());
    let mut out = vec![
        Row::new("place", run.q(X)).row(),
        Row::new("energy of place, by Taylor at the bottom", by_taylor)
            .against(run.q(U))
            .row(),
        Row::new("the well's bottom, where U is least", bottom)
            .against(l)
            .row(),
        Row::new("the push near the bottom, a line", near)
            .against(newton * (-curve * (x - lv)))
            .row(),
        Row::new("kept against the push since let go", run.q(KEPT))
            .against(run.q(U) - at_start)
            .row(),
    ];
    // The curvature's period, against the last whole swing's. No whole swing: two upward
    // crossings come within two periods of any start, so none by two and a half of the
    // curvature's periods is none found.
    let period = Row::new("period from the curvature", run.q(PERIOD));
    match swing(run) {
        Some((t, mid)) => {
            out.push(Row::new("where it swings about", mid).against(l).row());
            out.push(period.against(t).row());
        }
        None => {
            if let Some(mid) = middle(run) {
                out.push(Row::new("where it swings about", mid).against(l).row());
            }
            out.push(
                period
                    .against(run.q(PERIOD))
                    .row()
                    .none_by(run.t(), 2.5 * run.q(PERIOD).value()),
            );
        }
    }
    out
}

const MIDDLE: f32 = 0.8;
const SCALE: f32 = 0.55;
const FLOOR: f32 = 0.8;
/// Stage units a joule.
const HIGH: f32 = 0.1;

fn to_stage(x: f64, u: f64) -> [f32; 2] {
    [MIDDLE + x as f32 * SCALE, FLOOR - u as f32 * HIGH]
}

fn shape(e0: f64, l: f64, x: f64) -> f64 {
    let w = (x / l).powi(2) - 1.;
    e0 * w * w
}

fn draw(run: &Run, stage: &mut Stage) {
    let (e0, l) = (run.q(E0).value(), run.q(L).value());
    // The wire: the well's shape, as far as it stays on the stage.
    let reach = (1.3 / SCALE as f64).min(l * (1. + (6. / e0).sqrt()).sqrt());
    let pts: Vec<[f32; 2]> = (0..=200)
        .map(|i| {
            let x = -reach + 2. * reach * f64::from(i) / 200.;
            to_stage(x, shape(e0, l, x))
        })
        .collect();
    kit::glow_path(stage, &pts, 0.0015, ink::MUTED, 0.9);
    // The bead where the model has it, and the wire's push on it, its sign the model's.
    let (x, u) = (run.q(X).value(), run.q(U).value());
    let at = to_stage(x, u);
    stage.disc(at, 0.018, ink::WARM, 1., 0.3);
    let f = run.q(F).value() as f32;
    kit::push(stage, [at[0], at[1] - 0.05], [f * 0.01, 0.], ink::HOT);
    // The two bottoms.
    for side in [-1., 1.] {
        let p = to_stage(side * l, 0.);
        stage.line(
            [p[0], p[1] + 0.01],
            [p[0], p[1] + 0.04],
            kit::pen::FINE,
            ink::DIM,
            1.,
            0.,
        );
    }
    stage.tag(
        to_stage(0., -0.6),
        format!("bottoms at ±{} m", crate::short(l)),
        ink::DIM,
        Anchor::Middle,
    );
    kit::note(
        stage,
        "the wire's shape is the bead's energy of place; red: the wire's push",
    );
}

/// The place against the time: near the bottom, the parabola's swing L + u₀ cos ωt.
fn plot(run: &Run) -> Plot {
    let v = &run.params;
    let (e0, l, u0) = (DEPTH.read(v), HALF.read(v), OFF.read(v));
    let w: Q<RadianPerSecond> = (e0 * 8. / (l * l * Q::<Kilogram>::new(MASS))).sqrt().to();
    Graph::<Second, Metre>::new(
        Axis::new("time", 0., 4.),
        Axis::new(
            "place",
            HALF.min().value() - 0.12,
            HALF.max().value() + 0.12,
        ),
    )
    .law(|t| l + u0 * (w * t).to::<Radian>().value().cos())
    .measured("the bead", Trace::Line, kept(run, X), ink::WARM)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (e0, l) = (run.q(E0).value(), run.q(L).value());
    let x = run.q(X).value();
    let at = to_stage(x, shape(e0, l, x));
    let bottom = to_stage(l, 0.);
    algebra::places(
        run,
        &[
            X.at([at[0], at[1] + 0.04]),
            V.at([at[0] + 0.04, at[1] - 0.02]),
            F.at([at[0], at[1] - 0.05]),
            A.at([at[0] + 0.05, at[1] - 0.08]),
            U.at([at[0] - 0.05, at[1]]),
            M.at(at),
            Q_.at([at[0], FLOOR + 0.06]),
            W.at([at[0], FLOOR + 0.1]),
            L.at([bottom[0], bottom[1] + 0.05]),
            E0.at(to_stage(0., e0)),
            U0.at([bottom[0] + 0.05, bottom[1] + 0.05]),
            CURVE.at([bottom[0], bottom[1] + 0.1]),
            OMEGA.at([bottom[0] + 0.05, bottom[1] + 0.12]),
            PERIOD.at([bottom[0] + 0.1, bottom[1] + 0.1]),
        ],
    )
}

pub static POTENTIAL_WELL_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(potential_well_form, rows, draw, plot, places)
};

pub const POTENTIAL_WELL: crate::Lens = crate::Lens {
    scale: Some(0),
    params: POTENTIAL_WELL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::phys::spine::lens_of("potential-well", "4A", |_| {
        Box::new(Algebra::new(&POTENTIAL_WELL_SPEC, POTENTIAL_WELL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn let_go(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&POTENTIAL_WELL_SPEC, POTENTIAL_WELL_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn a_small_swing_centres_on_the_bottom_at_the_parabolas_period() {
        for (e0, l, u0) in [(2., 0.5, 0.05), (4., 0.3, -0.02), (0.5, 0.8, 0.05)] {
            let r = let_go(&[e0, l, u0], None, 360);
            // 2π √(m L²/8E₀), worked here.
            let small = std::f64::consts::TAU * (MASS * l * l / (8. * e0)).sqrt();
            let (period, mid) = swing(&r.run).map_or((0., 0.), |(p, m)| (p.value(), m.value()));
            assert!(
                (period - small).abs() < 0.02 * small,
                "{e0} {l}: {period} {small}"
            );
            assert!((mid - l).abs() < 0.02 * l, "{e0} {l}: {mid}");
            assert!((r.run.q(PERIOD).value() - small).abs() < 1e-9);
        }
    }

    #[test]
    fn without_the_slope_or_the_curvature_a_row_breaks() {
        // No slope: the bead stays where it was let go, off the bottom.
        let form = potential_well_form();
        let slope = form.parts().iter().position(|&i| {
            form.nodes
                .get(i)
                .and_then(|n| n.part)
                .is_some_and(|p| p.name == "the well's slope, downhill")
        });
        let r = let_go(&[2., 0.5, 0.05], slope, 120);
        assert!((r.run.q(X).value() - 0.55).abs() < 1e-12);
        assert!((middle(&r.run).map_or(0., Q::value) - 0.55).abs() < 1e-9);
        // No root: no turning rate from the curvature.
        let k = crate::phys::kinematics::measure::switch_of(&potential_well_form(), "roots");
        let r = let_go(&[2., 0.5, 0.05], k, 1);
        assert!(k.is_some() && r.run.q(OMEGA).value().abs() < 1e-12);
    }
}
