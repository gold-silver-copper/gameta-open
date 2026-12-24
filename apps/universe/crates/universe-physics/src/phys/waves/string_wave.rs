//! A pulse along a taut string, made of its formulas: the string as pieces, each pulled by
//! its two neighbours, w = ∫ (T/μ)·(u before + u after − 2u)/Δx² dt and u = ∫ w dt, its left
//! end flicked up and back once. The pulse runs along at √(T/μ).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::wave_pull;
use crate::math::number::square_root;
use crate::math::vector_calculus::slope_along;
use crate::phys::dynamics::accel;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const TENSION: Slider<Newton> = Slider::new(0, Range::new("tension", 10., 200., 60.));
const MASS_A_METRE: Slider<GramPerMetre> =
    Slider::new(1, Range::new("mass a metre", 5., 100., 20.).log());

pub const STRING_WAVE_PARAMS: &[Param] = &[TENSION.param, MASS_A_METRE.param];

/// The string's pieces and length (m); the two places the pulse is watched at (m); the
/// flick's height (mm) and how long a stretch of string it lifts at once (m).
const PIECES: usize = 80;
const LONG: f64 = 2.;
const WATCH: [f64; 2] = [0.5, 1.5];
const FLICK: f64 = 10.;
const FLICK_LONG: f64 = 0.3;

/// The letters of the form, each with the unit it is read in.
const T: Letter<Newton> = Letter::new("T");
const MU: Letter<GramPerMetre> = Letter::new("μ");
const U: Letter<Millimetre> = Letter::new("u");
const W: Letter<MillimetrePerSecond> = Letter::new("w");
const DX: Letter<Metre> = Letter::new("Δx");
const V: Letter<MetrePerSecond> = Letter::new("v");

/// The speed of a wave along a string of tension `t` and mass a metre `mu`: √(T/μ).
pub fn string_speed(t: Q<Newton>, mu: Q<GramPerMetre>) -> Q<MetrePerSecond> {
    (t / mu).sqrt().to()
}

/// The speed along a string of tension `t` and mass a metre `mu`: v = √(T/μ) (the root's own).
fn speed_in<'b>(
    b: &'b Build<Second>,
    t: N<'b, Force>,
    mu: N<'b, LinearDensity>,
) -> N<'b, Velocity> {
    square_root(b, t / mu)
}

/// A string wave's own law, as a part of another lens's form: the speed a wave runs along a
/// string of tension `t` and mass a metre `mu`, v = √(T/μ), marked there as this lens.
pub fn speed_on<'b>(
    b: &'b Build<Second>,
    t: N<'b, Force>,
    mu: N<'b, LinearDensity>,
) -> N<'b, Velocity> {
    b.entry("string-wave", || {
        let v = speed_in(b, t, mu);
        b.mark(
            v,
            "the string's wave speed, √(T/μ)",
            0.,
            Some("string-wave"),
        );
        v
    })
}

/// [`speed_on`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    speed_on(
        &b,
        b.constant::<Newton>(60., "T"),
        b.constant::<GramPerMetre>(20., "μ"),
    );
    b.finish()
}

/// Each piece pulled by its two neighbours, T·(u before + u after − 2u)/Δx, over its mass μ·Δx
/// (Newton's second law's own); the left end flicked up and back by the hand, eased up to A
/// over 2σ and down over 2σ; v = √(T/μ) (the root's own), the cards' speed.
pub fn string_wave_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(PIECES - 1));
    let t = b.slider(TENSION, T);
    let mu_g = b.slider(MASS_A_METRE, MU);
    let mu = mu_g / b.convert(1000.);
    let dx = b.constant_as(LONG / PIECES as f64, DX);
    let j = b.site();
    let u = b.integral::<Millimetre>(None);
    let u = b.named(u, U);
    let w = b.integral::<MillimetrePerSecond>(None);
    let w = b.named(w, W);
    b.feed(u, w);
    // The left end flicked once: eased up to A and back, each in 2σ (r²·(3 − 2r) of the way
    // after r of the time: no corner for the pieces to scatter), seen by the first piece; σ as
    // long as the string takes to carry it a stretch FLICK_LONG.
    let stretch = b.constant::<Metre>(FLICK_LONG, "flick");
    let height = b.constant::<Millimetre>(FLICK, "A");
    b.hush(stretch);
    b.hush(height);
    let v = b.named(speed_in(&b, t, mu), V);
    let wide = stretch / v;
    let s = b.t() / wide;
    let (two, three, four) = (b.number(2.), b.number(3.), b.number(4.));
    let eased = |r: N<'_, One>| b.mul(b.mul(r, r), three - b.mul(two, r));
    let rising = b.mul(eased(s / two), b.less(s, two));
    let falling = b.mul(eased((four - s) / two), b.less(s, four) - b.less(s, two));
    let flick = b.mul(height, b.sum(&[rising, falling]));
    b.term(flick, "the flick");
    let first = b.less(j, b.number(1.5));
    let before = b.sum(&[b.neighbour(u, -1, "u before"), b.mul(first, flick)]);
    let after = b.neighbour(u, 1, "u after");
    // T·∂²u/∂x² (the wave equation's own pull, by the Laplacian on the lattice) on a piece Δx
    // long is the force on it; over its mass μ·Δx (Newton's second law's own).
    let pull = wave_pull(&b, t, u, &[before, after], dx);
    let a = accel(&b, b.mul(pull, dx), b.mul(mu, dx));
    b.feed(w, a);
    b.root(u);
    b.finish()
}

