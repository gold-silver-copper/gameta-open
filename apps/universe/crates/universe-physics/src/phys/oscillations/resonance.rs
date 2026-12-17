//! A spring pushed in rhythm: the damped oscillator driven by a turning vector, its swing
//! once settled against the driven amplitude's law.

use crate::Switch;
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::Oscillator;
use crate::math::Rotor;
use crate::math::differential::steady_amplitude;
use crate::math::number::square_root_of;
use crate::math::trigonometry::{complex_times, cos, sin};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const PUSHED: Slider<Hertz> = Slider::new(0, Range::new("pushed at", 0.2, 3., 1.).sym("f"));
const OWN: Slider<Hertz> = Slider::new(
    1,
    Range::new("the spring's own rate", 0.5, 2., 1.).sym("f₀"),
);
const DRAG: Slider<PerSecond> = Slider::new(2, Range::new("drag", 0.2, 3., 0.6).sym("γ"));

/// A zigzag from `a` to `b`: a spring.
pub fn draw_spring(stage: &mut Stage, a: [f32; 2], b: [f32; 2], coils: usize, wide: f32) {
    let pts: Vec<[f32; 2]> = (0..=coils * 2)
        .map(|i| {
            let f = i as f32 / (coils * 2) as f32;
            let w = if i == 0 || i == coils * 2 {
                0.
            } else if i % 2 == 0 {
                wide
            } else {
                -wide
            };
            [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f + w]
        })
        .collect();
    stage.path(&pts, 0.0025, ink::MUTED, 0.9, 0.1);
}

static LAW: Law = Law::new("resonance");

/// Resonance's own law, as a law called: the rate a body swings at by itself, ω₀ = 1/√(m·c),
/// from its inertia `inertia` (a mass, or a coil's inductance) and its give `compliance` (one
/// over a spring's stiffness, or a capacitor's capacitance), in rad/s.
pub fn resonant_rate(inertia: f64, compliance: f64) -> f64 {
    LAW.gives(1. / square_root_of(inertia * compliance))
}

/// Resonance's own law, as a law called: the steady swing a push of one unit (a unit of
/// mass) at the rate `omega` gives a body of own rate `omega0` and drag `gamma` (all a second),
/// 1/√((ω₀² − ω²)² + (γ·ω)²) (the driven swing's own steady amplitude).
pub fn response(omega: f64, omega0: f64, gamma: f64) -> f64 {
    LAW.gives(steady_amplitude(1., omega0, omega, gamma))
}

/// A body on a spring pushed in rhythm: it swings widest when the push keeps the time the
/// spring keeps by itself.
#[derive(Clone)]
struct Resonance {
    /// The body on its spring, pushed.
    pub osc: Oscillator,
    /// The push: a turning vector's shadow.
    pub drive: Rotor,
    pub f: Q<Hertz>,
    pub f0: Q<Hertz>,
    pub gamma: Q<PerSecond>,
    pub damped: bool,
    /// The push in rhythm, the turning vector's shadow (off: nothing pushes).
    pub pushing: bool,
    pub peak: Q<Metre>,
    /// The widest swing over the last turn of the push.
    pub swing: Q<Metre>,
    pub turn: Q<Second>,
    pub settle: Q<Second>,
    /// Each push's rate tried, with its steady swing.
    pub tried: Vec<(Q<Hertz>, Q<Metre>)>,
}

pub const RES_PARAMS: &[Param] = &[PUSHED.param, OWN.param, DRAG.param];
/// The push's size on a unit of mass.
pub const PUSH: Q<MetrePerSecondSquared> = Q::new(1.);

