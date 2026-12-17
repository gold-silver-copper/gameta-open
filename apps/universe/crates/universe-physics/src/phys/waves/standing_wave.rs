//! A string shaken at one end, made of its formulas: the speed v = √(T/μ) the tension and the
//! mass a metre set, the wave's ω, k and λ, the first standing wave f₁ = v/2L. The string
//! itself is the wave equation's, carrying waves at the form's v; taken away, no wave runs
//! along it and it does not answer its standing waves.

use crate::algebra::{self, Algebra, Build, Form, Held, HeldView, Letter, Run, Spec, Subs};
use crate::kit::{self, Graph};
use crate::math::fourier_pde::mode_at;
use crate::math::trigonometry::sin;
use crate::math::{Field, PIECES};
use crate::phys::waves::{phase_of, speed_on};
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

/// How much slower than life the string is shown.
const SLOW: f64 = 0.6;
/// How far the shaker moves the end, m, and how much of its motion a piece loses a second.
const DRIVE: f64 = 0.004;
const DAMPING: f64 = 1.5;
/// What the shaking starts fades as e^(−γt/2): under 5 % (e⁻³) after 6/γ of the string's
/// seconds.
const STEADY: f64 = 6. / DAMPING;
/// The sliders, each in its unit.
const SHAKING: Slider<Hertz> = Slider::new(0, Range::new("shaking", 2., 60., 20.));
const TENSION: Slider<Newton> = Slider::new(1, Range::new("tension", 5., 80., 36.));
const MASS_A_METRE: Slider<GramPerMetre> = Slider::new(2, Range::new("mass a metre", 5., 40., 10.));

pub const STRING_PARAMS: &[Param] = &[SHAKING.param, TENSION.param, MASS_A_METRE.param];

/// The letters of the form, each with the unit it is read in.
const F: Letter<Hertz> = Letter::new("f");
const T: Letter<Newton> = Letter::new("T");
const MU: Letter<GramPerMetre> = Letter::new("μ");
const V: Letter<MetrePerSecond> = Letter::new("v");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const K: Letter<PerMetre> = Letter::new("k");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const L: Letter<Metre> = Letter::new("L");
const F1: Letter<Hertz> = Letter::new("f₁");
const HALVES: Letter<Pure> = Letter::new("2L/λ");
const TWO_PI: Letter<Pure> = Letter::new("2π");

static LAW: crate::law::Law = crate::law::Law::new("standing-wave");

/// The standing waves' own law, as a law called: the n-th note (Hz) of a length `l` (m) held
/// alike at both ends, along which waves run at `v` (m/s): n whole half-waves fit, f = n·v/(2L).
pub fn nth_note(n: f64, v: f64, l: f64) -> f64 {
    LAW.gives(n * v / (2. * l))
}

/// The standing waves' own law, as a law called: the n-th standing wave's shape at `x`, a share
/// of the length from a held end, sin(n·π·x) (the sine's own).
pub fn standing_shape(n: f64, x: f64) -> f64 {
    LAW.gives(sin(n * std::f64::consts::PI * x))
}

/// The frequency of the n-th standing wave of a string of length `l`, Hz.
pub fn harmonic(n: u32, l: f64, tension: f64, density: f64) -> f64 {
    f64::from(n) * (tension / density).sqrt() / (2. * l)
}

/// The largest swing, m, of a 1 m string (tension N, mass g/m) whose end is shaken DRIVE at
/// `freq` Hz, once settled: the damped wave equation's steady answer a·sin κ(L−x)/sin κL with
/// κ² = (ω² − iγω)/c², at its largest along the string.
pub fn steady_swing(freq: f64, tension: f64, grams: f64) -> f64 {
    let c = (tension / (grams / 1000.)).sqrt();
    let w = TAU * freq;
    // √(1 − iγ/ω), by its length and angle.
    let (len, ang) = ((1. + (DAMPING / w).powi(2)).sqrt(), (-DAMPING / w).atan());
    let (kr, ki) = (
        w / c * len.sqrt() * (ang / 2.).cos(),
        w / c * len.sqrt() * (ang / 2.).sin(),
    );
    // |sin(a + ib)|² = sin²a + sinh²b.
    let size = |s: f64| ((kr * s).sin().powi(2) + (ki * s).sinh().powi(2)).sqrt();
    let below = size(1.).max(1e-12);
    (0..=PIECES)
        .map(|i| size(1. - i as f64 / PIECES as f64))
        .fold(0., f64::max)
        * DRIVE
        / below
}

