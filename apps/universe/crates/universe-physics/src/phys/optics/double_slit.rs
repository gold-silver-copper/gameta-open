//! Light through two slits, made of its formulas: at every point past the slits, the wave
//! from each slit is a turning vector of half the light's length, turned by k·r for the path
//! r from its slit; the two add head to tail (ψ = ψ₁ + ψ₂) and the brightness is |ψ|². The
//! second slit's wave is the superposition's second vector: taken away, the fringes go.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::squared;
use crate::math::trigonometry::{double_angle_cos, hypotenuse, superposed_in};
use crate::phys::optics::wavelet;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

/// Slits to screen, m.
pub const SCREEN: f64 = 1.;
/// The sliders, each in its unit.
const WAVELENGTH: Slider<Nanometre> = Slider::new(0, Range::new("wavelength", 400., 700., 550.));
const APART: Slider<Micrometre> = Slider::new(1, Range::new("slits apart", 20., 120., 60.));
const PROBE: Slider<Centimetre> = Slider::new(2, Range::new("probe on the screen", -3., 3., 0.92));

const SLIT_PARAMS: &[Param] = &[WAVELENGTH.param, APART.param, PROBE.param];

/// The brightest the two waves make: the unit a brightness is read in.
const BRIGHTEST: Q<Pure> = Q::new(1.);

/// The letters the sliders set in the form.
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const D: Letter<Micrometre> = Letter::new("d");
/// The letters of the form's own nodes.
const OPEN: Letter<Pure> = Letter::new("slit 2");
const K: Letter<PerMetre> = Letter::new("k");
const R1: Letter<Metre> = Letter::new("r₁");
const R2: Letter<Metre> = Letter::new("r₂");
const BRIGHT: Letter<Pure> = Letter::new("|ψ|²");
const TURN: Letter<Radian> = Letter::new("k·Δr");

/// The slider values a run holds: the wavelength, the slits' gap and the probe.
fn settings(run: &Run) -> (Q<Nanometre>, Q<Micrometre>, Q<Centimetre>) {
    (run.q(LAMBDA), run.q(D), run.slider(PROBE))
}

/// Fringes d sin θ = m λ apart on a screen far off: λ L / d between neighbours.
pub fn fringe_spacing(lambda: Q<Nanometre>, d: Q<Micrometre>, l: Q<Metre>) -> Q<Millimetre> {
    (lambda * l / d).to()
}

/// Where the slits and the screen stand on the stage, and the slits' height.
const SLIT_X: f32 = 0.3;
const SLIT_SCREEN: f32 = 1.3;
const SLIT_MID: f32 = 0.5;

/// At a point (x m past the slits, y m up): rᵢ = √(x² + (y ∓ d/2)²), each wave the turning
/// vector ½(cos k rᵢ, sin k rᵢ), ψ their sum, the brightness |ψ|²; and kΔr, the turn between
/// the two.
type Pair<'b> = (N<'b, One>, N<'b, One>);

/// Two slits' waves, arrows of heights `a1`, `a2` turned by `ph1`, `ph2`, added as waves (the
/// superposition's own law).
fn two_waves<'b>(
    b: &'b Build<Second>,
    a1: N<'b, One>,
    ph1: N<'b, One>,
    a2: N<'b, One>,
    ph2: N<'b, One>,
) -> Pair<'b> {
    superposed_in(b, &[(a1, ph1), (a2, ph2)])
}

/// The double slit's own law, as a part of another lens's form: two slits' waves of heights
/// `a1`, `a2`, turned by `ph1`, `ph2`, added as waves (across and up), marked there as this
/// lens.
pub fn pair_of<'b>(
    b: &'b Build<Second>,
    a1: N<'b, One>,
    ph1: N<'b, One>,
    a2: N<'b, One>,
    ph2: N<'b, One>,
) -> Pair<'b> {
    b.entry("double-slit", || {
        let (re, im) = two_waves(b, a1, ph1, a2, ph2);
        b.mark(re, "two slits' waves added", 0., Some("double-slit"));
        b.join(im, re);
        (re, im)
    })
}

