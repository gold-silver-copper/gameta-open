//! Dispersion on deep water, made of its formulas: a wave of wavenumber k turns at
//! ω = √(g·k), so longer waves run faster. Two such waves of wavenumbers a little apart,
//! k₁ = k − Δk/2 and k₂ = k + Δk/2, added, y = A·cos(k₁x − ω₁t) + A·cos(k₂x − ω₂t), make
//! groups: the crests move at (ω₁ + ω₂)/(k₁ + k₂), the groups at Δω/Δk, which comes to
//! dω/dk = ½·√(g/k), half the crests' speed, as Δk shrinks.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::transform_of;
use crate::math::number::square_root;
use crate::math::series::taylor_sum;
use crate::math::trigonometry::{cosine, long_side, sin_sum};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::waves::phase_apart;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const WAVELENGTH: Slider<Metre> = Slider::new(0, Range::new("wavelength", 0.4, 1.2, 0.8));
const SPREAD: Slider<Percent> = Slider::new(1, Range::new("wavenumbers apart", 12., 40., 20.));

pub const DISPERSION_PARAMS: &[Param] = &[WAVELENGTH.param, SPREAD.param];

/// The water's length shown, m; the samples it is read at; each wave's height, cm.
const SHOWN: f64 = 12.;
const SAMPLES: usize = 960;
const HEIGHT: f64 = 2.;

/// The letters of the form, each with the unit it is read in.
const LAMBDA: Letter<Metre> = Letter::new("λ");
const DELTA: Letter<Percent> = Letter::new("Δk/k");
const G: Letter<MetrePerSecondSquared> = Letter::new("g");
const K: Letter<PerMetre> = Letter::new("k");
const DK: Letter<PerMetre> = Letter::new("Δk");
const K1: Letter<PerMetre> = Letter::new("k₁");
const K2: Letter<PerMetre> = Letter::new("k₂");
const W1: Letter<RadianPerSecond> = Letter::new("ω₁");
const W2: Letter<RadianPerSecond> = Letter::new("ω₂");
const SLOPE: Letter<MetrePerSecond> = Letter::new("Δω/Δk");
const Y2: Letter<Centimetre> = Letter::new("y₂");
const Y: Letter<Centimetre> = Letter::new("y");

/// How fast deep water of wavenumber `k` turns: ω = √(g·k).
pub fn deep_water(k: Q<PerMetre>) -> Q<RadianPerSecond> {
    (STANDARD_GRAVITY * k).sqrt().to()
}

/// The groups' speed in the limit of waves close together: dω/dk = ½·√(g/k).
pub fn group_speed(k: Q<PerMetre>) -> Q<MetrePerSecond> {
    ((STANDARD_GRAVITY / k).sqrt() * 0.5).to()
}

/// How fast deep water of wavenumber `k` turns where things fall at `g`: ω = √(g·k) (the
/// root's own).
fn deep_in<'b>(
    b: &'b Build<Second>,
    g: N<'b, Acceleration>,
    k: N<'b, PerLength>,
) -> N<'b, Frequency> {
    square_root(b, b.mul(g, k))
}

/// Dispersion's own law, as a part of another lens's form: how fast a wave of wavenumber `k`
/// turns on deep water where things fall at `g`, ω = √(g·k) (longer waves run faster), marked
/// there as this lens.
pub fn deep_rate<'b>(
    b: &'b Build<Second>,
    g: N<'b, Acceleration>,
    k: N<'b, PerLength>,
) -> N<'b, Frequency> {
    b.entry("dispersion", || {
        let w = deep_in(b, g, k);
        b.mark(w, "deep water's turning, √(g·k)", 0., Some("dispersion"));
        w
    })
}

/// [`deep_rate`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let g = b.constant::<MetrePerSecondSquared>(STANDARD_GRAVITY.value(), "g");
    deep_rate(&b, g, b.constant::<PerMetre>(TAU, "k"));
    b.finish()
}

static LAW: Law = Law::new("dispersion");

/// Dispersion's own law, as a law called: the speed of the crests of a wave turning at
/// `omega` with wavenumber `k`, ω/k, and of its groups, dω/dk, the slope of `rate` (ω of k)
/// over a small step there.
pub fn wave_speeds(rate: impl Fn(f64) -> f64, k: f64) -> [f64; 2] {
    let h = 1e-6 * k.abs().max(1e-9);
    LAW.gives([rate(k) / k, (rate(k + h) - rate(k - h)) / (2. * h)])
}