/// The string shaken at one end, its waves the wave equation's at the speed it is given.
#[derive(Clone)]
pub struct Shaken {
    pub f: Field,
    pub freq: Q<Hertz>,
    pub tension: Q<Newton>,
    pub grams: Q<GramPerMetre>,
    /// The first standing wave the form gives.
    pub first: Q<Hertz>,
    /// The largest swing in the last whole turn of the shaker, and in this one so far.
    pub swing: Q<Metre>,
    top: Q<Metre>,
    since: Q<Second>,
    /// The string's time since it was last set: what the shaking started has faded once it
    /// is past [`STEADY`].
    ran: Q<Second>,
    /// Each piece pulled by its neighbours (the wave equation's own term); taken away, no wave
    /// goes along the string.
    pulled: bool,
}

impl Shaken {
    pub(crate) fn new() -> Self {
        let mut f = Field::new(60.);
        f.damping = DAMPING;
        Self {
            f,
            freq: SHAKING.start(),
            tension: TENSION.start(),
            grams: MASS_A_METRE.start(),
            first: Q::new(30.),
            swing: Q::new(0.),
            top: Q::new(0.),
            since: Q::new(0.),
            ran: Q::new(0.),
            pulled: true,
        }
    }
    /// `dt` seconds of the string's own time, its largest swing kept each turn (the string's
    /// shifts are in metres, its time in seconds).
    pub fn advance(&mut self, dt: crate::Dt) {
        let turn: Q<Second> = (Q::<count::Turns>::new(1.) / self.freq.max(Q::new(1e-6))).to();
        let period = turn.value();
        let h = (0.9 * self.f.dx() / self.f.c.max(1e-9)).min(period / 50.);
        let n = (dt.s() / h).ceil() as usize;
        let h = if n > 0 {
            dt / n as f64
        } else {
            crate::Dt::ZERO
        };
        let w = TAU * self.freq.value();
        let c = self.f.c;
        if !self.pulled {
            self.f.c = 0.;
        }
        for _ in 0..n.min(40_000) {
            self.f.drive(Some(Q::from_si(DRIVE * sin(w * self.f.time))));
            self.f.tick(h);
            let top = self.f.heights().iter().fold(0., |m: f64, u| m.max(u.abs()));
            // The kernel's number is in SI by construction.
            self.top = self.top.max(Q::from_si(top));
            self.since = self.since + Q::from_si(h.s());
            if self.since >= turn {
                self.since = self.since - turn;
                self.swing = self.top;
                self.top = Q::new(0.);
            }
        }
        self.ran = self.ran + Q::from_si(dt.s());
        self.f.c = c;
    }
    /// Whether what the shaking started has faded, so the swing is the steady one.
    pub fn steady(&self) -> bool {
        self.ran.value() >= STEADY
    }
    /// The standing wave nearest the shaking, by the form's first: its number and frequency.
    pub fn nearest(&self) -> (u32, f64) {
        if self.first <= Q::new(0.) {
            return (0, 0.);
        }
        let ratio: Q<Pure> = (self.freq / self.first).to();
        let n = ratio.value().round().max(1.) as u32;
        (n, f64::from(n) * self.first.value())
    }
}

