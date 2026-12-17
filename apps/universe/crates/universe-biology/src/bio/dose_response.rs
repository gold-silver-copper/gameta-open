//! A drug finding its receptors: receptors and drug molecules meeting and letting go by
//! chance (the equilibrium beneath, R + L ⇌ RL, the drug kept at its dose), the dose raised
//! a step at a time. The share of receptors bound traces the dose-response curve, half bound
//! where the dose equals the dissociation constant.

use crate::Switch;
use crate::chem::{equilibrium::Equilibrium, first_order::PER_MICROMOLAR};
use crate::math::MassAction;
use crate::math::Reaction;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

#[derive(Clone)]
pub struct Receptors {
    pub binding: Equilibrium,
    /// The dose now, µM; the step it is on; seconds at this step; the share bound, a mean.
    pub dose: f64,
    pub step: usize,
    pub held: f64,
    pub bound: f64,
    pub tried: Vec<[f64; 2]>,
    pub letting_go: bool,
}

pub(crate) const RECEPTOR_PARAMS: &[Param] = &[
    Param::new("binding rate", 0.3, 3., 1.)
        .of::<PerMicromolarSecond>()
        .log(),
    Param::new("letting go", 0.3, 3., 1.)
        .of::<PerSecond>()
        .log(),
];
pub const RECEPTORS: u64 = 300;
/// The doses stepped through, µM: a hundredth to a hundred, a quarter of a power of ten apart.
const STEPS: usize = 17;
pub fn dose_at(i: usize) -> f64 {
    10f64.powf(-2. + 4. * i as f64 / (STEPS - 1) as f64)
}

impl Receptors {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("R", ink::COOL), ("L", ink::WARM), ("RL", ink::GOLD)],
            &[RECEPTORS, 0, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let binding = Equilibrium::with(m, 1., 1.);
        let mut r = Self {
            binding,
            dose: dose_at(0),
            step: 0,
            held: 0.,
            bound: 0.,
            tried: Vec::new(),
            letting_go: true,
        };
        r.hold();
        r
    }
    /// The drug topped back up to its dose (it is far more plentiful than the receptors).
    pub fn hold(&mut self) {
        let want = (self.dose * PER_MICROMOLAR).round() as i64;
        let now = self.binding.m.count(1) as i64;
        self.binding.m.add(1, want - now);
    }
    /// The dissociation constant, µM: letting go over binding.
    pub fn kd(&self) -> f64 {
        self.binding.kr.value() / self.binding.kf()
    }
    /// The law: the share bound is [L] / (Kd + [L]).
    pub fn law(&self, dose: f64) -> f64 {
        if self.letting_go {
            dose / (self.kd() + dose)
        } else {
            1.
        }
    }
    pub fn share(&self) -> f64 {
        self.binding.m.count(2) as f64 / RECEPTORS as f64
    }
    pub fn advance(&mut self, seconds: crate::Dt) {
        let mut left = crate::bounded(seconds, crate::step!(0.01));
        while left.s() > 1e-12 {
            let h = left.at_most(0.01);
            left -= h;
            self.binding.m.advance(h);
            self.hold();
            self.held += h.s();
            // The first two seconds at a dose let it settle; then the share is averaged.
            if self.held > 2. {
                let k = h.s() / (self.held - 2.).max(h.s());
                self.bound += (self.share() - self.bound) * k;
            }
            if self.held > 6. {
                let d = self.dose;
                self.tried.retain(|q| (q[0] - d.log10()).abs() > 0.05);
                self.tried.push([d.log10(), self.bound]);
                self.step = (self.step + 1) % STEPS;
                if self.step == 0 {
                    self.tried.clear();
                }
                self.dose = dose_at(self.step);
                self.held = 0.;
                self.bound = 0.;
                self.hold();
            }
        }
        self.binding.record();
    }
    /// Where half are bound, µM, read off the doses tried.
    pub fn half(&self) -> Option<f64> {
        self.tried.windows(2).find_map(|w| match w {
            [a, b] if a[1] < 0.5 && b[1] >= 0.5 => {
                Some(10f64.powf(a[0] + (0.5 - a[1]) / (b[1] - a[1]).max(1e-9) * (b[0] - a[0])))
            }
            _ => None,
        })
    }
}

