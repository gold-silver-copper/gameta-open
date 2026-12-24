//! Light as a wave of fields, made of its formulas: along a line cut into pieces Δx long, a
//! changing electric field turns the magnetic field round it, ∂B/∂t = −∂E/∂x (Faraday), and
//! a changing magnetic field turns the electric, ∂E/∂t = −(1/μ₀ε₀)·∂B/∂x (Ampère and
//! Maxwell). A source at the left end swings E at the frequency set; what comes of the two
//! is a wave that runs right at 1/√(μ₀ε₀), its E and B in step, E = c·B; at the right end a
//! soaking layer takes it in.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::wave_pull;
use crate::math::number::{power_of, square_root, square_root_of};
use crate::math::trigonometry::cosine;
use crate::math::vector_calculus::{curl_z, laplacian_on};
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::kinematics::measure::time;
use crate::phys::magnetism::{ampere_turn, faraday_turn};
use crate::phys::waves::speed_of;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const WAVELENGTH: Slider<Nanometre> = Slider::new(0, Range::new("wavelength", 300., 800., 500.));
const AMPLITUDE: Slider<VoltPerMetre> = Slider::new(1, Range::new("source's field", 1., 10., 5.));

pub const EM_WAVE_PARAMS: &[Param] = &[WAVELENGTH.param, AMPLITUDE.param];

/// The pieces of the line, each this long; the last ones soak the wave up.
const SITES: usize = 240;
const STEP: Q<Nanometre> = Q::new(10.);
const SOAK_FROM: usize = 200;
/// How fast the soaking layer takes the wave in at its far end.
const SOAK: Q<PerSecond> = Q::new(1e16);
/// The stretch of the line, from the source, where the wave is measured.
const MEASURED: (usize, usize) = (20, 190);

/// The letters of the form, each with the unit it is read in.
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const E0: Letter<VoltPerMetre> = Letter::new("E₀");
const DX: Letter<Metre> = Letter::new("Δx");
const W: Letter<RadianPerSecond> = Letter::new("ω");
const E: Letter<VoltPerMetre> = Letter::new("E_y");
const X: Letter<Metre> = Letter::new("x");
const T: Letter<Second> = Letter::new("t");
const B: Letter<Tesla> = Letter::new("B");
const MU: Letter<HenryPerMetre> = Letter::new("μ_0");
const EPS: Letter<FaradPerMetre> = Letter::new("ε_0");
const C: Letter<MetrePerSecond> = Letter::new("c");
/// The names E's acceleration along the line is kept under: by the wave equation's pull, and
/// as c² times its bend (in V/(m·s²), a unit no lens reads).
const PULL: &str = "c²∂²E/∂x²";
const BEND: &str = "c²∇²E";
/// The piece whose field the rows read as it swings.
const WATCHED: usize = 100;
const ONE: Q<Pure> = Q::new(1.);

static LAW: crate::law::Law = crate::law::Law::new("em-wave");

/// The wave of fields' own law, as a law called: the speed of light c = 1/√(μ₀·ε₀) from the
/// permeability `mu0` and the permittivity `eps0`, the root by its own law.
pub fn light_speed_of(mu0: Q<HenryPerMetre>, eps0: Q<FaradPerMetre>) -> Q<MetrePerSecond> {
    LAW.gives(Q::from_si(1. / square_root_of((mu0 * eps0).si())))
}

/// The wave of fields' own law, as a part of another lens's form: the speed 1/√(μ·ε) of light
/// in a medium of permeability `mu` and permittivity `eps`, the root by its own law, marked
/// there as this lens.
pub fn light_speed_in<'b, T: Unit>(
    b: &'b Build<T>,
    mu: N<'b, <HenryPerMetre as Unit>::D>,
    eps: N<'b, <FaradPerMetre as Unit>::D>,
) -> N<'b, <MetrePerSecond as Unit>::D> {
    b.entry("em-wave", || {
        let c = b.number(1.) / square_root(b, mu * eps);
        b.mark(c, "the speed of light", 0., Some("em-wave"));
        c
    })
}

/// [`light_speed_in`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    light_speed_in(
        &b,
        b.constant_as(PERMEABILITY.si(), MU),
        b.constant_as(PERMITTIVITY.si(), EPS),
    );
    b.finish()
}

