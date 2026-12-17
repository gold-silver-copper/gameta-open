use crate::Switch;
use crate::bio::lung::Lung;
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};

/// Breathing sets the blood's pH: the body makes carbon dioxide steadily, breathing carries
/// it off in proportion to what the air sacs hold, and dissolved it is the acid of the
/// bicarbonate buffer. The air emptied of it holds more oxygen for the lung's blood.
#[derive(Clone)]
pub struct BreathPh {
    /// The carbon dioxide in the air sacs, mmHg, stepped minute by minute.
    pub co2: Stepper,
    /// The blood taking up the oxygen the air sacs hold.
    pub lung: Lung,
    pub ventilation: f64,
    pub made: f64,
    pub bicarbonate: f64,
    pub breathing: bool,
    pub trace: Tape,
}

pub(crate) const BREATH_PARAMS: &[Param] = &[
    Param::new("air reaching the air sacs", 2., 12., 4.2).of::<LitrePerMinute>(),
    Param::new("carbon dioxide made", 100., 400., 200.).of::<MillilitrePerMinute>(),
    Param::new("bicarbonate", 12., 36., 24.).of::<Millimolar>(),
];
/// Carbonic acid's pKa in blood; carbon dioxide dissolved, mmol/L a mmHg; mL/min over L/min
/// to mmHg at body warmth; oxygen in the moistened air breathed in, mmHg; the respiratory
/// quotient; how long the body's store takes to follow, min; minutes a viewer's second.
pub const PKA: f64 = 6.1;
pub const SOLUBLE: f64 = 0.03;
pub const ALVEOLAR: f64 = 0.863;
pub const INSPIRED: f64 = 150.;
pub const QUOTIENT: f64 = 0.8;
pub const STORE: f64 = 2.;
pub const MINUTES: f64 = 0.5;

impl BreathPh {
    pub fn new(seed: u64) -> Self {
        let mut co2 = Stepper::new(vec![40.], crate::step!(0.01), Method::Euler);
        co2.what = (
            "carbon dioxide in the air sacs",
            crate::units::measure::<crate::units::MillimetreMercury>(),
        );
        let mut b = Self {
            co2,
            lung: Lung::new(seed),
            ventilation: 4.2,
            made: 200.,
            bicarbonate: 24.,
            breathing: true,
            trace: Tape::new(900),
        };
        let start = b.law_pco2();
        b.co2.restart(vec![start]);
        b
    }
    /// Where the carbon dioxide settles: 0.863 times what is made over the air reaching the sacs.
    pub fn law_pco2(&self) -> f64 {
        ALVEOLAR * self.made / self.ventilation
    }
    /// Henderson–Hasselbalch for bicarbonate over dissolved carbon dioxide.
    pub fn ph(bicarbonate: f64, pco2: f64) -> f64 {
        PKA + (bicarbonate / (SOLUBLE * pco2.max(1e-9))).log10()
    }
    pub fn pco2(&self) -> f64 {
        self.co2.first()
    }
    /// The oxygen the air sacs hold: what is breathed in, less what the carbon dioxide displaces.
    pub fn alveolar_o2(&self) -> f64 {
        (INSPIRED - self.pco2() / QUOTIENT).max(0.)
    }
    pub fn advance(&mut self, minutes: crate::Dt) {
        let (made, va, usual) = (
            ALVEOLAR * self.made,
            if self.breathing { self.ventilation } else { 0. },
            4.2,
        );
        self.co2.advance(minutes, &|_, y, d| {
            if let (Some(p), Some(d)) = (y.first(), d.first_mut()) {
                *d = (made - va * p) / (STORE * usual);
            }
        });
        if let Some(p) = self.co2.y.first_mut() {
            *p = p.clamp(1., INSPIRED * QUOTIENT);
        }
        let law = self.law_pco2();
        self.co2.exact(law);
    }
}

/// The blood's scale in the scene: a share of places a mmol/L over this.
pub const BLOOD_SCALE: f64 = 60.;

