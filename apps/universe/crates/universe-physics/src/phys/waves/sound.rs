//! Sound spreading from a source: little packets of its energy leave at random times (the
//! steady chance of Poisson's) in random directions; three ears at one, two and three times
//! a distance count those that reach them. Their intensities fall as the inverse square, six
//! decibels a doubling; kept to a plane, the sound spreads in a circle and falls as 1/r.

use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::Counts;
use crate::math::calculus::volume_of;
use crate::math::functions::ln;
use crate::math::linear::dot_of;
use crate::math::number::square_root_of;
use crate::math::trigonometry::{cos, sin};
use crate::phys::law;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage,
    Trace, ink,
};
use std::f64::consts::PI;

#[derive(Clone)]
pub struct Sound {
    /// The nearest ear's counter, fed the packets that reach it.
    pub ear: Counts,
    pub near: Q<Metre>,
    pub power: Q<Milliwatt>,
    pub spreading: bool,
    /// Each packet's direction drawn by chance (off: the directions laid evenly round, one
    /// second's packets covering the sphere once).
    pub chance: bool,
    pub sent: u64,
    /// Packets that reached each ear, and the seconds counted.
    hits: [f64; 3],
    pub seconds: Q<Second>,
    /// Recent packets: direction and age, s, for the picture.
    flying: Vec<([f64; 3], f64)>,
    /// The packets owed to the next step.
    owed: Q<count::Events>,
    dice: Dice,
}

/// The sliders, each in its unit.
const NEAREST: Slider<Metre> = Slider::new(0, Range::new("nearest ear", 2., 6., 3.));
const POWER: Slider<Milliwatt> =
    Slider::new(1, Range::new("the source's power", 0.1, 10., 1.).log());

const SOUND_PARAMS: &[Param] = &[NEAREST.param, POWER.param];

/// The intensity at `r` from a source of power `p` spreading over a sphere: P / (4π r²).
pub fn inverse_square(p: Q<Milliwatt>, r: Q<Metre>) -> Q<WattPerSquareMetre> {
    (p / (r * r) / (4. * PI)).to()
}
/// Packets a second, the ears' radius (m), the hearing threshold (W/m²).
const PACKETS: f64 = 100_000.;
const EAR: f64 = 0.25;
const I0: f64 = 1e-12;
const PACKET_RATE: Q<PerSecond> = Q::new(PACKETS);
const EAR_RADIUS: Q<Metre> = Q::new(EAR);
/// Counted for longer than this, the levels are read.
const COUNTED: Q<Second> = Q::new(1.);
/// Each ear's direction in the plane, and its distance in nearest-ear lengths.
const EARS: [(f64, f64); 3] = [(0., 1.), (2.2, 2.), (4.2, 3.)];

