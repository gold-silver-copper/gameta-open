use crate::Switch;
use crate::bio::enzyme::Enzyme;
use crate::kit::{self, LawPlot};
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Stage, Trace, ink};

/// A nephron: plasma filtered into the tubule, its glucose carried back by carriers that
/// are enzymes (the enzyme lens's very model, its substrate the tubule's glucose); what
/// they cannot carry leaves in the urine.
#[derive(Clone)]
pub struct Kidney {
    pub carriers: Enzyme,
    /// Plasma glucose, mg/dL; filtration, mL/min; the carriers' most, mg/min; their
    /// half-saturation, mg/dL.
    pub plasma: f64,
    pub gfr: f64,
    pub tm: f64,
    pub half: f64,
    pub carrying: bool,
    pub sweeping: bool,
    pub target: f64,
    /// Reabsorbed and excreted, mg/min, at each plasma glucose seen.
    pub back: Vec<[f64; 2]>,
    pub out: Vec<[f64; 2]>,
    pub clock: f64,
    /// The carriers' turnover, µM/s, a running mean over a quarter second.
    pub rate: f64,
}

pub const KIDNEY_PARAMS: &[Param] = &[
    Param::new("plasma glucose", 50., 600., 100.).of::<MilligramPerDecilitre>(),
    Param::new("filtration (GFR)", 60., 180., 125.).of::<MillilitrePerMinute>(),
    Param::new("carriers' most", 150., 600., 375.).of::<MilligramPerMinute>(),
    Param::new("carriers' half-saturation", 20., 200., 100.).of::<MilligramPerDecilitre>(),
];
pub const HALF: f64 = 100.;

impl Kidney {
    pub fn new(seed: u64) -> Self {
        let mut carriers = Enzyme::new(seed);
        carriers.s = carriers.km() * 50. / HALF;
        carriers.advance(crate::dt!(1.));
        let rate = carriers.v;
        Self {
            carriers,
            plasma: 50.,
            gfr: 125.,
            tm: 375.,
            half: HALF,
            carrying: true,
            sweeping: true,
            target: 100.,
            back: Vec::new(),
            out: Vec::new(),
            clock: 0.,
            rate,
        }
    }
    /// Glucose filtered, mg/min: GFR × plasma glucose.
    pub fn filtered(&self) -> f64 {
        self.gfr * self.plasma / 100.
    }
    /// What the carriers can carry at this glucose, mg/min, from the enzyme's measured rate.
    pub fn capacity(&self) -> f64 {
        if self.carrying {
            self.tm * self.rate / self.carriers.vmax().max(1e-12)
        } else {
            0.
        }
    }
    pub fn reabsorbed(&self) -> f64 {
        self.capacity().min(self.filtered())
    }
    pub fn excreted(&self) -> f64 {
        self.filtered() - self.reabsorbed()
    }
    /// Whether the carriers' capacity, read from turnovers counted over a quarter second,
    /// reaches what is filtered by chance alone more than one time in a thousand: a count's rate
    /// held over a time constant τ spreads by √(rate / 2τ).
    pub fn carried_all_by_chance(&self) -> bool {
        let per = crate::chem::first_order::PER_MICROMOLAR;
        let scale = self.tm / self.carriers.vmax().max(1e-12);
        let sd = scale * (2. * self.rate.max(0.) / per).sqrt();
        let law = self.tm * self.plasma / (self.half + self.plasma);
        let short = self.filtered() - law;
        self.carrying && sd > 0. && 1. - crate::math::share_below(short / sd) > 1e-3
    }
    /// The law: carried back is the lesser of what is filtered and Tm P / (K + P). It does
    /// not read the switch: with the carriers gone nothing is carried back.
    pub fn law_back(&self, p: f64) -> f64 {
        (self.tm * p / (self.half + p)).min(self.gfr * p / 100.)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.sweeping {
            self.plasma += dt.s() * 12.;
            if self.plasma > 600. {
                self.plasma = 50.;
                self.back.clear();
                self.out.clear();
            }
        } else {
            self.plasma += (self.target - self.plasma) * (1. - (-dt.s() * 3.).exp());
        }
        // The tubule's glucose, on the enzyme's scale: its Km is the carriers' half-saturation.
        self.carriers.s = self.carriers.km() * self.plasma / self.half;
        let before = self.carriers.made;
        self.carriers.advance(dt);
        let now = (self.carriers.made - before) as f64
            / crate::chem::first_order::PER_MICROMOLAR
            / dt.s().max(1e-9);
        let k = (-dt.s() / 0.25).exp();
        self.rate = self.rate * k + now * (1. - k);
        self.clock += dt.s();
        if self.clock > 0.25 {
            self.clock = 0.;
            let p = self.plasma;
            self.back.retain(|q| (q[0] - p).abs() > 1.5);
            self.out.retain(|q| (q[0] - p).abs() > 1.5);
            self.back.push([p, self.reabsorbed()]);
            self.out.push([p, self.excreted()]);
        }
    }
}

