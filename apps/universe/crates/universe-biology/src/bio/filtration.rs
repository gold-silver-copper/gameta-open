//! Biology, statistics and society beyond the first set: the kidney's filter, a synapse
//! letting go by chance, a strand copied cycle after cycle, hunters and hunted, a trait
//! carried on the X, scores falling back toward the mean, chance exchanges making rich and poor.

use crate::Switch;
use crate::phys::Pipe;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

/// The kidney's filter: blood pressure pushes plasma out of the capillary, the capsule's
/// pressure and the pull of the blood's proteins hold it back; what is left over drives
/// plasma through the filter's pores.
#[derive(Clone)]
pub struct Filtration {
    /// A pore of the filter, run as the pipe beneath under the pressure left over.
    pub pore: Pipe,
    pub blood: f64,
    pub capsule: f64,
    pub proteins: f64,
    pub radius: f64,
    pub oncotic: bool,
    /// mL/min, last measured from the pore's flow.
    pub filtrate: f64,
    pub drops: f64,
}

pub const FILT_PARAMS: &[Param] = &[
    Param::new("blood pressure in the glomerulus", 30., 80., 55.).of::<MillimetreMercury>(),
    Param::new("pressure in the capsule", 5., 40., 15.).of::<MillimetreMercury>(),
    Param::new("blood's colloid osmotic pressure", 10., 45., 30.).of::<MillimetreMercury>(),
    Param::new("pores' radius", 0.6, 1.4, 1.).word("mm (model)"),
];
/// The model pore's pressure a mm Hg left over, Pa; its liquid's stickiness, mPa s; the
/// filtrate a model pore of radius 1 mm stands for under 1 mm Hg, mL/min.
pub const PORE_PA: f64 = 8.;
pub const PORE_ETA: f64 = 4.;
pub const FILTER: f64 = 12.5;

impl Filtration {
    pub fn new() -> Self {
        let mut f = Self {
            pore: Pipe::new(),
            blood: 55.,
            capsule: 15.,
            proteins: 30.,
            radius: 1.,
            oncotic: true,
            filtrate: 0.,
            drops: 0.,
        };
        f.tune();
        f.pore
            .advance(crate::Dt::new(f.pore.settle() * 6.).unwrap_or_default());
        f.measure();
        f
    }
    /// The pressure left over, mm Hg: out of the capillary less what holds it back.
    pub fn net(&self) -> f64 {
        let pull = if self.oncotic { self.proteins } else { 0. };
        self.blood - self.capsule - pull
    }
    pub fn tune(&mut self) {
        // The pipe beneath takes 10 to 200 Pa: a net pressure outside that is held at its edge.
        let dp = (self.net() * PORE_PA).clamp(10., 200.);
        self.pore.set(&[self.radius, dp, PORE_ETA]);
    }
    /// Poiseuille's flow through the model pore at radius 1 mm under 1 mm Hg, m³/s.
    pub fn reference() -> f64 {
        PI * 1e-12 * PORE_PA / (8. * PORE_ETA * 1e-3)
    }
    pub fn measure(&mut self) {
        if self.net() * PORE_PA < 10. {
            // Too little left over to push anything through (or pulled the other way).
            self.filtrate = 0.;
        } else if let Some(q) = self.pore.steady_flow() {
            let driven = (self.net() * PORE_PA).clamp(10., 200.) / PORE_PA;
            // The pipe's flow at the pressure it was run at, brought to the net pressure.
            self.filtrate = FILTER * q / Self::reference() * self.net() / driven;
        }
    }
    /// The law (Starling, then Poiseuille): the filtrate is the filter's ease times the
    /// pressure left over, and the ease goes as the pores' radius to the fourth, mL/min.
    /// The law at `blood`'s pressure in the glomerulus.
    pub fn law(&self, blood: f64) -> f64 {
        let net = blood - self.capsule - self.proteins;
        (FILTER * self.radius.powi(4) * net).max(0.)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.pore.step(dt * 4.);
        self.measure();
        self.drops += dt.s() * self.filtrate / 25.;
    }
}

