use crate::Switch;
use crate::kit;
use crate::phys::Pressure;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    curve, ink,
};

/// A membrane the solute cannot pass: the solute's push on it.
#[derive(Clone)]
pub struct Osmosis {
    pub p: Pressure,
    pub solute: usize,
    pub on: bool,
}

/// The molecules' tick, ps: an eighth of the gas's own (0.02 ps). At the gas's tick a solute turned
/// back by the membrane while it overlaps a water molecule warms the solute and cools the
/// water (about 335 K against 302 K at 310 K); at this tick the two kinds keep one
/// temperature to within the chance of 60 molecules.
pub const FINE: f64 = 0.02 / 8.;

/// The sliders, each in its unit.
const SOLUTE: Slider<count::Particles> =
    Slider::new(0, Range::new("solute particles", 20., 120., 60.).whole());
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(1, Range::new("temperature", 270., 370., 310.).sym("T"));

pub const OSM_PARAMS: &[Param] = &[SOLUTE.param, TEMPERATURE.param];

/// A megapascal: the kernel's pressures are numbers of it.
const MPA: Q<Megapascal> = Q::new(1.);

impl Osmosis {
    pub fn new(seed: u64) -> Self {
        let mut p = Pressure::new(seed);
        p.gas.mm().membrane = Some(4.);
        // The push is the running mean since the solute was last put in (or the warmth set).
        p.gas.mm().memory = 1e9;
        let mut o = Self {
            p,
            solute: 60,
            on: true,
        };
        o.fill();
        o
    }
    /// The first `solute` spheres on the right become solute.
    pub fn fill(&mut self) {
        let mut n = 0;
        let x = 4.;
        let m = self.p.gas.mm();
        for b in &mut m.balls {
            b.kind = if n < self.solute && b.p[0] > x + m.radius {
                n += 1;
                1
            } else {
                0
            };
        }
        m.pressing = 0.;
        m.span = 0.;
    }
    /// van 't Hoff's law, π = c R T, with c the solute on its side, MPa.
    pub fn law(&self) -> Q<Megapascal> {
        let m = self.p.gas.m();
        let side =
            (m.size[0] - 4. - m.radius) * (m.size[1] - 2. * m.radius) * (m.size[2] - 2. * m.radius);
        m.ideal(m.count(Some(1)), self.p.gas.temperature().value(), side)
    }
    /// The solute's push on the membrane, measured.
    pub fn push(&self) -> Q<Megapascal> {
        MPA * self.p.gas.m().membrane_pressure()
    }
}

