use crate::Switch;
use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::area_of;
use crate::math::functions::along_line;
use crate::math::{Method, Stepper};
use crate::phys::dynamics::weighs;
use crate::phys::fluids::pressure_from;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// The gravity the liquid weighs in.
const GRAVITY: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;

/// The sliders, each in its unit.
const DEPTH_SET: Slider<Metre> = Slider::new(0, Range::new("gauge's depth", 0., 40., 10.).sym("h"));
const DENSITY: Slider<KilogramPerCubicMetre> = Slider::new(
    1,
    Range::new("liquid's density", 700., 1400., 1000.).sym("ρ"),
);

/// The layers a column is cut into when its weight is added up.
const LAYERS: usize = 16;

/// The pressure a column of liquid of density `rho` (kg/m³) and depth `h` (m) gives where
/// things fall at `g` (m/s²): every layer's weight over the area under it (pressure's own
/// law), added up from the top down (the integral's own), ∫₀ʰ ρ·g dz.
fn layers(rho: f64, g: f64, h: f64) -> f64 {
    // A layer under a square metre, a metre deep, holds ρ kilograms and weighs ρ·g newtons
    // (weight's own law).
    // The layer's kilograms and the fall's pull, in SI by construction.
    let layer = weighs(Q::from_si(rho), Q::from_si(g)).value();
    area_of(|_| pressure_from(layer, 1.), 0., h, LAYERS)
}

/// Pressure with depth's own law, as a part of another lens's form: the pressure a column of
/// liquid of density `rho` and depth `h` gives where things fall at `g`, ρ·g·h, marked there
/// as this lens.
pub fn column_of<'b>(
    b: &'b Build<Second>,
    rho: N<'b, Density>,
    g: N<'b, Acceleration>,
    h: N<'b, Length>,
) -> N<'b, Pressure> {
    b.part("depth", "the column's weight, ρ·g·h", 0., || {
        b.mul3(rho, g, h)
    })
}

/// [`column_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let rho = b.constant::<KilogramPerCubicMetre>(1000., "ρ");
    let g = b.constant::<MetrePerSecondSquared>(GRAVITY.value(), "g");
    column_of(&b, rho, g, b.constant::<Metre>(1., "h"));
    b.finish()
}

static LAW: Law = Law::new("depth");

/// Pressure with depth's own law, as a law called: the pressure (Pa) a column of liquid of
/// density `rho` (kg/m³) and depth `h` (m) gives where things fall at `g` (m/s²), its layers'
/// weights added up, ρ·g·h.
pub fn column_pressure(rho: f64, g: f64, h: f64) -> f64 {
    LAW.gives(layers(rho, g, h))
}

/// A gauge lowered into water: the pressure on it is the weight of every layer above,
/// added up layer by layer.
#[derive(Clone)]
pub struct Depth {
    /// The pressure, Pa, stepped down through the water.
    pub s: Stepper,
    pub depth: Q<Metre>,
    pub density: Q<KilogramPerCubicMetre>,
    pub air: bool,
}

pub const DEPTH_PARAMS: &[Param] = &[DEPTH_SET.param, DENSITY.param];
pub const ATMOSPHERE: Q<Pascal> = Q::new(101_325.);

impl Depth {
    pub fn new() -> Self {
        let mut d = Self {
            s: Stepper::new(vec![ATMOSPHERE.value()], crate::step!(0.05), Method::Euler),
            depth: DEPTH_SET.start(),
            density: DENSITY.start(),
            air: true,
        };
        d.s.what = ("pressure", crate::units::measure::<crate::units::Pascal>());
        d
    }
    pub fn top(&self) -> Q<Pascal> {
        if self.air { ATMOSPHERE } else { Q::new(0.) }
    }
    /// The law: the pressure at depth z, p₀ + ρ g z, with the atmosphere's p₀ on top.
    /// It does not read the switch: with the air gone the gauge reads below it.
    pub fn law(&self, z: Q<Metre>) -> Q<Pascal> {
        ATMOSPHERE + (self.density * GRAVITY * z).to()
    }
    /// The pressure the layers above give the gauge, with the air the switch leaves: the
    /// layers' weights added up.
    pub fn held(&self, z: Q<Metre>) -> Q<Pascal> {
        // The column's number, in pascals (SI by construction).
        self.top() + Q::from_si(layers(self.density.value(), GRAVITY.value(), z.value()))
    }
    /// How deep the gauge has gone.
    pub fn at(&self) -> Q<Metre> {
        // The stepper walks down in metres.
        Q::from_si(self.s.t)
    }
    /// The pressure the layers added up give the gauge where it has got to.
    pub fn pressure(&self) -> Q<Pascal> {
        self.held(self.at())
    }
    /// The gauge sinks `dz` metres; each layer it passes adds its weight.
    pub fn advance(&mut self, dz: f64) {
        let room = (self.depth.value() - self.s.t).max(0.);
        let weight: Q<PascalPerMetre> = (self.density * GRAVITY).to();
        self.s.advance(
            crate::Dt::new(dz.min(room)).unwrap_or_default(),
            &|_, _, d| {
                if let Some(d) = d.first_mut() {
                    *d = weight.value();
                }
            },
        );
        let law = self.held(self.at());
        self.s.exact(law.value());
    }
    pub fn again(&mut self) {
        self.s.restart(vec![self.top().value()]);
    }
}