impl Default for Filtration {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Filtration {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, FILT_PARAMS);
        if v != [self.blood, self.capsule, self.proteins, self.radius] {
            [self.blood, self.capsule, self.proteins, self.radius] = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.oncotic {
            self.oncotic = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("filtrate", self.filtrate)
                .of::<MillilitrePerMinute>()
                .against(self.law(self.blood)),
            Observable::new("pressure left over", self.net()).of::<MillimetreMercury>(),
            Observable::new("a day's filtrate", self.filtrate * 1.44).of::<Litre>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The capillary's loops inside the capsule's cup; three arrows to one scale: out of
        // the blood, and the two that hold back; drops leaving as fast as the filtrate.
        let c = [0.62f32, 0.5f32];
        stage.ring(c, 0.33, 0.006, ink::WARM, 0.9, 0.3);
        stage.rect(
            [c[0] + 0.3, c[1] - 0.05],
            [1.5, c[1] + 0.05],
            0.03,
            ink::WARM,
            0.25,
            0.,
        );
        for i in 0..6 {
            let a = TAU as f32 * i as f32 / 6.;
            stage.ring(
                [c[0] + 0.1 * a.cos(), c[1] + 0.1 * a.sin()],
                0.085,
                0.012,
                ink::HOT,
                0.9,
                0.4,
            );
        }
        stage.line([0.05, 0.42], [c[0] - 0.12, 0.47], 0.012, ink::HOT, 0.9, 0.3);
        stage.line([0.05, 0.6], [c[0] - 0.12, 0.54], 0.008, ink::HOT, 0.7, 0.2);
        let k = 0.0045f32;
        let from = [c[0] + 0.2, c[1] - 0.2];
        stage.arrow(
            from,
            [from[0] + self.blood as f32 * k, from[1]],
            0.004,
            ink::HOT,
            1.,
            0.4,
        );
        let back = [c[0] + 0.2 + self.blood as f32 * k, c[1] - 0.14];
        stage.arrow(
            back,
            [back[0] - self.capsule as f32 * k, back[1]],
            0.004,
            ink::COOL,
            1.,
            0.4,
        );
        if self.oncotic {
            let again = [back[0] - self.capsule as f32 * k, c[1] - 0.08];
            stage.arrow(
                again,
                [again[0] - self.proteins as f32 * k, again[1]],
                0.004,
                ink::GOLD,
                1.,
                0.4,
            );
        }
        let n = 7;
        for i in 0..n {
            let f = ((self.drops as f32 + i as f32) / n as f32).rem_euclid(1.);
            if self.filtrate > 0. {
                stage.disc(
                    [c[0] + 0.34 + 0.5 * f, c[1]],
                    0.012,
                    ink::GOLD,
                    0.9 - 0.5 * f,
                    0.5,
                );
            }
        }
        stage.tag(
            [0.75, 0.12],
            "out of the blood (red); held back by the capsule (blue) and the proteins (gold)",
            ink::MUTED,
            Anchor::Middle,
        );
        stage.tag(
            [1.3, 0.62],
            format!("{} mL/min", crate::short(self.filtrate)),
            ink::INK,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("blood pressure in the glomerulus", 30., 80.)
                .of::<crate::units::MillimetreMercury>(),
            y: Axis::new("filtrate", 0., 320.).of::<crate::units::MillilitrePerMinute>(),
            series: vec![
                Series::measured(
                    "from the pore",
                    Trace::Dots,
                    vec![[self.blood, self.filtrate]],
                    ink::GOLD,
                ),
                Series::law("the law", 30., 80., 60, |p| self.law(p)),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.95, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pipe-flow", &self.pore)]
    }
    /// The glomerulus in its capsule in three dimensions, with the three pressures as arrows
    /// to one scale on a loop and the filtrate in the tubule as dense as the rate, moved on
    /// as it is filtered. `D(0)`, `D(1)`, `D(2)` the blood's, the capsule's and the proteins'
    /// pressure over [`ARROW_FULL`] (the proteins' 0 when taken away), `D(3)` the filtrate
    /// over [`TUBULE_FULL`], `D(4)` the drops filtered so far.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "corpuscle",
            View {
                at: [0.85, 0.4, 0.],
                distance: 5.0,
                yaw: 0.35,
                pitch: 0.3,
            },
        );
        let pull = if self.oncotic { self.proteins } else { 0. };
        s.put(0, (self.blood / ARROW_FULL) as f32);
        s.put(1, (self.capsule / ARROW_FULL) as f32);
        s.put(2, (pull / ARROW_FULL) as f32);
        s.put(3, (self.filtrate / TUBULE_FULL).clamp(0., 1.) as f32);
        s.put(4, self.drops as f32);
        // The arrows' tips on the wall beside the capsule.
        let wall = [1.55f32, 1.05, 0.25];
        let top = |x: f32, len: f64| [wall[0] + x, wall[1] + len as f32 * 0.9 + 0.22, wall[2]];
        s.label(
            top(-0.25, self.blood / ARROW_FULL),
            format!("blood {} mm Hg", crate::short(self.blood)),
            ink::HOT,
        );
        s.label(
            top(0.05, self.capsule / ARROW_FULL),
            format!("capsule {} mm Hg", crate::short(self.capsule)),
            ink::COOL,
        );
        s.label(
            top(0.3, pull / ARROW_FULL),
            format!("proteins {pull} mm Hg", pull = crate::short(pull)),
            ink::GOLD,
        );
        s.label(
            [2.4, -0.15, 0.3],
            format!("filtrate {} mL/min", crate::short(self.filtrate)),
            ink::COOL,
        );
        s.spots = vec![Some([1.55, 1.05, 0.25])];
        Some(s)
    }
    crate::inside!(pore);
}

/// The pressure an arrow of length one stands for, mm Hg; the filtration rate that fills
/// every place of the tubule, mL/min.
pub const ARROW_FULL: f64 = 80.;
pub const TUBULE_FULL: f64 = 250.;

pub const FILTRATION: Lens = Lens {
    scale: Some(-4),
    built_from: &["pipe-flow"],
    formula: Some("starling"),
    params: FILT_PARAMS,
    switches: &[Switch::term("the blood's proteins", &["filtrate"])],
    inside: &[crate::Inside::new("pipe-flow", 0, &["filtrate"])],
    ..Lens::new(
        "filtration",
        "The kidney filters the blood",
        Level::Biology,
        "3B",
        |_| Box::new(Filtration::new()),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_are_the_three_pressures_and_the_tubule_the_rate() {
        let mut f = Filtration::new();
        for (blood, oncotic) in [(55., true), (70., true), (55., false)] {
            f.set(&[blood, 15., 30., 1.]);
            f.switch(0, oncotic);
            f.step(crate::dt!(0.1));
            let s = f.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            assert!((d(0) * ARROW_FULL - blood).abs() < 1e-3);
            assert!((d(1) * ARROW_FULL - 15.).abs() < 1e-3);
            assert!((d(2) * ARROW_FULL - if oncotic { 30. } else { 0. }).abs() < 1e-3);
            assert!((d(3) - (f.filtrate / TUBULE_FULL).clamp(0., 1.)).abs() < 1e-6);
            // The arrows add up to what drives the filtrate.
            assert!(((d(0) - d(1) - d(2)) * ARROW_FULL - f.net()).abs() < 1e-3);
        }
    }

    #[test]
    fn the_filter_passes_125_ml_a_minute_at_the_printed_pressures() {
        let mut f = Filtration::new();
        assert!((f.net() - 10.).abs() < 1e-9 && (f.law(f.blood) - 125.).abs() < 1e-9);
        assert!(
            (f.filtrate / f.law(f.blood) - 1.).abs() < 0.03,
            "{}",
            f.filtrate
        );
        // Wider pores pass far more; more protein, or less blood pressure, none.
        f.set(&[55., 15., 30., 1.2]);
        for _ in 0..400 {
            f.advance(crate::dt!(0.05));
        }
        assert!(
            (f.filtrate / f.law(f.blood) - 1.).abs() < 0.04 && f.law(f.blood) > 250.,
            "{}",
            f.filtrate
        );
        f.set(&[40., 15., 30., 1.]);
        f.advance(crate::dt!(0.05));
        assert!(f.filtrate == 0. && f.law(f.blood) == 0.);
        // Without the proteins' pull far more is left over.
        let mut bare = Filtration::new();
        bare.switch(0, false);
        for _ in 0..400 {
            bare.advance(crate::dt!(0.05));
        }
        assert!(
            bare.filtrate > 3. * bare.law(bare.blood),
            "{}",
            bare.filtrate
        );
    }
}