/// One piece j of the line, run as a lattice: B = ∫ (−(E(j + 1) − E)/Δx − σB) dt, E = ∫
/// (−c²·(B − B(j − 1))/Δx − σE) dt with c = 1/√(μ₀ε₀) (the wave's own law, called), and at
/// j = 1 the source, E = E₀ sin ωt with ω = 2π·c/λ; σ grows over the soaking layer.
pub fn em_wave_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SITES));
    let nano = b.convert(1e-9);
    let lambda = b.scaled(b.slider(WAVELENGTH, LAMBDA), &[nano]);
    let e0 = b.slider(AMPLITUDE, E0);
    b.constant_as(PERMEABILITY.value(), MU);
    b.constant_as(PERMITTIVITY.value(), EPS);
    let c = light_speed_of(PERMEABILITY, PERMITTIVITY);
    let speed = b.constant_as(c.value(), C);
    let dx = b.constant_as(STEP.to::<Metre>().value(), DX);
    let w = b.named(b.number(TAU) * speed / lambda, W);
    let j = b.site();
    let source = b.less(j, b.number(1.5));
    let one = b.number(1.);
    // Where piece j stands along the line from the source.
    let x = b.named(b.mul(j - one, dx), X);
    b.hush(x);
    let rest = one - source;
    let past = b.number(SOAK_FROM as f64 + 0.5);
    let soaking = b.less(past, j);
    let depth = (j - b.number(SOAK_FROM as f64)) / b.number((SITES - SOAK_FROM) as f64);
    let sigma = b.mul3(b.constant::<PerSecond>(SOAK.value(), "σ"), soaking, depth);
    let e = b.integral::<VoltPerMetre>(None);
    b.named(e, E);
    let field = b.integral::<Tesla>(None);
    b.named(field, B);
    let e_next = b.neighbour(e, 1, "E(j + 1)");
    let b_before = b.neighbour(field, -1, "B(j − 1)");
    b.hush(e_next);
    b.hush(b_before);
    // E's curl along the line, ∂E/∂x (the curl's own law, its other part none), turns B
    // (Maxwell's: ∂B/∂t = −∇×E).
    let none = b.zero();
    let curl_e = curl_z(&b, [e_next, e, none, none], dx);
    let turn_b = faraday_turn(&b, curl_e);
    // c², by power's own law: how hard the field's bend pulls it back.
    let c2 = b.constant::<JoulePerKilogram>(power_of(c.value(), 2), "c²");
    b.hush(c2);
    // B's curl along the line, −∂B/∂x, turns E (Maxwell's: ∂E/∂t = c²·∇×B).
    let flat = b.zero();
    let curl_of_b = curl_z(&b, [flat, flat, field, b_before], dx);
    b.join(curl_of_b, curl_e);
    let curl_b = ampere_turn(&b, c2, curl_of_b);
    b.join(curl_b, turn_b);
    b.feed(field, turn_b - b.mul(sigma, field));
    // E pulled by its neighbours along the line, c²·∂²E/∂x²: the wave equation's own pull,
    // and the laplacian's, beside the fields that make it.
    let e_before = b.neighbour(e, -1, "E(j − 1)");
    b.hush(e_before);
    let pull = wave_pull(&b, c2, e, &[e_next, e_before], dx);
    let bend = b.mul(c2, laplacian_on(&b, e, &[e_next, e_before], dx));
    b.with(|f| {
        f.name(pull.id, PULL);
        f.name(bend.id, BEND);
    });
    let t = b.named(b.t(), T);
    b.hush(t);
    let swing = b.mul3(e0, w, cosine(&b, b.mul(w, t)));
    let driven = b.mul(source, swing);
    b.feed(e, b.mul(rest, curl_b - b.mul(sigma, e)) + driven);
    b.root(e);
    b.finish()
}

/// Where E crosses zero going up along the measured stretch, in pieces from the source.
fn crossings(e: &[Q<VoltPerMetre>]) -> Vec<f64> {
    (MEASURED.0..MEASURED.1)
        .filter_map(|k| {
            let (a, b) = (e.get(k)?.value(), e.get(k + 1)?.value());
            (a < 0. && b >= 0.).then_some(k as f64 + a / (a - b))
        })
        .collect()
}

/// The wavelength measured along the line: the mean gap between crossings.
fn measured_wavelength(e: &[Q<VoltPerMetre>]) -> Option<Q<Nanometre>> {
    let c = crossings(e);
    let (first, last) = (c.first()?, c.last()?);
    (c.len() >= 2).then(|| STEP * ((last - first) / (c.len() - 1) as f64))
}

/// The light's speed from the source's frequency and the wavelength measured.
/// None before two crossings are seen.
fn measured_speed(run: &Run, e: &[Q<VoltPerMetre>]) -> Option<Q<MetrePerSecond>> {
    let f = (run.q(W) / std::f64::consts::TAU).value();
    let l = measured_wavelength(e)?.to::<Metre>().value();
    Some(Q::from_si(speed_of(f, l)))
}

/// The largest field along the measured stretch.
fn peak<U: Unit>(v: &[Q<U>]) -> Q<U> {
    v.iter()
        .skip(MEASURED.0)
        .take(MEASURED.1 - MEASURED.0)
        .fold(Q::new(0.), |m, x| m.max(x.abs()))
}