impl Model for Shaken {
    /// The shaking, Hz, the speed, m/s (the string a metre long, its speed in lengths a
    /// second), the tension, N, the mass a metre, g/m, and the first standing wave, Hz: the
    /// form's values, handed down in those units.
    fn set(&mut self, values: &[f64]) {
        let get = |i: usize| values.get(i).copied();
        let freq = get(0).map_or(self.freq, Q::from_si);
        let c = get(1).unwrap_or(self.f.c).max(0.);
        if freq != self.freq || c != self.f.c {
            (self.freq, self.f.c) = (freq, c);
            (self.swing, self.top, self.since) = (Q::new(0.), Q::new(0.), Q::new(0.));
            self.ran = Q::new(0.);
        }
        self.tension = get(2).map_or(self.tension, Q::from_si);
        // The kernel's number is in SI by construction.
        self.grams = get(3).map_or(self.grams, |g| Q::from_si(g * 1e-3));
        self.first = get(4).map_or(self.first, Q::from_si);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.pulled {
            self.pulled = on;
            (self.swing, self.top, self.since) = (Q::new(0.), Q::new(0.), Q::new(0.));
            self.ran = Q::new(0.);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * SLOW);
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("swing", self.swing.to::<Millimetre>())
                .row()
                .waiting_if(!self.steady()),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A string from the shaker at the left over a pulley at the right, held taut by a
        // hanging weight as heavy as the tension; the string as thick as its mass a metre,
        // where the model has it (its swing drawn as large as the picture allows); under
        // it a metre rule with the nodes of the nearest standing wave.
        let (x0, x1, y) = (STRING.0, STRING.1, STRING.2);
        let k = (0.22 / self.swing.value().max(DRIVE)) as f32;
        let pts: Vec<[f32; 2]> = self
            .f
            .points()
            .iter()
            .map(|p| [x0 + (x1 - x0) * p[0] as f32, y - k * p[1] as f32])
            .collect();
        let thick = 0.0015 + 0.00012 * self.grams.value() as f32;
        let end = pts.first().copied().unwrap_or([x0, y]);
        kit::block(stage, [0.04, y - 0.07], [0.13, y + 0.1], ink::VIOLET, 0.);
        stage.line([0.13, y], [x0, end[1]], kit::pen::BOLD, ink::MUTED, 1., 0.);
        stage.disc([x0, end[1]], 0.008, ink::MUTED, 1., 0.);
        kit::glow_path(stage, &pts, thick, ink::COOL, 1.);
        let r = 0.03;
        stage.disc(
            [x1 + r * 0.2, y + r],
            r,
            kit::shade(ink::MUTED, 0.3),
            1.,
            0.,
        );
        stage.ring([x1 + r * 0.2, y + r], r, kit::pen::FINE, ink::MUTED, 1., 0.);
        let drop = [x1 + r * 1.2, y + r];
        let kg = (self.tension / crate::phys::constants::STANDARD_GRAVITY)
            .to::<Kilogram>()
            .value();
        let side = (0.035 + 0.012 * kg.sqrt()) as f32;
        let w_top = 0.72;
        stage.line(drop, [drop[0], w_top], thick, ink::COOL, 0.9, 0.);
        kit::block(
            stage,
            [drop[0] - side / 2., w_top],
            [drop[0] + side / 2., w_top + side * 1.2],
            ink::GOLD,
            0.,
        );
        kit::readout(
            stage,
            [drop[0], w_top + side * 1.2 + 0.04],
            format!("{kg} kg", kg = crate::short(kg)),
            ink::GOLD,
        );
        kit::support(
            stage,
            [x1 - 0.02, y + 2. * r + 0.02],
            [x1 + 0.06, y + 2. * r + 0.02],
            1.,
        );
        let rule = RULE;
        stage.line([x0, rule], [x1, rule], kit::pen::FINE, ink::DIM, 1., 0.);
        for i in 0..=10 {
            let x = x0 + (x1 - x0) * i as f32 / 10.;
            stage.line(
                [x, rule],
                [x, rule + 0.012],
                kit::pen::HAIR,
                ink::DIM,
                1.,
                0.,
            );
        }
        let (n, _) = self.nearest();
        for i in (0..=n).filter(|_| n > 0) {
            let x = x0 + (x1 - x0) * i as f32 / n as f32;
            stage.line(
                [x, rule - 0.02],
                [x, rule + 0.02],
                kit::pen::LINE,
                ink::GOLD,
                0.9,
                0.3,
            );
        }
        kit::readout(stage, [(x0 + x1) / 2., rule + 0.05], "1 m", ink::DIM);
        if n > 0 {
            stage.tag(
                [x0, rule - 0.045],
                format!("nodes of standing wave {n}"),
                ink::GOLD,
                Anchor::Start,
            );
        }
        stage.tag(
            [0.1, 0.08],
            format!(
                "shaken at {} Hz, shown slower",
                crate::short(self.freq.value())
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (t, g) = (self.tension.value(), self.grams.value());
        // The steady swing is in metres.
        let law =
            |f: Q<Hertz>| Q::<Metre>::from_si(steady_swing(f.value(), t, g)).to::<Millimetre>();
        let tenth = Q::<Hertz>::new(0.1);
        let top = (0..=600)
            .map(|i| law(SHAKING.min() + tenth * f64::from(i)).value())
            .fold(1., f64::max);
        let rules: Vec<[f64; 2]> = (1..=12)
            .map(|n| [harmonic(n, 1., t, g / 1000.), 0.])
            .filter(|p| p[0] <= 62.)
            .collect();
        let mut plot = Graph::<Hertz, Millimetre>::new(
            Axis::new("shaking", 0., 62.),
            Axis::new("swing", 0., top * 1.1),
        )
        .law(law)
        .measured(
            "swing",
            Trace::Dots,
            [(self.freq, self.swing.to::<Millimetre>())],
            ink::COOL,
        )
        .done();
        // Where the standing waves are, as rules across the shaking.
        plot.series
            .push(Series::theory("standing waves", Trace::Rule, rules));
        plot
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.4])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("wave-equation", &self.f)]
    }
}

