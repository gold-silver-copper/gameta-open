use crate::Switch;
use crate::kit;
use crate::kit::Graph;
use crate::law::Law;
use crate::math::Coin;
use crate::math::linear::projection_of;
use crate::math::number::power_of;
use crate::math::trigonometry::{cos, long_side, sin};
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::magnetism::light_speed_of;
use crate::units::count::Photons;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace,
    ink,
};

/// Light through turned filters: each photon passes a filter by a chance, the squared
/// cosine of the angle between its swing and the filter.
#[derive(Clone)]
pub struct Polariser {
    /// Each photon at the middle filter, and at the last: a coin thrown.
    pub middle: Coin,
    pub last: Coin,
    /// The middle filter's angle from the first's, and the last's.
    pub turned: Q<Degree>,
    pub crossed: Q<Degree>,
    pub between: bool,
    pub sent: u64,
    pub through: u64,
    /// Photons owed to the viewer's time.
    pub clock: Q<Photons>,
}

/// The sliders, each in its unit.
const MIDDLE: Slider<Degree> = Slider::new(
    0,
    Range::new("middle filter turned by", 0., 90., 45.).sym("θ"),
);
const LAST: Slider<Degree> = Slider::new(
    1,
    Range::new("last filter turned by", 0., 90., 90.).sym("φ"),
);

pub const POL_PARAMS: &[Param] = &[MIDDLE.param, LAST.param];

/// Malus: the share of polarised light a filter turned by `theta` from its swing lets through,
/// cos² θ, as (1 + cos 2θ)/2: exactly none at a right angle.
pub fn malus(theta: Q<Degree>) -> Q<Pure> {
    WHOLE * ((1. + (theta * 2.).cos()) / 2.)
}

static LAW: Law = Law::new("polariser");

/// The chance a photon swinging along the last filter's axis passes one turned `theta` from
/// it: the new filter's axis, one long (by the cosine's law and the sine's), and the swing, one
/// long, share the length of each projected on the other; the axis projected on the swing (the
/// projection's own law), the length of what is left (Pythagoras) squared (power). The filter's
/// law as this lens runs it, for a lens that holds a filter.
pub fn passes(theta: Q<Degree>) -> Q<Pure> {
    let a = theta.to::<Radian>().value();
    let axis = [cos(a), sin(a)];
    let left = projection_of(axis, [1., 0.]);
    let [x, y] = left;
    LAW.gives(WHOLE * power_of(long_side(x, y), 2))
}

/// The share through the middle filter turned by `middle` and the last turned by `last`.
pub fn through_both(middle: Q<Degree>, last: Q<Degree>) -> Q<Pure> {
    (malus(middle) * malus(last - middle)).to()
}

/// The whole of the light, and one photon: the units a share and a count are read in.
const WHOLE: Q<Pure> = Q::new(1.);
const PHOTON: Q<Photons> = Q::new(1.);

/// The light's electric field past the first filter, at its largest (about sunlight's).
const FIELD: Q<VoltPerMetre> = Q::new(1000.);

/// What a wave of fields of largest field `field` carries through each square metre, ½·ε₀·c·E²,
/// at the speed `c` it runs at.
fn carried(c: Q<MetrePerSecond>, field: Q<VoltPerMetre>) -> Q<WattPerSquareMetre> {
    (PERMITTIVITY * c * field * field * 0.5).to()
}

impl Polariser {
    pub fn new(seed: u64) -> Self {
        let mut p = Self {
            middle: Coin::new(seed),
            last: Coin::new(seed + 1),
            turned: MIDDLE.start(),
            crossed: LAST.start(),
            between: true,
            sent: 0,
            through: 0,
            clock: Q::new(0.),
        };
        p.tune();
        p
    }
    pub fn tune(&mut self) {
        self.clock = Q::new(0.);
        // With the middle filter out, the light meets the last one as the first left it.
        let (first, second) = if self.between {
            (self.turned, self.crossed - self.turned)
        } else {
            (Q::new(0.), self.crossed)
        };
        self.middle.p = passes(first).value();
        self.last.p = passes(second).value();
        self.middle.clear();
        self.last.clear();
        (self.sent, self.through) = (0, 0);
    }
    /// The law (Malus, twice): cos² θ through the middle filter, cos² (φ − θ) of that through the last.
    pub fn law(&self) -> Q<Pure> {
        through_both(self.turned, self.crossed)
    }
    /// One photon: through the middle filter by its coin, then the last by its.
    pub fn photon(&mut self) {
        self.sent += 1;
        if self.middle.flip() && self.last.flip() {
            self.through += 1;
        }
    }
}