/// When the wave's front, leaving the source at c, reaches site `k`, s.
fn reached(k: usize) -> f64 {
    (STEP * k as f64).to::<Metre>().value() / LIGHT.value()
}

/// Over the watched piece's last swings (the last tenth of its history, from two turns after
/// the front passed it), a node's largest size against ω² times the field's largest: the
/// acceleration a field swinging at ω has. None before then.
fn swung(run: &Run, name: &str) -> Option<f64> {
    let w = run.q(W).value();
    let node = run.form.named(name)?;
    let field = run.form.named(E.name)?;
    let since = reached(WATCHED) + 2. * std::f64::consts::TAU / w.max(1e-30);
    let most = |i: usize| {
        let h = run.history(i);
        let from = h.len() - h.len() / 10;
        h.iter()
            .skip(from)
            .filter(|p| p[0] >= since)
            .fold(0., |m: f64, p| m.max(p[1].abs()))
    };
    let swing = w * w * most(field);
    (swing > 0.).then(|| most(node) / swing)
}

/// Watch a piece in the middle of the measured stretch.
fn after(run: &mut Run) {
    run.watch(WATCHED);
}

fn rows(run: &Run) -> Vec<Observable> {
    let e = crate::phys::electricity::along_of(run, E);
    let fields = crate::phys::electricity::along_of(run, B);
    let c = LIGHT;
    let ratio: Q<MetrePerSecond> = (peak(&e) / peak(&fields).max(Q::new(1e-30))).to();
    let speed = measured_speed(run, &e);
    let row = Row::new("speed: wavelength × frequency", speed.unwrap_or(Q::new(0.)))
        .against(c)
        .row();
    // Until the front, at c, has crossed the measured stretch into the soaking layer, the
    // stretch's far part holds no wave yet.
    let crossing = run.t() < reached(SOAK_FROM);
    let mut out = vec![
        // No wavelength measured yet: nothing to judge.
        if speed.is_some() { row } else { row.waiting() },
        Row::new("largest E over largest B", ratio)
            .against(c)
            .row()
            .waiting_if(crossing),
        // The wave carries the source's swing along the line undimmed.
        Row::new("largest E along the line", peak(&e))
            .against(AMPLITUDE.read(&run.params))
            .row()
            .waiting_if(crossing),
        Row::new("time", time::<Second>(run).to::<Femtosecond>()).row(),
    ];
    // The watched piece's field swings as its neighbours pull it: the wave equation's pull,
    // and c² times its bend (the laplacian), at their most, over ω² times its field's most.
    for (name, label) in [
        (PULL, "the wave equation's pull, of ω²E"),
        (BEND, "c²∇²E, of ω²E"),
    ] {
        if let Some(share) = swung(run, name) {
            out.push(Row::new(label, ONE * share).against(ONE).row());
        }
    }
    out
}

/// The line on the stage: its left end and length, and its middle height.
const X0: f32 = 0.12;
const LONG: f32 = 1.3;
const MID: f32 = 0.5;

