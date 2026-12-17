//! Oxygen crossing into the blood: a plug of blood runs the length of a lung capillary
//! while oxygen walks across the membrane (the layer of "flow through a layer", its
//! thickness the membrane's, its measured flow setting how fast oxygen crosses) and is
//! taken up by haemoglobin (the haemoglobin lens's very molecules, at the plug's pressure).

use crate::Switch;
use crate::bio::haemoglobin::Haemoglobin;
use crate::phys::Fick;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

#[derive(Clone)]
pub struct Lung {
    pub membrane: Fick,
    pub hb: Haemoglobin,
    /// The transit, s; the membrane, µm; the alveolar oxygen, mmHg.
    pub transit: f64,
    pub thickness: f64,
    pub alveolar: f64,
    /// Haemoglobin in the blood, g/dL, set by the student.
    pub grams: f64,
    pub carrying: bool,
    /// Whether oxygen crosses the membrane at the layer's measured flow (Fick); without it,
    /// none crosses.
    pub crossing: bool,
    /// The last plug's oxygen as it left, mL/dL.
    pub left_with: Option<f64>,
    /// The plug: how far along (share of the transit), its oxygen content, mL/dL.
    pub along: f64,
    pub content: f64,
    path: Tape,
    /// The last plug's end pressure, mmHg, and where it came within a mmHg of the air's.
    pub last: Option<(f64, Option<f64>)>,
    reached: Option<f64>,
}

const LUNG_PARAMS: &[Param] = &[
    Param::new("time in the capillary", 0.2, 1., 0.75).of::<Second>(),
    Param::new("membrane", 0.5, 2.5, 0.5).of::<Micrometre>(),
    Param::new("oxygen in the air sac", 60., 120., 104.).of::<MillimetreMercury>(),
    Param::new("haemoglobin", 7., 18., 15.).of::<GramPerDecilitre>(),
];
/// Haemoglobin, g/dL; oxygen it holds, mL a gram; dissolved, mL/dL a mmHg.
const HB: f64 = 15.;
const PER_GRAM: f64 = 1.34;
const DISSOLVED: f64 = 0.003;
/// The blood coming in, mmHg.
const VENOUS: f64 = 40.;
/// Uptake, mL/dL a second a mmHg, for the membrane's measured flow at its thinnest.
const UPTAKE: f64 = 0.5;
/// Sites a µm in the layer beneath.
const SITES: f64 = 20.;