/// The piece at a place along the string.
fn piece(x: f64) -> usize {
    ((x / LONG * PIECES as f64).round() as usize).saturating_sub(1)
}

/// The model's seconds a second of the viewer's: slowed so the pulse takes four seconds to
/// run the string's length, whatever its speed.
fn pace(run: &Run) -> f64 {
    LONG / string_speed(run.q(T), run.q(MU)).value().max(1e-9) / 4.
}

/// The two watched pieces' heights over time, one entry each a step, the nearer first.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    // A sample a step, until the plot's end.
    // Until the plot's end at the form's own speed, the cards' v.
    if run.log.last().is_some_and(|p| p[0] == t) || t > shown_at(run.q(V).value()) {
        return;
    }
    let u = run.along(run.form.root);
    for x in WATCH {
        run.log.push([t, u.get(piece(x)).copied().unwrap_or(0.)]);
    }
}

/// How long the plot shows: the flick and the pulse's run there, back and along again, at
/// the speed `v` (m/s); nothing while it is none.
fn shown_at(v: f64) -> f64 {
    if v > 0. {
        (8. * FLICK_LONG + 3. * LONG) / v
    } else {
        0.
    }
}

/// [`shown_at`] the law's speed, for the plot.
fn shown(run: &Run) -> f64 {
    shown_at(string_speed(run.q(T), run.q(MU)).value())
}

/// When the first crest passed the watched place `k`.
fn passed(run: &Run, k: usize) -> Option<f64> {
    let seen: Vec<[f64; 2]> = run.log.iter().skip(k).step_by(2).copied().collect();
    first_crest(&seen, 0.2 * FLICK)
}

/// The time of the first crest of samples (time, height) higher than `least`: its highest
/// before it fell back below half, between the samples by the parabola through the highest
/// and its two neighbours.
pub(super) fn first_crest(seen: &[[f64; 2]], least: f64) -> Option<f64> {
    let mut best = 0;
    for (i, p) in seen.iter().enumerate() {
        let top = seen.get(best).map_or(0., |b| b[1]);
        if p[1] > top {
            best = i;
        } else if top > least && p[1] < 0.5 * top {
            let at = |j: usize| seen.get(j).copied();
            let middle = at(best)?;
            return Some(match (best.checked_sub(1).and_then(at), at(best + 1)) {
                (Some(a), Some(c)) => vertex(a, middle, c).unwrap_or(middle[0]),
                _ => middle[0],
            });
        }
    }
    None
}

/// Where the parabola through three points is highest, if it opens downwards.
fn vertex([x0, y0]: [f64; 2], [x1, y1]: [f64; 2], [x2, y2]: [f64; 2]) -> Option<f64> {
    let d = (x0 - x1) * (x0 - x2) * (x1 - x2);
    let a = (x2 * (y1 - y0) + x1 * (y0 - y2) + x0 * (y2 - y1)) / d;
    let b = (x2 * x2 * (y0 - y1) + x1 * x1 * (y2 - y0) + x0 * x0 * (y1 - y2)) / d;
    let x = -b / (2. * a);
    (a < 0. && x.is_finite() && x >= x0 && x <= x2).then_some(x)
}

/// The pulse's speed: the distance between the watched places over the time between its
/// crest passing each.
fn measured(run: &Run) -> Option<f64> {
    let (a, b) = (passed(run, 0)?, passed(run, 1)?);
    let gap = (piece(WATCH[1]) - piece(WATCH[0])) as f64 * LONG / PIECES as f64;
    (b > a).then_some(gap / (b - a))
}

/// The near watched piece's heights over time (s, mm), joined straight between samples.
fn near_heights(run: &Run) -> Vec<[f64; 2]> {
    run.log.iter().step_by(2).copied().collect()
}