impl Model for BreathPh {
    fn set(&mut self, values: &[f64]) {
        [self.ventilation, self.made, self.bicarbonate] = crate::kit::read(values, BREATH_PARAMS);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.breathing = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.advance(dt * MINUTES);
        self.lung.alveolar = self.alveolar_o2().clamp(20., 140.);
        self.lung.step(dt);
        let t = self.co2.t;
        self.trace
            .push_timed([t, Self::ph(self.bicarbonate, self.pco2())]);
    }
    fn observables(&self) -> Vec<Observable> {
        let law = self.law_pco2();
        let mut out = vec![
            Observable::new("carbon dioxide in the air sacs", self.pco2())
                .of::<MillimetreMercury>()
                .against(law),
            Observable::new("blood pH", Self::ph(self.bicarbonate, self.pco2()))
                .against(Self::ph(self.bicarbonate, law)),
            Observable::new("oxygen in the air sacs", self.alveolar_o2()).of::<MillimetreMercury>(),
            Observable::new("oxygen in the blood now", self.lung.pressure())
                .of::<MillimetreMercury>(),
        ];
        // The blood leaving the lung comes level with the air sacs' oxygen (the lung's own
        // law), once a plug has passed through.
        if let Some((end, _)) = self.lung.last {
            out.push(
                Observable::new("oxygen in the blood leaving the lung", end)
                    .of::<MillimetreMercury>()
                    .against(self.lung.alveolar),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The air sac with its carbon dioxide (gold) and oxygen (blue) as dots in proportion,
        // the blood's pH on a scale beside it.
        let (c, r) = ([0.42f32, 0.5f32], 0.28f32);
        stage.ring(c, r, 0.004, ink::MUTED, 0.8, 0.2);
        let co2 = (self.pco2() / 4.).round() as usize;
        let o2 = (self.alveolar_o2() / 4.).round() as usize;
        let mut k = 0usize;
        let golden = 2.399_963_f32;
        for (n, col) in [(co2, ink::GOLD), (o2, ink::COOL)] {
            for _ in 0..n.min(60) {
                let a = golden * k as f32;
                let d = r * 0.9 * ((k as f32 + 0.5) / 100.).sqrt();
                stage.disc(
                    [c[0] + d * a.cos(), c[1] + d * a.sin()],
                    0.008,
                    col,
                    0.9,
                    0.4,
                );
                k += 1;
            }
        }
        let flow = if self.breathing {
            (self.ventilation / 12.) as f32
        } else {
            0.
        };
        stage.line(
            [0.42, 0.06],
            [0.42, 0.22],
            0.006 + 0.01 * flow,
            ink::DIM,
            0.8,
            0.,
        );
        stage.tag([0.46, 0.1], "air in and out", ink::MUTED, Anchor::Start);
        // pH scale 6.8 to 7.8.
        let ph = Self::ph(self.bicarbonate, self.pco2());
        let (x, y0, y1) = (1.15f32, 0.85f32, 0.15f32);
        let y = |v: f64| y0 - (y0 - y1) * (((v - 6.8) / 1.0) as f32).clamp(0., 1.);
        stage.line([x, y0], [x, y1], 0.006, ink::WALL, 1., 0.);
        for v in [6.8, 7.0, 7.2, 7.4, 7.6, 7.8] {
            stage.line([x - 0.02, y(v)], [x + 0.02, y(v)], 0.0015, ink::DIM, 1., 0.);
            stage.tag([x + 0.04, y(v)], crate::short(v), ink::MUTED, Anchor::Start);
        }
        stage.disc([x, y(ph)], 0.018, ink::HOT, 1., 1.);
        stage.tag(
            [x - 0.04, y(ph)],
            format!("pH {ph}", ph = crate::short(ph)),
            ink::INK,
            Anchor::End,
        );
        stage.tag([0.78, 0.84], "gold CO₂, blue O₂", ink::MUTED, Anchor::Start);
        // The blood passing the sac.
        stage.line([0.1, 0.84], [0.74, 0.84], 0.012, ink::HOT, 0.5, 0.3);
    }
    fn plot(&self) -> Plot {
        let t1 = self.co2.t.max(10.);
        let law = Self::ph(self.bicarbonate, self.law_pco2());
        Plot {
            x: Axis::new("time", (t1 - 10.).max(0.), t1).of::<crate::units::Minute>(),
            y: Axis::new("blood pH", 6.8, 7.8),
            series: vec![
                Series::measured("pH", Trace::Line, self.trace.to_vec(), ink::HOT),
                Series::theory("where it settles", Trace::Level, vec![[0., law]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.5]), Some([0.42, 0.84])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.co2), ("lung", &self.lung)]
    }
    crate::inside!(co2, lung);
    /// The air sac with its carbon dioxide and oxygen as dense as their pressures, the
    /// blood with its bicarbonate and dissolved carbon dioxide on one scale, a pH meter
    /// reading the blood's pH. `D(0)` pCO₂ over 100, `D(1)` pO₂ over 150, `D(2)`, `D(3)`
    /// bicarbonate and dissolved CO₂ over [`BLOOD_SCALE`] mmol/L, `D(4)` the pH.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "bloodgas",
            View {
                at: [0.15, 0.4, 0.],
                distance: 4.6,
                yaw: 0.,
                pitch: 0.3,
            },
        );
        let (pco2, po2) = (self.pco2(), self.alveolar_o2());
        let dissolved = SOLUBLE * pco2;
        let ph = Self::ph(self.bicarbonate, pco2);
        s.put(0, (pco2 / 100.).clamp(0., 1.) as f32);
        s.put(1, (po2 / 150.).clamp(0., 1.) as f32);
        s.put(2, (self.bicarbonate / BLOOD_SCALE) as f32);
        s.put(3, (dissolved / BLOOD_SCALE) as f32);
        s.put(4, ph as f32);
        s.label(
            [-1.35, 1.35, 0.],
            format!(
                "CO₂ {pco2} mmHg, O₂ {po2} mmHg",
                pco2 = crate::short(pco2),
                po2 = crate::short(po2)
            ),
            ink::GOLD,
        );
        s.label(
            [0.75, 1.15, 0.2],
            format!(
                "HCO₃⁻ {}, CO₂ {dissolved} mmol/L",
                crate::short(self.bicarbonate),
                dissolved = crate::short(dissolved)
            ),
            ink::COOL,
        );
        s.label(
            [1.75, 1.0, -0.4],
            format!("pH {ph}", ph = crate::short(ph)),
            ink::INK,
        );
        s.label([1.45, 0.62, -0.38], "6.8", ink::MUTED);
        s.label([2.05, 0.62, -0.38], "7.8", ink::MUTED);
        s.spots = vec![Some([-1.35, 0.45, 0.]), Some([0.75, 0.3, 0.])];
        Some(s)
    }
}