impl Model for Receptors {
    fn set(&mut self, values: &[f64]) {
        let [on, off] = crate::kit::read(values, RECEPTOR_PARAMS);
        if (on, off) != (self.binding.kf(), self.binding.kr.value()) {
            self.binding.set_rates(on, off);
            self.binding.switch(0, self.letting_go);
            self.tried.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.letting_go {
            self.letting_go = on;
            self.binding.switch(0, on);
            self.tried.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 4.);
    }
    fn observables(&self) -> Vec<Observable> {
        let bound = Observable::new("receptors bound", self.share())
            .word("share")
            .against(self.law(self.dose));
        let mut out = vec![
            Observable::new("dose", self.dose).of::<Micromolar>(),
            // No receptor has met the drug yet: no binding measured.
            bound.waiting_if(self.binding.m.count(2) == 0),
        ];
        if let Some(h) = self.half() {
            out.push(
                Observable::new("half bound at", h)
                    .of::<Micromolar>()
                    .against(self.kd()),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The membrane across the bottom, its receptors standing in it, gold when bound; the
        // drug above, more dots the higher the dose (by its logarithm: a hundredfold apart).
        stage.rect([0.05, 0.72], [1.55, 0.8], 0.01, ink::WARM, 0.25, 0.);
        let bound = self.binding.m.count(2) as usize;
        let n = 60usize;
        for i in 0..n {
            let x = 0.08 + 1.44 * i as f32 / (n - 1) as f32;
            let lit = (i * 7919 + 5) % n < bound * n / RECEPTORS as usize;
            let c = if lit { ink::GOLD } else { ink::COOL };
            stage.line([x, 0.76], [x, 0.64], 0.003, c, 0.9, 0.2);
            stage.line([x, 0.64], [x - 0.01, 0.6], 0.003, c, 0.9, 0.2);
            stage.line([x, 0.64], [x + 0.01, 0.6], 0.003, c, 0.9, 0.2);
            if lit {
                stage.disc([x, 0.6], 0.008, ink::HOT, 1., 0.8);
            }
        }
        let drug = ((self.dose.log10() + 2.5) * 60.).clamp(5., 400.) as usize;
        crate::kit::scatter(stage, [0.06, 0.1], [1.54, 0.5], drug, 0.004, ink::HOT, 0.2);
        stage.tag(
            [0.06, 0.07],
            format!("dose {} µM", crate::short(self.dose)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [1.54, 0.86],
            "receptors in the membrane",
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("dose, log₁₀ µM", -2., 2.),
            y: Axis::new("receptors bound", 0., 1.05).word("share"),
            series: vec![
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::GOLD),
                Series::law("the law", -2., 2., 80, |x| self.law(10f64.powf(x))),
            ],
        }
    }
    fn poke(&mut self) {
        self.step = 0;
        self.dose = dose_at(0);
        self.held = 0.;
        self.tried.clear();
        self.hold();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.72])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.binding)]
    }
    /// The membrane seen from outside with its receptors standing in it, as many with the
    /// drug in their pocket as the model has bound, and the drug above as dense as the
    /// dose's place on a log scale from 0.01 to 100 µM. `D(0)` receptors, `D(1)` that place,
    /// `D(16 + k)` 1 where receptor k holds the drug.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "binding",
            View {
                at: [0., 0.2, 0.3],
                distance: 4.3,
                yaw: 0.2,
                pitch: 0.55,
            },
        );
        let m = &self.binding.m;
        let (free, bound) = (m.count(0) as usize, m.count(2) as usize);
        let n = free + bound;
        s.put(0, n as f32);
        s.put(1, ((self.dose.log10() + 2.) / 4.).clamp(0., 1.) as f32);
        s.put_scattered(16, n, &[(1., bound)]);
        s.key(&[
            (
                format!("{bound} of {n} receptors holding the drug"),
                ink::HOT,
            ),
            (format!("dose {} µM", crate::short(self.dose)), ink::INK),
        ]);
        s.spots = vec![Some([0., 0.12, 0.])];
        Some(s)
    }
    crate::inside!(binding);
}

pub const DOSE_RESPONSE: Lens = Lens {
    scale: Some(-8),
    built_from: &["equilibrium"],
    params: RECEPTOR_PARAMS,
    switches: &[Switch::part(
        "letting go",
        "equilibrium",
        &["half bound at"],
    )],
    poke: Some("From the lowest dose"),
    ..Lens::new(
        "dose-response",
        "A drug finds its receptors",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Receptors::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A switch sent in the state it is in keeps the doses tried.
    #[test]
    fn a_switch_sent_as_it_stands_keeps_the_doses_tried() {
        let mut r = Receptors::new(1);
        r.advance(crate::dt!(6.01));
        let tried = r.tried.clone();
        assert!(!tried.is_empty());
        r.switch(0, true);
        assert_eq!(r.tried, tried);
    }

    #[test]
    fn the_dose_axis_counts_powers_of_ten_so_it_has_no_unit() {
        let x = Receptors::new(1).plot().x;
        assert_eq!(x.unit, crate::units::Measure::PURE, "{}", x.name);
    }

    #[test]
    fn as_many_receptors_hold_the_drug_as_the_model_has_bound() {
        let mut r = Receptors::new(4);
        for _ in 0..80 {
            r.step(crate::dt!(0.1));
            let s = r.solid().unwrap();
            let n = (r.binding.m.count(0) + r.binding.m.count(2)) as usize;
            let k = s.data.get(16..16 + n).unwrap_or(&[]);
            assert_eq!(
                k.iter().filter(|v| **v == 1.).count() as u64,
                r.binding.m.count(2)
            );
            assert!(n <= 300);
        }
    }

    #[test]
    fn the_share_bound_follows_the_dose_response_and_is_half_at_kd() {
        let mut r = Receptors::new(3);
        for _ in 0..STEPS - 1 {
            r.advance(crate::dt!(6.01));
        }
        assert!(r.tried.len() >= 15, "{}", r.tried.len());
        for p in &r.tried {
            let law = r.law(10f64.powf(p[0]));
            assert!((p[1] - law).abs() < 0.08, "{p:?} {law}");
        }
        let h = r.half().unwrap_or(0.);
        assert!((h / r.kd() - 1.).abs() < 0.3, "{h}");
        // Never letting go, at the dose that binds half: nearly all end up bound.
        let mut held = Receptors::new(3);
        held.switch(0, false);
        held.dose = held.kd();
        for _ in 0..1000 {
            held.binding.m.advance(crate::dt!(0.01));
            held.hold();
        }
        assert!(held.share() > 0.95, "{}", held.share());
    }
}