fn draw(run: &Run, stage: &mut Stage) {
    let e = crate::phys::electricity::along_of(run, E);
    let fields = crate::phys::electricity::along_of(run, B);
    let e_max = AMPLITUDE.max().value();
    let x_of = |k: usize| X0 + LONG * k as f32 / SITES as f32;
    // The soaking layer, shaded.
    kit::wash(
        stage,
        [x_of(SOAK_FROM), MID - 0.3],
        [X0 + LONG, MID + 0.3],
        ink::WALL,
        0.25,
    );
    stage.line(
        [X0, MID],
        [X0 + LONG, MID],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    // E up the page (gold), c·B slanted back into it (violet), both to one scale.
    let c = LIGHT.value() as f32;
    let up: Vec<[f32; 2]> = e
        .iter()
        .enumerate()
        .map(|(k, v)| [x_of(k), MID - 0.25 * (v.value() as f32) / e_max as f32])
        .collect();
    let back: Vec<[f32; 2]> = fields
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let s = 0.25 * c * (v.value() as f32) / e_max as f32;
            [x_of(k) + 0.5 * s, MID + 0.6 * s]
        })
        .collect();
    for k in (0..SITES).step_by(4) {
        if let (Some(a), Some(b)) = (up.get(k), back.get(k)) {
            stage.line([x_of(k), MID], *a, kit::pen::HAIR, ink::GOLD, 0.5, 0.);
            stage.line([x_of(k), MID], *b, kit::pen::HAIR, ink::VIOLET, 0.4, 0.);
        }
    }
    stage.path(&up, kit::pen::LINE, ink::GOLD, 0.95, 0.3);
    stage.path(&back, kit::pen::LINE, ink::VIOLET, 0.9, 0.2);
    // The source at the left end.
    kit::ball(stage, [X0, MID], 0.02, ink::HOT, 0.4);
    kit::readout(stage, [X0 + 0.05, MID - 0.32], "E", ink::GOLD);
    kit::readout(stage, [X0 + 0.12, MID + 0.2], "c·B", ink::VIOLET);
    if let Some(l) = measured_wavelength(&e) {
        kit::readout(
            stage,
            [X0 + LONG * 0.45, MID + 0.36],
            format!("λ measured {}", crate::phys::electricity::quantity_text(l)),
            ink::MUTED,
        );
    }
    kit::note(
        stage,
        format!(
            "a line {} long, from a source (left) to a soaking layer (shaded)",
            crate::phys::electricity::quantity_text(STEP.to::<Micrometre>() * SITES as f64)
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let e = crate::phys::electricity::along_of(run, E);
    let values = run.params.clone();
    let t: Q<Second> = time(run);
    let w = run.q(W);
    let k = Q::<Pure>::new(TAU) / WAVELENGTH.read(&values).to::<Metre>();
    let e0 = AMPLITUDE.read(&values);
    let end = STEP.value() * SOAK_FROM as f64;
    Graph::<Nanometre, VoltPerMetre>::new(
        Axis::new("along the line", 0., end),
        Axis::new("E", -AMPLITUDE.max().value(), AMPLITUDE.max().value()),
    )
    .law(move |x| {
        // A wave from the source at the speed of light, not yet past c·t.
        let x = x.to::<Metre>();
        if x > (LIGHT * t).to() {
            Q::new(0.)
        } else {
            e0 * (w * t - k * x).sin()
        }
    })
    .measured(
        "the line",
        Trace::Line,
        e.iter()
            .take(SOAK_FROM)
            .enumerate()
            .map(|(j, &v)| (STEP * j as f64, v)),
        ink::GOLD,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = X0 + LONG * 0.3;
    algebra::places(
        run,
        &[
            E0.at([X0, MID - 0.05]),
            W.at([X0 + 0.03, MID + 0.05]),
            LAMBDA.at([X0 + 0.2, MID - 0.2]),
            E.at([x, MID - 0.15]),
            B.at([x + 0.05, MID + 0.12]),
            MU.at([x + 0.3, MID + 0.25]),
            EPS.at([x + 0.4, MID + 0.25]),
            DX.at([x + 0.5, MID]),
        ],
    )
}

pub static EM_WAVE_SPEC: Spec = Spec {
    h: crate::step!(1e-17),
    // A femtosecond of the light's time a second of the viewer's.
    pace: |_| 1e-15,
    after: Some(after),
    // The small step, where the wave is.
    spots: |_| vec![Some([X0 + LONG * 0.3, MID])],
    ..Spec::new(em_wave_form, rows, draw, plot, places)
};

pub const EM_WAVE: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("em-wave"),
    params: EM_WAVE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("em-wave", "4C", |_| {
        Box::new(Algebra::new(&EM_WAVE_SPEC, EM_WAVE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_fields_run_as_a_wave_at_one_over_root_mu_epsilon_with_e_c_times_b() {
        let mut m = Algebra::new(&EM_WAVE_SPEC, EM_WAVE_PARAMS);
        m.set(&[500., 5.]);
        // Twelve femtoseconds: the wave has crossed the line (2 µm at c is 6.7 fs).
        for _ in 0..720 {
            m.step(crate::dt!(1. / 60.));
        }
        let e = crate::phys::electricity::along_of(&m.run, E);
        let fields = crate::phys::electricity::along_of(&m.run, B);
        // Closed form: c = 1/√(μ₀ε₀) = 299 792 458 m/s; the wavelength is the one set.
        let l = measured_wavelength(&e).map_or(0., |q| q.value());
        assert!((l / 500. - 1.).abs() < 0.01, "{l}");
        let c = 299_792_458.;
        let speed = measured_speed(&m.run, &e).map_or(0., |v| v.value());
        assert!((speed / c - 1.).abs() < 0.01);
        assert!((peak(&e).value() / peak(&fields).value() / c - 1.).abs() < 0.03);
        assert!((peak(&e).value() / 5. - 1.).abs() < 0.05, "{:?}", peak(&e));
        // Without the curl or Maxwell's turnings (the first two parts) there is no wave
        // along the line.
        for part in [0, 1] {
            let mut m = Algebra::new(&EM_WAVE_SPEC, EM_WAVE_PARAMS);
            m.switch(part, false);
            for _ in 0..720 {
                m.step(crate::dt!(1. / 60.));
            }
            let e = crate::phys::electricity::along_of(&m.run, E);
            assert!(peak(&e).value() < 1e-9, "{part}: {:?}", peak(&e));
        }
    }
}