/// [`pair_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let one = b.number(1.);
    pair_of(&b, one, b.number(0.), one, b.number(0.5));
    b.finish()
}

pub fn double_slit_form() -> Form {
    let b = Build::<Second>::new();
    let lam = b.slider(WAVELENGTH, LAMBDA);
    let d = b.slider(APART, D);
    let tau = b.constant::<Pure>(TAU, "2π");
    let nano = b.constant::<MetrePerNanometre>(1e-9, "nm");
    let micro = b.constant::<MetrePerMicrometre>(1e-6, "µm");
    // The second slit's wave, whole: a term of the form (the first switch).
    let open = b.constant_as(1., OPEN);
    b.term(open, "second slit");
    let lam_m = b.mul(lam, nano);
    let k = b.named(tau / lam_m, K);
    let half = b.number(0.5);
    let hd = b.name::<Metre>(b.mul3(half, d, micro), "d/2");
    let x = b.axis::<Metre>(0);
    let y = b.axis::<Metre>(1);
    let a = b.number(0.5);
    // From each slit to the point: its path (Pythagoras), and the wavelet it sends there, a
    // turning arrow of half the light's height (Huygens' principle).
    let r1 = b.named(hypotenuse(&b, x, y - hd), R1);
    let r2 = b.named(hypotenuse(&b, x, b.sum(&[y, hd])), R2);
    b.join(r2, r1);
    let ph1 = wavelet(&b, r1, lam_m);
    let ph2 = wavelet(&b, r2, lam_m);
    b.join(ph2, ph1);
    // The two arrows added as waves (superposition); the brightness, the sum's size squared.
    let (re, im) = two_waves(&b, a, ph1, b.mul(open, a), ph2);
    let (re2, im2) = (squared(&b, re), squared(&b, im));
    b.join(im2, re2);
    let bright = b.named(b.sum(&[re2, im2]), BRIGHT);
    let dr = r2 - r1;
    let turn = b.named(b.mul(k, dr), TURN);
    // Two waves of half height, their brightness as the identity has it: ½·(1 + cos kΔr) =
    // ½·2cos²(kΔr/2).
    b.name::<Pure>(
        b.mul(b.number(0.5), double_angle_cos(&b, turn)),
        "½·2cos²(kΔr/2)",
    );
    b.root(bright);
    b.finish()
}

/// Whether the second slit is open.
fn second(run: &Run) -> bool {
    run.form.named(OPEN.name).is_some_and(|i| run.present(i))
}

/// The two-slit law's brightness at `y` m up the screen (1 at the brightest), from the two
/// paths there: ½ + ½ cos(k (b − a)).
pub fn intensity(nm: f64, gap: f64, y: f64) -> f64 {
    let d = gap * 1e-6;
    let a = (SCREEN * SCREEN + (y - d / 2.).powi(2)).sqrt();
    let b = (SCREEN * SCREEN + (y + d / 2.).powi(2)).sqrt();
    let k = TAU / (nm * 1e-9);
    (0.5 + 0.5 * (k * (b - a)).cos()).max(0.)
}

/// The law: bright where d sin θ = m λ.
pub fn fringes(nm: f64, gap: f64) -> Vec<f64> {
    let (d, l) = (gap * 1e-6, nm * 1e-9);
    (-12..=12)
        .filter_map(|m| {
            let s = f64::from(m) * l / d;
            (s.abs() < 1.).then(|| SCREEN * s.asin().tan())
        })
        .filter(|y| y.abs() <= 0.03)
        .collect()
}

/// The form's brightness at `y` m up the screen.
fn brightness(run: &Run, y: f64) -> f64 {
    run.value_at(run.form.root, [SCREEN, y, 0.])
}

