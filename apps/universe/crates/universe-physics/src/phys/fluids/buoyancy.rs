use crate::Switch;
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::volume_by_slices;
use crate::math::{Method, Stepper};
use crate::phys::fluids::column_pressure;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const BLOCK: Slider<KilogramPerCubicMetre> = Slider::new(
    0,
    Range::new("block's density", 100., 1500., 600.).sym("ρ_obj"),
);
const LIQUID: Slider<KilogramPerCubicMetre> = Slider::new(
    1,
    Range::new("liquid's density", 700., 1300., 1000.).sym("ρ_fl"),
);

static LAW: Law = Law::new("buoyancy");

/// Buoyancy's own law, as a law called: the liquid's push (N) up on a body whose flat bottom of
/// `area` (m²) is `under` (m) below the surface of a liquid of density `rho` (kg/m³), where
/// things fall at `g` (m/s²): the pressure a column that deep gives, over the bottom, the
/// weight of the liquid the body puts aside (a body of volume V counts as A = V/h with h its
/// height).
pub fn lift(rho: f64, g: f64, area: f64, under: f64) -> f64 {
    LAW.gives(column_pressure(rho, g, under) * area)
}

/// A block let go in a liquid: pulled down by its weight, pushed up by the weight of the liquid
/// it puts aside, slowed by drag; stepped until it floats (or sinks).
#[derive(Clone)]
struct Float {
    pub s: Stepper,
    pub block: Q<KilogramPerCubicMetre>,
    pub liquid: Q<KilogramPerCubicMetre>,
    pub pushing: bool,
    /// Where the block was when it last moved a millimetre, and how long since, s: it has come
    /// to rest once within a millimetre of there for `STILL_FOR`.
    anchor: Q<Metre>,
    still: Q<Second>,
}

/// How long the block stays still before it is taken to have come to rest.
const STILL_FOR: Q<Second> = Q::new(0.25);
/// Where the block is let go: its bottom a tenth of a metre above the surface.
const LET_GO: Q<Metre> = Q::new(-0.1);
const METRE: Q<Metre> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);

pub const FLOAT_PARAMS: &[Param] = &[BLOCK.param, LIQUID.param];
/// The block is a cube this many metres on a side.
pub const SIDE: f64 = 0.2;
/// The gravity the block weighs in, m/s² (and as a quantity).
const G: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;
const GRAVITY: f64 = G.value();

/// The block's volume, a cube of side [`SIDE`].
fn volume() -> Q<CubicMetre> {
    let side = Q::<Metre>::new(SIDE);
    (side * side * side).to()
}

impl Float {
    pub fn new() -> Self {
        let mut f = Self {
            s: Stepper::new(vec![-0.1, 0.], crate::step!(0.002), Method::Symplectic),
            block: BLOCK.start(),
            liquid: LIQUID.start(),
            pushing: true,
            anchor: LET_GO,
            still: Q::new(0.),
        };
        f.s.what = (
            "bottom below the surface",
            crate::units::measure::<crate::units::Metre>(),
        );
        f
    }
    /// The depth of the block's bottom below the surface, m (negative: above it).
    pub fn depth(&self) -> f64 {
        self.s.first()
    }
    pub fn submerged(&self) -> f64 {
        (self.depth() / SIDE).clamp(0., 1.)
    }
    /// The law: it floats with the share of it under that its density is of the liquid's.
    pub fn law(&self) -> Q<Pure> {
        (self.block / self.liquid).to::<Pure>().min(Q::new(1.))
    }
    /// The liquid's push on the part under the surface.
    pub fn push(&self) -> Q<Newton> {
        let rho = if self.pushing {
            self.liquid
        } else {
            Q::new(0.)
        };
        (rho * G * volume()).to::<Newton>() * self.submerged()
    }
    /// The block's weight.
    pub fn heft(&self) -> Q<Newton> {
        (self.block * volume() * G).to()
    }
    /// The push, in newtons.
    pub fn buoyancy(&self) -> f64 {
        self.push().value()
    }
    /// The weight, in newtons.
    pub fn weight(&self) -> f64 {
        self.heft().value()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // The block's mass: its density times its volume, its square slices added up (a
        // volume by its slices, its own law).
        let slices = volume_by_slices(|_| SIDE * SIDE, 0., SIDE);
        let mass: Q<Kilogram> = (self.block * Q::<CubicMetre>::from_si(slices)).to();
        let (m, rho, side) = (
            mass.value(),
            if self.pushing {
                self.liquid.value()
            } else {
                0.
            },
            SIDE,
        );
        let floor = 0.6;
        self.s.advance(dt, &|_, y, d| {
            if let ([depth, v], [a, b]) = (y, d) {
                let under = (depth / side).clamp(0., 1.);
                // The liquid presses on the bottom as a column as deep as the bottom is under
                // (pressure with depth's own), over the bottom's area.
                let up = lift(rho, GRAVITY, side * side, under * side);
                // Drag in the liquid, as much as the part under it.
                let drag = 40. * under * v;
                *a = *v;
                *b = (m * GRAVITY - up - drag) / m;
                if *depth > floor && *v > 0. {
                    *b = -*v / 0.002;
                }
            }
        });
        // The floor holds it: never below it, never moving down into it.
        if let [depth, v] = self.s.y.as_mut_slice()
            && *depth > floor
        {
            (*depth, *v) = (floor, v.min(0.));
        }
    }
    /// Scene units a newton for the two forces: the larger 0.9 long.
    pub fn force_scale(&self) -> f64 {
        0.9 / self.weight().max(self.buoyancy()).max(1e-9)
    }
}

