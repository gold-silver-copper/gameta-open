use crate::Switch;
use crate::math::TwoState;
use crate::phys::R;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Proteins folding and coming undone: each hops between two states, and warmth tips the
/// balance all at once near one temperature.
#[derive(Clone)]
pub struct Folding {
    /// The chains: folded (on) or undone.
    pub chains: TwoState,
    pub kelvin: f64,
    pub melt: f64,
    pub heat: f64,
    pub held: bool,
    /// Whether the chains hop between the two states at all; without it they stay as made.
    pub hops: bool,
    pub mean: f64,
    pub since: f64,
    pub tried: Vec<[f64; 2]>,
}

pub const FOLD_PARAMS: &[Param] = &[
    Param::new("temperature", 290., 370., 325.).of::<Kelvin>(),
    Param::new("half undone at", 310., 360., 330.).of::<Kelvin>(),
    Param::new("heat to undo it", 100., 400., 250.).of::<KilojoulePerMole>(),
];
pub const CHAINS: u64 = 600;

impl Folding {
    pub fn new(seed: u64) -> Self {
        let mut chains = TwoState::new(seed);
        chains.n = CHAINS;
        chains.held = true;
        chains.e.refill(&[0, CHAINS]);
        let mut f = Self {
            chains,
            kelvin: 325.,
            melt: 330.,
            heat: 250.,
            held: true,
            hops: true,
            mean: 0.,
            since: 0.,
            tried: Vec::new(),
        };
        f.tune();
        f
    }
    /// Undone over folded, at balance: e^(ΔH/R (1/Tm − 1/T)).
    pub fn undone_over_folded(&self, kelvin: f64) -> f64 {
        let heat = if self.held { self.heat } else { 0. };
        (heat / R * (1. / self.melt - 1. / kelvin)).exp()
    }
    /// The law: the share folded.
    pub fn law_at(&self, kelvin: f64) -> f64 {
        1. / (1. + self.undone_over_folded(kelvin))
    }
    /// The share folded: averaged once it has settled, the count itself before.
    pub fn folded(&self) -> f64 {
        if self.since > 4. {
            self.mean
        } else {
            self.chains.share_on()
        }
    }
    pub fn tune(&mut self) {
        let k = self.undone_over_folded(self.kelvin);
        self.chains.e.set_rate(0, 2. / (1. + k));
        self.chains.e.set_rate(1, 2. * k / (1. + k));
        (self.mean, self.since) = (0., 0.);
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.05));
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            if self.hops {
                self.chains.e.advance(h, 100_000);
            }
            self.since += h.s();
            if self.since > 3. {
                let k = h.s() / (self.since - 3.).max(h.s());
                self.mean += (self.chains.share_on() - self.mean) * k;
            }
        }
        if self.since > 8. {
            let t = self.kelvin;
            crate::kit::keep(&mut self.tried, [t, self.mean], 1.5);
        }
    }
}