impl Model for Polariser {
    fn set(&mut self, values: &[f64]) {
        let v = (MIDDLE.read(values), LAST.read(values));
        if v != (self.turned, self.crossed) {
            (self.turned, self.crossed) = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.between {
            self.between = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A hundred and twenty photons a second.
        self.clock = self.clock + PHOTON * (dt.at_most(0.1).s() * 120.);
        while self.clock >= PHOTON {
            self.clock = self.clock - PHOTON;
            self.photon();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.sent.max(1) as f64;
        let law = self.law();
        let first = malus(self.turned);
        // The spread chance alone gives a share counted from n photons: √(p(1 − p)/n).
        let chance = |p: Q<Pure>| WHOLE * (p.value() * (1. - p.value()) / n).sqrt().max(1e-4);
        let share = WHOLE * (self.through as f64 / n);
        // The light past the first filter as a wave of fields, running at the wave of fields'
        // own speed 1/√(μ₀ε₀); through all, the share counted of it. Apart: at c.
        let past_first = carried(light_speed_of(PERMEABILITY, PERMITTIVITY), FIELD);
        let at_c = carried(LIGHT, FIELD);
        // Before a photon is sent, nothing is measured yet.
        let measured = |o: Observable| if self.sent == 0 { o.waiting() } else { o };
        vec![
            measured(
                Row::new("through all the filters", share)
                    .against(law)
                    .spread(chance(law))
                    .row(),
            ),
            measured(
                Row::new(
                    "through the middle filter",
                    WHOLE * self.middle.share_of_heads(),
                )
                .against(first)
                .spread(chance(first))
                .row(),
            ),
            measured(
                Row::new(
                    "light through, each square metre",
                    past_first * share.value(),
                )
                .against(at_c * law.value())
                .spread(at_c * chance(law).value())
                .row(),
            ),
            Count::new("photons sent", self.sent, "photons").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Three filters along the beam, each a ring with its axis; the beam as bright after
        // each as the share that got through.
        let n = self.sent.max(1) as f32;
        let after_middle = if self.between {
            self.middle.heads as f32 / n
        } else {
            1.
        };
        let after_last = self.through as f32 / n;
        let filters = [
            (0.35f32, 0f64, true),
            (0.8, self.turned.value(), self.between),
            (1.25, self.crossed.value(), true),
        ];
        let beams = [
            (0.08f32, 0.35f32, 1f32),
            (0.35, 0.8, 1.),
            (0.8, 1.25, after_middle),
            (1.25, 1.52, after_last),
        ];
        for (from, to, bright) in beams {
            stage.line(
                [from, 0.5],
                [to, 0.5],
                0.01,
                ink::GOLD,
                0.15 + 0.85 * bright,
                1.2 * bright,
            );
        }
        for (x, angle, there) in filters {
            if !there {
                stage.ring([x, 0.5], 0.14, 0.002, ink::DIM, 0.5, 0.);
                continue;
            }
            stage.ring([x, 0.5], 0.14, 0.004, ink::COOL, 1., 0.3);
            let a = angle.to_radians() as f32;
            stage.line(
                [x - 0.13 * a.sin(), 0.5 - 0.13 * a.cos()],
                [x + 0.13 * a.sin(), 0.5 + 0.13 * a.cos()],
                0.003,
                ink::INK,
                0.9,
                0.3,
            );
            stage.tag(
                [x, 0.72],
                format!("{angle}°", angle = crate::short(angle)),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        stage.tag(
            [0.08, 0.1],
            format!("{} of {} photons through", self.through, self.sent),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let last = self.crossed;
        let n = self.sent.max(1) as f64;
        let mut plot = Graph::<Degree, Pure>::new(
            Axis::new("middle filter turned by", 0., 90.),
            Axis::new("through all the filters", 0., 1.05),
        )
        .measured(
            "counted",
            Trace::Dots,
            [(self.turned, WHOLE * (self.through as f64 / n))],
            ink::GOLD,
        )
        .law(|t| through_both(t, last))
        .done();
        plot.y = plot.y.word("share");
        plot
    }
    fn poke(&mut self) {
        self.tune();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5]), Some([1.25, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.middle), ("coin", &self.last)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

impl Polariser {
    /// The shares of the light the model counted getting past the middle filter and past all.
    pub fn shares(&self) -> [f64; 2] {
        let n = self.sent.max(1) as f64;
        if self.sent == 0 {
            return [1., 1.];
        }
        [self.middle.share_of_heads(), self.through as f64 / n]
    }
    /// The filters in three dimensions along the beam, each turned to its angle (a knob on the
    /// rim where its axis points, fine lines along it); the light's swing drawn as a wave in
    /// the plane it swings in: every way before the first filter, along each filter's axis
    /// after it, as tall as the square root of the share the model counted getting there; the
    /// screen lit as the share that arrives.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "polariser",
            View {
                at: [0., 0., 0.2],
                distance: 7.2,
                yaw: -1.05,
                pitch: 0.28,
            },
        );
        let [middle, all] = self.shares();
        s.put(1, 0.);
        s.put(
            2,
            if self.between {
                self.turned.to::<Radian>().value() as f32
            } else {
                -20.
            },
        );
        s.put(3, self.crossed.to::<Radian>().value() as f32);
        s.put(4, 1.);
        s.put(5, middle as f32);
        s.put(6, all as f32);
        let knob = |z: f32, deg: f64| {
            let a = deg.to_radians();
            [(a.cos() * 0.85) as f32, (a.sin() * 0.85) as f32 + 0.1, z]
        };
        s.label(knob(-2., 0.), "0°", ink::MUTED);
        if self.between {
            s.label(
                knob(0., self.turned.value()),
                format!("{}°", crate::short(self.turned.value())),
                ink::GOLD,
            );
        }
        s.label(
            knob(2., self.crossed.value()),
            format!("{}°", crate::short(self.crossed.value())),
            ink::GOLD,
        );
        if self.between {
            s.label(
                [0., 1.0, 1.],
                format!("{}% past the middle", crate::short(middle * 100.)),
                ink::INK,
            );
        }
        s.label(
            [0., 1.0, 2.9],
            format!("{}% arrive", crate::short(all * 100.)),
            ink::INK,
        );
        kit::note(
            &mut s.flat,
            format!("{} of {} photons through", self.through, self.sent),
        );
        s.spots = vec![Some([0., 0., 0.]), Some([0., 0., 2.])];
        s
    }
}

pub const POLARISER: Lens = Lens {
    scale: Some(-2),
    params: POL_PARAMS,
    switches: &[Switch::term(
        "the middle filter",
        &[
            "through all the filters",
            "through the middle filter",
            "light through, each square metre",
        ],
    )],
    poke: Some("Count afresh"),
    ..crate::phys::spine::lens_of("polariser", "4D", |seed| Box::new(Polariser::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_scene_holds_the_models_angles_and_counted_shares() {
        let mut p = Polariser::new(5);
        for between in [true, false] {
            p.switch(0, between);
            for _ in 0..30 {
                p.step(crate::dt!(0.1));
            }
            let s = p.solid_state();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(3), p.crossed.to::<Radian>().value() as f32);
            if between {
                assert_eq!(d(2), p.turned.to::<Radian>().value() as f32);
            } else {
                assert!(d(2) < -10.);
            }
            let n = p.sent as f64;
            assert_eq!(d(6), (p.through as f64 / n) as f32);
            assert_eq!(d(5), p.middle.share_of_heads() as f32);
        }
    }
    #[test]
    fn a_filter_between_crossed_filters_lets_a_quarter_through() {
        let mut p = Polariser::new(3);
        for _ in 0..40_000 {
            p.photon();
        }
        let got = p.through as f64 / p.sent as f64;
        assert!(
            (p.law().value() - 0.25).abs() < 1e-9 && (got - 0.25).abs() < 0.01,
            "{got}"
        );
        let mut none = Polariser::new(3);
        none.switch(0, false);
        for _ in 0..4000 {
            none.photon();
        }
        assert_eq!(none.through, 0);
    }
}
