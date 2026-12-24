//! Sound as a wave of pressure, made of its formulas: the air in a tube as slices, each
//! pushed by the pressures either side, the pressure where the slices crowd,
//! p = −B·Δs/Δx, and each slice moved on by the difference, ρ·dw/dt = −Δp/Δx: the wave
//! equation of sound. A clap at the left end runs along at √(B/ρ).

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::wave_pull;
use crate::math::number::{square_root, square_root_of};
use crate::phys::fluids::density_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const STIFFNESS: Slider<Kilopascal> =
    Slider::new(0, Range::new("air's stiffness B", 50., 300., 142.));
const DENSITY: Slider<KilogramPerCubicMetre> =
    Slider::new(1, Range::new("air's density", 0.5, 5., 1.2).log());

pub const SOUND_WAVE_PARAMS: &[Param] = &[STIFFNESS.param, DENSITY.param];

/// The tube's slices and length (m); the two places the clap is heard at (m); the clap's
/// push (µm) and how long a stretch of air it moves at once (m).
const SLICES: usize = 80;
const LONG: f64 = 2.;
const HEAR: [f64; 2] = [0.5, 1.5];
const PUSH: f64 = 10.;
const CLAP_LONG: f64 = 0.3;
/// The tube's cross-section, m²: the air in it is its density times its volume.
const SECTION: f64 = 0.01;

/// The letters of the form, each with the unit it is read in.
const B: Letter<Kilopascal> = Letter::new("B");
const RHO: Letter<KilogramPerCubicMetre> = Letter::new("ρ");
const S: Letter<Micrometre> = Letter::new("s");
const W: Letter<MillimetrePerSecond> = Letter::new("w");
const DX: Letter<Metre> = Letter::new("Δx");
const P: Letter<Pascal> = Letter::new("p");
const V: Letter<MetrePerSecond> = Letter::new("v");

/// The speed of sound in a medium of stiffness `b` and density `rho`: √(B/ρ).
pub fn sound_speed(b: Q<Kilopascal>, rho: Q<KilogramPerCubicMetre>) -> Q<MetrePerSecond> {
    (b / rho).sqrt().to()
}

/// The speed of sound in a medium of stiffness `stiff` and density `rho`: v = √(B/ρ) (the
/// root's own).
fn speed_in<'b>(
    b: &'b Build<Second>,
    stiff: N<'b, Pressure>,
    rho: N<'b, Density>,
) -> N<'b, Velocity> {
    square_root(b, stiff / rho)
}

/// Sound's own law, as a part of another lens's form: the speed of sound in a medium of
/// stiffness `stiff` and density `rho`, v = √(B/ρ), marked there as this lens.
pub fn sound_speed_in<'b>(
    b: &'b Build<Second>,
    stiff: N<'b, Pressure>,
    rho: N<'b, Density>,
) -> N<'b, Velocity> {
    b.entry("sound-waves", || {
        let v = speed_in(b, stiff, rho);
        b.mark(v, "the speed of sound, √(B/ρ)", 0., Some("sound-waves"));
        v
    })
}

/// [`sound_speed_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let stiff = b.constant::<Kilopascal>(142., "B");
    sound_speed_in(&b, stiff, b.constant::<KilogramPerCubicMetre>(1.2, "ρ"));
    b.finish()
}

static LAW: Law = Law::new("sound-waves");

/// Sound's own law, as a law called: the speed of sound (m/s) in a medium of stiffness `stiff`
/// (Pa) and density `rho` (kg/m³), √(B/ρ).
pub fn sound_speed_of(stiff: f64, rho: f64) -> f64 {
    LAW.gives(square_root_of(stiff / rho))
}