/// The brightness a cell of the picture at stage point `p` shows: the form's |ψ|² there,
/// where the two waves turn against each other faster than a cell (the gradient of k·Δr,
/// from the form), faded to its mean.
fn seen(run: &Run, p: [f32; 2]) -> f64 {
    let x = f64::from((p[0] - SLIT_X) / (SLIT_SCREEN - SLIT_X)) * SCREEN;
    let y = f64::from((p[1] - SLIT_MID) / 0.45) * 0.03;
    let h = 0.0045 / 0.45 * 0.03;
    let w = f64::from(0.012 / (SLIT_SCREEN - SLIT_X)) * SCREEN;
    let v = run.field([x.max(1e-6), y, 0.]);
    let at = |name: &str| run.form.named(name).and_then(|i| v.get(i)).copied();
    let (Some((b, _)), Some((_, g))) = (at(BRIGHT.name), at(TURN.name)) else {
        return 0.;
    };
    let mean = if second(run) { 0.5 } else { 0.25 };
    let (up, along) = (g[1] * h, g[0] * w);
    let fade = (-(up * up + along * along) / 8.).exp();
    mean + (b - mean) * fade
}

/// The bright fringe the form's screen shows within half of `spacing` (m) of `near`: the
/// brightest of the brightness looked at there, set at the parabola's top through it and its
/// neighbours, (where, how bright).
fn fringe_found(run: &Run, near: f64, spacing: f64) -> (f64, f64) {
    let looks = 4000;
    let step = spacing / looks as f64;
    let at = |i: usize| near - spacing / 2. + step * i as f64;
    let ys: Vec<f64> = (0..=looks).map(|i| brightness(run, at(i))).collect();
    let (i, top) =
        ys.iter().copied().enumerate().fold(
            (0, f64::MIN),
            |(bi, by), (i, y)| if y > by { (i, y) } else { (bi, by) },
        );
    let (a, c) = (
        ys.get(i.wrapping_sub(1)).copied().unwrap_or(top),
        ys.get(i + 1).copied().unwrap_or(top),
    );
    let bend = a - 2. * top + c;
    let off = if bend.abs() > 1e-15 {
        0.5 * (a - c) / bend
    } else {
        0.
    };
    (at(i) + off * step, top - 0.25 * (a - c) * off)
}

/// The cards are read at the probe: on the screen, at the probe's place.
fn after(run: &mut Run) {
    let (_, _, probe) = settings(run);
    run.here = [SCREEN, probe.to::<Metre>().value(), 0.];
}

fn rows(run: &Run) -> Vec<Observable> {
    let (lambda, gap, probe) = settings(run);
    let (nm, at) = (lambda.value(), probe.to::<Metre>().value());
    let f = fringes(nm, gap.value());
    let near = f
        .iter()
        .copied()
        .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
        .unwrap_or(0.);
    let identity = run
        .form
        .named("½·2cos²(kΔr/2)")
        .map_or(0., |i| run.value_at(i, [SCREEN, at, 0.]));
    // The fringe nearest the probe and the next one up, found on the form's screen.
    let spacing = fringe_spacing(lambda, gap, Q::new(SCREEN));
    let apart = spacing.to::<Metre>().value();
    let (found, top) = fringe_found(run, near, apart);
    let next = f
        .iter()
        .copied()
        .find(|y| *y > near + apart / 2.)
        .map(|y| fringe_found(run, y, apart).0);
    let mut out = vec![
        Row::new("brightness at the probe", BRIGHTEST * brightness(run, at))
            .against(BRIGHTEST * intensity(nm, gap.value(), at))
            .row(),
        Row::new("brightness there, by the identity", BRIGHTEST * identity)
            .against(BRIGHTEST * intensity(nm, gap.value(), at))
            .row(),
        Row::new(
            "nearest bright fringe",
            Q::<Metre>::from_si(found).to::<Centimetre>(),
        )
        .against(Q::<Metre>::from_si(near).to())
        // The look's own fineness: the places looked at are a 4000th of a spacing apart.
        .spread(Q::<Metre>::from_si(apart / 4000.).to())
        .row(),
        Row::new("brightness at that fringe", BRIGHTEST * top)
            .against(BRIGHTEST)
            .row(),
        Count::new("bright fringes on the screen", f.len() as u64, "fringes").row(),
    ];
    // The next fringe up, found, from the nearest: far off, the spacing λL/d.
    if let Some(next) = next {
        out.push(
            Row::new(
                "fringe spacing",
                Q::<Metre>::from_si(next - found).to::<Millimetre>(),
            )
            .against(spacing)
            .row(),
        );
    }
    out
}

