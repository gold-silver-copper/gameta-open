use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::fourier_pde::spread_at;
use crate::math::vector_calculus::gradient_at;
use crate::math::{Walk, Walkers};
use crate::phys::thermal::{depths, walk_d};
use crate::units::{Kelvin, Metre, Per, Q, Second, Times, Unit, WattPerMetreKelvin, count};
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Fick's own law, as a part of another lens's form: what flows down a difference `drop` (of
/// crowding, or of temperature) across a layer `step` thick, carried at `k` (a diffusion
/// coefficient, or a conductivity), J = k·Δ/Δx, marked there as this lens.
pub fn down_gradient<'b, T: Unit, K, D, L>(
    b: &'b Build<T>,
    k: N<'b, K>,
    drop: N<'b, D>,
    step: N<'b, L>,
) -> N<'b, <K as Times<<D as Per<L>>::Out>>::Out>
where
    D: Per<L>,
    K: Times<<D as Per<L>>::Out>,
{
    b.part("fick", "Fick's flow down the difference", 0., || {
        b.mul(k, drop / step)
    })
}

/// [`down_gradient`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let k = b.constant::<WattPerMetreKelvin>(200., "k");
    down_gradient(
        &b,
        k,
        b.constant::<Kelvin>(10., "ΔT"),
        b.constant::<Metre>(0.1, "Δx"),
    );
    b.finish()
}

static LAW: Law = Law::new("fick");

/// Fick's own law, as a law called: what flows down a difference `drop` across a layer `thick`
/// thick, carried at `d` (in the units they are given in): J = −d·∇c, the crowding falling
/// straight across the layer, its slope by the gradient's own law (d·Δ/L).
pub fn flow_down(d: f64, drop: f64, thick: f64) -> f64 {
    let [slope] = gradient_at(|[x]| drop * (1. - x / thick), [thick / 2.]);
    LAW.gives(-d * slope)
}

/// The walkers' diffusion coefficient, sites² a tick: a site every tick, along one line.
fn walked() -> f64 {
    walk_d(1., 1., 1.)
}

/// Walkers across a layer between a crowded side and an empty one: the crowded side kept full,
/// walkers that reach the far side taken away. The crowding falls in a straight line across
/// the layer, and the flow through it is Fick's: D times the difference over the thickness.
#[derive(Clone)]
pub struct Fick {
    pub walk: Walk,
    /// Sites across the layer and walkers kept at the crowded edge.
    pub thick: usize,
    pub crowd: usize,
    /// Walkers that reached the far side, and the ticks counted (after the first settling).
    pub out: u64,
    pub ticks: u64,
    /// The walkers at each site across, averaged over the ticks counted.
    profile: Vec<f64>,
    /// The part of a tick owed to the next step.
    pub owed: Q<count::Steps>,
    /// The walkers in the layer when the crowding had spread a third of the way across.
    pub soaked: Option<u64>,
}

/// The sliders: counts, each in its counting word (the walkers kept at the near edge's site).
const THICKNESS: Slider<count::Sites> =
    Slider::new(0, Range::new("thickness", 10., 50., 25.).whole().sym("L"));
const CROWDING: Slider<count::Walkers> = Slider::new(
    1,
    Range::new("crowding on the near side", 5., 40., 20.)
        .whole()
        .sym("c"),
);

pub const FICK_PARAMS: &[Param] = &[THICKNESS.param, CROWDING.param];
/// Ticks a second of the viewer's time.
pub const TICKS: f64 = 240.;

impl Fick {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, 0, false, 1., 0));
        walk.free = false;
        let mut f = Self {
            walk,
            thick: 25,
            crowd: 20,
            out: 0,
            ticks: 0,
            profile: Vec::new(),
            owed: Q::new(0.),
            soaked: None,
        };
        f.clear();
        f
    }
    pub fn clear(&mut self) {
        self.owed = Q::new(0.);
        self.walk.walkers.pos.clear();
        self.walk.walkers.steps = 0;
        self.profile = vec![0.; self.thick + 1];
        self.out = 0;
        self.ticks = 0;
        self.soaked = None;
    }
    /// When the crowding has spread about a third of the way across, ticks: (L/3)², sixteen
    /// at the least.
    pub fn soak_ticks(&self) -> u64 {
        ((self.thick * self.thick) as u64 / 9).max(16)
    }
    /// The ticks a layer takes to settle: about L² over D.
    pub fn settle(&self) -> u64 {
        (2 * self.thick * self.thick) as u64
    }
    /// One tick: every walker a step; the near edge topped up to its crowding; what reaches the
    /// far edge taken away (and counted).
    pub fn tick(&mut self) {
        let l = self.thick as f64;
        // Every walker one step of the random walk's own, left or right by chance.
        self.walk.walkers.step_all();
        let far = self.walk.walkers.pos.iter().filter(|p| p[0] >= l).count();
        self.walk.walkers.pos.retain(|p| p[0] < l && p[0] >= 0.);
        let near = self.walk.walkers.pos.iter().filter(|p| p[0] == 0.).count();
        for _ in near..self.crowd {
            self.walk.walkers.pos.push([0., 0.]);
        }
        if self.soaked.is_none() && self.walk.walkers.steps >= self.soak_ticks() {
            self.soaked = Some(self.walk.walkers.pos.len() as u64);
        }
        if self.walk.walkers.steps > self.settle() {
            self.out += far as u64;
            self.ticks += 1;
            let counts = depths(&self.walk.walkers.pos, self.thick + 1);
            let k = 1. / (self.ticks.min(3000) as f64);
            for (a, c) in self.profile.iter_mut().zip(&counts) {
                *a += (c - *a) * k;
            }
        }
    }
    /// Walkers out a tick, measured.
    pub fn flux(&self) -> f64 {
        self.out as f64 / self.ticks.max(1) as f64
    }
    /// Fick: D Δc / L (Fick's own law), D = ½ site² a tick, the walk's (diffusion's own).
    pub fn law(&self) -> f64 {
        flow_down(walked(), self.crowd as f64, self.thick as f64)
    }
}