impl Model for Float {
    fn set(&mut self, values: &[f64]) {
        (self.block, self.liquid) = (BLOCK.read(values), LIQUID.read(values));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.pushing = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.advance(dt);
        let depth = METRE * self.depth();
        if (depth - self.anchor).value().abs() > 1e-3 {
            (self.anchor, self.still) = (depth, Q::new(0.));
        } else {
            self.still = self.still + SECOND * dt.s();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let share = Row::new(
            "share under the surface",
            // The kernel's number, in a pure number (SI by construction).
            Q::<Pure>::from_si(self.submerged()),
        )
        .against(self.law())
        .row();
        vec![
            // Let go above the surface, it bobs until it comes to rest: judged once it has
            // stayed within a millimetre for a quarter of a second, afloat or on the floor.
            share.waiting_if(self.depth() <= 0. || self.still < STILL_FOR),
            Row::new("push of the liquid", self.push()).row(),
            Row::new("weight", self.heft()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let k = 0.9_f32;
        let surface = 0.4;
        let y = |d: f64| surface + d as f32 * k;
        // A beaker whose floor is where the block's bottom comes to rest (0.6 m down).
        let strength = 0.45 + 0.45 * ((self.liquid.value() - 700.) / 600.) as f32;
        let mut beaker = kit::Vessel::new([0.3, 0.12], [1.3, y(0.6) + 0.012]).fill_to(surface);
        beaker.strength = strength;
        beaker.marks = 11;
        beaker.draw(stage);
        let (top, bottom) = (y(self.depth() - SIDE), y(self.depth()));
        let half = (SIDE as f32 * k) / 2.;
        let shade = ((self.block.value() - 100.) / 1400.) as f32;
        let wood = ink::mix(ink::GOLD, ink::WARM, shade);
        kit::block(stage, [0.8 - half, top], [0.8 + half, bottom], wood, 0.2);
        // The part under the surface, seen through the liquid.
        if bottom > surface {
            let under = [0.8 - half, top.max(surface)];
            kit::liquid(stage, under, [0.8 + half, bottom], beaker.liquid, strength);
        }
        // The forces, as long as they are.
        let scale = 0.25 / (self.weight().max(self.buoyancy()).max(1e-9)) as f32;
        let mid = (top + bottom) / 2.;
        let (w, b) = (self.weight() as f32 * scale, self.buoyancy() as f32 * scale);
        stage.arrow(
            [0.77, mid],
            [0.77, mid + w],
            kit::pen::BOLD,
            ink::HOT,
            1.,
            0.6,
        );
        stage.arrow(
            [0.83, mid],
            [0.83, mid - b],
            kit::pen::BOLD,
            ink::COOL,
            1.,
            0.6,
        );
        stage.tag(
            [0.82 + half, mid],
            "weight (red), the liquid's push (blue)",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let liquid = self.liquid;
        Graph::<KilogramPerCubicMetre, Pure>::new(
            Axis::new("block's density", 100., 1500.),
            Axis::new("share under the surface", 0., 1.1),
        )
        .law(|b| (b / liquid).to::<Pure>().min(Q::new(1.)))
        // The kernel's number is in SI by construction.
        .now((self.block, Q::from_si(self.submerged())), ink::GOLD)
        .done()
    }
    fn poke(&mut self) {
        self.s.restart(vec![-0.1, 0.]);
        (self.anchor, self.still) = (LET_GO, Q::new(0.));
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    /// The block in its tank in three dimensions, to one scale: the block where the model has
    /// it, the liquid up to the surface, its weight and the liquid's push as long as the
    /// model's forces.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = TANK_SCALE;
        let mut s = Solid::new(
            "tank",
            View {
                at: [0., -0.45, 0.],
                distance: 5.2,
                yaw: 0.35,
                pitch: 0.28,
            },
        );
        let f = self.force_scale();
        s.put(1, 1.3);
        s.put(2, 0.7);
        s.put(3, -1.9);
        s.put(4, (-self.depth() * k) as f32);
        s.put(5, (SIDE * k / 2.) as f32);
        s.put(6, ((self.block.value() - 100.) / 1400.) as f32);
        s.put(7, ((self.liquid.value() - 700.) / 600.) as f32);
        s.put(8, (self.weight() * f) as f32);
        s.put(9, (self.buoyancy() * f) as f32);
        let mid = (-self.depth() * k + SIDE * k / 2.) as f32;
        s.label(
            [-0.05, mid - (self.weight() * f) as f32, 0.35],
            format!("weight {} N", crate::short(self.weight())),
            ink::HOT,
        );
        s.label(
            [0.25, mid + (self.buoyancy() * f) as f32 * 0.6 + 0.1, 0.35],
            format!("push {} N", crate::short(self.buoyancy())),
            ink::COOL,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{}% under the surface; the law {}%",
                crate::short(self.submerged() * 100.),
                crate::short(self.law().value() * 100.)
            ),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., mid, 0.])];
        Some(s)
    }
}

/// The tank scene's scale, scene units a metre.
pub const TANK_SCALE: f64 = 3.;

pub const FLOAT: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some(crate::phys::law::BUOYANCY.key),
    params: FLOAT_PARAMS,
    switches: &[Switch::term(
        "the liquid's push",
        &["share under the surface"],
    )],
    poke: Some("Drop it again"),
    ..crate::phys::spine::lens_of("buoyancy", "4B", |_| Box::new(Float::new()))
};