pub const BREATH_PH: Lens = Lens {
    scale: Some(-1),
    built_from: &["small-step", "lung"],
    formula: Some("henderson-hasselbalch"),
    params: BREATH_PARAMS,
    switches: &[Switch::part(
        "breathing carrying carbon dioxide away",
        "lung",
        &["carbon dioxide in the air sacs", "blood pH"],
    )],
    ..Lens::new(
        "breath-ph",
        "Breathing sets the blood's pH",
        Level::Biology,
        "3B",
        |seed| Box::new(BreathPh::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meter_reads_the_ph_the_two_amounts_in_the_blood_give() {
        let mut b = BreathPh::new(1);
        b.set(&[8., 200., 24.]);
        for _ in 0..200 {
            b.step(crate::dt!(0.05));
            let s = b.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            let ratio = d(2) / d(3);
            assert!((d(4) - (PKA + ratio.log10())).abs() < 1e-3, "{}", d(4));
            assert!((d(0) - b.pco2() / 100.).abs() < 1e-6);
        }
    }
    #[test]
    fn breathing_settles_the_carbon_dioxide_and_sets_the_ph() {
        let mut b = BreathPh::new(3);
        b.set(&[4.2, 200., 24.]);
        b.advance(crate::dt!(30.));
        assert!((b.pco2() - b.law_pco2()).abs() < 0.1, "{}", b.pco2());
        let normal = BreathPh::ph(24., b.pco2());
        // Twice the air: half the carbon dioxide, and the pH up by log10 2.
        b.set(&[8.4, 200., 24.]);
        b.advance(crate::dt!(30.));
        let fast = BreathPh::ph(24., b.pco2());
        assert!(
            (fast - normal - 2f64.log10()).abs() < 0.01,
            "{fast} {normal}"
        );
        // Not breathing, the carbon dioxide climbs and the pH falls.
        b.switch(0, false);
        b.advance(crate::dt!(5.));
        assert!(BreathPh::ph(24., b.pco2()) < normal - 0.2);
    }
}
