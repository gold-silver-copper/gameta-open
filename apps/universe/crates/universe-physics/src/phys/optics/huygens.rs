//! Huygens' principle, made of its formulas: a front of light meets glass at θ₁; each point it
//! touches along the surface starts a wavelet into the glass, the points a distance s apart,
//! each later than the last by a share s·sin θ₁/λ₁ of a turn. Far off in the glass at an angle
//! θ, the wavelet from point k has come k·s·sin θ/λ₂ of a turn less far, λ₂ = λ₁·v₂/v₁, so
//! there they add as turning arrows of turn φ = 2π·s·(sin θ₁/λ₁ − sin θ/λ₂). They are all in
//! step only where sin θ = (v₂/v₁)·sin θ₁: the light goes on into the glass that way.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::added;
use crate::math::number::squared;
use crate::math::trigonometry::{sine, superposed_in};
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::magnetism::light_speed_in;
use crate::phys::waves::{phase_apart, phase_of};
use crate::units::count::Points;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const INCIDENCE: Slider<Degree> = Slider::new(0, Range::new("front comes in at", 5., 75., 40.));
const SLOWER: Slider<Pure> = Slider::new(
    1,
    Range::new("speed in the glass, of in the air", 0.5, 1., 0.67),
);
const POINTS: Slider<Points> = Slider::new(
    2,
    Range::new("points sending wavelets", 4., 40., 24.).whole(),
);

pub const HUYGENS_PARAMS: &[Param] = &[INCIDENCE.param, SLOWER.param, POINTS.param];

/// The most points the form holds; their spacing, of a wavelength in the air; the angles
/// looked along, and how many.
const MOST: usize = 40;
/// The light's wavelength in the air, which the paths are counted in.
const AIR: Q<Metre> = Q::new(5e-7);
const SPACING: f64 = 0.25;
const LOOKS: usize = 1800;

/// A degree, and one slit's (or all in step's) brightness: the units an angle and a
/// brightness are read in.
const DEGREE: Q<Degree> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// The letters of the form, each with the unit it is read in.
const T1: Letter<Degree> = Letter::new("θ₁");
const RATIO: Letter<Pure> = Letter::new("v₂/v₁");
const MU: Letter<HenryPerMetre> = Letter::new("μ_0");
const EPS: Letter<FaradPerMetre> = Letter::new("ε_0");
const EPS2: Letter<FaradPerMetre> = Letter::new("ε_2");
const V1: Letter<MetrePerSecond> = Letter::new("v₁");
const V2: Letter<MetrePerSecond> = Letter::new("v₂");
const N: Letter<Points> = Letter::new("N");
const LATER: Letter<Pure> = Letter::new("s·sin θ₁/λ₁");
const AHEAD: Letter<Pure> = Letter::new("s·sin θ/λ₂");
const PHI: Letter<Pure> = Letter::new("φ");
const MORE: Letter<Pure> = Letter::new("the other wavelets");
const SUM_RE: Letter<Pure> = Letter::new("Σ cos kφ");
const SUM_IM: Letter<Pure> = Letter::new("Σ sin kφ");
const I: Letter<Pure> = Letter::new("I");

/// Where the light goes on into the glass: sin θ₂ = (v₂/v₁)·sin θ₁.
pub fn snell_by_speeds(theta1: Q<Degree>, ratio: f64) -> Q<Degree> {
    Q::<Radian>::from_si((ratio * theta1.sin()).asin()).to()
}

/// φ = 2π(s sin θ₁/λ₁ − s sin θ/λ₂); I = |Σ_{k<N} e^(ikφ)|²/N², all in step 1.
type Ld = <Metre as Unit>::D;

/// A point's wavelet, the turns it has made along its path `path` of light of wavelength
/// `lambda` (interference's own law of a path).
fn turns<'b>(b: &'b Build<Second>, path: N<'b, Ld>, lambda: N<'b, Ld>) -> N<'b, One> {
    phase_of(b, path, lambda)
}

/// Huygens' principle, as a part of another lens's form: the wavelet a point of a front sends,
/// as its turn where it has come the path `path` (light of wavelength `lambda`), marked there
/// as this lens.
pub fn wavelet<'b>(b: &'b Build<Second>, path: N<'b, Ld>, lambda: N<'b, Ld>) -> N<'b, One> {
    b.entry("huygens", || {
        let t = turns(b, path, lambda);
        b.mark(t, "a point's wavelet", 0., Some("huygens"));
        t
    })
}

static LAW: crate::law::Law = crate::law::Law::new("huygens");

/// Huygens' principle, as a law called: the turns a point's wavelet has made where it has come
/// the path `path` (light of wavelength `lambda`), by interference's own law of a path.
pub fn wavelet_turns(path: f64, lambda: f64) -> f64 {
    LAW.gives(phase_apart(path, lambda))
}

