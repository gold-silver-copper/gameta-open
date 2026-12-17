use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::fraction;
use crate::phys::nice;
use crate::phys::*;
use crate::units::count::Sites;
use crate::units::*;
use crate::{Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// Two wires side by side under one voltage, each the Ohm lens's very wire: the currents
/// they carry add, so together they pass more than either, as one wire of resistance
/// R₁R₂ / (R₁ + R₂). Take the collisions out of both and neither keeps to Ohm, nor the pair.
#[derive(Clone)]
pub struct Parallel {
    pub a: Wire,
    pub b: Wire,
    /// The voltages tried and the current both carried, electrons a step.
    tried: Vec<(Q<Volt>, f64)>,
}

const VOLTAGE: Slider<Volt> = Slider::new(0, Range::new("voltage", 0., 6., 4.));
const FIRST: Slider<Sites> = Slider::new(
    1,
    Range::new("first wire's length", 100., 400., 200.).whole(),
);
const SECOND: Slider<Sites> = Slider::new(
    2,
    Range::new("second wire's length", 100., 400., 300.).whole(),
);

pub const PARALLEL_PARAMS: &[Param] = &[VOLTAGE.param, FIRST.param, SECOND.param];

static LAW: crate::law::Law = crate::law::Law::new("parallel-wires");

/// Two wires side by side, as a law called: the one resistance they make, their currents
/// added, R₁·R₂/(R₁ + R₂).
pub fn in_parallel(r1: Q<Ohm>, r2: Q<Ohm>) -> Q<Ohm> {
    LAW.gives((r1 * r2 / (r1 + r2)).to())
}

/// The wires' electrons and length, of one metal: as many electrons a site.
fn cut(volts: Q<Volt>, sites: f64) -> [f64; 3] {
    [volts.value(), (WIRE_DENSITY * sites).round(), sites]
}

impl Parallel {
    pub fn new(seed: u64) -> Self {
        let mut p = Self {
            a: Wire::new(seed),
            b: Wire::new(seed ^ 0x5a5a),
            tried: Vec::new(),
        };
        p.b.set(&cut(VOLTAGE.start(), SECOND.start().value()));
        p
    }
    /// Both wires' current, electrons a step, measured.
    pub fn measured(&self) -> f64 {
        self.a.measured() + self.b.measured()
    }
    /// The pair's resistance from the two wires': R₁R₂ / (R₁ + R₂), worked apart from the
    /// pair's law it checks.
    pub fn resistance(&self) -> f64 {
        let (r1, r2) = (self.a.resistance(), self.b.resistance());
        r1 * r2 / (r1 + r2)
    }
    pub fn law(&self) -> f64 {
        self.a.volts.value() / self.resistance()
    }
    pub fn tick(&mut self) {
        self.a.tick();
        self.b.tick();
    }
}

impl Model for Parallel {
    fn set(&mut self, values: &[f64]) {
        let v = VOLTAGE.read(values);
        let (l1, l2) = (FIRST.read(values).value(), SECOND.read(values).value());
        if (l1, l2) != (self.a.length.value(), self.b.length.value()) {
            self.tried.clear();
        }
        self.a.set(&cut(v, l1));
        self.b.set(&cut(v, l2));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.a.collisions {
            self.a.switch(0, on);
            self.b.switch(0, on);
            self.tried.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Both wires counted over the same steps: they are started again together.
        self.a.step(dt);
        self.b.step(dt);
        if self.a.ticks != self.b.ticks {
            self.a.spread();
            self.b.spread();
        }
        if self.a.ticks > 400 {
            let (v, i) = (self.a.volts, self.measured());
            self.tried.retain(|q| (q.0 - v).abs() > Q::new(0.1));
            self.tried.push((v, i));
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // No step counted since the count was started: nothing measured yet.
        let fresh = self.a.ticks == 0 || self.b.ticks == 0;
        let mut out: Vec<Observable> = [
            Row::new("first wire", wire_amperes(self.a.measured()))
                .against(wire_amperes(self.a.law()))
                .row(),
            Row::new("second wire", wire_amperes(self.b.measured()))
                .against(wire_amperes(self.b.law()))
                .row(),
            Row::new("both", wire_amperes(self.measured()))
                .against(wire_amperes(self.law()))
                .row(),
        ]
        .into_iter()
        .map(|o| if fresh { o.waiting() } else { o })
        .collect();
        if self.a.volts > Q::new(0.) && self.a.ticks > 400 {
            out.push(
                // The pair's resistance measured: the voltage over the current both carry, a
                // quotient by fractions' own law.
                Row::new(
                    "V / I of the pair",
                    fraction(
                        self.a.volts,
                        wire_amperes(self.measured()).max(Q::new(1e-30)),
                    )
                    .to::<Kiloohm>(),
                )
                .against(wire_ohms(self.resistance()))
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Two wires, magnified, between the same two rails, each as long as it is; the
        // battery across the rails; an ammeter in each branch and one in the main line,
        // each reading the current the model measures there (gold ticks at Ohm's law for
        // each wire and at V / R for the pair).
        let (left, right) = (0.22f32, 1.14f32);
        let ys = [0.22f32, 0.47];
        let full = nice(self.law() * 1.3);
        let flow = (self.measured() / full).clamp(0., 1.) as f32;
        let rail = |stage: &mut Stage, pts: &[[f32; 2]]| {
            stage.path(pts, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
            if flow > 0.01 {
                kit::glow_path(stage, pts, kit::pen::FINE, ink::GOLD, 0.6 * flow);
            }
        };
        rail(stage, &[[left, ys[0]], [left, 0.82], [0.62, 0.82]]);
        rail(stage, &[[0.98, 0.82], [right, 0.82], [right, ys[0]]]);
        for (w, y, c) in [(&self.a, ys[0], ink::COOL), (&self.b, ys[1], ink::WARM)] {
            let span = 0.66 * (w.length.value() / 400.) as f32;
            let x0 = (left + right) / 2. - span / 2.;
            rail(stage, &[[left, y], [x0, y]]);
            rail(stage, &[[x0 + span, y], [right, y]]);
            w.draw_wire(stage, [x0, y - 0.065], [x0 + span, y + 0.065], c, 1);
            let mut dial = w.ammeter([right + 0.12, y], full);
            dial.radius = 0.07;
            dial.color = c;
            stage.line(
                [right, y],
                [dial.at[0] - 0.065, y],
                kit::pen::HAIR,
                ink::DIM,
                0.8,
                0.,
            );
            dial.draw(stage);
        }
        kit::Battery {
            from: [0.62, 0.82],
            to: [0.98, 0.82],
            volts: self.a.volts.value(),
        }
        .draw(stage);
        let (now, law) = (wire_amperes(self.measured()), wire_amperes(self.law()));
        kit::Dial::of(
            ([0.36, 0.66], 0.075),
            wire_amperes(full),
            now,
            Some(law),
            ink::GOLD,
        )
        .named("mA")
        .draw(stage);
        stage.line(
            [0.36, 0.735],
            [0.36, 0.82],
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
    }
    fn plot(&self) -> Plot {
        let (r, r1, r2) = (self.resistance(), self.a.resistance(), self.b.resistance());
        let most = VOLTAGE.max().value();
        let top = wire_amperes(most / r * 1.3).value();
        let mut g = Graph::<Volt, Milliampere>::new(
            Axis::new("voltage", 0., most),
            Axis::new("current", 0., top.max(1e-12)),
        )
        .law_named("the pair", move |v| wire_amperes(v.value() / r))
        .law_named("each wire alone", move |v| wire_amperes(v.value() / r1))
        .law_named("each wire alone", move |v| wire_amperes(v.value() / r2))
        .measured(
            "both, measured",
            Trace::Dots,
            self.tried.iter().map(|&(v, i)| (v, wire_amperes(i))),
            ink::COOL,
        );
        if self.a.ticks > 0 {
            g = g.now((self.a.volts, wire_amperes(self.measured())), ink::GOLD);
        }
        g.done()
    }
    fn poke(&mut self) {
        self.tried.clear();
        self.a.spread();
        self.b.spread();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.32]), Some([0.8, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("ohm", &self.a), ("ohm", &self.b)]
    }
    crate::inside!(a, b);
}

pub const PARALLEL: Lens = Lens {
    scale: Some(-8),
    formula: Some("parallel-resistors"),
    params: PARALLEL_PARAMS,
    switches: &[Switch::part(
        "collisions in both",
        "ohm",
        &["first wire", "second wire", "both", "V / I of the pair"],
    )],
    poke: Some("Count again"),
    ..crate::phys::spine::lens_of("parallel-wires", "4C", |seed| Box::new(Parallel::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_wires_side_by_side_add_their_currents_and_without_collisions_do_not_keep_to_it() {
        let mut p = Parallel::new(5);
        p.set(&[6., 200., 300.]);
        for _ in 0..3000 {
            p.tick();
        }
        // The pair runs the Ohm wire beneath: each keeps to its own law, the sum to the pair's.
        assert!((p.a.measured() / p.a.law() - 1.).abs() < 0.1);
        assert!(
            (p.measured() / p.law() - 1.).abs() < 0.1,
            "{}",
            p.measured()
        );
        // Its resistance is less than either wire's; with equal wires, half of one.
        assert!(p.resistance() < p.a.resistance().min(p.b.resistance()));
        p.set(&[6., 200., 200.]);
        assert!((p.resistance() / p.a.resistance() - 0.5).abs() < 1e-9);
        // In the limit of an endless second wire, the pair is the first wire alone.
        p.set(&[6., 200., 400.]);
        let one = p.a.resistance();
        assert!(p.resistance() < one && p.resistance() > one / 2.);
        let mut free = Parallel::new(5);
        free.switch(0, false);
        for _ in 0..400 {
            free.tick();
        }
        assert!(free.measured() > 1.5 * free.law(), "{}", free.measured());
    }
}