impl Default for Depth {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Depth {
    fn set(&mut self, values: &[f64]) {
        let v = (DEPTH_SET.read(values), DENSITY.read(values));
        if v.1 != self.density || v.0 < self.at() {
            (self.depth, self.density) = v;
            self.again();
        }
        self.depth = v.0;
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.air {
            self.air = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance((dt.at_most(0.1) * 6.).s());
    }
    fn observables(&self) -> Vec<Observable> {
        let p = self.pressure();
        vec![
            Row::new("pressure on the gauge", p.to::<Kilopascal>())
                .against(self.law(self.at()).to())
                .row(),
            Row::new("gauge's depth", self.at()).row(),
            // A metre deeper along the straight line the pressure keeps (the line's own law, its
            // slope the layer's weight ρ·g a metre), against the law there.
            Row::new(
                "a metre deeper, along the line",
                // The law's number, in pascals (SI by construction).
                Q::<Pascal>::from_si(along_line(p.value(), (self.density * GRAVITY).value(), 1.))
                    .to::<Kilopascal>(),
            )
            .against(self.law(self.at() + Q::new(1.)).to())
            .row(),
            Row::new("in atmospheres", p.to::<Atmosphere>()).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A tall tank of the liquid (as dark as it is dense) under the air (or under nothing
        // once the air is taken away), a rule down its side; the gauge let down on its cable
        // to where the model has stepped, pressed from every side as hard as the model says,
        // and its dial reading the pressure there (a gold tick at the law's).
        let (y0, k) = (0.16f32, 0.019f32);
        let (x0, x1) = (0.3f32, 1.05f32);
        if self.air {
            kit::wash(stage, [x0, 0.02], [x1, y0], ink::COOL, 0.08);
            stage.tag([x1 - 0.02, 0.1], "air", ink::MUTED, Anchor::End);
        } else {
            stage.tag([x1 - 0.02, 0.1], "no air", ink::MUTED, Anchor::End);
        }
        // The liquid, each metre as deep a blue as the pressure the layers above give there
        // (on the dial's scale): the air's share at the top, the liquid's added below.
        let full = crate::phys::nice(self.law(Q::new(40.)).to::<Kilopascal>().value()) * 1000.;
        for m in 0..40 {
            let p = (self.held(Q::from_si(f64::from(m) + 0.5)).value() / full).clamp(0., 1.) as f32;
            let y = y0 + m as f32 * k;
            stage.rect(
                [x0, y],
                [x1, y + k + 0.001],
                0.,
                kit::shade(ink::COOL, 0.85 - 0.75 * p),
                0.06 + 0.8 * p,
                0.,
            );
        }
        stage.line([x0, y0], [x1, y0], kit::pen::FINE, ink::COOL, 0.7, 0.5);
        kit::glass(stage, [x0 - 0.01, 0.04], [x1 + 0.01, y0 + 40. * k + 0.01]);
        for m in (0..=40).step_by(10) {
            let y = y0 + m as f32 * k;
            stage.line([x0, y], [x0 + 0.03, y], 0.002, ink::MUTED, 0.8, 0.);
            stage.tag(
                [x0 - 0.02, y + 0.012],
                format!("{m} m"),
                ink::DIM,
                Anchor::End,
            );
        }
        let z = self.s.t as f32;
        let c = [0.62, y0 + z * k];
        // What presses on the gauge: the column of liquid over it and the air over that, each
        // with the share of the pressure the model has added up.
        let water = (self.pressure() - self.top()).to::<Kilopascal>().value();
        if c[1] - y0 > 0.03 {
            stage.rect(
                [c[0] - 0.03, y0],
                [c[0] + 0.03, c[1] - 0.022],
                0.004,
                ink::GOLD,
                0.25,
                0.,
            );
            stage.tag(
                [c[0] + 0.045, (y0 + c[1]) / 2. + 0.01],
                format!("liquid above {water} kPa", water = crate::short(water)),
                ink::GOLD,
                Anchor::Start,
            );
        }
        if self.air {
            stage.rect(
                [c[0] - 0.03, 0.04],
                [c[0] + 0.03, y0],
                0.004,
                ink::COOL,
                0.18,
                0.,
            );
            stage.tag(
                [c[0] + 0.045, 0.11],
                format!(
                    "air {} kPa",
                    crate::short(self.top().to::<Kilopascal>().value())
                ),
                ink::COOL,
                Anchor::Start,
            );
        }
        stage.line(
            [0.62, 0.02],
            [0.62, c[1] - 0.02],
            kit::pen::FINE,
            ink::MUTED,
            0.9,
            0.,
        );
        let p = (self.s.first() / self.law(Q::new(40.)).value().max(1.)) as f32;
        // Pressed from every side alike, as hard as the model's pressure.
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let (dx, dy) = (a.cos(), a.sin());
            let far = 0.035 + 0.06 * p;
            stage.arrow(
                [c[0] + dx * far, c[1] + dy * far],
                [c[0] + dx * 0.024, c[1] + dy * 0.024],
                0.0022,
                ink::HOT,
                0.9,
                0.3,
            );
        }
        kit::ball(stage, c, 0.018, ink::GOLD, 0.3);
        let kpa = |p: Q<Pascal>| p.to::<Kilopascal>();
        let top = crate::phys::nice_end(kpa(self.law(Q::new(40.))));
        let (now, law) = (kpa(self.pressure()), kpa(self.law(self.at())));
        let at = ([1.27, c[1].clamp(0.2, 0.8)], 0.1);
        let dial = kit::Dial::of(at, top, now, Some(law), ink::GOLD).below();
        stage.line(
            [c[0] + 0.02, c[1]],
            [dial.at[0] - 0.1, dial.at[1]],
            kit::pen::HAIR,
            ink::GOLD,
            0.6,
            0.,
        );
        dial.draw(stage);
        kit::note(stage, "drag the gauge down");
    }
    fn plot(&self) -> Plot {
        let ends = [Q::new(0.), Q::new(40.)].map(|z| self.law(z).to::<Kilopascal>().value());
        Graph::<Metre, Kilopascal>::new(
            Axis::new("depth", 0., 40.),
            Axis::fit("pressure", ends.into_iter()),
        )
        .measured(
            "layers added up",
            Trace::Line,
            self.s
                .trace()
                .iter()
                // The kernel's number, in pascals (SI by construction).
                .map(|p| (Q::from_si(p[0]), Q::<Pascal>::from_si(p[1]).to())),
            ink::GOLD,
        )
        .law(|z| self.law(z).to())
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (0.3..1.05)
            .contains(&at[0])
            .then(|| (0, f64::from((at[1] - 0.16) / 0.019)))
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.62, 0.16 + self.s.t as f32 * 0.019])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
}

pub const DEPTH: Lens = Lens {
    scale: Some(1),
    params: DEPTH_PARAMS,
    switches: &[Switch::term("the air above", &["pressure on the gauge"])],
    offer: Some(offered),
    poke: Some("From the surface"),
    ..crate::phys::spine::lens_of("depth", "4B", |_| Box::new(Depth::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ten_metres_of_water_add_about_an_atmosphere() {
        let mut d = Depth::new();
        d.advance(10.);
        // p₀ + ρ g h, computed apart: 101 325 Pa + 1000 × 9.806 65 × 10.
        assert!((d.s.first() / (101_325. + 1000. * 9.806_65 * 10.) - 1.).abs() < 0.005);
        assert!((d.s.first() / 101_325. - 1.968).abs() < 0.01);
        // Without the air above, the gauge misses the law by an atmosphere.
        let mut off = Depth::new();
        off.switch(0, false);
        off.advance(10.);
        let row = off
            .observables()
            .into_iter()
            .find(|o| o.name() == "pressure on the gauge");
        assert!(row.and_then(|o| o.off()).is_some_and(|x| x > 0.4));
    }
    #[test]
    fn the_picture_splits_the_gauges_pressure_as_the_model_adds_it() {
        let mut d = Depth::new();
        d.advance(10.);
        let mut stage = Stage::default();
        d.draw(&mut stage);
        let said = |head: &str| {
            stage
                .tags
                .iter()
                .find_map(|t| t.text.strip_prefix(head))
                .and_then(|t| t.trim_end_matches(" kPa").parse::<f64>().ok())
        };
        let water = (d.s.first() - 101_325.) / 1000.;
        assert_eq!(said("liquid above "), crate::short(water).parse().ok());
        assert_eq!(said("air "), Some(101.));
        // With the air taken away, only the liquid presses.
        d.switch(0, false);
        d.advance(10.);
        let mut stage = Stage::default();
        d.draw(&mut stage);
        assert!(!stage.tags.iter().any(|t| t.text.starts_with("air ")));
    }
}