/// [`wavelet`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let lambda = b.constant::<Metre>(5e-7, "λ");
    wavelet(&b, b.constant::<Metre>(1e-6, "r"), lambda);
    b.finish()
}

/// The glass a medium of the wave of fields: the speed set, of the air's, held as the glass's
/// permittivity ε₂ = ε₀/(v₂/v₁)²; the light's speed in it v₂ = 1/√(μ₀ε₂) by the wave of fields'
/// own law, in the air v₁ = c.
pub fn huygens_form() -> Form {
    let b = Build::<Second>::new();
    let theta1 = b.slider(INCIDENCE, T1);
    let share = b.slider(SLOWER, RATIO);
    let mu0 = b.constant_as(PERMEABILITY.value(), MU);
    let eps0 = b.constant_as(PERMITTIVITY.value(), EPS);
    b.hush(mu0);
    b.hush(eps0);
    let share2 = squared(&b, share);
    let eps2 = b.named(eps0 / share2, EPS2);
    b.hush(eps2);
    let v2 = b.named(light_speed_in(&b, mu0, eps2), V2);
    let v1 = b.constant_as(LIGHT.value(), V1);
    b.hush(v1);
    let ratio = v2 / v1;
    let count = b.slider(POINTS, N);
    let theta = b.axis::<Degree>(0);
    let rad = PI / 180.;
    let s = b.number(SPACING);
    let in_sine = sine(&b, b.mul(theta1, b.convert(rad)));
    let out_sine = sine(&b, b.mul(theta, b.convert(rad)));
    b.join(out_sine, in_sine);
    let later = b.named(b.mul(s, in_sine), LATER);
    let ahead = b.named(b.mul(s, out_sine) / ratio, AHEAD);
    // Each next point's wavelet a path Δ = s·(sin θ₁/λ₁ − sin θ/λ₂) wavelengths of the air on:
    // the turns apart its path makes (interference's own law), λ₁ the air's.
    let air = b.constant::<Metre>(AIR.value(), "λ₁");
    b.hush(air);
    let phi = b.named(turns(&b, b.mul(later - ahead, air), air), PHI);
    // The other wavelets, each a turning arrow k·φ on, superposed.
    let more = b.constant_as(1., MORE);
    b.term(more, "the other wavelets");
    let arrows: Vec<_> = (1..MOST)
        .map(|k| {
            let on = b.less(b.number(k as f64 + 0.5), count);
            (b.mul(more, on), b.mul(b.number(k as f64), phi))
        })
        .collect();
    let (re_more, im_more) = superposed_in(&b, &arrows);
    // The first point's arrow and the others' added head to tail.
    let first = Vector::new(&b, [b.number(1.), b.number(0.)]);
    let [re, im] = added(&b, first, &[Vector::new(&b, [re_more, im_more])]).xs;
    let (re, im) = (b.named(re, SUM_RE), b.named(im, SUM_IM));
    let (re2, im2, n2) = (squared(&b, re), squared(&b, im), squared(&b, count));
    b.join(im2, re2);
    b.join(n2, re2);
    b.join(share2, re2);
    let i = b.named(b.sum(&[re2, im2]) / n2, I);
    b.root(i);
    b.finish()
}

/// The brightness at `theta` degrees into the glass, of all in step.
fn bright(run: &Run, theta: f64) -> f64 {
    run.value_at(run.form.root, [theta, 0., 0.])
}

/// The brightest way into the glass, (angle, brightness), between the surface's two ends.
fn brightest(run: &Run) -> (f64, f64) {
    let step = 180. / LOOKS as f64;
    let ys: Vec<f64> = (0..=LOOKS)
        .map(|i| bright(run, -90. + i as f64 * step))
        .collect();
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
    let off = if bend.abs() > 1e-12 {
        0.5 * (a - c) / bend
    } else {
        0.
    };
    (-90. + (i as f64 + off) * step, top - 0.25 * (a - c) * off)
}

/// The first dark way past the brightest `at` (toward the surface), the bottom of the dip that
/// follows, set at the parabola's bottom through it and its neighbours; none before 90°.
fn dark_after(run: &Run, at: f64) -> Option<f64> {
    let step = 180. / LOOKS as f64;
    let mut ys = vec![bright(run, at)];
    let mut x = at;
    while x + step <= 90. {
        x += step;
        let y = bright(run, x);
        match ys.as_slice() {
            [.., a, b] if y > *b && *b <= *a => {
                let bend = a - 2. * b + y;
                let off = if bend.abs() > 1e-12 {
                    0.5 * (a - y) / bend
                } else {
                    0.
                };
                return Some(x - step + off * step);
            }
            _ => ys.push(y),
        }
    }
    None
}