/// How fast the piece whose heights over time are `seen` rises at `t` (mm a second): the
/// heights joined straight between samples, their slope in time by the partial derivative's
/// own law.
fn rate_at(seen: &[[f64; 2]], t: f64) -> f64 {
    let joined = |t: f64| {
        let k = seen
            .partition_point(|p| p[0] <= t)
            .clamp(1, seen.len().max(2) - 1);
        match (seen.get(k - 1), seen.get(k)) {
            (Some(a), Some(b)) if b[0] > a[0] => a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]),
            (Some(a), _) => a[1],
            _ => 0.,
        }
    };
    slope_along(|p| joined(p[0]), [t, 0., 0.], 0)
}

/// How fast the near watched piece rose as the pulse lifted it through half the flick's
/// height (mm a second).
fn rising(run: &Run) -> Option<f64> {
    let seen = near_heights(run);
    let i = seen.iter().position(|p| p[1] >= 0.5 * FLICK)?;
    let ([t0, u0], [t1, u1]) = (*seen.get(i.checked_sub(1)?)?, *seen.get(i)?);
    let half = t0 + (t1 - t0) * (0.5 * FLICK - u0) / (u1 - u0).max(1e-12);
    Some(rate_at(&seen, half))
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = string_speed(run.q(T), run.q(MU));
    let mut out = Vec::new();
    // Once the crest has passed both watched places, or the law has it well past the far one,
    // what was measured (none passing, no speed).
    let speed = measured(run).unwrap_or(0.);
    if measured(run).is_some() || run.t() > (8. * FLICK_LONG + 2. * WATCH[1]) / law.value() {
        out.push(
            // The kernel's number, in metres a second (SI by construction).
            Row::new("the pulse's speed", Q::<MetrePerSecond>::from_si(speed))
                .against(law)
                .row(),
        );
    }
    // The cards' speed, √(T/μ), against the pulse's measured.
    // No crest past both by the law's time well past the far one: none found.
    let by = (8. * FLICK_LONG + 2. * WATCH[1]) / law.value();
    match measured(run) {
        // The kernel's number, in metres a second (SI by construction).
        Some(m) => out.push(
            Row::new("√(T/μ), from the cards", run.q(V))
                .against(Q::<MetrePerSecond>::from_si(m))
                .row(),
        ),
        None if run.t() > by => out.push(
            Row::new("√(T/μ), from the cards", run.q(V))
                .against(law)
                .row()
                .found_none(),
        ),
        None => {}
    }
    // How fast the near watched piece rises now, shown.
    let seen = near_heights(run);
    if let Some(last) = seen.last().filter(|_| seen.len() > 1) {
        out.push(
            Row::new(
                "the piece at 0.5 m rising now",
                // The law's slope, mm a second as m a second (SI by construction).
                Q::<MillimetrePerSecond>::from_si(rate_at(&seen, last[0]) * 1e-3),
            )
            .row(),
        );
    }
    // The pulse keeps its shape: it lifts the near watched piece as fast as the hand rose
    // through half its height, 3/2·A over its rise, 2·(the flick's stretch)/v, worked out
    // apart.
    // Not lifted half the flick by then: none found.
    let rise = |r: f64| {
        Row::new(
            "the piece at 0.5 m rising, by the partial derivative",
            // The law's slope, mm a second as m a second (SI by construction).
            Q::<MillimetrePerSecond>::from_si(r * 1e-3),
        )
        .against(Q::<MillimetrePerSecond>::from_si(
            1.5 * FLICK * 1e-3 * law.value() / (2. * FLICK_LONG),
        ))
        .row()
    };
    match rising(run) {
        Some(r) => out.push(rise(r)),
        None if run.t() > by => out.push(rise(0.).found_none()),
        None => {}
    }
    // The kernel's number, in seconds (SI by construction).
    out.push(Row::new("time", Q::<Second>::from_si(run.t()).to::<Millisecond>()).row());
    out
}

/// The string on the stage.
const STRING: (f32, f32, f32) = (0.12, 1.48, 0.5);
const PER_MM: f32 = 0.012;