impl Lung {
    pub fn new(seed: u64) -> Self {
        let mut membrane = Fick::new(seed);
        membrane.set(&[10., 20.]);
        for _ in 0..4000 {
            membrane.tick();
        }
        let mut l = Self {
            membrane,
            hb: Haemoglobin::new(seed ^ 9),
            transit: 0.75,
            grams: HB,
            thickness: 0.5,
            alveolar: 104.,
            carrying: true,
            crossing: true,
            left_with: None,
            along: 0.,
            content: 0.,
            path: Tape::new(600),
            last: None,
            reached: None,
        };
        l.fresh();
        l
    }
    /// The share of haemoglobin's sites filled at `p`, from the haemoglobin model's law at
    /// its own tense-over-relaxed ratio.
    pub fn saturation(&self, p: f64) -> f64 {
        if self.carrying {
            // Without its tense shape, haemoglobin holds as its relaxed shape alone.
            let l = if self.hb.tense { self.hb.l } else { 0. };
            crate::bio::haemoglobin::mwc(p, l, 0.01)
        } else {
            0.
        }
    }
    /// Oxygen in a decilitre of blood at `p`: on haemoglobin and dissolved.
    pub fn content_at(&self, p: f64) -> f64 {
        self.grams * PER_GRAM * self.saturation(p) + DISSOLVED * p
    }
    /// The law for the blood leaving, level with the air: haemoglobin's share filled at the
    /// air's pressure (its own law with both its shapes, whatever the held haemoglobin's
    /// switches or this lens's) and the oxygen dissolved.
    pub fn law_carried(&self) -> f64 {
        self.law_at(self.alveolar)
    }
    /// How far along the capillary the blood comes level with the air (within 1 mmHg), worked
    /// apart: Fick's flow g·(P_A − P) into the blood from the veins' pressure, its pressure
    /// read off haemoglobin's own law with both its shapes (whatever the held haemoglobin's
    /// switches), stepped a millisecond at a time over the transit. None if it never does.
    pub fn law_reached(&self) -> Option<f64> {
        let g = self.conductance();
        let pressure = |c: f64| crate::kit::bisect(0., 800., 40, |m| self.law_at(m) < c);
        let (h, mut c, mut t) = (0.001, self.law_at(VENOUS), 0.);
        while t < self.transit {
            c += g * (self.alveolar - pressure(c)) * h;
            t += h;
            if self.alveolar - pressure(c) < 1. {
                return Some(t / self.transit);
            }
        }
        None
    }
    /// Oxygen in a decilitre of blood at `p` by haemoglobin's own law with both its shapes,
    /// and the oxygen dissolved.
    pub fn law_at(&self, p: f64) -> f64 {
        self.grams * PER_GRAM * crate::bio::haemoglobin::mwc(p, self.hb.l, 0.01) + DISSOLVED * p
    }
    /// The pressure that holds `c` (the content's curve turned round).
    pub fn pressure_of(&self, c: f64) -> f64 {
        crate::kit::bisect(0., 800., 60, |m| self.content_at(m) < c)
    }
    pub fn pressure(&self) -> f64 {
        self.pressure_of(self.content)
    }
    fn fresh(&mut self) {
        self.along = 0.;
        self.content = self.content_at(VENOUS);
        self.path.clear();
        self.reached = None;
        self.path.push([0., VENOUS]);
    }
    /// How fast oxygen crosses, mL/dL a second a mmHg: the layer's measured flow, over its
    /// flow at the thinnest membrane.
    pub fn conductance(&self) -> f64 {
        if !self.crossing {
            return 0.;
        }
        let thin = 0.5 / 10.;
        UPTAKE * (self.membrane.flux() / self.membrane.crowd as f64) / thin
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // Viewer seconds to the blood's: the transit drawn out over six seconds.
        let real = dt * (self.transit / 6.);
        let g = self.conductance();
        let mut left = crate::bounded(real, crate::step!(0.001));
        while left.s() > 1e-12 {
            let h = left.at_most(0.001);
            left -= h;
            let p = self.pressure();
            self.content += g * (self.alveolar - p) * h.s();
            self.along += h.s() / self.transit;
            if self.reached.is_none() && self.alveolar - self.pressure() < 1. {
                self.reached = Some(self.along);
            }
            if self.along >= 1. {
                self.last = Some((self.pressure(), self.reached));
                self.left_with = Some(self.content);
                self.fresh();
            }
        }
        let p = self.pressure();
        // A run of no time keeps nothing more on the path.
        if real.s() > 1e-12 {
            self.path.push([self.along, p]);
        }
        // The haemoglobin beneath, at the plug's pressure; the layer beneath, walking on.
        let (l, c) = (self.hb.l, self.hb.c);
        self.hb.set(&[p.clamp(1., 120.), l, c]);
        self.hb.step(dt);
        self.membrane.step(dt);
    }
}