fn draw(run: &Run, stage: &mut Stage) {
    let both = second(run);
    let (lambda, gap, probe) = settings(run);
    let (nm, gap, at) = (lambda.value(), gap.value(), probe.to::<Metre>().value());
    // A lamp's light on the barrier; past it, the light's brightness everywhere between
    // the slits and the screen, from the two paths at each place (the slits' metre to the
    // screen drawn across, its centimetres up and down); on the screen, the same.
    let color = wavelength_color(nm);
    let cy = SLIT_MID;
    kit::ball(stage, [0.1, cy], 0.03, color, 1.2);
    kit::Beam {
        from: [0.13, cy],
        to: [SLIT_X, cy],
        width: 0.05,
        strength: 0.8,
        color,
    }
    .draw(stage);
    kit::Field {
        min: [SLIT_X + 0.004, 0.12],
        max: [SLIT_SCREEN, 0.95],
        cell: [0.012, 0.0045],
        color,
        low: None,
    }
    .draw(stage, |p| 0.85 * seen(run, p) as f32);
    // The barrier, its slits opened wide enough to see.
    let half = 0.012;
    let slits: Vec<f32> = if both {
        vec![cy - half * 1.6, cy + half * 1.6]
    } else {
        vec![cy - half * 1.6]
    };
    let mut edges = vec![0.12];
    for s in &slits {
        edges.push(s - half * 0.5);
        edges.push(s + half * 0.5);
    }
    edges.push(0.95);
    for pair in edges.chunks(2) {
        if let [a, b] = pair {
            kit::block(
                stage,
                [SLIT_X - 0.008, *a],
                [SLIT_X + 0.008, *b],
                ink::DIM,
                0.,
            );
        }
    }
    kit::readout(
        stage,
        [SLIT_X, 0.985],
        format!("{gap} µm apart", gap = crate::short(gap)),
        ink::MUTED,
    );
    // The screen, lit as the law says, and the brightness drawn out beside it.
    stage.rect(
        [SLIT_SCREEN, 0.05],
        [SLIT_SCREEN + 0.012, 0.95],
        0.002,
        ink::WALL,
        1.,
        0.,
    );
    for i in 0..150 {
        let fy = -0.0253 + i as f64 / 149. * 0.0553;
        let y = cy + (fy / 0.03) as f32 * 0.45;
        let b = brightness(run, fy) as f32;
        stage.line(
            [SLIT_SCREEN + 0.02, y],
            [SLIT_SCREEN + 0.02 + 0.13 * b + 0.002, y],
            0.0016,
            color,
            0.25 + 0.75 * b,
            0.6 * b,
        );
    }
    let py = cy + (at / 0.03) as f32 * 0.45;
    stage.ring([SLIT_SCREEN + 0.006, py], 0.016, 0.003, ink::INK, 1., 0.6);
    stage.tag(
        [SLIT_SCREEN + 0.006, py - 0.03],
        "probe",
        ink::INK,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (lambda, gap, probe) = settings(run);
    let rules: Vec<[f64; 2]> = fringes(lambda.value(), gap.value())
        .iter()
        .map(|y| [y * 100., 0.])
        .collect();
    let bright = |y: Q<Centimetre>| BRIGHTEST * brightness(run, y.to::<Metre>().value());
    let mut plot = Graph::<Centimetre, Pure>::new(
        Axis::new("on the screen", -3., 3.),
        Axis::new("brightness", 0., 1.15),
    )
    .measured(
        "brightness",
        Trace::Line,
        (0..=400).map(|i| {
            let y = Q::<Centimetre>::new(-3.) + Q::new(6.) * (f64::from(i) / 400.);
            (y, bright(y))
        }),
        wavelength_color(lambda.value()),
    )
    .measured("probe", Trace::Dots, [(probe, bright(probe))], ink::INK)
    .done();
    plot.series
        .insert(1, Series::theory("the law", Trace::Rule, rules));
    plot
}

/// Each formula where it is at work: the paths from each slit, the brightness at the
/// probe on the screen, the slit itself.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let py = SLIT_MID + (run.get_param(2) / 100. / 0.03) as f32 * 0.45;
    let probe = [SLIT_SCREEN, py];
    let s1 = [SLIT_X, SLIT_MID - 0.019];
    let s2 = [SLIT_X, SLIT_MID + 0.019];
    let mid =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    algebra::places(
        run,
        &[
            OPEN.at(s2),
            R1.at(mid(s1, probe, 0.35)),
            R2.at(mid(s2, probe, 0.35)),
            BRIGHT.at([probe[0] + 0.06, py]),
            K.at([0.1, SLIT_MID]),
        ],
    )
}

