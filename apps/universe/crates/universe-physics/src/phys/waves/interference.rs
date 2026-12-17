//! Two sources sending the same wave, and a listener: each wave reaches the listener turned
//! on by the path it has come, y₁ = sin(2π(r₁/λ − f·t)), y₂ = sin(2π(r₂/λ − f·t)), and the
//! two add. Where the paths differ by whole wavelengths the waves add to twice one; by half
//! a wavelength more, to nothing: the height of the sum is 2·|cos(π·Δr/λ)|.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::trigonometry::{hypotenuse, sin_sum, waves_added};
use crate::phys::waves::travelling;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

/// The sliders, each in its unit.
const ACROSS: Slider<Metre> = Slider::new(0, Range::new("listener across", -4., 4., 1.));
const WAVELENGTH: Slider<Metre> = Slider::new(1, Range::new("wavelength", 0.5, 3., 1.5));
const APART: Slider<Metre> = Slider::new(2, Range::new("sources apart", 1., 4., 3.));

pub const TWO_SOURCE_PARAMS: &[Param] = &[ACROSS.param, WAVELENGTH.param, APART.param];

/// How far ahead of the sources the listener stands, m; the waves' frequency, Hz.
const AHEAD: f64 = 4.;
const FREQ: f64 = 1.;

/// The letters of the form, each with the unit it is read in.
const X: Letter<Metre> = Letter::new("x");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const D: Letter<Metre> = Letter::new("d");
const R1: Letter<Metre> = Letter::new("r₁");
const R2: Letter<Metre> = Letter::new("r₂");
const Y1: Letter<Pure> = Letter::new("y₁");
const Y2: Letter<Pure> = Letter::new("y₂");
const Y: Letter<Pure> = Letter::new("y");
const F: Letter<Hertz> = Letter::new("f");
const PHASE: Letter<Radian> = Letter::new("Δφ");

/// The height of two equal waves added whose paths differ by `dr`: 2·|cos(π·Δr/λ)|.
pub fn two_waves(dr: Q<Metre>, lambda: Q<Metre>) -> Q<Pure> {
    Q::from_si(2. * (PI * (dr / lambda).to::<Pure>().value()).cos().abs())
}

/// The paths from the two sources (at ±d/2) to the listener at x, AHEAD in front.
fn paths(x: f64, d: f64) -> (f64, f64) {
    ((x + d / 2.).hypot(AHEAD), (x - d / 2.).hypot(AHEAD))
}

/// How far apart in their turns two waves of wavelength `lambda` are whose paths differ by
/// `dr`: Δφ = 2π·Δr/λ.
fn phase_in<'b>(b: &'b Build<Second>, dr: N<'b, Length>, lambda: N<'b, Length>) -> N<'b, One> {
    b.mul(b.number(TAU), dr / lambda)
}

/// Interference's own law, as a part of another lens's form: how far apart in their turns two
/// waves of wavelength `lambda` are whose paths differ by `dr`, Δφ = 2π·Δr/λ, marked there as
/// this lens.
pub fn phase_of<'b>(b: &'b Build<Second>, dr: N<'b, Length>, lambda: N<'b, Length>) -> N<'b, One> {
    b.entry("interference", || {
        let p = phase_in(b, dr, lambda);
        b.mark(p, "the turns apart, 2π·Δr/λ", 0., Some("interference"));
        p
    })
}

/// [`phase_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    phase_of(
        &b,
        b.constant::<Metre>(0.3, "Δr"),
        b.constant::<Metre>(1., "λ"),
    );
    b.finish()
}

static LAW: Law = Law::new("interference");

/// Interference's own law, as a law called: how far apart in their turns (rad) two waves of
/// wavelength `lambda` are whose paths differ by `dr` (one unit of length), 2π·Δr/λ.
pub fn phase_apart(dr: f64, lambda: f64) -> f64 {
    LAW.gives(TAU * dr / lambda)
}