impl Resonance {
    pub fn new() -> Self {
        let mut r = Self {
            osc: Oscillator::new(0.3, 1., crate::step!(0.002)),
            drive: Rotor::new(PUSH.value(), 1., PI / 2.),
            f: PUSHED.start(),
            f0: OWN.start(),
            gamma: DRAG.start(),
            damped: true,
            pushing: true,
            peak: Q::new(0.),
            swing: Q::new(0.),
            turn: Q::new(0.),
            settle: Q::new(0.),
            tried: Vec::new(),
        };
        r.again();
        r
    }
    pub fn drag(&self) -> Q<PerSecond> {
        if self.damped { self.gamma } else { Q::new(0.) }
    }
    /// The law: the steady swing, (F/m) / √((ω₀² − ω²)² + (γω)²), at the drag set (it does
    /// not read the switch: without the drag the swing outgrows it); none where it has no end.
    pub fn law_at(&self, f: Q<Hertz>) -> Option<Q<Metre>> {
        let (w, w0) = (angular(f), angular(self.f0));
        let apart = w0 * w0 - w * w;
        let lost = self.gamma * w;
        let d = (apart * apart + lost * lost).sqrt();
        (d.value() > 1e-6).then(|| (PUSH / d).to())
    }
    pub fn law(&self) -> Option<Q<Metre>> {
        self.law_at(self.f)
    }
    pub fn again(&mut self) {
        self.osc.omega = angular(self.f0).value();
        self.osc.rotor.frequency = self.f0.value();
        self.osc.s.restart(vec![0., 0.]);
        self.osc.driven = true;
        self.drive.frequency = self.f.value();
        self.drive.reset();
        (self.peak, self.swing) = (Q::new(0.), Q::new(0.));
        (self.turn, self.settle) = (Q::new(0.), Q::new(0.));
    }
    /// Whether the start's ringing has died away.
    pub fn settled(&self) -> bool {
        !self.damped || (self.settle * self.gamma).to::<Pure>().value() > 5.
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // The push: the drive's shadow, the turning vector's own height (a quarter turn on).
        let (drive, pushing) = (&self.drive, self.pushing);
        self.osc.advance_driven(dt, self.drag().value(), &|t| {
            if pushing { drive.height_at(t) } else { 0. }
        });
        // The crank turns only while it pushes.
        if self.pushing {
            self.drive.time = self.osc.s.t;
        }
        self.drive.advance(crate::dt!(0.));
        // The oscillator's place is in metres, its time in seconds.
        self.peak = self.peak.max(Q::from_si(self.osc.place().abs()));
        self.turn = self.turn + Q::from_si(dt.s());
        self.settle = self.settle + Q::from_si(dt.s());
        if (self.turn * self.f).to::<Pure>().value() >= 1. {
            self.turn = Q::new(0.);
            self.swing = std::mem::replace(&mut self.peak, Q::new(0.));
            if self.damped && self.settled() {
                let f = self.f;
                self.tried.retain(|p| (p.0 - f).abs().value() > 0.02);
                self.tried.push((f, self.swing));
            }
        }
    }
    /// How far the spring's far end moves either way, m: the stroke that pushes a unit mass
    /// as hard as the model's push, F / (m ω₀²).
    pub fn stroke(&self) -> f64 {
        let w0 = angular(self.f0);
        (PUSH / (w0 * w0)).to::<Metre>().value()
    }
}