/// y = A·cos(k₁x − ω₁t) + A·cos(k₂x − ω₂t) (the cosine's own, one part), each ω = √(g·k)
/// (deep water's, by the root's own, one part); and the chord Δω/Δk.
pub fn dispersion_form() -> Form {
    let b = Build::<Second>::new();
    let lambda = b.slider(WAVELENGTH, LAMBDA);
    let delta = b.slider(SPREAD, DELTA);
    let g = b.constant_as(STANDARD_GRAVITY.value(), G);
    let k = b.named(b.number(TAU) / lambda, K);
    // A share in percent, as the number it is.
    let dk = b.named(b.mul(b.mul(delta, b.convert(0.01)), k), DK);
    let half = b.mul(b.number(0.5), dk);
    let k1 = b.named(k - half, K1);
    let k2 = b.named(b.sum(&[k, half]), K2);
    let w1 = b.named(deep_in(&b, g, k1), W1);
    let w2 = b.named(deep_in(&b, g, k2), W2);
    b.join(w2, w1);
    b.named((w2 - w1) / dk, SLOPE);
    let x = b.axis::<Metre>(0);
    let a = b.constant::<Centimetre>(HEIGHT, "A");
    b.hush(a);
    let c1 = cosine(&b, b.mul(k1, x) - b.mul(w1, b.t()));
    let y1 = b.mul(a, c1);
    let c2 = cosine(&b, b.mul(k2, x) - b.mul(w2, b.t()));
    b.join(c2, c1);
    let y2 = b.named(b.mul(a, c2), Y2);
    let y = b.named(b.sum(&[y1, y2]), Y);
    b.root(y);
    b.finish()
}

/// The water's height along it now, cm, a sample every SHOWN/SAMPLES m.
fn surface(run: &Run) -> Vec<f64> {
    (0..=SAMPLES)
        .map(|i| run.value_at(run.form.root, [i as f64 * SHOWN / SAMPLES as f64, 0., 0.]))
        .collect()
}

/// The tops of `ys` (higher than both neighbours and than `least`), m.
fn tops(ys: &[f64], least: f64) -> Vec<f64> {
    super::tops(ys, SHOWN / SAMPLES as f64, least)
}

/// The groups' middles: the tops of the water's square averaged over a wavelength.
fn groups(run: &Run, ys: &[f64]) -> Vec<f64> {
    let dx = SHOWN / SAMPLES as f64;
    let wide = ((run.q(LAMBDA).value() / dx).round() as usize).max(1);
    let squares: Vec<f64> = ys.iter().map(|y| y * y).collect();
    let mean: Vec<f64> = squares
        .windows(wide)
        .map(|w| w.iter().sum::<f64>() / wide as f64)
        .collect();
    // The average of a window sits half a window along.
    let shift = (wide - 1) as f64 * dx / 2.;
    // A group is where the waves add to more than one wave's own.
    tops(&mean, 0.6 * HEIGHT * HEIGHT)
        .into_iter()
        .map(|x| x + shift)
        .collect()
}

/// The one of `found` nearest `last` (within `reach` m), if it is clear of the far end.
fn nearest(found: &[f64], last: f64, reach: f64) -> Option<f64> {
    found
        .iter()
        .copied()
        .filter(|x| (x - last).abs() < reach && *x < SHOWN - 0.5)
        .min_by(|a, b| (a - last).abs().total_cmp(&(b - last).abs()))
}

/// How long a crest and its group are followed, at the least, before their speeds are read
/// as none found, s.
const FOLLOWS: f64 = 2.;

/// The speeds of a track, [t, crest], [t, group] in pairs, once followed half a second.
fn speeds(track: &[[f64; 2]]) -> Option<[f64; 2]> {
    match track {
        [c0, g0, .., c1, g1] if c1[0] - c0[0] > 0.5 => {
            let dt = c1[0] - c0[0];
            Some([(c1[1] - c0[1]) / dt, (g1[1] - g0[1]) / dt])
        }
        _ => None,
    }
}