impl Model for Folding {
    fn set(&mut self, values: &[f64]) {
        let v @ [_, melt, heat] = crate::kit::read(values, FOLD_PARAMS);
        if v != [self.kelvin, self.melt, self.heat] {
            if (melt, heat) != (self.melt, self.heat) {
                self.tried.clear();
            }
            [self.kelvin, self.melt, self.heat] = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.held {
            self.held = on;
            self.tried.clear();
            self.tune();
        }
        if index == 1 && on != self.hops {
            self.hops = on;
            self.tried.clear();
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let heat = self.heat;
        let law = 1. / (1. + (heat / R * (1. / self.melt - 1. / self.kelvin)).exp());
        let looks = ((self.since - 3.).max(0.5) * 2.).max(1.);
        let share = if self.since > 4. {
            self.mean
        } else {
            self.chains.share_on()
        };
        vec![
            // The chains fold and undo at k_f + k_u = 2 a second: from 3 s (six of those
            // times) their share is averaged, and read once a second of it is in.
            Observable::new("folded", share)
                .word("share")
                .against(law)
                .spread((law * (1. - law) / CHAINS as f64 / looks).sqrt().max(1e-4))
                .waiting_if(self.since <= 4.),
            Observable::new(
                "undone over folded, at balance",
                self.undone_over_folded(self.kelvin),
            ),
            Observable::new("chains", CHAINS as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Sixty of the chains: folded into a knot, or undone into a loose line.
        let folded = (self.chains.share_on() * 60.).round() as usize;
        for i in 0..60usize {
            let (c, r) = (i % 12, i / 12);
            let at = [
                0.2 + 1.2 * (c as f32 + 0.5) / 12.,
                0.2 + 0.66 * (r as f32 + 0.5) / 5.,
            ];
            let knot = (i * 37 + 11) % 60 < folded;
            if knot {
                for j in 0..7 {
                    let a = j as f32 * 0.9;
                    stage.disc(
                        [at[0] + 0.018 * a.cos(), at[1] + 0.018 * a.sin()],
                        0.011,
                        ink::WARM,
                        0.95,
                        0.4,
                    );
                }
            } else {
                let pts: Vec<[f32; 2]> = (0..7)
                    .map(|j| {
                        let f = j as f32 / 6. - 0.5;
                        [
                            at[0] + 0.085 * f,
                            at[1] + 0.02 * ((j + i) as f32 * 2.1).sin(),
                        ]
                    })
                    .collect();
                stage.path(&pts, 0.003, ink::COOL, 0.9, 0.2);
            }
        }
        stage.tag(
            [0.2, 0.1],
            format!(
                "{} K: knots are folded, loose lines undone",
                crate::short(self.kelvin)
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let mut pts = self.tried.clone();
        if self.since > 4. {
            pts.push([self.kelvin, self.mean]);
        }
        let heat = self.heat;
        let melt = self.melt;
        Plot {
            x: Axis::new("temperature", 290., 370.).of::<crate::units::Kelvin>(),
            y: Axis::new("folded", 0., 1.05).word("share"),
            series: vec![
                Series::measured("counted", Trace::Dots, pts, ink::WARM),
                Series::law("the law", 290., 370., 120, move |t| {
                    1. / (1. + (heat / R * (1. / melt - 1. / t)).exp())
                }),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("two-state", &self.chains)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.solid_state(false);
        s.spots = vec![Some([0., 0.1, 0.])];
        Some(s)
    }
}

/// Where the chains scene reads each chain's state.
pub const CHAIN_SLOTS: usize = 16;

impl Folding {
    /// Every chain in three dimensions, on a floor: folded (three helices packed, or an
    /// enzyme's fold when `enzymes`) or undone (a loose strand), as many of each as the model
    /// counts now; a thermometer at the model's temperature. `D(0)` chains, `D(1)` 1 for
    /// enzymes, `D(2)` the thermometer's column (290 K to 370 K), `D(CHAIN_SLOTS + k)` chain
    /// k: 1 folded, 0 undone.
    pub fn solid_state(&self, enzymes: bool) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "chains",
            View {
                at: [0.5, 0.1, 0.4],
                distance: 5.2,
                yaw: 0.3,
                pitch: 0.62,
            },
        );
        let n = self.chains.n as usize;
        let folded = self.chains.e.count(1) as usize;
        s.put(0, n as f32);
        s.put(1, if enzymes { 1. } else { 0. });
        s.put(2, ((self.kelvin - 290.) / 80.) as f32);
        s.put_scattered(CHAIN_SLOTS, n, &[(1., folded)]);
        let top = 0.12 + 1.0 * ((self.kelvin - 290.) / 80.).clamp(0., 1.) as f32;
        s.label(
            [2.34 + 0.2, top, -2.93],
            format!("{} K", crate::short(self.kelvin)),
            ink::HOT,
        );
        // The inks of the scene's folded and undone chains.
        let inks = if enzymes {
            (ink::WARM, ink::COOL)
        } else {
            (ink::COOL, ink::PINK)
        };
        s.key(&[
            (format!("{folded} folded"), inks.0),
            (format!("{} undone", n - folded), inks.1),
        ]);
        s
    }
}

pub const FOLDING: Lens = Lens {
    scale: Some(-9),
    built_from: &["two-state"],
    params: FOLD_PARAMS,
    switches: &[
        Switch::term("the heat that holds it folded", &["folded"]),
        Switch::part("chains hopping between the two", "two-state", &["folded"]),
    ],
    ..Lens::new(
        "folding",
        "A protein folds and comes undone",
        Level::Biology,
        "1A",
        |seed| Box::new(Folding::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_scene_folds_as_many_chains_as_the_model_counts() {
        let mut f = Folding::new(2);
        for t in [310., 330., 350.] {
            f.set(&[t, 330., 250.]);
            for _ in 0..10 {
                f.step(crate::dt!(0.1));
                let s = f.solid_state(false);
                let k = s.data.get(CHAIN_SLOTS..).unwrap_or(&[]);
                assert_eq!(k.len() as u64, f.chains.n);
                let folded = k.iter().filter(|v| **v == 1.).count() as u64;
                assert_eq!(folded, f.chains.e.count(1));
                assert_eq!(s.data.get(2).copied(), Some(((t - 290.) / 80.) as f32));
            }
        }
    }
    #[test]
    fn a_protein_is_half_folded_at_its_melting_point_and_tips_over_near_it() {
        let folded = |kelvin: f64| {
            let mut f = Folding::new(7);
            f.set(&[kelvin, 330., 250.]);
            f.advance(crate::dt!(40.));
            (f.mean, f.law_at(kelvin))
        };
        let (half, law_half) = folded(330.);
        assert!(
            (law_half - 0.5).abs() < 1e-9 && (half - 0.5).abs() < 0.03,
            "{half}"
        );
        let (cool, law_cool) = folded(315.);
        let (warm, law_warm) = folded(345.);
        assert!((cool - law_cool).abs() < 0.03 && law_cool > 0.95, "{cool}");
        assert!((warm - law_warm).abs() < 0.03 && law_warm < 0.05, "{warm}");
    }
}