/// The string's ends and height on the stage, and the rule's height.
const STRING: (f32, f32, f32) = (0.16, 1.36, 0.42);
const RULE: f32 = 0.62;

/// The string's numbers: v = √(T/μ) (μ given in g/m), ω = 2πf, k = ω/v, λ = v/f, f₁ = v/2L.
pub fn standing_form() -> Form {
    let b = Build::<Second>::new();
    let fr = b.slider(SHAKING, F);
    let t = b.slider(TENSION, T);
    let mu_g = b.slider(MASS_A_METRE, MU);
    let thousand = b.convert(1000.);
    let mu = mu_g / thousand;
    let v = b.named(speed_on(&b, t, mu), V);
    let tau = b.constant_as(TAU, TWO_PI);
    let w = b.named(b.mul(tau, fr), OMEGA);
    let k = b.named(w / v, K);
    let lam = b.named(v / fr, LAMBDA);
    let _ = (k, lam);
    let l = b.constant_as(1., L);
    let two = b.number(2.);
    let two_l = b.mul(two, l);
    let f1 = b.named(v / two_l, F1);
    // The wave running along and the one running back differ by the way there and back, 2L:
    // their turns apart (interference's own), as half waves along the string.
    let apart = phase_of(&b, two_l, lam);
    b.named(apart / tau, HALVES);
    b.root(f1);
    b.finish()
}

/// The held string's swing, read off its row (in millimetres, a thousandth of a metre), and
/// whether it is yet the steady one (the row waits until it is).
fn held_swing(held: &Held) -> (Q<Millimetre>, bool) {
    let row = held
        .first()
        .and_then(|(_, m)| m.observables().first().copied());
    (
        Q::from_si(row.map_or(0., |o| o.value()) * 1e-3),
        row.is_some_and(|o| !o.is_waiting()),
    )
}

fn rows(run: &Run, held: &Held) -> Vec<Observable> {
    let (freq, f1) = (run.q(F), run.q(F1));
    let n = if f1.value() > 0. {
        (freq.value() / f1.value()).round().max(1.)
    } else {
        0.
    };
    // The steady swing is in metres.
    let law = Q::<Metre>::from_si(steady_swing(
        freq.value(),
        run.q(T).value(),
        run.q(MU).value(),
    ));
    // The held string keeps its largest swing each whole turn of the shaker, the steady one
    // once what the shaking started has faded (none before its first turn since it was set: a
    // swing measured is never exactly 0, its end is shaken).
    let (swing, steady) = held_swing(held);
    vec![
        Row::new("largest swing", swing)
            .against(law.to())
            .row()
            .waiting_if(!steady || swing.value() == 0.),
        Row::new("shaking", freq).row(),
        Row::new("nearest standing wave", f1 * n).row(),
        // The kernel's number is in SI by construction.
        Row::new("its number n", Q::<count::Modes>::from_si(n)).row(),
        Row::new("speed along the string", run.q(V)).row(),
        // The nearest standing wave as separation's mode X(x)·T(t) at its first loop, an
        // eighth of that note's turn on: its swing has come to cos(π/4) of its start.
        Row::new(
            "its mode an eighth of a turn on, by separation",
            // The law's share of the loop's start, a pure number (SI by construction).
            Q::<Pure>::from_si(if n > 0. {
                let (v, l) = (run.q(V).value(), run.q(L).value());
                mode_at(n, l, v, l / (2. * n), 1. / (8. * (f1 * n).value()))
            } else {
                0.
            }),
        )
        .against(Q::<Pure>::from_si(if n > 0. {
            std::f64::consts::FRAC_1_SQRT_2
        } else {
            0.
        }))
        .row(),
        // The half waves the string holds at this shaking, by the two running waves' turns
        // apart, against the shaking over the first standing wave's, worked apart.
        Row::new("half waves along the string", run.q(HALVES))
            .against(Q::<Pure>::from_si(
                freq.value() / harmonic(1, 1., run.q(T).value(), run.q(MU).value() / 1000.),
            ))
            .row(),
    ]
}