/// r₁, r₂ from the sources at ±d/2 to the listener (Pythagoras's own, one part); each wave
/// there, sin(2π(r/λ − f·t)) (a travelling wave's own, one part); their sum; the turns they
/// are apart, 2π·(r₁ − r₂)/λ.
pub fn interference_form() -> Form {
    let b = Build::<Second>::new();
    let x = b.slider(ACROSS, X);
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let d = b.slider(APART, D);
    let f = b.constant_as(FREQ, F);
    let ahead = b.constant::<Metre>(AHEAD, "ahead");
    b.hush(ahead);
    let half = b.number(0.5);
    let hd = b.mul(half, d);
    let r1 = b.named(hypotenuse(&b, b.sum(&[x, hd]), ahead), R1);
    let r2 = b.named(hypotenuse(&b, x - hd, ahead), R2);
    b.join(r2, r1);
    // Each wave is turned on a turn for every wavelength of its path.
    let one = b.number(1.);
    let y1 = b.named(travelling(&b, one, r1, lambda, f), Y1);
    let y2 = b.named(travelling(&b, one, r2, lambda, f), Y2);
    b.join(y2, y1);
    let y = b.named(waves_added(&b, &[y1, y2]), Y);
    b.named(phase_in(&b, r1 - r2, lambda), PHASE);
    b.root(y);
    b.finish()
}

/// The height of the sum the listener has had over the last whole period.
fn heard(run: &Run) -> Option<f64> {
    let t = run.t();
    (t > 1. / FREQ).then(|| {
        run.log
            .iter()
            .filter(|p| p[0] > t - 1. / FREQ)
            .map(|p| p[1].abs())
            .fold(0., f64::max)
    })
}

fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    run.log.push([t, run.q(Y).value()]);
    let keep = t - 2. / FREQ;
    run.log.retain(|p| p[0] >= keep);
}

fn rows(run: &Run) -> Vec<Observable> {
    // The paths apart, for the law.
    let (r1, r2) = paths(run.q(X).value(), run.q(D).value());
    // The paths' number, in metres (SI by construction).
    let dr = Q::<Metre>::from_si(r1 - r2);
    let mut out = Vec::new();
    if let Some(h) = heard(run) {
        out.push(
            // The kernel's number, in a pure number (SI by construction).
            Row::new("the sum's height, of one", Q::<Pure>::from_si(h))
                .against(two_waves(dr, run.q(LAMBDA)))
                .row(),
        );
    }
    // The sum's height by the sum formula: sin a + sin b = 2·sin((a + b)/2)·cos((a − b)/2) (the
    // identities' own), its turning part's height 2·|cos((a − b)/2)|, the turns a and b the
    // paths', against the height heard.
    let lam = run.q(LAMBDA).value();
    let [_, half] = sin_sum(TAU * r1 / lam, TAU * r2 / lam);
    if let Some(h) = heard(run) {
        out.push(
            // The law's number, a pure number (SI by construction).
            Row::new(
                "the sum's height, by the sum formula",
                Q::<Pure>::from_si(2. * half.abs()),
            )
            .against(Q::<Pure>::from_si(h))
            .row(),
        );
    }
    out.push(Row::new("paths differ by", dr.abs()).row());
    out.push(Row::new("in wavelengths", (dr.abs() / run.q(LAMBDA)).to::<Pure>()).row());
    out
}

/// The stage: the sources' line, a metre's length, the middle.
const SOURCES_Y: f32 = 0.85;
const PER_M: f32 = 0.16;
const MID: f32 = 0.8;