/// The cards are read along the brightest way into the glass.
fn after(run: &mut Run) {
    run.here = [brightest(run).0, 0., 0.];
}

fn rows(run: &Run) -> Vec<Observable> {
    // The law reads the sliders, not the form.
    let theta1 = run.slider(INCIDENCE);
    let ratio = run.get_param(SLOWER.index);
    let (at, height) = brightest(run);
    let mut out = vec![
        Row::new("brightest way into the glass", DEGREE * at)
            .against(snell_by_speeds(theta1, ratio))
            .row(),
        Row::new("how bright there, of all in step", ONE * height)
            .against(Q::new(1.))
            .row(),
    ];
    // Halfway (in the sine, where the turn φ is) from the brightest to the first dark found
    // past it: the N wavelets each π/N on from the last. Apart: |Σ e^(ikπ/N)|²/N² =
    // 1/(N sin(π/2N))².
    // No dark found past it at all (one wavelet alone): none found.
    let n = run.get_param(POINTS.index).round().max(1.);
    // Dark where the N wavelets go once round, N·φ = 2π: sin θ = (v₂/v₁)(sin θ₁ + 1/(N·s)).
    let sine = ratio * (theta1.sin() + 1. / (n * SPACING));
    let dark = dark_after(run, at);
    if sine < 1. {
        let row = Row::new("first dark past it", DEGREE * dark.unwrap_or(0.))
            .against(DEGREE * sine.asin().to_degrees())
            .row();
        out.push(if dark.is_some() {
            row
        } else {
            row.found_none()
        });
    }
    let halfway = |b: f64| {
        Row::new("halfway to the first dark, of all in step", ONE * b)
            .against(ONE / (n * (PI / (2. * n)).sin()).powi(2))
            .row()
    };
    out.push(match dark {
        Some(dark) => {
            let half = ((at.to_radians().sin() + dark.to_radians().sin()) / 2.)
                .asin()
                .to_degrees();
            halfway(bright(run, half))
        }
        None => halfway(0.).found_none(),
    });
    out
}