impl Model for Osmosis {
    fn set(&mut self, values: &[f64]) {
        let (n, t) = (
            SOLUTE.read(values).value() as usize,
            TEMPERATURE.read(values),
        );
        if t != self.p.gas.temperature() {
            self.p.gas.set_t(t);
            let m = self.p.gas.mm();
            m.pressing = 0.;
            m.span = 0.;
        }
        if n != self.solute {
            self.solute = n;
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.on {
            self.on = on;
            self.p.gas.mm().membrane = on.then_some(4.);
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let m = self.p.gas.mm();
        for h in crate::ticks(dt.at_most(0.1) * 6., crate::step!(FINE)) {
            m.tick(h);
        }
        self.p.gas.read();
    }
    fn observables(&self) -> Vec<Observable> {
        let m = self.p.gas.m();
        let right = m
            .balls
            .iter()
            .filter(|b| b.kind == 1 && b.p[0] > 4.)
            .count() as u64;
        let push = Row::new("solute's push on the membrane", self.push())
            .against(self.law())
            .row();
        vec![
            // No time counted since the solute was put in: no push measured.
            push.waiting_if(m.span <= 0.),
            Count::new("solute on the right", right, "particles").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.p.gas.m().draw_box(stage, 0.105, |b, _| {
            if b.kind == 1 { ink::WARM } else { ink::COOL }
        });
        kit::note(stage, "orange solute cannot pass the gold membrane");
    }
    fn plot(&self) -> Plot {
        let t = self.p.gas.temperature().value();
        let m = self.p.gas.m();
        let side =
            (m.size[0] - 4. - m.radius) * (m.size[1] - 2. * m.radius) * (m.size[2] - 2. * m.radius);
        let law = curve(0., 130., 2, |n| {
            self.p.gas.m().ideal(n as usize, t, side).value()
        });
        Plot {
            x: Axis::new("solute particles", 0., 130.),
            y: Axis::new(
                "push on the membrane",
                0.,
                m.ideal(130, t, side).value() * 1.2,
            )
            .of::<crate::units::Megapascal>(),
            series: vec![
                Series::theory("the law", Trace::Line, law),
                Series::measured(
                    "measured",
                    Trace::Dots,
                    vec![[m.count(Some(1)) as f64, m.membrane_pressure()]],
                    ink::WARM,
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pressure", &self.p)]
    }
    /// The water and the solute in their box in three dimensions, each molecule where it is
    /// (water blue, solute orange), the membrane across it with its pores, which water
    /// passes and the solute does not.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.p.gas.m();
        let mut s = super::box3d::solid(
            m,
            |b| (if b.kind == 1 { 3. } else { 2. }, 0.),
            &[],
            0.,
            super::box3d::view(false),
        );
        if let Some(x) = m.membrane {
            let at = super::box3d::place(m, [x, m.size[1], m.size[2] / 2.]);
            s.label([at[0], at[1] + 0.15, at[2]], "membrane", ink::GOLD);
        }
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "solute's push on the membrane {} MPa",
                crate::short(m.membrane_pressure())
            ),
            ink::INK,
            Anchor::Start,
        );
        s.flat.tag([0.06, 0.93], "water", ink::COOL, Anchor::Start);
        s.flat.tag([0.2, 0.93], "solute", ink::WARM, Anchor::Start);
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(p);
}

pub const OSMOSIS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("osmotic-pressure"),
    params: OSM_PARAMS,
    switches: &[Switch::term("the membrane", &["solute's push on the membrane"]).after(120.)],
    inside: &[crate::Inside::new("pressure", 0, &["solute's push on the membrane"]).after(120.)],
    poke: Some("Solute back to the right"),
    ..super::spine::lens_of("osmosis", "5A", |seed| Box::new(Osmosis::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_solute_pushes_on_the_membrane_as_van_t_hoff_says() {
        let mut o = Osmosis::new(5);
        // Equipartition: held apart by the membrane, solute and water keep one temperature (at
        // the gas's own tick the solute ran about 11 % warmer).
        let (mut solute, mut water) = (0., 0.);
        for k in 0..2000 {
            o.step(crate::dt!(0.1));
            if k % 10 == 0 {
                solute += o.p.gas.m().temperature(Some(1)) / 200.;
                water += o.p.gas.m().temperature(Some(0)) / 200.;
            }
        }
        assert!((solute / water - 1.).abs() < 0.06, "{solute} {water}");
        let got = o.p.gas.m().membrane_pressure();
        assert!(
            (got / o.law().value() - 1.).abs() < 0.08,
            "{got} {:?}",
            o.law()
        );
        o.switch(0, false);
        for _ in 0..500 {
            o.step(crate::dt!(0.1));
        }
        assert!(o.p.gas.m().membrane_pressure() < o.law().value() * 0.02);
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_membrane_stands_where_the_model_has_it_and_each_kind_wears_its_ink() {
        let o = Osmosis::new(3);
        let s = o.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let m = o.p.gas.m();
        let x = m.membrane.unwrap_or(-1.);
        assert_eq!(d(5), 1.);
        assert_eq!(d(4), crate::chem::box3d::place(m, [x, 0., 0.])[0]);
        let first = crate::chem::box3d::BALLS;
        for (slot, i) in crate::chem::box3d::order(m).into_iter().enumerate() {
            let b = &m.balls[i];
            assert_eq!(d(first + 5 * slot + 3), if b.kind == 1 { 3. } else { 2. });
        }
    }
}