impl Model for Resonance {
    fn set(&mut self, values: &[f64]) {
        let v = (PUSHED.read(values), OWN.read(values), DRAG.read(values));
        if v != (self.f, self.f0, self.gamma) {
            if (v.1, v.2) != (self.f0, self.gamma) {
                self.tried.clear();
            }
            (self.f, self.f0, self.gamma) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.damped {
            self.damped = on;
            self.tried.clear();
            self.again();
        }
        if index == 1 && on != self.pushing {
            self.pushing = on;
            self.tried.clear();
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        // The swing is read once settled, against the law; before, the spring is on its way.
        let mut out: Vec<Observable> = self
            .law()
            .filter(|_| self.settled())
            .map(|a| Row::new("swing, last turn", self.swing).against(a).row())
            .into_iter()
            .collect();
        // The driven swing's own steady amplitude, against the swing measured once settled.
        let (w, w0) = (angular(self.f).value(), angular(self.f0).value());
        let steady = steady_amplitude(PUSH.value(), w0, w, self.gamma.value());
        if self.settled() && self.damped && self.pushing {
            out.push(
                // The law's number, in metres (SI by construction).
                Row::new(
                    "the driven swing's steady size",
                    Q::<Metre>::from_si(steady),
                )
                .against(self.swing)
                .row(),
            );
        }
        // The push back from the swing: the swing now as a turning complex number, x − i·v/ω,
        // times the spring's (ω₀² − ω²) + i·γω (the complex product's own) is the push turning
        // with it, a·e^(iωt); its share along the push's turn, against the push's size.
        let swing = [self.osc.place(), -self.osc.speed() / w.max(1e-9)];
        let [re, im] = complex_times([w0 * w0 - w * w, self.gamma.value() * w], swing);
        let turned = w * self.osc.s.t;
        let along = re * cos(turned) + im * sin(turned);
        if self.settled() && self.damped && self.pushing {
            out.push(
                // The product's number, in m/s² (SI by construction).
                Row::new(
                    "the push, the spring's Z times its swing",
                    Q::<MetrePerSecondSquared>::from_si(along),
                )
                .against(PUSH)
                .row(),
            );
        }
        // The kernel's number, in metres (SI by construction).
        out.push(Row::new("place", Q::<Metre>::from_si(self.osc.place())).row());
        out.push(Row::new("time", Q::<Second>::from_si(self.osc.s.t)).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A motor's crank wheel at the left, turned as the push's turning vector; its rod
        // moves the spring's far end; the body rides the spring on a rail where the model
        // has it; gold rules where the law puts the swing's ends.
        let k = 0.9f32;
        let y = 0.5;
        let c = [0.2, y];
        kit::block(stage, [0.08, y - 0.13], [0.32, y + 0.13], ink::WALL, 0.);
        stage.disc(c, 0.09, kit::shade(ink::MUTED, 0.5), 1., 0.);
        stage.ring(c, 0.09, 0.004, ink::MUTED, 1., 0.);
        let a = self.drive.angle() as f32;
        let pin = [c[0] + 0.07 * a.sin(), c[1] - 0.07 * a.cos()];
        stage.line(c, pin, 0.006, kit::light(ink::MUTED, 0.2), 1., 0.);
        stage.disc(pin, 0.012, ink::GOLD, 1., 0.4);
        let hand = [0.4 + 0.03 * a.sin(), y];
        stage.line(pin, hand, 0.004, ink::MUTED, 1., 0.);
        kit::block(
            stage,
            [hand[0] - 0.012, y - 0.04],
            [hand[0] + 0.012, y + 0.04],
            ink::MUTED,
            0.,
        );
        let x = 0.95 + self.osc.place() as f32 * k;
        stage.line(
            [0.4, y + 0.065],
            [1.55, y + 0.065],
            kit::pen::LINE,
            kit::shade(ink::MUTED, 0.3),
            1.,
            0.,
        );
        kit::Spring {
            from: [hand[0] + 0.012, y],
            to: [x - 0.05, y],
            coils: 12,
            radius: 0.028,
        }
        .draw(stage);
        kit::block(
            stage,
            [x - 0.05, y - 0.05],
            [x + 0.05, y + 0.06],
            ink::COOL,
            0.,
        );
        stage.line([0.95, y + 0.1], [0.95, y + 0.16], 0.0015, ink::DIM, 0.8, 0.);
        if let Some(law) = self.law() {
            for s in [-1f32, 1.] {
                let lx = 0.95 + s * law.value() as f32 * k;
                if (0.4..1.58).contains(&lx) {
                    stage.line([lx, y - 0.12], [lx, y + 0.12], 0.002, ink::GOLD, 0.8, 0.2);
                }
            }
        }
        kit::note(
            stage,
            format!(
                "pushed {} times a second; alone the spring swings {} times a second",
                crate::short(self.f.value()),
                crate::short(self.f0.value())
            ),
        );
        stage.tag(
            [0.95, y + 0.2],
            format!("swing {} m", crate::short(self.swing.value())),
            ink::COOL,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let top = self
            .law_at(self.f0)
            .unwrap_or(Q::new(1.))
            .min(Q::new(1.5))
            .max(self.swing);
        let mut pts = self.tried.clone();
        pts.push((self.f, self.swing));
        Graph::<Hertz, Metre>::new(
            Axis::new("pushed at", 0., 3.),
            Axis::new("swing", 0., top.value() * 1.25),
        )
        .measured("swings measured", Trace::Dots, pts, ink::COOL)
        .law(|f| self.law_at(f).unwrap_or(Q::new(f64::NAN)))
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.95, 0.5]), Some([0.22, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("oscillator", &self.osc), ("sine", &self.drive)]
    }
    crate::inside!(osc, drive);
    /// The bench in three dimensions: the motor's wheel turned to the push's angle, its pin
    /// one stroke off the middle moving the spring's far end; the spring and the body on its
    /// rail where the model has it; gold rules where the law puts the swing's ends.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = RES_SCALE;
        let mut s = Solid::new(
            "resonance",
            View {
                at: [0.25, 0.05, 0.],
                distance: 3.4,
                yaw: 0.25,
                pitch: 0.3,
            },
        );
        let a = self.drive.angle();
        let stroke = self.stroke() * k;
        s.put(0, a as f32);
        s.put(1, (RES_HAND + stroke * a.sin()) as f32);
        s.put(2, (RES_REST + self.osc.place() * k) as f32);
        s.put(3, self.law().map_or(0., |l| l.value() * k) as f32);
        s.put(4, RES_WHEEL as f32);
        s.put(5, stroke as f32);
        s.put(6, RES_REST as f32);
        s.label(
            [RES_REST as f32, 0.32, 0.],
            format!("swing {} m", crate::short(self.swing.value())),
            ink::COOL,
        );
        s.label(
            [RES_WHEEL as f32, 0.3, 0.],
            format!("{} Hz", crate::short(self.f.value())),
            ink::GOLD,
        );
        kit::note(
            &mut s.flat,
            format!(
                "pushed {} times a second; alone the spring swings {} times a second",
                crate::short(self.f.value()),
                crate::short(self.f0.value())
            ),
        );
        s.spots = vec![
            Some([(RES_REST + self.osc.place() * k) as f32, 0., 0.]),
            Some([RES_WHEEL as f32, 0., 0.]),
        ];
        Some(s)
    }
}

/// The bench's scene: scene units a metre of swing, where the wheel, the spring's far end
/// and the body at rest stand.
pub const RES_SCALE: f64 = 0.8;
pub const RES_WHEEL: f64 = -0.95;
pub const RES_HAND: f64 = -0.45;
pub const RES_REST: f64 = 1.0;

pub const RESONANCE: Lens = Lens {
    scale: Some(0),
    params: RES_PARAMS,
    switches: &[
        Switch::term("drag", &["swing, last turn"]),
        Switch::part("the push in rhythm", "sine", &["swing, last turn"]),
    ],
    inside: &[crate::Inside::new("oscillator", 0, &["swing, last turn"])],
    poke: Some("From rest"),
    ..crate::phys::spine::lens_of("resonance", "4D", |_| Box::new(Resonance::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn the_bench_holds_the_push_the_body_and_the_laws_swing() {
        let mut r = Resonance::new();
        for _ in 0..200 {
            r.step(crate::dt!(1. / 60.));
        }
        let s = r.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let k = RES_SCALE;
        assert!((d(2) - (RES_REST + r.osc.place() * k)).abs() < 1e-5);
        assert!((d(0) - r.drive.angle()).abs() < 1e-4);
        // The far end moves by one stroke times the push's shadow: k × stroke is the push.
        let push = (TAU * r.f0.value()).powi(2) * (d(1) - RES_HAND) / k;
        assert!((push - PUSH.value() * r.drive.angle().sin()).abs() < 1e-4);
        assert!((d(3) - r.law().map_or(0., Q::value) * k).abs() < 1e-5);
    }

    #[test]
    fn a_pushed_spring_swings_as_the_law_says_and_widest_at_its_own_rate() {
        let swing = |f: f64| {
            let mut r = Resonance::new();
            r.set(&[f, 1., 0.6]);
            for _ in 0..3000 {
                r.advance(crate::dt!(0.01));
            }
            // The closed form apart: 1 / √((ω₀² − ω²)² + (γω)²).
            let (w, w0) = (TAU * f, TAU);
            let law = 1. / ((w0 * w0 - w * w).powi(2) + (0.6 * w).powi(2)).sqrt();
            (r.swing.value(), law)
        };
        let (at, law_at) = swing(1.);
        let (off, law_off) = swing(2.);
        assert!((at / law_at - 1.).abs() < 0.03, "{at} {law_at}");
        assert!((off / law_off - 1.).abs() < 0.05, "{off} {law_off}");
        assert!(at > 5. * off);
        // Without drag the start's ringing never dies: the swing keeps leaving the law.
        let mut free = Resonance::new();
        free.set(&[1.3, 1., 0.6]);
        free.switch(0, false);
        let law = free.law().map_or(f64::NAN, Q::value);
        let mut widest = 0f64;
        for _ in 0..4000 {
            free.advance(crate::dt!(0.01));
            widest = widest.max(free.swing.value());
        }
        assert!(widest > 1.5 * law, "{widest} {law}");
    }
}