/// Carriers the tubule scene shows (14 along, 4 round).
pub const CARRIERS: usize = 56;

impl Kidney {
    /// Carriers shown busy: their share of their most, of [`CARRIERS`].
    pub fn busy(&self) -> usize {
        ((self.capacity() / self.tm.max(1e-9)).clamp(0., 1.) * CARRIERS as f64).round() as usize
    }
}

impl Model for Kidney {
    fn set(&mut self, values: &[f64]) {
        let [p, g, t, h] = crate::kit::read(values, KIDNEY_PARAMS);
        if (g, t, h) != (self.gfr, self.tm, self.half) {
            (self.gfr, self.tm, self.half) = (g, t, h);
            self.back.clear();
            self.out.clear();
        }
        if p != self.target {
            self.target = p;
            self.sweeping = false;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.carrying = on;
            self.back.clear();
            self.out.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let p = self.plasma;
        let urine = Observable::new("in the urine", self.excreted())
            .of::<MilligramPerMinute>()
            .against(self.gfr * p / 100. - self.law_back(p));
        vec![
            Observable::new("plasma glucose", p).of::<MilligramPerDecilitre>(),
            Observable::new("filtered", self.filtered()).of::<MilligramPerMinute>(),
            Observable::new("carried back", self.reabsorbed())
                .of::<MilligramPerMinute>()
                .against(self.law_back(p)),
            // None in the urine while the carriers' counted capacity reaches what is filtered
            // by chance alone more than one time in a thousand: none measured yet.
            urine.waiting_if(self.excreted() == 0. && self.carried_all_by_chance()),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The glomerulus: a knot of capillary loops; the tubule running right to the urine.
        let g = [0.2f32, 0.45f32];
        for k in 0..7 {
            let a = k as f32 * 0.9;
            stage.ring(
                [g[0] + 0.035 * a.cos(), g[1] + 0.035 * a.sin()],
                0.04,
                0.006,
                ink::HOT,
                0.8,
                0.4,
            );
        }
        stage.ring(g, 0.1, 0.004, ink::MUTED, 0.8, 0.);
        let (x0, x1, y) = (0.3f32, 1.36f32, 0.45f32);
        // The tubule: its lumen, walled by a row of cells either side, each with a carrier on
        // its face to the lumen, lit by how busy the carriers are.
        kit::wash(stage, [x0, y - 0.05], [x1, y + 0.05], ink::COOL, 0.25);
        let busy = (self.capacity() / self.tm.max(1e-9)) as f32;
        for k in 0..14 {
            let x = x0 + 0.04 + k as f32 * 0.075;
            for s in [-1f32, 1.] {
                kit::Cell::new([x, y + s * 0.087], 0.036).draw(stage);
                kit::ball(stage, [x, y + s * 0.055], 0.009, ink::GOLD, busy);
            }
        }
        // Glucose flowing along: as many as filtered, each one carried back at its own place,
        // as many reaching the end as are excreted.
        let f = self.filtered().max(1e-9);
        let keep = (self.excreted() / f) as f32;
        let n = ((f / 6.).round() as usize).clamp(4, 140);
        let t = self.carriers.eq.m.e.time as f32;
        for i in 0..n {
            let h1 = ((i * 7919 + 17) % 1000) as f32 / 1000.;
            let h2 = ((i * 104_729 + 3) % 1000) as f32 / 1000.;
            let h3 = ((i * 31 + 11) % 97) as f32 / 97.;
            let along = (h1 + t * 0.12).fract();
            let taken_at = if h2 < keep { 2. } else { h3 };
            let at = [x0 + along * (x1 - x0), y + (h2 - 0.5) * 0.07];
            if along < taken_at {
                stage.disc(at, 0.007, ink::COOL, 1., 0.6);
            }
        }
        // The urine: a pool filling with what got through.
        let mut urine = kit::Vessel::new([1.38, 0.6], [1.54, 0.9]);
        urine.level = (self.excreted() / 300.).min(1.) as f32;
        urine.liquid = ink::GOLD;
        urine.strength = 0.7;
        urine.draw(stage);
        stage.tag([1.45, 0.93], "urine", ink::MUTED, Anchor::Middle);
        stage.tag([0.2, 0.6], "filtered", ink::MUTED, Anchor::Middle);
        stage.tag(
            [0.3, 0.29],
            format!("{} mg/dL in the plasma", crate::short(self.plasma)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag([0.3, 0.63], "carriers (gold)", ink::GOLD, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let g = self.gfr;
        LawPlot::new(
            Axis::new("plasma glucose", 0., 600.).of::<crate::units::MilligramPerDecilitre>(),
            Axis::new("glucose", 0., (g * 6.).max(self.tm) * 1.05)
                .of::<crate::units::MilligramPerMinute>(),
        )
        .measured("carried back", Trace::Dots, self.back.clone(), ink::GOLD)
        .measured("in the urine", Trace::Dots, self.out.clone(), ink::COOL)
        .law_named("filtered", |p| g * p / 100.)
        .law_named("carried back", |p| self.law_back(p))
        .law_named("in the urine", |p| g * p / 100. - self.law_back(p))
        .done()
    }
    fn poke(&mut self) {
        self.sweeping = true;
        self.plasma = 50.;
        self.back.clear();
        self.out.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.83, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("enzyme", &self.carriers)]
    }
    crate::inside!(carriers);
    /// The tubule cut open: as many of its carriers busy as their share of their most
    /// (the enzyme's measured rate over its Vmax), glucose in the lumen as dense as the
    /// plasma's and thinning toward the urine by the share carried back, glucose on its
    /// way to the capillary as dense as the amount carried back. `D(0)` plasma over
    /// 600 mg/dL, `D(2)` carried back over filtered, `D(4)` carried back over 600 mg/min,
    /// `D(16 + k)` 1 where carrier k is busy.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "tubule",
            View {
                at: [0., -0.15, -0.2],
                distance: 4.1,
                yaw: 0.,
                pitch: 0.38,
            },
        );
        let (f, back) = (self.filtered(), self.reabsorbed());
        s.put(0, (self.plasma / 600.).clamp(0., 1.) as f32);
        s.put(2, (back / f.max(1e-9)).clamp(0., 1.) as f32);
        s.put(4, (back / 600.).clamp(0., 1.) as f32);
        let busy = self.busy();
        s.put_scattered(16, CARRIERS, &[(1., busy)]);
        s.label(
            [-2.2, 0.45, -0.2],
            format!("filtered {f} mg/min", f = crate::short(f)),
            ink::INK,
        );
        s.label(
            [2.2, 0.45, -0.2],
            format!("to the urine {} mg/min", crate::short(self.excreted())),
            ink::COOL,
        );
        s.label(
            [0., -0.45, -1.1],
            format!("carried back {back} mg/min", back = crate::short(back)),
            ink::GOLD,
        );
        s.key(&[
            (
                format!("plasma {} mg/dL", crate::short(self.plasma)),
                ink::INK,
            ),
            (format!("{busy} of {CARRIERS} carriers busy"), ink::GOLD),
        ]);
        s.spots = vec![Some([0., -0.25, -0.2])];
        Some(s)
    }
}

pub const KIDNEY: Lens = Lens {
    scale: Some(-4),
    built_from: &["enzyme"],
    params: KIDNEY_PARAMS,
    switches: &[Switch::part(
        "the carriers",
        "enzyme",
        &["carried back", "in the urine"],
    )],
    poke: Some("Sweep the glucose"),
    ..Lens::new(
        "kidney",
        "The kidney gives glucose back",
        crate::Level::Biology,
        "3B",
        |seed| Box::new(Kidney::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_carriers_are_busy_as_the_model_carries_and_the_lumen_thins_as_it_takes() {
        let mut k = Kidney::new(6);
        for _ in 0..400 {
            k.advance(crate::dt!(0.05));
            let s = k.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            let busy = (0..CARRIERS).filter(|i| d(16 + i) == 1.).count();
            assert_eq!(busy, k.busy());
            let share = k.capacity() / k.tm;
            assert!((busy as f64 / CARRIERS as f64 - share).abs() <= 0.5 / CARRIERS as f64 + 1e-9);
            assert_eq!(d(2), (k.reabsorbed() / k.filtered()) as f32);
            assert_eq!(d(0), (k.plasma / 600.) as f32);
        }
        k.switch(0, false);
        k.advance(crate::dt!(0.05));
        let s = k.solid().unwrap();
        assert!(
            s.data
                .get(16..16 + CARRIERS)
                .is_some_and(|c| c.iter().all(|v| *v == 0.))
        );
    }
    #[test]
    fn glucose_reaches_the_urine_only_past_the_carriers_most() {
        let mut k = Kidney::new(6);
        k.sweeping = false;
        for (p, spills) in [(100., false), (500., true)] {
            k.target = p;
            k.plasma = p;
            for _ in 0..120 {
                k.advance(crate::dt!(0.05));
            }
            assert_eq!(k.excreted() > 5., spills, "{p}: {}", k.excreted());
            assert!((k.reabsorbed() / k.law_back(p) - 1.).abs() < 0.12, "{p}");
        }
        // The threshold: filtered equals the carriers' capacity at 100 Tm / GFR − K.
        let p = 100. * k.tm / k.gfr - k.half;
        assert!((k.gfr * p / 100. - k.tm * p / (k.half + p)).abs() < 1e-9);
        k.switch(0, false);
        k.advance(crate::dt!(0.1));
        assert!((k.excreted() - k.filtered()).abs() < 1e-9);
    }
}