fn draw(run: &Run, held: &Held, stage: &mut Stage) {
    match held.first() {
        Some((_, m)) => m.draw(stage),
        None => Shaken::new().draw(stage),
    }
    let _ = run;
}

fn plot(run: &Run, held: &Held) -> Plot {
    match held.first() {
        Some((_, m)) => m.plot(),
        None => {
            let mut s = Shaken::new();
            s.set(&[
                run.q(F).value(),
                run.q(V).value(),
                run.q(T).value(),
                run.q(MU).value(),
            ]);
            s.plot()
        }
    }
}

fn bare_rows(run: &Run) -> Vec<Observable> {
    rows(run, &Vec::new())
}
fn bare_draw(run: &Run, stage: &mut Stage) {
    draw(run, &Vec::new(), stage);
}
fn bare_plot(run: &Run) -> Plot {
    plot(run, &Vec::new())
}

/// The shaker's numbers at the shaker, the speed and the wave along the string, the tension
/// at the weight, the standing waves on the rule.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x0, x1, y) = STRING;
    let at = |s: f32| x0 + (x1 - x0) * s;
    algebra::places(
        run,
        &[
            F.at([0.085, y - 0.04]),
            OMEGA.at([0.085, y + 0.06]),
            MU.at([at(0.15), y]),
            V.at([at(0.45), y]),
            K.at([at(0.3), y]),
            LAMBDA.at([at(0.6), y]),
            T.at([x1 + 0.036, 0.76]),
            F1.at([at(0.5), RULE]),
        ],
    )
}

fn subs() -> Held {
    vec![("wave-equation", Box::new(Shaken::new()) as Box<dyn Model>)]
}

fn feed(run: &Run, held: &mut Held, dt: crate::Dt) {
    let v = [
        run.q(F).value(),
        run.q(V).value(),
        run.q(T).value(),
        run.q(MU).value(),
        run.q(F1).value(),
    ];
    for (_, m) in held.iter_mut() {
        m.set(&v);
        m.step(dt);
    }
}

fn spots(_: &Run) -> Vec<Option<[f32; 2]>> {
    vec![Some([0.8, STRING.2])]
}

pub static STANDING_SPEC: Spec = Spec {
    spots,
    subs: Some(Subs { make: subs, feed }),
    held_view: Some(HeldView { rows, draw, plot }),
    ..Spec::new(standing_form, bare_rows, bare_draw, bare_plot, places)
};

pub const STANDING: crate::Lens = crate::Lens {
    scale: Some(0),
    formula: Some("standing-wave"),
    params: STRING_PARAMS,
    switches: algebra::FROM_PARTS,
    inside: &[crate::Inside::new("wave-equation", 0, &["largest swing"])],
    poke: Some("Still the string"),
    ..crate::phys::spine::lens_of("standing-wave", "4D", |_| {
        Box::new(Algebra::new(&STANDING_SPEC, STRING_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    fn settled(f: f64, on: bool) -> (f64, f64) {
        let mut s = Algebra::new(&STANDING_SPEC, STRING_PARAMS);
        s.set(&[f, 36., 10.]);
        if !on {
            s.switch(0, false);
        }
        for _ in 0..(14 * 60) {
            s.step(crate::dt!(1. / 60.));
        }
        s.observables()
            .first()
            .map_or((0., 1.), |o| (o.value(), o.predicted().unwrap_or(1.)))
    }

    #[test]
    fn the_string_settles_to_the_damped_wave_equations_swing_and_answers_its_harmonics() {
        let f1 = harmonic(1, 1., 36., 0.01);
        assert!((f1 - 30.).abs() < 1e-9);
        for f in [20., 45.] {
            let (got, law) = settled(f, true);
            assert!((got - law).abs() / law < 0.03, "{f}: {got} {law}");
        }
        assert!(steady_swing(f1, 36., 10.) > 10. * steady_swing(f1 * 1.5, 36., 10.));
        // No wave along the string: only the shaken end moves.
        let (got, law) = settled(20., false);
        assert!((got - DRIVE * 1000.).abs() < 0.05 * DRIVE * 1000., "{got}");
        assert!((got - law).abs() / law > 0.1, "{got} {law}");
    }
}