/// A uniform number in [0, 1) from the dice, stirred by splitmix64's finaliser: the dice's
/// plain xorshift draws, taken two at a time for a direction, fall into a tiny cone (an ear)
/// in runs, and the counts come out wider than chance; stirred, they do not.
fn stirred(dice: &mut Dice) -> f64 {
    let mut x = (dice.unit() * (1u64 << 53) as f64) as u64;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// A direction evenly over the sphere from stirred draws.
fn stirred_direction(dice: &mut Dice) -> [f64; 3] {
    let z = 2. * stirred(dice) - 1.;
    let a = std::f64::consts::TAU * stirred(dice);
    on_sphere(z, a)
}

/// The direction at the height `z` and the turn `a` round: its reach across √(1 − z²) (the
/// root's own), turned by the cosine and the sine (their own laws).
fn on_sphere(z: f64, a: f64) -> [f64; 3] {
    let r = square_root_of((1. - z * z).max(0.));
    [r * cos(a), r * sin(a), z]
}

impl Sound {
    pub fn new(seed: u64) -> Self {
        Self {
            ear: Counts::new(seed ^ 3, crate::rate!(1.), crate::step!(1.), false),
            near: NEAREST.start(),
            power: POWER.start(),
            spreading: true,
            chance: true,
            sent: 0,
            hits: [0.; 3],
            seconds: Q::new(0.),
            flying: Vec::new(),
            owed: Q::new(0.),
            dice: Dice::new(seed),
        }
    }
    fn clear(&mut self) {
        self.owed = Q::new(0.);
        self.hits = [0.; 3];
        self.seconds = Q::new(0.);
        self.sent = 0;
        self.ear.clear();
    }
    /// The intensity an ear measures, W/m²: packets a second, each the power's share of
    /// energy, over the ear's area.
    pub fn measured(&self, i: usize) -> f64 {
        self.intensity(i).value()
    }
    /// The same, as a quantity.
    pub fn intensity(&self, i: usize) -> Q<WattPerSquareMetre> {
        let hits = Q::<count::Events>::from_si(self.hits.get(i).copied().unwrap_or(0.));
        let rate = hits / self.seconds.max(Q::new(1e-9));
        let area = EAR_RADIUS * EAR_RADIUS * PI;
        (rate * self.power / PACKET_RATE / area).to()
    }
    /// The level of an intensity in W/m².
    pub fn level(i: f64) -> f64 {
        Self::level_q(Q::from_si(i)).value()
    }
    /// How far ear `i` is.
    fn ear_at(&self, i: usize) -> Q<Metre> {
        self.near * EARS.get(i).map_or(1., |e| e.1)
    }
    /// The sound level of an intensity, by the pinned law.
    pub fn level_q(i: Q<WattPerSquareMetre>) -> Q<Decibel> {
        law::decibel(i.max(Q::new(1e-30)), Q::new(I0))
    }
    pub fn advance(&mut self, seconds: crate::Dt) {
        // The kernel's number, in seconds (SI by construction).
        self.owed = self.owed + (PACKET_RATE * Q::<Second>::from_si(seconds.s())).to();
        let mut n = 0usize;
        let ears: Vec<([f64; 2], f64)> = EARS
            .iter()
            .map(|(a, k)| ([cos(*a), sin(*a)], k * self.near.value()))
            .collect();
        let mut near_hits = 0usize;
        let one = Q::<count::Events>::new(1.);
        while self.owed >= one {
            self.owed = self.owed - one;
            n += 1;
            // Evenly: the golden angle round, and down the sphere by equal areas.
            let i = (self.sent % PACKETS as u64) as f64;
            self.sent += 1;
            let golden = i * PI * (3. - square_root_of(5.));
            let d = match (self.spreading, self.chance) {
                (true, true) => stirred_direction(&mut self.dice),
                (true, false) => on_sphere(1. - (2. * i + 1.) / PACKETS, golden),
                (false, chance) => {
                    let a = if chance {
                        std::f64::consts::TAU * stirred(&mut self.dice)
                    } else {
                        golden
                    };
                    [cos(a), sin(a), 0.]
                }
            };
            for (k, (u, r)) in ears.iter().enumerate() {
                // Along the ear's direction, and how far off it at the ear's distance.
                let along = d[0] * u[0] + d[1] * u[1];
                if along <= 0. {
                    continue;
                }
                let across = [d[0] - along * u[0], d[1] - along * u[1], d[2]];
                // How far off: the across part's length, √(a·a) (the dot product's and the
                // root's own).
                let off = square_root_of(dot_of(across, across)) / along * r;
                if off < EAR {
                    if let Some(h) = self.hits.get_mut(k) {
                        *h += 1.;
                    }
                    if k == 0 {
                        near_hits += 1;
                    }
                }
            }
            if n.is_multiple_of(400) {
                self.flying.push((d, 0.));
            }
        }
        // The nearest ear's expected count a second: the share of directions its disc covers.
        let r = self.near.value();
        self.ear.set_rate(crate::Rate::or_none(
            PACKETS * (1. - r / square_root_of(r * r + EAR * EAR)) / 2.,
        ));
        self.ear.feed(near_hits, seconds);
        // The kernel's number is in SI by construction.
        self.seconds = self.seconds + Q::from_si(seconds.s());
        for f in &mut self.flying {
            f.1 += seconds.s();
        }
        self.flying.retain(|f| f.1 < 0.06);
    }
}

impl Model for Sound {
    fn set(&mut self, values: &[f64]) {
        let (r, p) = (NEAREST.read(values), POWER.read(values));
        if (r, p) != (self.near, self.power) {
            (self.near, self.power) = (r, p);
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.spreading {
            self.spreading = on;
            self.clear();
        }
        if index == 1 && on != self.chance {
            self.chance = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        if self.seconds > Q::new(60.) {
            self.clear();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        for (i, name) in ["at the nearest ear", "at twice as far", "at three times"]
            .iter()
            .enumerate()
        {
            // The level measured, 10·ln(I/I₀)/ln 10 (the logarithm's own law), against the
            // pinned level of the inverse square once counted a while.
            let heard = (self.intensity(i).value() / I0).max(1e-30);
            // The law's number, in decibels (SI by construction).
            let row = Row::new(
                name,
                Q::<Decibel>::from_si(10. * ln(heard) / std::f64::consts::LN_10),
            );
            out.push(if self.seconds > COUNTED {
                row.against(Self::level_q(inverse_square(self.power, self.ear_at(i))))
                    .row()
            } else {
                row.row()
            });
        }
        // The sphere through the nearest ear, its area by slices across it, each band 2π·r a
        // metre of its height (the slices' own law).
        let r = self.ear_at(0).value();
        let sphere = volume_of(|_| 2. * PI * r, -r, r, 64);
        out.push(
            Row::new(
                "the nearest ear's sphere, by its slices",
                // The law's area, m² (SI by construction).
                Q::<SquareMetre>::from_si(sphere),
            )
            .row(),
        );
        if self.seconds > COUNTED {
            // The intensity the nearest ear measures, against the inverse square.
            out.push(
                Row::new("intensity at the nearest ear", self.intensity(0))
                    .against(inverse_square(self.power, self.ear_at(0)))
                    .row(),
            );
            // The intensity there times the sphere's area: the power through it, against the
            // source's.
            out.push(
                Row::new(
                    "power through the nearest ear's sphere, by its slices",
                    // The law's area, m², times W/m² (SI by construction), in milliwatts.
                    Q::<Watt>::from_si(self.intensity(0).value() * sphere).to::<Milliwatt>(),
                )
                .against(self.power)
                .row(),
            );
        }
        let n = self.ear.windows();
        if n >= 2 {
            // Packets sent by chance arrive by Poisson's law: the count's variance is its mean,
            // the packets a window the share of directions the ear's disc covers is sent (a
            // sample variance over n windows wanders by √((m + 2m²) / n)).
            let r = self.near.value();
            let m =
                PACKETS * (1. - r / square_root_of(r * r + EAR * EAR)) / 2. * self.ear.window().s();
            out.push(
                Row::new(
                    "variance of the nearest ear's count a second",
                    // The kernel's number, in a pure number (SI by construction).
                    Q::<Pure>::from_si(self.ear.variance()),
                )
                .against(Q::from_si(m))
                // The kernel's number is in SI by construction.
                .spread(Q::from_si(((m + 2. * m * m) / n as f64).sqrt().max(1e-9)))
                .row(),
            );
        }
        out.push(
            Count::new(
                "packets heard by the nearest",
                self.hits.first().copied().unwrap_or(0.) as u64,
                "packets",
            )
            .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let c = [0.8f32, 0.5f32];
        let k = 0.38 / (3. * self.near.value()) as f32;
        // The spheres the sound has spread over by each ear's distance (as far round as the
        // ear is out), faint; the packets of sound flying out the way the model sent them,
        // each a short streak; the loudspeaker in the middle.
        for (_, m) in EARS {
            let r = (m * self.near.value()) as f32 * k;
            stage.ring(c, r, kit::pen::FINE, ink::COOL, 0.25, 0.);
            stage.disc(c, r, ink::COOL, 0.035, 0.);
        }
        for (d, age) in &self.flying {
            let r = (*age / 0.06) as f32 * 0.45;
            let tail = (r - 0.03).max(0.);
            stage.line(
                [c[0] + d[0] as f32 * tail, c[1] - d[1] as f32 * tail],
                [c[0] + d[0] as f32 * r, c[1] - d[1] as f32 * r],
                kit::pen::FINE,
                ink::GOLD,
                0.85,
                0.5,
            );
        }
        kit::block(
            stage,
            [c[0] - 0.03, c[1] - 0.03],
            [c[0] + 0.03, c[1] + 0.03],
            ink::DIM,
            0.,
        );
        stage.ring(c, 0.022, kit::pen::LINE, ink::MUTED, 1., 0.);
        stage.disc(c, 0.008, ink::HOT, 1., 0.8);
        for (i, (a, m)) in EARS.iter().enumerate() {
            let r = (m * self.near.value()) as f32 * k;
            let at = [c[0] + a.cos() as f32 * r, c[1] - a.sin() as f32 * r];
            // The ear, as wide as it is, facing the loudspeaker.
            kit::ball(stage, at, (EAR as f32 * k).max(0.012), ink::GREEN, 0.3);
            stage.tag(
                [at[0], at[1] - 0.04],
                format!("{} m", crate::short(m * self.near.value())),
                ink::DIM,
                Anchor::Middle,
            );
            if self.seconds > COUNTED {
                stage.tag(
                    [at[0], at[1] + 0.05],
                    format!("{} dB", crate::short(Self::level(self.measured(i)))),
                    ink::INK,
                    Anchor::Middle,
                );
            }
        }
        kit::note(
            stage,
            if self.spreading {
                "spreading every way"
            } else {
                "kept to a plane"
            },
        );
    }
    fn plot(&self) -> Plot {
        let pts: Vec<(Q<Metre>, Q<Decibel>)> = if self.seconds > COUNTED {
            (0..3)
                .map(|i| (self.ear_at(i), Self::level_q(self.intensity(i))))
                .collect()
        } else {
            Vec::new()
        };
        let p = self.power;
        let top = Self::level_q(inverse_square(p, Q::new(1.5))).value() + 6.;
        Graph::<Metre, Decibel>::new(
            Axis::new("distance", 0., 19.),
            Axis::new("level", top - 40., top),
        )
        .measured("ears", Trace::Dots, pts, ink::GREEN)
        .law(|r| Self::level_q(inverse_square(p, r.max(Q::new(0.5)))))
        .done()
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("poisson", &self.ear)]
    }
    crate::inside!(ear);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// Where the packets start in the scene `spreading`'s data; three floats each.
pub const SPREAD_AT: usize = 20;

impl Sound {
    /// Scene units a metre: the farthest ear's sphere 2 across.
    fn world(&self) -> f64 {
        2. / (3. * self.near.value())
    }
    /// The loudspeaker in three dimensions: the spheres the sound has spread over by each
    /// ear's distance, each ear on its sphere facing the loudspeaker, as wide as it is, with
    /// its measured level; the packets in flight each where its direction and age put it (the
    /// model's directions, every way or kept to a plane). The model's plane is the floor's.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let w = self.world();
        let mut s = Solid::new(
            "spreading",
            View {
                at: [0., 0., 0.],
                distance: 6.4,
                yaw: 0.5,
                pitch: 0.22,
            },
        );
        let n = self.flying.len().min(60);
        s.put(0, n as f32);
        for (i, (_, m)) in EARS.iter().enumerate() {
            s.put(2 + i, (m * self.near.value() * w) as f32);
        }
        s.put(5, (EAR * w) as f32);
        let mut ears = Vec::new();
        for (i, (a, m)) in EARS.iter().enumerate() {
            let r = m * self.near.value() * w;
            let at = [(a.cos() * r) as f32, 0., (a.sin() * r) as f32];
            for (j, v) in at.into_iter().enumerate() {
                s.put(8 + 3 * i + j, v);
            }
            ears.push(at);
            let text = if self.seconds > COUNTED {
                format!(
                    "{} m: {} dB",
                    crate::short(m * self.near.value()),
                    crate::short(Self::level(self.measured(i)))
                )
            } else {
                format!("{} m", crate::short(m * self.near.value()))
            };
            s.label([at[0], at[1] + 0.25, at[2]], text, ink::GREEN);
        }
        for (k, (d, age)) in self.flying.iter().take(n).enumerate() {
            let r = age / 0.06 * 2.4;
            for (j, v) in [d[0] * r, d[2] * r, d[1] * r].into_iter().enumerate() {
                s.put(SPREAD_AT + 3 * k + j, v as f32);
            }
        }
        kit::note(
            &mut s.flat,
            if self.spreading {
                "spreading every way"
            } else {
                "kept to a plane"
            },
        );
        s.spots = vec![ears.first().copied()];
        s
    }
}

pub const SOUND: Lens = Lens {
    scale: Some(1),
    formula: Some("decibel"),
    params: SOUND_PARAMS,
    switches: &[
        Switch::term(
            "spreading every way",
            &["at the nearest ear", "at twice as far", "at three times"],
        ),
        Switch::part(
            "each packet's way by chance",
            "poisson",
            &["variance of the nearest ear's count a second"],
        ),
    ],
    poke: Some("Count again"),
    ..crate::phys::spine::lens_of("sound", "4D", |seed| Box::new(Sound::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Sound::new(1);
        m.step(crate::dt!(1.5 / PACKETS));
        assert!(m.owed.value() > 0.);
        m.poke();
        assert_eq!(m.owed.value(), 0.);
    }

    #[test]
    fn the_nearest_ears_count_is_poisson_by_chance_and_steady_without_it() {
        let ratio = |chance: bool| {
            let mut s = Sound::new(1);
            s.switch(1, chance);
            let (mut v, mut last) = (Vec::new(), 0.);
            for i in 0..9000 {
                s.advance(crate::dt!(1. / 60.));
                if i % 60 == 59 {
                    v.push(s.hits[0] - last);
                    last = s.hits[0];
                }
            }
            let m = v.iter().sum::<f64>() / v.len() as f64;
            v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64 / m
        };
        let by_chance = ratio(true);
        assert!((by_chance - 1.).abs() < 0.3, "{by_chance}");
        assert!(ratio(false) < 0.2);
    }

    #[test]
    fn the_spreading_scene_holds_the_packets_and_ears_where_the_model_has_them() {
        for spreading in [true, false] {
            let mut snd = Sound::new(7);
            snd.switch(0, spreading);
            for _ in 0..12 {
                snd.step(crate::dt!(0.02));
            }
            let s = snd.solid_state();
            let n = snd.flying.len().min(60);
            assert_eq!(s.data.first().copied(), Some(n as f32));
            let w = snd.world();
            for (k, (d, age)) in snd.flying.iter().take(n).enumerate() {
                let r = age / 0.06 * 2.4;
                let at = |j: usize| {
                    s.data
                        .get(SPREAD_AT + 3 * k + j)
                        .copied()
                        .unwrap_or(f32::NAN)
                };
                assert_eq!(at(0), (d[0] * r) as f32);
                assert_eq!(at(1), (d[2] * r) as f32);
                assert_eq!(at(2), (d[1] * r) as f32);
                // Kept to a plane: every packet on the floor's plane.
                assert!(spreading || at(1) == 0.);
            }
            for (i, (_, m)) in EARS.iter().enumerate() {
                let p = [8 + 3 * i, 9 + 3 * i, 10 + 3 * i]
                    .map(|j| s.data.get(j).copied().unwrap_or(0.));
                let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                assert!((f64::from(r) - m * snd.near.value() * w).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn intensity_falls_as_the_inverse_square_six_decibels_a_doubling() {
        let mut s = Sound::new(1);
        s.advance(crate::dt!(20.));
        // The inverse-square law: P / (4π r²), r in metres.
        let law_at = |r: f64| inverse_square(s.power, Q::from_si(r)).value();
        for (i, ear) in EARS.iter().enumerate() {
            let r = ear.1 * s.near.value();
            let (got, law) = (s.measured(i), law_at(r));
            assert!((got / law - 1.).abs() < 0.12, "{i}: {got} {law}");
        }
        let drop = Sound::level(law_at(3.)) - Sound::level(law_at(6.));
        assert!((drop - 6.02).abs() < 0.01);
        // In a plane, twice as far is half as loud: three decibels, not six.
        let mut flat = Sound::new(1);
        flat.switch(0, false);
        flat.advance(crate::dt!(20.));
        let d = Sound::level(flat.measured(0)) - Sound::level(flat.measured(1));
        assert!((d - 3.01).abs() < 0.6, "{d}");
    }
}