fn sx(x: f64) -> f32 {
    STRING.0 + (STRING.1 - STRING.0) * (x / LONG) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = STRING.2;
    algebra::places(
        run,
        &[
            T.at([STRING.1 + 0.03, y + 0.1]),
            MU.at([sx(0.5), y + 0.06]),
            DX.at([sx(0.2), y + 0.06]),
            V.at([sx(1.), y + 0.16]),
            U.at([sx(WATCH[1]), y - 0.1]),
            W.at([sx(WATCH[1]) + 0.08, y - 0.1]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The string from the hand at the left to a post at the right, where the form has it;
    // a weight over a pulley as heavy as the tension; the watched place marked.
    let y = STRING.2;
    let u = run.along(run.form.root);
    let dx = LONG / PIECES as f64;
    let pts: Vec<[f32; 2]> = std::iter::once(0.)
        .chain(u.iter().copied())
        .chain(std::iter::once(0.))
        .enumerate()
        .map(|(i, h)| [sx(i as f64 * dx), y - PER_MM * h as f32])
        .collect();
    let thick = 0.0015 + 0.00004 * run.q(MU).value() as f32;
    kit::glow_path(stage, &pts, thick, ink::COOL, 1.);
    kit::block(
        stage,
        [0.04, y - 0.05],
        [STRING.0, y + 0.05],
        ink::VIOLET,
        0.,
    );
    kit::support(stage, [STRING.1, y - 0.06], [STRING.1, y + 0.06], 1.);
    let kg = run.q(T).value() / crate::phys::constants::STANDARD_GRAVITY.value();
    let side = (0.03 + 0.01 * kg.sqrt()) as f32;
    kit::block(
        stage,
        [STRING.1 + 0.02, y + 0.15],
        [STRING.1 + 0.02 + side, y + 0.15 + side],
        ink::GOLD,
        0.,
    );
    kit::readout(
        stage,
        [STRING.1 - 0.05, y + 0.32],
        format!("{} N", crate::short(run.q(T).value())),
        ink::GOLD,
    );
    for x in WATCH {
        let wx = sx(x);
        stage.line(
            [wx, y - 0.2],
            [wx, y + 0.08],
            kit::pen::HAIR,
            ink::GREEN,
            0.8,
            0.,
        );
        stage.tag([wx, y + 0.11], "watched", ink::GREEN, Anchor::Middle);
    }
    kit::note(
        stage,
        format!(
            "{} ms, shown {} times slower",
            crate::short(run.t() * 1000.),
            crate::short(1. / pace(run).max(1e-9))
        ),
    );
}

fn plot(run: &Run) -> Plot {
    // The far watched place's height against the time, and when the law has the crest
    // there, from when it passed the near one.
    let law = string_speed(run.q(T), run.q(MU)).value();
    let end = shown(run);
    let mut plot = Graph::<Second, Millimetre>::new(
        Axis::new("time", 0., end),
        Axis::new("watched place", -FLICK * 1.2, FLICK * 1.2),
    )
    .measured(
        "the string",
        Trace::Line,
        run.log
            .iter()
            .skip(1)
            .step_by(2)
            // The log holds seconds and millimetres (1e-3 m).
            .map(|[t, u]| (Q::from_si(*t), Q::from_si(*u * 1e-3))),
        ink::COOL,
    )
    .done();
    // From when the crest passed the near place, or before that from the peak of the
    // push at the end (two of its widths in), when the law has it at the far place.
    let arrive = passed(run, 0).map_or(2. * FLICK_LONG / law + WATCH[1] / law, |a| {
        a + (WATCH[1] - WATCH[0]) / law
    });
    plot.series.push(Series::theory(
        "√(T/μ) has it here",
        Trace::Rule,
        vec![[arrive, 0.]],
    ));
    plot
}

pub static STRING_WAVE_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    pace,
    after: Some(after),
    ..Spec::new(string_wave_form, rows, draw, plot, places)
};

pub const STRING_WAVE: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    params: STRING_WAVE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Flick it again"),
    ..crate::phys::spine::lens_of("string-wave", "4D", |_| {
        Box::new(Algebra::new(&STRING_WAVE_SPEC, STRING_WAVE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&STRING_WAVE_SPEC, STRING_WAVE_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(20 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn the_pulse_runs_at_the_root_of_t_over_mu() {
        for v in [[60., 20.], [200., 5.], [10., 100.]] {
            let a = run(&v, None);
            // Closed form: √(T/μ), μ in kg/m.
            let want = (v[0] / (v[1] / 1000.)).sqrt();
            let row = a
                .observables()
                .into_iter()
                .find(|o| o.name() == "the pulse's speed");
            let got = row.map_or(0., |o| o.value());
            assert!((got / want - 1.).abs() < 0.03, "{v:?}: {got} {want}");
        }
    }

    #[test]
    fn without_the_flick_or_the_neighbours_pull_no_pulse_arrives() {
        // The parts in order: the root (the flick as wide as the speed), the flick, the
        // neighbours' pull.
        for i in [0, 1, 2] {
            let a = run(&[60., 20.], Some(i));
            assert!(measured(&a.run).is_none(), "{i}");
        }
    }
}