/// The stage: the glass's surface, where the points are, and a wavelength in the air.
const SURFACE_Y: f32 = 0.45;
const LEFT: f32 = 0.3;
const PER_WAVE: f32 = 0.09;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = run.get_param(POINTS.index).round();
    let right = LEFT + PER_WAVE * (SPACING * n) as f32;
    algebra::places(
        run,
        &[
            T1.at([LEFT - 0.1, SURFACE_Y - 0.12]),
            RATIO.at([right + 0.1, SURFACE_Y + 0.12]),
            V2.at([right + 0.1, SURFACE_Y + 0.22]),
            N.at([(LEFT + right) / 2., SURFACE_Y - 0.05]),
            LATER.at([LEFT + 0.1, SURFACE_Y - 0.06]),
            AHEAD.at([LEFT + 0.1, SURFACE_Y + 0.1]),
            PHI.at([(LEFT + right) / 2., SURFACE_Y + 0.2]),
            MORE.at([right, SURFACE_Y - 0.05]),
            I.at([(LEFT + right) / 2. + 0.2, SURFACE_Y + 0.35]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The air above, the glass below; fronts coming in at θ₁, a wavelength apart, moving on;
    // from each point the front has reached along the surface, its wavelet, a ring growing at
    // the glass's speed; and the way the wavelets add in step, drawn from the brightest found.
    let theta1 = run.get_param(INCIDENCE.index).to_radians();
    let ratio = run.get_param(SLOWER.index);
    let n = run.get_param(POINTS.index).round() as usize;
    let right = LEFT + PER_WAVE * (SPACING * n as f64) as f32;
    stage.rect([0.05, SURFACE_Y], [1.55, 0.95], 0., ink::COOL, 0.12, 0.);
    stage.line(
        [0.05, SURFACE_Y],
        [1.55, SURFACE_Y],
        kit::pen::FINE,
        ink::COOL,
        0.9,
        0.,
    );
    // A wavelength of travel a second in the air, shown slowly.
    let t = run.t() * 0.5;
    let (sn, cs) = (theta1.sin() as f32, theta1.cos() as f32);
    for m in 0..10 {
        // Fronts: lines at right angles to the way in, a wavelength apart, past the left end
        // by (m − t mod 1) wavelengths.
        let back = PER_WAVE * (m as f32 - (t.fract() as f32));
        let foot = [LEFT - back / sn.max(0.05), SURFACE_Y];
        let along = [-cs, -sn];
        let start = [foot[0] + along[0] * 0.02, foot[1] + along[1] * 0.02];
        let end = [foot[0] + along[0] * 0.4, foot[1] + along[1] * 0.4];
        if foot[0] > 0.05 && foot[0] < 1.55 {
            stage.line(start, end, kit::pen::HAIR, ink::GOLD, 0.5, 0.);
        }
    }
    for k in 0..n {
        let x = LEFT + PER_WAVE * (SPACING * k as f64) as f32;
        kit::ball(stage, [x, SURFACE_Y], 0.006, ink::GOLD, 0.6);
        // Reached by the front (k·s·sin θ₁ wavelengths of travel) and grown since.
        let since = t - SPACING * k as f64 * theta1.sin();
        let r = PER_WAVE * (ratio * since.rem_euclid(3.)) as f32;
        if since > 0. && r > 0.003 {
            stage.ring([x, SURFACE_Y], r, kit::pen::HAIR, ink::COOL, 0.25, 0.);
        }
    }
    let (at, _) = brightest(run);
    let way = at.to_radians();
    let mid = [(LEFT + right) / 2., SURFACE_Y];
    stage.line(
        mid,
        [
            mid[0] + 0.45 * way.sin() as f32,
            mid[1] + 0.45 * way.cos() as f32,
        ],
        kit::pen::LINE,
        ink::HOT,
        0.9,
        0.4,
    );
    stage.tag(
        [
            mid[0] + 0.48 * way.sin() as f32,
            mid[1] + 0.48 * way.cos() as f32,
        ],
        format!("{at}°", at = crate::short(at)),
        ink::HOT,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    // The brightness against the way into the glass, and where Snell's law has it.
    let theta1 = run.slider(INCIDENCE);
    let ratio = run.get_param(SLOWER.index);
    let law = snell_by_speeds(theta1, ratio).value();
    let looks = 600;
    let mut plot = Graph::<Degree, Pure>::new(
        Axis::new("way into the glass", -90., 90.),
        Axis::new("brightness, of all in step", 0., 1.1),
    )
    .measured(
        "the wavelets",
        Trace::Line,
        (0..=looks).map(|i| {
            let theta = -90. + 180. * i as f64 / looks as f64;
            (DEGREE * theta, ONE * bright(run, theta))
        }),
        ink::GOLD,
    )
    .done();
    plot.series.push(crate::Series::theory(
        "sin θ₂ = (v₂/v₁) sin θ₁",
        Trace::Rule,
        vec![[law, 0.]],
    ));
    plot
}

pub static HUYGENS_SPEC: Spec = Spec {
    after: Some(after),
    ..Spec::new(huygens_form, rows, draw, plot, places)
};

pub const HUYGENS: crate::Lens = crate::Lens {
    scale: Some(-6),
    params: HUYGENS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("huygens", "4D", |_| {
        Box::new(Algebra::new(&HUYGENS_SPEC, HUYGENS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    use std::f64::consts::TAU;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&HUYGENS_SPEC, HUYGENS_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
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
    fn the_wavelets_add_in_step_where_snells_law_has_the_light() {
        for v in [[40., 0.67, 24.], [70., 0.5, 40.], [10., 0.9, 8.]] {
            let a = run(&v, None);
            // Closed form: sin θ₂ = (v₂/v₁)·sin θ₁, all N arrows in line there.
            let want = (v[1] * v[0].to_radians().sin()).asin().to_degrees();
            let (at, height) = brightest(&a.run);
            assert!((at - want).abs() < 0.05, "{v:?}: {at} {want}");
            assert!((height - 1.).abs() < 1e-3, "{v:?}: {height}");
            // The geometric sum: |Σ e^(ikφ)|²/N² = sin²(Nφ/2)/(N² sin²(φ/2)).
            let theta = want + 3.;
            let phi = TAU * SPACING * (v[0].to_radians().sin() - theta.to_radians().sin() / v[1]);
            let n = v[2];
            let law = ((n * phi / 2.).sin() / (n * (phi / 2.).sin())).powi(2);
            assert!((bright(&a.run, theta) - law).abs() < 1e-9, "{v:?}");
        }
    }

    #[test]
    fn without_the_later_front_or_the_wavelets_a_row_breaks() {
        let v = [40., 0.67, 24.];
        assert!(off(&run(&v, None), "brightest way into the glass") < 1e-3);
        // Parts in order: the squares, the light's speed in the glass, the sines, the turns
        // apart, the other wavelets, their superposing.
        assert!(off(&run(&v, Some(1)), "brightest way into the glass") > 0.5);
        assert!(off(&run(&v, Some(2)), "brightest way into the glass") > 0.5);
        assert!(off(&run(&v, Some(4)), "how bright there, of all in step") > 0.5);
        assert!(off(&run(&v, Some(5)), "how bright there, of all in step") > 0.5);
    }
}