impl Model for Fick {
    fn set(&mut self, values: &[f64]) {
        let (t, c) = (
            THICKNESS.read(values).value() as usize,
            CROWDING.read(values).value() as usize,
        );
        if (t, c) != (self.thick, self.crowd) {
            (self.thick, self.crowd) = (t, c);
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != (self.walk.walkers.step > 0.) {
            // Without the walk's random steps the walkers stay at the crowded edge.
            self.walk.walkers.step = if on { 1. } else { 0. };
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let one = Q::<count::Steps>::new(1.);
        self.owed = self.owed + one * (dt.at_most(0.1).s() * TICKS);
        while self.owed >= one {
            self.owed = self.owed - one;
            self.tick();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Count::new(
                "walkers in the layer",
                self.walk.walkers.pos.len() as u64,
                "walkers",
            )
            .row(),
            Row::new(
                "walkers through each tick, by Fick's law",
                // The law's number of walkers (SI by construction).
                Q::<count::Walkers>::from_si(self.law()),
            )
            .row(),
        ];
        if let Some(soaked) = self.soaked {
            // Walkers soaked in from a side kept at crowding c, the far side not yet felt:
            // c·√(2/π)·√(2Dt) (the diffusion equation's spread, its own law), and the near
            // side's site, half inside the layer; against those counted then.
            let c = self.crowd as f64;
            let spread = spread_at(walked(), self.soak_ticks() as f64);
            let law = c * (0.5 + (2. / std::f64::consts::PI).sqrt() * spread);
            out.push(
                Row::new(
                    "walkers soaked in early on, by the diffusion equation",
                    // The law's number of walkers (SI by construction).
                    Q::<count::Walkers>::from_si(law),
                )
                .against(Q::from_si(soaked as f64))
                .spread(Q::from_si(law.sqrt()))
                .row(),
            );
        }
        if self.ticks > 200 {
            // The walkers out since the layer settled, against Fick's flow times the ticks:
            // each tick's few leave independently, a count of rare events.
            out.insert(
                0,
                Count::new("walkers out", self.out, "walkers")
                    .expected(self.law() * self.ticks as f64)
                    .row(),
            );
            // The kernel's number is in SI by construction.
            let crowd = Q::<count::Walkers>::from_si(self.crowd as f64);
            let mid = Q::<count::Walkers>::from_si(
                self.profile.get(self.thick / 2).copied().unwrap_or(0.),
            );
            let half = crowd * (1. - (self.thick / 2) as f64 / self.thick as f64);
            out.insert(1, Row::new("crowding halfway", mid).against(half).row());
            // Fick's law on the crowding counted: its fall from two sites in to three short
            // of the far side, over that span (its slope the gradient's own, inside the law),
            // times the ticks; against the walkers counted out, a count of rare events.
            let (a, b) = (2, self.thick.saturating_sub(3));
            let at = |i: usize| self.profile.get(i).copied().unwrap_or(0.);
            let flowed = flow_down(walked(), at(a) - at(b), (b - a).max(1) as f64);
            let out_q = Q::<count::Walkers>::from_si(self.out as f64);
            out.push(
                Row::new(
                    "walkers out, down the crowding counted",
                    // The law's number of walkers (SI by construction).
                    Q::<count::Walkers>::from_si(flowed * self.ticks as f64),
                )
                .against(out_q)
                .spread(Q::from_si((self.out as f64).sqrt()))
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A layer between a bath kept crowded (left) and a stream that carries away whatever
        // gets through (right): every walker where the model has it across the layer (up and
        // down a place of its own), the layer shaded as crowded as the model's count at each
        // place, and under it the crowding against the law's straight fall.
        let (x0, x1, y0, y1) = (0.25f32, 1.3f32, 0.14f32, 0.72f32);
        let w = (x1 - x0) / self.thick as f32;
        kit::wash(stage, [0.05, y0], [x0, y1], ink::GOLD, 0.35);
        kit::scatter(
            stage,
            [0.06, y0 + 0.01],
            [x0 - 0.01, y1 - 0.01],
            self.crowd * 6,
            0.005,
            ink::GOLD,
            0.3,
        );
        kit::wash(stage, [x1, y0], [1.52, y1], ink::COOL, 0.25);
        let count = depths(&self.walk.walkers.pos, self.thick);
        let most = self.crowd.max(1) as f32;
        for (i, c) in count.iter().enumerate() {
            stage.rect(
                [x0 + i as f32 * w, y0],
                [x0 + (i + 1) as f32 * w + 0.001, y1],
                0.,
                ink::GOLD,
                0.04 + 0.3 * (*c as f32 / most).min(1.),
                0.,
            );
        }
        kit::outline(stage, [x0, y0], [x1, y1], kit::pen::FINE, ink::DIM, 0.9);
        for (j, p) in self.walk.walkers.pos.iter().enumerate() {
            let lot = kit::spread(j)[1];
            let at = [
                x0 + (p[0] as f32 + 0.5) * w,
                y0 + 0.01 + (y1 - y0 - 0.02) * lot,
            ];
            if at[0] < x1 {
                stage.disc(at, 0.0045, ink::GOLD, 0.9, 0.4);
            }
        }
        // The crowding across the layer, and the law's straight fall.
        let (b0, b1) = (0.94f32, 0.78f32);
        let pts: Vec<[f32; 2]> = count
            .iter()
            .enumerate()
            .take(self.thick)
            .map(|(i, c)| {
                [
                    x0 + (i as f32 + 0.5) * w,
                    b0 - (b0 - b1) * (*c as f32 / most).min(1.2),
                ]
            })
            .collect();
        kit::glow_path(stage, &pts, 0.0015, ink::GOLD, 0.8);
        stage.line([x0, b1], [x1, b0], kit::pen::FINE, ink::INK, 0.6, 0.);
        stage.line([x0, b0], [x1, b0], kit::pen::HAIR, ink::DIM, 1., 0.);
        stage.tag([0.05, 0.09], "kept crowded", ink::GOLD, Anchor::Start);
        stage.tag([1.52, 0.09], "carried away", ink::COOL, Anchor::End);
        stage.tag(
            [(x0 + x1) / 2., 0.09],
            format!("a layer {} sites thick", self.thick),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let (c0, l) = (self.crowd as f64, self.thick as f64);
        // The kernel's number is in SI by construction.
        let crowd = Q::<count::Walkers>::from_si(c0);
        Graph::<count::Sites, count::Walkers>::new(
            Axis::new("across the layer", 0., l),
            Axis::new("crowding", 0., c0 * 1.2),
        )
        .measured(
            "walkers",
            Trace::Bars,
            self.profile
                .iter()
                .enumerate()
                // The kernel's number is in SI by construction.
                .map(|(i, c)| (Q::from_si(i as f64), Q::from_si(*c))),
            ink::GOLD,
        )
        .law_named("a straight fall", |x| crowd * (1. - x.value() / l))
        .done()
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
}

pub const FICK: crate::Lens = crate::Lens {
    scale: Some(-6),
    params: FICK_PARAMS,
    switches: &[crate::Switch::part(
        "the walkers' random steps",
        "random-walk",
        &["walkers out", "crowding halfway"],
    )],
    offer: Some(offered),
    poke: Some("Empty the layer"),
    ..crate::phys::spine::lens_of("fick", "4B", |seed| Box::new(Fick::new(seed)))
};

#[cfg(test)]
mod fick_tests {
    use super::*;

    #[test]
    fn the_flow_is_ficks_and_the_crowding_falls_straight() {
        let mut f = Fick::new(1);
        f.set(&[20., 20.]);
        for _ in 0..(f.settle() + 40_000) {
            f.tick();
        }
        assert!(
            (f.flux() / f.law() - 1.).abs() < 0.08,
            "{} {}",
            f.flux(),
            f.law()
        );
        let mid = f.profile.get(10).copied().unwrap_or(0.);
        assert!((mid - 10.).abs() < 1.5, "{mid}");
        // Twice as thick, half the flow.
        let mut thick = Fick::new(2);
        thick.set(&[40., 20.]);
        for _ in 0..(thick.settle() + 40_000) {
            thick.tick();
        }
        assert!((thick.flux() / f.flux() - 0.5).abs() < 0.08);
    }
}