impl Model for Lung {
    fn set(&mut self, values: &[f64]) {
        let t;
        [self.transit, t, self.alveolar, self.grams] = crate::kit::read(values, LUNG_PARAMS);
        if t != self.thickness {
            self.thickness = t;
            let sites = (t * SITES).round();
            self.membrane.set(&[sites, 20.]);
            for _ in 0..(4. * sites * sites) as usize {
                self.membrane.tick();
            }
            for _ in 0..4000 {
                self.membrane.tick();
            }
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.carrying {
            self.carrying = on;
            self.fresh();
        }
        if index == 1 && on != self.crossing {
            self.crossing = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Observable::new("oxygen in the plug", self.pressure()).of::<MillimetreMercury>(),
            Observable::new("haemoglobin filled", self.saturation(self.pressure())).word("share"),
            Observable::new("oxygen carried", self.content).of::<MillilitrePerDecilitre>(),
        ];
        if let Some((end, reached)) = self.last {
            out.push(
                Observable::new("leaving the capillary", end)
                    .of::<MillimetreMercury>()
                    .against(self.alveolar),
            );
            if let Some(c) = self.left_with {
                out.push(
                    Observable::new("oxygen carried, leaving", c)
                        .of::<MillilitrePerDecilitre>()
                        .against(self.law_carried()),
                );
            }
            if let Some(r) = reached {
                let row = Observable::new("level with the air by", r).word("share of the way");
                out.push(match self.law_reached() {
                    Some(law) => row.against(law),
                    None => row,
                });
            }
        }
        out.push(
            Observable::new("crossing, from the layer", self.conductance())
                .of::<MillilitrePerDecilitreSecondMmHg>(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The air sac above, the membrane, the capillary below with its plug moving along.
        stage.rect([0.15, 0.08], [1.45, 0.42], 0.15, ink::COOL, 0.12, 0.2);
        stage.tag(
            [0.8, 0.12],
            format!("air sac, {} mmHg", crate::short(self.alveolar)),
            ink::COOL,
            Anchor::Middle,
        );
        let wall = (0.012 * self.thickness / 0.5) as f32;
        stage.rect(
            [0.15, 0.45],
            [1.45, 0.45 + wall],
            0.002,
            ink::GOLD,
            0.6,
            0.2,
        );
        let (y0, y1) = (0.5f32 + wall, 0.72f32 + wall);
        stage.rect([0.15, y0], [1.45, y1], 0.08, ink::HOT, 0.12, 0.);
        // Oxygen crossing, as many as the pressure difference.
        let p = self.pressure();
        let n = ((self.alveolar - p).max(0.) / 2.) as usize;
        let x = 0.15 + 1.3 * self.along as f32;
        for k in 0..n.min(40) {
            let f = ((k * 37 + (self.along * 900.) as usize) % 100) as f32 / 100.;
            stage.disc(
                [x - 0.05 + 0.1 * ((k * 13 % 10) as f32 / 10.), 0.3 + 0.2 * f],
                0.006,
                ink::COOL,
                0.9,
                0.5,
            );
        }
        // The plug: dark when unloaded, bright as haemoglobin fills.
        let s = self.saturation(p) as f32;
        let colour = ink::mix([0.45, 0.12, 0.25], ink::HOT, s);
        for k in 0..6 {
            stage.disc(
                [
                    x - 0.06 + 0.024 * k as f32,
                    (y0 + y1) / 2. + 0.03 * ((k % 2) as f32 - 0.5),
                ],
                0.022,
                colour,
                0.95,
                0.3 + s,
            );
        }
        stage.tag(
            [x, y1 + 0.06],
            format!("{p} mmHg", p = crate::short(p)),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag([0.15, 0.86], "in", ink::MUTED, Anchor::Start);
        stage.tag([1.45, 0.86], "out", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("along the capillary", 0., 1.).word("share of the way"),
            y: Axis::new("oxygen in the plug", 30., self.alveolar.max(100.) * 1.1)
                .of::<crate::units::MillimetreMercury>(),
            series: vec![
                Series::measured("this plug", Trace::Line, self.path.to_vec(), ink::HOT),
                Series::theory("the air sac's", Trace::Level, vec![[0., self.alveolar]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.45]), Some([0.8, 0.62])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("fick", &self.membrane), ("haemoglobin", &self.hb)]
    }
    /// An air sac and the capillary round it in three dimensions: oxygen in the sac as dense
    /// as its pressure, the walls as thick as the membrane, the plug of red cells as far
    /// along its transit as the model's and lit by its haemoglobin's share filled, and as
    /// many oxygen molecules crossing beside it as the 2D picture: one a 2 mmHg of the
    /// difference, at most 40. `D(0)` along, `D(1)` filled, `D(2)` the wall, `D(3)` the sac's
    /// oxygen over 120 mmHg, `D(4)` those crossing over 40.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "alveolus",
            View {
                at: [0., 0.5, 0.],
                distance: 3.9,
                yaw: 0.55,
                pitch: 0.55,
            },
        );
        let p = self.pressure();
        let filled = self.saturation(p);
        let crossing = ((self.alveolar - p).max(0.) / 2.).floor().min(40.);
        s.put(0, self.along as f32);
        s.put(1, filled as f32);
        s.put(2, (0.01 + 0.012 * self.thickness) as f32);
        s.put(3, (self.alveolar / 120.) as f32);
        s.put(4, (crossing / 40.) as f32);
        let a = (-2.6 + self.along * 5.2) as f32;
        let r = 1.0 + 0.11;
        let plug = [a.cos() * r, 0.75 + 0.18, a.sin() * r];
        s.label(
            plug,
            format!(
                "blood {p} mmHg, {}% filled",
                crate::short(filled * 100.),
                p = crate::short(p)
            ),
            ink::HOT,
        );
        s.label(
            [-0.4, 1.95, -0.3],
            format!("air sac {} mmHg", crate::short(self.alveolar)),
            ink::COOL,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!("membrane {} µm", crate::short(self.thickness)),
            ink::GOLD,
            Anchor::Start,
        );
        s.spots = vec![Some([-0.75, 0.75, -0.75]), Some(plug)];
        Some(s)
    }
    crate::inside!(membrane, hb);
}

pub const LUNG: Lens = Lens {
    scale: Some(-5),
    built_from: &["fick", "haemoglobin"],
    params: LUNG_PARAMS,
    switches: &[
        Switch::part("haemoglobin", "haemoglobin", &["oxygen carried, leaving"]),
        Switch::part(
            "oxygen crossing the membrane",
            "fick",
            &["leaving the capillary"],
        ),
    ],
    poke: Some("A fresh plug"),
    ..Lens::new(
        "lung",
        "Oxygen crosses into the blood",
        crate::Level::Biology,
        "3B",
        |seed| Box::new(Lung::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen of more frames a second than the membrane's ticks still ticks it as often.
    #[test]
    fn a_fast_screen_ticks_the_membrane_as_often_as_a_slow_one() {
        let mut l = Lung::new(3);
        let before = l.membrane.walk.walkers.steps;
        for _ in 0..300 {
            l.step(crate::dt!(1. / 300.));
        }
        let ticks = l.membrane.walk.walkers.steps - before;
        assert!((239..=241).contains(&ticks), "{ticks}");
    }

    #[test]
    fn the_plug_rides_and_fills_as_the_model_says() {
        let mut l = Lung::new(3);
        let mut lo = 1f32;
        let mut hi = 0f32;
        for _ in 0..60 {
            l.step(crate::dt!(0.05));
            let s = l.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(0), l.along as f32);
            assert_eq!(d(1), l.saturation(l.pressure()) as f32);
            (lo, hi) = (lo.min(d(1)), hi.max(d(1)));
        }
        // Along the transit the cells go from part filled to nearly full.
        assert!(hi > 0.9 && lo < hi, "{lo} {hi}");
    }

    fn through(l: &mut Lung) -> (f64, Option<f64>) {
        l.fresh();
        l.last = None;
        while l.last.is_none() {
            l.advance(crate::dt!(0.05));
        }
        l.last.unwrap_or((0., None))
    }

    #[test]
    fn blood_comes_level_with_the_air_early_unless_the_membrane_is_thick_and_time_short() {
        let mut l = Lung::new(2);
        let (end, reached) = through(&mut l);
        assert!((end - l.alveolar).abs() < 1., "{end}");
        assert!(reached.is_some_and(|r| r < 0.6), "{reached:?}");
        assert!((l.content_at(100.) - 20.).abs() < 1.);
        // A thick membrane and a short transit: the blood leaves short of the air.
        l.set(&[0.25, 2.5, 100.]);
        let (end, _) = through(&mut l);
        assert!(end < 90., "{end}");
        // The layer's flow falls with its thickness, as Fick's law has it.
        assert!(l.conductance() < 0.35 * UPTAKE, "{}", l.conductance());
        // Without haemoglobin a decilitre carries a third of a millilitre.
        let mut plain = Lung::new(2);
        plain.switch(0, false);
        through(&mut plain);
        assert!(plain.content_at(100.) < 0.31);
        // The blood leaves holding what the law gives at the air's pressure; without
        // haemoglobin a sixtieth of it, and with nothing crossing, the veins' pressure.
        let mut l = Lung::new(2);
        through(&mut l);
        let law = l.law_carried();
        assert!((l.left_with.unwrap_or(0.) / law - 1.).abs() < 0.01, "{law}");
        through(&mut plain);
        assert!(plain.left_with.unwrap_or(1e3) < law / 50.);
        let mut shut = Lung::new(2);
        shut.switch(1, false);
        let (end, _) = through(&mut shut);
        assert!((end - VENOUS).abs() < 0.5, "{end}");
    }
}