pub static SLITS_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(double_slit_form, rows, draw, plot, places)
};

/// A colour for light of a wavelength in nm (roughly, for the picture only).
pub fn wavelength_color(nm: f64) -> crate::Rgb {
    let t = ((nm - 400.) / 300.).clamp(0., 1.) as f32;
    if t < 0.33 {
        ink::mix([0.55, 0.4, 1.], [0.3, 0.8, 1.], t / 0.33)
    } else if t < 0.66 {
        ink::mix([0.3, 0.8, 1.], [0.5, 1., 0.4], (t - 0.33) / 0.33)
    } else {
        ink::mix([1., 0.85, 0.3], [1., 0.35, 0.3], (t - 0.66) / 0.34)
    }
}

pub const SLITS: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("double-slit"),
    params: SLIT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("double-slit", "4D", |_| {
        Box::new(Algebra::new(&SLITS_SPEC, SLIT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_form_is_the_two_slit_pattern_and_one_slit_loses_its_fringes() {
        let mut s = Algebra::new(&SLITS_SPEC, SLIT_PARAMS);
        for y in [-0.02, -0.004, 0., 0.0046, 0.011] {
            let b = brightness(&s.run, y);
            assert!((b - intensity(550., 60., y)).abs() < 1e-6, "{y}: {b}");
        }
        // Bright fringes are d sin θ = m λ apart: 550 nm, 60 µm, 1 m, about 9.17 mm.
        let f = fringes(550., 60.);
        let gap = f
            .windows(2)
            .filter_map(|w| w.get(1).zip(w.first()).map(|(b, a)| b - a))
            .next()
            .unwrap_or(0.);
        assert!((gap - 0.009_167).abs() < 1e-5, "{gap}");
        // The picture's light at the screen is the law's.
        let screen = [SLIT_SCREEN - 1e-4, SLIT_MID + (0.0046 / 0.03 * 0.45) as f32];
        assert!((seen(&s.run, screen) - intensity(550., 60., 0.0046)).abs() < 0.02);
        // One slit (the second slit, then the parts: Pythagoras, the wavelets): the same
        // brightness everywhere on the screen.
        s.switch(0, false);
        let one: Vec<f64> = (0..20)
            .map(|i| brightness(&s.run, -0.02 + 0.002 * f64::from(i)))
            .collect();
        assert!(one.iter().all(|b| (b - 0.25).abs() < 1e-9), "{one:?}");
    }
}