/// Each slice pushed by its neighbours' crowding, B·(s before + s after − 2s)/Δx² over ρ (the
/// wave equation's own pull), ρ the tube's air over its volume, m/V (density's own); the left
/// end clapped in and back once, a straight push in over 2σ and back over 2σ; v = √(B/ρ) (the
/// root's own), the cards' speed.
pub fn sound_wave_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SLICES - 1));
    let stiff = b.slider(STIFFNESS, B);
    let rho = b.slider(DENSITY, RHO);
    let dx = b.constant_as(LONG / SLICES as f64, DX);
    let j = b.site();
    let s = b.integral::<Micrometre>(None);
    let s = b.named(s, S);
    let w = b.integral::<MillimetrePerSecond>(None);
    let w = b.named(w, W);
    // µm a second from mm a second: the shift's rate in its own unit.
    b.feed(s, b.mul(w, b.convert(1e3)));
    // The clap: the left end pushed in and back once, as the first slice feels it.
    let stretch = b.constant::<Metre>(CLAP_LONG, "clap");
    let push = b.constant::<Micrometre>(PUSH, "push");
    b.hush(stretch);
    b.hush(push);
    // √(B/ρ) in metres a second: B in pascals.
    let v = b.named(speed_in(&b, b.mul(stiff, b.convert(1e3)), rho), V);
    let wide = stretch / v;
    let s2 = b.t() / wide;
    let (two, four) = (b.number(2.), b.number(4.));
    let rising = b.mul(s2, b.less(s2, two)) / two;
    let falling = b.mul(four - s2, b.less(s2, four) - b.less(s2, two)) / two;
    let clap = b.mul(push, b.sum(&[rising, falling]));
    b.term(clap, "the clap");
    let first = b.less(j, b.number(1.5));
    let before = b.sum(&[b.neighbour(s, -1, "s before"), b.mul(first, clap)]);
    let after = b.neighbour(s, 1, "s after");
    // The pressure this slice feels from its crowding (each side), and its push on.
    // kPa·µm/m is mPa: a thousandth of a pascal.
    b.named(b.mul(b.mul(stiff, before - s) / dx, b.convert(1e-3)), P);
    // The air the slices carry: the tube's air, as much as the density set fills it with,
    // over the tube's volume (density's own law).
    let volume = b.constant::<CubicMetre>(LONG * SECTION, "V");
    b.hush(volume);
    let carried = density_of(&b, b.mul(rho, volume), volume);
    // ρ·dw/dt = B·(s before + s after − 2s)/Δx²: kPa·µm/m² over kg/m³ is mm/s².
    b.feed(w, wave_pull(&b, stiff / carried, s, &[before, after], dx));
    b.root(s);
    b.finish()
}

/// The slice at a place along the tube.
fn slice(x: f64) -> usize {
    ((x / LONG * SLICES as f64).round() as usize).saturating_sub(1)
}

/// The model's seconds a second of the viewer's: slowed so the clap takes four seconds to
/// run the tube's length, whatever its speed.
fn pace(run: &Run) -> f64 {
    LONG / sound_speed(run.q(B), run.q(RHO)).value().max(1e-9) / 4.
}

/// How long the plot shows: the clap and its run there, back and along again, at the speed
/// `v` (m/s); nothing while it is none.
fn shown_at(v: f64) -> f64 {
    if v > 0. {
        (8. * CLAP_LONG + 3. * LONG) / v
    } else {
        0.
    }
}

/// [`shown_at`] the law's speed, for the plot.
fn shown(run: &Run) -> f64 {
    shown_at(sound_speed(run.q(B), run.q(RHO)).value())
}

/// The two listened-to slices' shifts over time, one entry each a step, the nearer first,
/// until the plot's end.
fn after(run: &mut Run) {
    let t = run.t();
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    // Until the plot's end at the form's own speed, the cards' v.
    if run.log.last().is_some_and(|p| p[0] == t) || t > shown_at(run.q(V).value()) {
        return;
    }
    let s = run.along(run.form.root);
    for x in HEAR {
        run.log.push([t, s.get(slice(x)).copied().unwrap_or(0.)]);
    }
}

/// When the clap's crest passed listened-to place `k`.
fn heard(run: &Run, k: usize) -> Option<f64> {
    let seen: Vec<[f64; 2]> = run.log.iter().skip(k).step_by(2).copied().collect();
    super::string_wave::first_crest(&seen, 0.2 * PUSH)
}

/// The clap's speed: the gap between the listened-to places over the time between them.
fn measured(run: &Run) -> Option<f64> {
    let (a, b) = (heard(run, 0)?, heard(run, 1)?);
    let gap = (slice(HEAR[1]) - slice(HEAR[0])) as f64 * LONG / SLICES as f64;
    (b > a).then_some(gap / (b - a))
}

fn rows(run: &Run) -> Vec<Observable> {
    let law = sound_speed(run.q(B), run.q(RHO));
    let mut out = Vec::new();
    if measured(run).is_some() || run.t() > (8. * CLAP_LONG + 2. * HEAR[1]) / law.value() {
        out.push(
            Row::new(
                "the clap's speed",
                // The kernel's number, in metres a second (SI by construction).
                Q::<MetrePerSecond>::from_si(measured(run).unwrap_or(0.)),
            )
            .against(law)
            .row(),
        );
    }
    // The cards' speed, √(B/ρ), against the clap's measured.
    // None heard at both by the law's time well past the far one: none found.
    let by = (8. * CLAP_LONG + 2. * HEAR[1]) / law.value();
    match measured(run) {
        // The kernel's number, in metres a second (SI by construction).
        Some(m) => out.push(
            Row::new("√(B/ρ), from the cards", run.q(V))
                .against(Q::<MetrePerSecond>::from_si(m))
                .row(),
        ),
        None if run.t() > by => out.push(
            Row::new("√(B/ρ), from the cards", run.q(V))
                .against(law)
                .row()
                .found_none(),
        ),
        None => {}
    }
    // The kernel's number, in seconds (SI by construction).
    out.push(Row::new("time", Q::<Second>::from_si(run.t()).to::<Millisecond>()).row());
    out
}