/// Follow a group and a crest near its middle. The log is the last speeds measured (crest,
/// group; not a number before any), then the track in pairs [t, crest], [t, group]. When
/// either is lost, the track's speeds are kept and both are taken up afresh: the group
/// nearest the near end, and the crest nearest its middle.
fn after(run: &mut Run) {
    let t = run.t();
    let ys = surface(run);
    let (crests, middles) = (tops(&ys, 0.), groups(run, &ys));
    let lambda = run.q(LAMBDA).value();
    // At the start (a run begun again), nothing measured is kept.
    let mut kept = match run.log.first() {
        Some(k) if t > 0.02 => *k,
        _ => [f64::NAN; 2],
    };
    let mut track: Vec<[f64; 2]> = run.log.iter().skip(1).copied().collect();
    if track.last().is_some_and(|p| p[0] >= t) {
        track.clear();
        kept = [f64::NAN; 2];
    }
    let next = match track.as_slice() {
        [.., c, g] => nearest(&crests, c[1], lambda / 4.).zip(nearest(&middles, g[1], lambda / 2.)),
        _ => None,
    };
    if next.is_none() {
        if let Some(v) = speeds(&track) {
            kept = v;
        }
        track.clear();
    }
    let fresh = || {
        let g = middles.iter().copied().find(|x| *x < SHOWN / 2.)?;
        Some((nearest(&crests, g, lambda)?, g))
    };
    if let Some((c, g)) = next.or_else(fresh) {
        track.push([t, c]);
        track.push([t, g]);
    }
    if let Some(v) = speeds(&track) {
        kept = v;
    }
    // The cards are read at the followed crest.
    run.here = [
        track
            .get(track.len().saturating_sub(2))
            .map_or(0., |c| c[1]),
        0.,
        0.,
    ];
    run.log.clear();
    run.log.push(kept);
    run.log.extend(track);
}

/// The track now: the log past its first entry.
fn track(run: &Run) -> &[[f64; 2]] {
    run.log.get(1..).unwrap_or(&[])
}

/// The speeds of the crest and the group last measured.
fn followed(run: &Run) -> Option<(f64, f64)> {
    let [c, g] = *run.log.first()?;
    (c.is_finite() && g.is_finite()).then_some((c, g))
}

/// The first wave's height in the water `ys` (cm, the samples of [`surface`]): its share of
/// the transform at k₁ over the water shown (the Fourier transform's own), its size by
/// Pythagoras's own, (2/L)·|F(k₁)|.
fn first_height(ys: &[f64], k1: f64) -> f64 {
    let dx = SHOWN / SAMPLES as f64;
    // Half as many steps as samples: each middle falls on a sample.
    let at = |x: f64| ys.get((x / dx).round() as usize).copied().unwrap_or(0.);
    let [re, im] = transform_of(at, 0., SHOWN, k1, SAMPLES / 2);
    2. / SHOWN * long_side(re, im)
}

/// The same apart, from the two waves as the law has them: each cosine's two turning halves,
/// (A/2)·e^(±i(k_j·x − ω_j·t)), against e^(−ik₁x) over the water shown, in closed form.
fn first_height_law(k: [f64; 2], w: [f64; 2], t: f64) -> f64 {
    // ∫₀ᴸ e^(iqx) dx as (re, im).
    let whole = |q: f64| {
        if q.abs() < 1e-12 {
            [SHOWN, 0.]
        } else {
            [(q * SHOWN).sin() / q, (1. - (q * SHOWN).cos()) / q]
        }
    };
    let mut sum = [0., 0.];
    for (kj, wj) in k.iter().zip(w) {
        for s in [1., -1.] {
            let [ir, ii] = whole(s * kj - k[0]);
            // e^(−i·s·ω_j·t).
            let turn = -s * wj * t;
            let (c, n) = (turn.cos(), turn.sin());
            sum[0] += 0.5 * HEIGHT * (ir * c - ii * n);
            sum[1] += 0.5 * HEIGHT * (ir * n + ii * c);
        }
    }
    2. / SHOWN * sum[0].hypot(sum[1])
}