#[cfg(test)]
mod tank_tests {
    use super::*;

    #[test]
    fn it_floats_where_archimedes_puts_it_and_sinks_without_the_push() {
        // At rest the push is the weight of the liquid put aside: ρ_liquid g V_under = ρ_block g V.
        let mut f = Float::new();
        f.set(&[450., 1100.]);
        for _ in 0..1800 {
            f.step(crate::dt!(1. / 60.));
        }
        let under = 450. / 1100.;
        assert!((f.submerged() - under).abs() < 0.01, "{}", f.submerged());
        let archimedes = crate::phys::law::buoyancy(
            Q::<KilogramPerCubicMetre>::new(1100.),
            Q::<CubicMetre>::new(0.2f64.powi(3) * under),
            G,
        );
        assert!((f.push().value() / archimedes.value() - 1.).abs() < 0.02);
        // Taken away, the block goes to the floor and the share row leaves its law.
        f.switch(0, false);
        for _ in 0..600 {
            f.step(crate::dt!(1. / 60.));
        }
        let row = f.observables().into_iter().next();
        assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.5));
    }

    #[test]
    fn the_share_under_is_judged_only_once_the_block_has_reached_the_liquid() {
        let share = |f: &Float| {
            f.observables()
                .into_iter()
                .find(|o| o.name() == "share under the surface")
        };
        // Let go above the surface: nothing is under it yet, and nothing is judged.
        let mut f = Float::new();
        let o = share(&f);
        assert!(o.is_some_and(|o| o.predicted().is_some() && o.off().is_none()));
        f.poke();
        f.step(crate::dt!(1. / 60.));
        assert!(share(&f).is_some_and(|o| o.off().is_none()));
        // In the liquid but still bobbing, it is not yet judged; at rest, it is.
        for _ in 0..30 {
            f.step(crate::dt!(1. / 60.));
        }
        assert!(f.depth() > 0. && share(&f).is_some_and(|o| o.off().is_none()));
        for _ in 0..1800 {
            f.step(crate::dt!(1. / 60.));
        }
        assert!(share(&f).is_some_and(|o| o.off().is_some()));
    }

    #[test]
    fn the_tank_holds_the_block_where_the_model_has_it_and_its_forces_to_one_scale() {
        let mut f = Float::new();
        for _ in 0..240 {
            f.step(crate::dt!(1. / 60.));
        }
        let s = f.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(4) + f.depth() * TANK_SCALE).abs() < 1e-5);
        let k = f.force_scale();
        assert!((d(8) - f.weight() * k).abs() < 1e-5 && (d(9) - f.buoyancy() * k).abs() < 1e-5);
        // Floating still, the two arrows are as long as each other.
        for _ in 0..1200 {
            f.step(crate::dt!(1. / 60.));
        }
        let s = f.solid().unwrap();
        let (w, b) = (s.data.get(8).copied(), s.data.get(9).copied());
        assert!((w.unwrap_or(0.) - b.unwrap_or(1.)).abs() < 0.02);
    }
}