/// The tube on the stage.
const TUBE: (f32, f32, f32) = (0.12, 1.48, 0.45);

fn sx(x: f64) -> f32 {
    TUBE.0 + (TUBE.1 - TUBE.0) * (x / LONG) as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = TUBE.2;
    algebra::places(
        run,
        &[
            B.at([sx(0.3), y - 0.12]),
            RHO.at([sx(0.5), y - 0.12]),
            DX.at([sx(0.2), y + 0.12]),
            S.at([sx(HEAR[1]), y + 0.12]),
            W.at([sx(HEAR[1]) + 0.08, y + 0.12]),
            P.at([sx(HEAR[0]), y + 0.12]),
            V.at([sx(1.), y - 0.2]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The tube of air as thin upright slices, each where its shift puts it (shifts drawn
    // a thousand times larger), crowded ones dark and spread ones light; two microphones.
    let y = TUBE.2;
    let s = run.along(run.form.root);
    let dx = LONG / SLICES as f64;
    kit::glass(stage, [TUBE.0, y - 0.1], [TUBE.1, y + 0.1]);
    let at = |i: usize| -> f64 {
        let shift = if i == 0 || i > s.len() {
            0.
        } else {
            s.get(i - 1).copied().unwrap_or(0.)
        };
        i as f64 * dx + shift * 1e-6 * 1000. * 20.
    };
    for i in 1..SLICES {
        let (here, left, right) = (at(i), at(i - 1), at(i + 1));
        let crowd = ((right - left) / (2. * dx) - 1.) as f32;
        stage.line(
            [sx(here), y - 0.09],
            [sx(here), y + 0.09],
            kit::pen::FINE,
            ink::mix(ink::COOL, ink::INK, (0.5 - 4. * crowd).clamp(0., 1.)),
            0.9,
            0.,
        );
    }
    kit::block(stage, [0.04, y - 0.09], [TUBE.0, y + 0.09], ink::VIOLET, 0.);
    for x in HEAR {
        kit::ball(stage, [sx(x), y - 0.14], 0.015, ink::GREEN, 0.3);
        stage.tag([sx(x), y - 0.17], "heard", ink::GREEN, Anchor::Middle);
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
    let law = sound_speed(run.q(B), run.q(RHO)).value();
    let end = shown(run);
    let mut plot = Graph::<Second, Micrometre>::new(
        Axis::new("time", 0., end),
        Axis::new("shift at the far microphone", -PUSH * 1.2, PUSH * 1.2),
    )
    .measured(
        "the air",
        Trace::Line,
        run.log
            .iter()
            .skip(1)
            .step_by(2)
            // The log holds seconds and micrometres (1e-6 m).
            .map(|[t, s]| (Q::from_si(*t), Q::from_si(*s * 1e-6))),
        ink::COOL,
    )
    .done();
    // From when the crest passed the near place, or before that from the peak of the
    // push at the end (four of its widths in), when the law has it at the far place.
    let arrive = heard(run, 0).map_or(2. * CLAP_LONG / law + HEAR[1] / law, |a| {
        a + (HEAR[1] - HEAR[0]) / law
    });
    plot.series.push(Series::theory(
        "√(B/ρ) has it here",
        Trace::Rule,
        vec![[arrive, 0.]],
    ));
    plot
}

pub static SOUND_WAVE_SPEC: Spec = Spec {
    h: crate::step!(4e-6),
    pace,
    after: Some(after),
    ..Spec::new(sound_wave_form, rows, draw, plot, places)
};

pub const SOUND_WAVES: crate::Lens = crate::Lens {
    scale: Some(0),
    offer: Some(offered),
    params: SOUND_WAVE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Clap again"),
    ..crate::phys::spine::lens_of("sound-waves", "4D", |_| {
        Box::new(Algebra::new(&SOUND_WAVE_SPEC, SOUND_WAVE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&SOUND_WAVE_SPEC, SOUND_WAVE_PARAMS);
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
    fn the_clap_runs_at_the_root_of_b_over_rho() {
        for v in [[142., 1.2], [300., 0.5], [50., 5.]] {
            let a = run(&v, None);
            // Closed form: √(B/ρ), B in pascals.
            let want = (v[0] * 1000. / v[1]).sqrt();
            let got = measured(&a.run).unwrap_or(0.);
            assert!((got / want - 1.).abs() < 0.03, "{v:?}: {got} {want}");
        }
    }

    #[test]
    fn without_the_clap_or_the_pressures_no_sound_is_heard() {
        // The parts in order: the root (the clap as wide as the speed), the clap, the air's
        // density, the wave equation's pull.
        for i in [0, 1, 3] {
            let a = run(&[142., 1.2], Some(i));
            assert!(measured(&a.run).is_none(), "{i}");
        }
    }
}