fn rows(run: &Run) -> Vec<Observable> {
    let (k1, k2, w1, w2) = (run.q(K1), run.q(K2), run.q(W1), run.q(W2));
    let crest_law: Q<MetrePerSecond> = ((w1 + w2) / (k1 + k2)).to();
    let group_law: Q<MetrePerSecond> = ((w2 - w1) / (k2 - k1)).to();
    let (crest, group) = followed(run).unwrap_or((0., 0.));
    // No crest and group followed for as long as it takes yet: nothing measured.
    let unfollowed = |o: Observable| {
        if followed(run).is_none() && run.t() < FOLLOWS {
            o.waiting()
        } else {
            o
        }
    };
    let mut out = Vec::new();
    // The chord between the two waves by ω's Taylor polynomial about k to the square (the
    // polynomial's own law; its derivatives ½√(g/k)… worked apart): the groups' speed, against
    // the groups followed.
    let (k, dk) = (run.q(K).value(), run.q(DK).value());
    let g = STANDARD_GRAVITY.value();
    let at = [
        (g * k).sqrt(),
        0.5 * (g / k).sqrt(),
        -0.25 * (g / (k * k * k)).sqrt(),
    ];
    let chord = (taylor_sum(&at, dk / 2.) - taylor_sum(&at, -dk / 2.)) / dk.max(1e-12);
    // The water at the followed crest by the sum formula (the identities' own): the two waves'
    // cosines as 2·cos(mean)·cos(half the difference), against the water there.
    let (x, t) = (run.here[0], run.t());
    let (a1, a2) = (
        run.q(K1).value() * x - run.q(W1).value() * t,
        run.q(K2).value() * x - run.q(W2).value() * t,
    );
    let quarter = std::f64::consts::FRAC_PI_2;
    let [twice_mean, half_diff] = sin_sum(a1 + quarter, a2 + quarter);
    // The groups a whole turn of the two waves apart (interference's own turns apart, Δk·x), as
    // far as one group from the next, against the groups found.
    let apart_one = phase_apart(1., TAU / dk.max(1e-12));
    let spacing = TAU / apart_one.max(1e-12);
    let middles = groups(run, &surface(run));
    if let Some(found) = middles.get(1).zip(middles.first()).map(|(b, a)| b - a) {
        out.push(
            // The law's number, in metres (SI by construction).
            Row::new(
                "groups apart, by the turns apart",
                Q::<Metre>::from_si(spacing),
            )
            .against(Q::<Metre>::from_si(found))
            .row(),
        );
    }
    out.push(
        // The law's number, in centimetres (SI by construction: 1e-2 m each).
        Row::new(
            "the water at the crest, by the sum formula",
            Q::<Centimetre>::from_si(HEIGHT * twice_mean * half_diff * 1e-2),
        )
        // The kernel's number, in centimetres.
        .against(Q::<Centimetre>::from_si(
            run.value_at(run.form.root, run.here) * 1e-2,
        ))
        .row(),
    );
    if followed(run).is_some() {
        // The law's number, in metres a second (SI by construction).
        out.push(
            Row::new(
                "the groups' speed, by the Taylor polynomial",
                Q::<MetrePerSecond>::from_si(chord),
            )
            .against(Q::<MetrePerSecond>::from_si(group))
            .row(),
        );
    }
    // The first wave picked out of the water by the Fourier transform, against its height as
    // the two waves' closed form has it over the water shown.
    let ys = surface(run);
    let (kv, wv) = ([k1.value(), k2.value()], [w1.value(), w2.value()]);
    out.push(
        // The transform's number, in centimetres (SI by construction: 1e-2 m each).
        Row::new(
            "the first wave's height, by the Fourier transform",
            Q::<Centimetre>::from_si(first_height(&ys, kv[0]) * 1e-2),
        )
        .against(Q::<Centimetre>::from_si(first_height_law(kv, wv, t) * 1e-2))
        .row(),
    );
    out.extend([
        // The kernel's number, in metres a second (SI by construction).
        unfollowed(
            Row::new("the crests move at", Q::<MetrePerSecond>::from_si(crest))
                .against(crest_law)
                .row(),
        ),
        // The kernel's number, in metres a second (SI by construction).
        unfollowed(
            Row::new("the groups move at", Q::<MetrePerSecond>::from_si(group))
                .against(group_law)
                .row(),
        ),
        Row::new("Δω/Δk, from the cards", run.q(SLOPE))
            .against(group_speed(run.q(K)))
            .row(),
    ]);
    out
}

/// The water on the stage: its ends and its level; stage units a metre along and a
/// centimetre up.
const WATER: (f32, f32, f32) = (0.08, 1.52, 0.4);
const PER_CM: f32 = 0.03;