fn at(x: f64, ahead: f64) -> [f32; 2] {
    [MID + PER_M * x as f32, SOURCES_Y - PER_M * ahead as f32]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, d) = (run.q(X).value(), run.q(D).value());
    let mid1 = at((x - d / 2.) / 2., AHEAD / 2.);
    let mid2 = at((x + d / 2.) / 2., AHEAD / 2.);
    algebra::places(
        run,
        &[
            D.at(at(0., -0.3)),
            R1.at(mid1),
            R2.at(mid2),
            LAMBDA.at(at(-d / 2. - 0.8, 0.5)),
            PHASE.at(at(x, AHEAD + 0.6)),
            F.at(at(-d / 2., -0.3)),
            X.at(at(x, AHEAD + 0.4)),
            Y1.at(at(x - 0.4, AHEAD - 0.2)),
            Y2.at(at(x + 0.4, AHEAD - 0.2)),
            Y.at(at(x, AHEAD + 0.2)),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Two sources and the crests of each spreading as rings (where the form's phase puts
    // them now), the listener with a meter whose needle is the height of the sum heard.
    let (x, lambda, d) = (run.q(X).value(), run.q(LAMBDA).value(), run.q(D).value());
    let turned = (FREQ * run.t()).fract();
    for (s, second) in [(-d / 2., false), (d / 2., true)] {
        let c = at(s, 0.);
        let on = !second || run.form.named(Y2.name).is_some_and(|i| run.present(i));
        if on {
            let mut r = turned * lambda;
            while r < AHEAD * 1.6 {
                stage.ring(c, PER_M * r as f32, kit::pen::HAIR, ink::COOL, 0.35, 0.1);
                r += lambda;
            }
        }
        kit::ball(stage, c, 0.02, if on { ink::GOLD } else { ink::WALL }, 0.6);
    }
    let l = at(x, AHEAD);
    kit::ball(stage, l, 0.018, ink::GREEN, 0.4);
    let h = heard(run).unwrap_or(0.);
    let g = [l[0], l[1] - 0.09];
    stage.ring(g, 0.06, kit::pen::FINE, ink::INK, 0.8, 0.);
    let a = (h / 2. - 0.5) * PI * 0.8;
    stage.line(
        g,
        [g[0] + 0.05 * a.sin() as f32, g[1] - 0.05 * a.cos() as f32],
        kit::pen::LINE,
        ink::GOLD,
        1.,
        0.3,
    );
    stage.tag(
        [g[0], g[1] - 0.075],
        crate::short(h),
        ink::GOLD,
        Anchor::Middle,
    );
    let (r1, r2) = paths(x, d);
    for s in [-d / 2., d / 2.] {
        stage.line(at(s, 0.), l, kit::pen::HAIR, ink::DIM, 0.6, 0.);
    }
    kit::note(
        stage,
        format!(
            "paths {r1} m and {r2} m",
            r1 = crate::short(r1),
            r2 = crate::short(r2)
        ),
    );
}

fn plot(run: &Run) -> Plot {
    // The sum's height along the line the listener walks, and where the listener is.
    let (lambda, d) = (run.q(LAMBDA), run.q(D).value());
    let law = move |x: Q<Metre>| {
        let (r1, r2) = paths(x.value(), d);
        // The paths are in metres.
        two_waves(Q::from_si(r1 - r2), lambda)
    };
    Graph::<Metre, Pure>::new(
        Axis::new("listener across", -4., 4.),
        Axis::new("the sum's height, of one", 0., 2.2),
    )
    .law(law)
    .measured(
        "heard",
        Trace::Dots,
        // The kernel's number is in SI by construction.
        heard(run).map(|h| (run.q(X), Q::from_si(h))),
        ink::GOLD,
    )
    .done()
}

pub static INTERFERENCE_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(interference_form, rows, draw, plot, places)
};

pub const INTERFERENCE: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    params: TWO_SOURCE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Listen again"),
    ..crate::phys::spine::lens_of("interference", "4D", |_| {
        Box::new(Algebra::new(&INTERFERENCE_SPEC, TWO_SOURCE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&INTERFERENCE_SPEC, TWO_SOURCE_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(4 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn the_sum_is_twice_one_on_whole_wavelengths_and_nothing_on_halves() {
        for v in [[1., 1.5, 3.], [0., 1., 2.], [-2.5, 0.7, 4.], [3., 2.5, 1.]] {
            let a = run(&v, None);
            let (r1, r2) = paths(v[0], v[2]);
            // The identity: sin a + sin b = 2 sin((a + b)/2) cos((a − b)/2).
            let want = 2. * (PI * (r1 - r2) / v[1]).cos().abs();
            let got = heard(&a.run).unwrap_or(0.);
            assert!((got - want).abs() < 0.01, "{v:?}: {got} {want}");
        }
    }

    #[test]
    fn each_part_taken_away_changes_what_is_heard() {
        let off = |i: Option<usize>| {
            let a = run(&[1., 1.5, 3.], i);
            a.observables()
                .into_iter()
                .find(|o| o.name() == "the sum's height, of one")
                .and_then(|o| o.off())
                .unwrap_or(0.)
        };
        assert!(off(None) < 0.01);
        // Marks in order: the paths (Pythagoras's), the waves (a travelling wave's).
        for i in 0..2 {
            assert!(off(Some(i)) > 0.2, "{i}: {}", off(Some(i)));
        }
    }
}