fn stage_x(x: f64) -> f32 {
    let (x0, x1, _) = WATER;
    x0 + (x1 - x0) * (x / SHOWN) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, _, y) = WATER;
    let (c, g) = match track(run) {
        [.., c, g] => (c[1], g[1]),
        _ => (3., 3.),
    };
    algebra::places(
        run,
        &[
            LAMBDA.at([stage_x(c), y + 0.2]),
            DELTA.at([stage_x(g) + 0.1, y + 0.3]),
            G.at([0.12, y - 0.3]),
            K.at([stage_x(c) + 0.1, y + 0.2]),
            DK.at([stage_x(g) + 0.2, y + 0.3]),
            K1.at([stage_x(g) - 0.2, y + 0.22]),
            K2.at([stage_x(g) + 0.2, y + 0.22]),
            W1.at([stage_x(g) - 0.2, y - 0.22]),
            W2.at([stage_x(g) + 0.2, y - 0.22]),
            SLOPE.at([stage_x(g), y - 0.3]),
            Y2.at([stage_x(c) + 0.15, y - 0.12]),
            Y.at([stage_x(c), y - 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The water's surface as the form has it, the deep below it; a gold ball on the followed
    // crest and a green bar under the followed group's middle, each with its track so far.
    let (x0, x1, y) = WATER;
    let ys = surface(run);
    let pts: Vec<[f32; 2]> = ys
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let x = i as f64 * SHOWN / SAMPLES as f64;
            [stage_x(x), y - PER_CM * *h as f32]
        })
        .collect();
    stage.rect(
        [x0, y + PER_CM * (2. * HEIGHT) as f32],
        [x1, 0.8],
        0.,
        ink::COOL,
        0.12,
        0.,
    );
    kit::glow_path(stage, &pts, kit::pen::LINE, ink::COOL, 1.);
    if let [.., c, g] = track(run) {
        let top = y - PER_CM * (2. * HEIGHT) as f32 - 0.03;
        kit::ball(stage, [stage_x(c[1]), top], 0.012, ink::GOLD, 0.6);
        stage.line(
            [stage_x(g[1]), y + PER_CM * (2. * HEIGHT) as f32 + 0.02],
            [stage_x(g[1]), y + PER_CM * (2. * HEIGHT) as f32 + 0.08],
            kit::pen::LINE,
            ink::GREEN,
            0.9,
            0.3,
        );
        if let [c0, g0, ..] = track(run) {
            stage.line(
                [stage_x(c0[1]), top],
                [stage_x(c[1]), top],
                kit::pen::HAIR,
                ink::GOLD,
                0.6,
                0.,
            );
            let low = y + PER_CM * (2. * HEIGHT) as f32 + 0.05;
            stage.line(
                [stage_x(g0[1]), low],
                [stage_x(g[1]), low],
                kit::pen::HAIR,
                ink::GREEN,
                0.6,
                0.,
            );
        }
    }
    let rule = 0.85;
    crate::phys::metre_ticks(stage, (0..=SHOWN as usize).step_by(2), stage_x, rule);
    kit::note(
        stage,
        format!("{} s; gold: a crest, green: a group", crate::short(run.t())),
    );
}

fn plot(run: &Run) -> Plot {
    // How fast deep water turns against its wavenumber, and the two waves on it.
    let top = 2. * run.q(K2).value();
    Graph::<PerMetre, RadianPerSecond>::new(
        Axis::new("wavenumber", 0., top),
        Axis::new("turns at", 0., deep_water(run.q(K2) * 2.).value() * 1.05),
    )
    .law(deep_water)
    .measured(
        "the two waves",
        Trace::Dots,
        [(run.q(K1), run.q(W1)), (run.q(K2), run.q(W2))],
        ink::GOLD,
    )
    .done()
}

pub static DISPERSION_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(dispersion_form, rows, draw, plot, places)
};

pub const DISPERSION: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    params: DISPERSION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Follow another group"),
    ..crate::phys::spine::lens_of("dispersion", "4D", |_| {
        Box::new(Algebra::new(&DISPERSION_SPEC, DISPERSION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&DISPERSION_SPEC, DISPERSION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(3 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn crests_run_at_omega_over_k_and_groups_at_the_chord_near_half_that() {
        for v in [[0.8, 20.], [0.5, 30.], [1.2, 15.]] {
            let a = run(&v, None);
            // Closed forms: k = 2π/λ, ω = √(gk) for k(1 ∓ δ/2).
            let k = TAU / v[0];
            let (k1, k2) = (k * (1. - v[1] / 200.), k * (1. + v[1] / 200.));
            let (w1, w2) = ((9.806_65 * k1).sqrt(), (9.806_65 * k2).sqrt());
            let (crest, group) = followed(&a.run).unwrap_or((0., 0.));
            let (want_c, want_g) = ((w1 + w2) / (k1 + k2), (w2 - w1) / (k2 - k1));
            assert!(
                (crest / want_c - 1.).abs() < 0.03,
                "{v:?}: {crest} {want_c}"
            );
            assert!(
                (group / want_g - 1.).abs() < 0.05,
                "{v:?}: {group} {want_g}"
            );
            // The chord comes to the tangent: ½√(g/k), within a part in a hundred.
            let tangent = 0.5 * (9.806_65 / k).sqrt();
            assert!((want_g / tangent - 1.).abs() < 0.01);
            assert!(off(&a, "Δω/Δk, from the cards") < 0.01);
        }
    }

    #[test]
    fn without_the_chord_or_the_second_wave_a_row_breaks() {
        let v = [0.8, 20.];
        // Marks in order: the chord, then the second wave.
        assert!(off(&run(&v, Some(0)), "Δω/Δk, from the cards") > 0.5);
        assert!(off(&run(&v, Some(1)), "the groups move at") > 0.2);
    }
}
