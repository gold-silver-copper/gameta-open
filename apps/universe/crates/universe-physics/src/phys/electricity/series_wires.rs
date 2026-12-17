//! Three more: two wires end to end sharing a voltage, a form of a gene lost or kept by
//! chance alone, and how often an interval round a sample's mean holds the truth.

use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::plus;
use crate::phys::Wire;
use crate::phys::{WIRE_DENSITY, circuit_loop, drift, nice, wire_amperes, wire_ohms, wire_time};
use crate::units::count::{Sites, Steps};
use crate::units::*;
use crate::{Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// One stretch of steps read: when, the voltage across the first wire, and the current each
/// wire carried, electrons a step.
type Read = (Q<Steps>, Q<Volt>, (f64, f64));

/// Two wires end to end across one battery: the place where they join charges up until as
/// much flows into it as out of it, and the voltage is then shared as the resistances.
#[derive(Clone)]
pub struct InSeries {
    pub first: Wire,
    pub second: Wire,
    pub volts: Q<Volt>,
    /// The voltage across the first wire: the join's charge moves it.
    pub across: Q<Volt>,
    pub joined: bool,
    /// How far each wire's electrons had gone when last read, and the first's steps then.
    pub marks: (Q<Sites>, Q<Sites>, u64),
    /// The current each carried over the last steps read, electrons a step.
    flows: (f64, f64),
    pub time: Q<Steps>,
    /// Each stretch of steps read.
    pub trace: crate::Tape<Read>,
    /// The part of a tick owed to the next frame.
    clock: crate::Carry,
}

const BATTERY: Slider<Volt> = Slider::new(0, Range::new("battery", 2., 10., 8.).sym("V"));
const FIRST: Slider<Sites> = Slider::new(
    1,
    Range::new("first wire's length", 100., 400., 300.).whole(),
);
const SECOND: Slider<Sites> = Slider::new(
    2,
    Range::new("second wire's length", 100., 400., 100.).whole(),
);

pub const SERIES_PARAMS: &[Param] = &[BATTERY.param, FIRST.param, SECOND.param];

static LAW: crate::law::Law = crate::law::Law::new("series-wires");

/// Two wires end to end, as a law called: the one resistance they make, the current through
/// both meeting each in turn, R₁ + R₂, by addition's own law.
pub fn in_series(r1: Q<Ohm>, r2: Q<Ohm>) -> Q<Ohm> {
    LAW.gives(plus(r1, r2))
}

impl InSeries {
    /// The current through each wire, its sites a tick.
    pub fn flows(&self) -> (f64, f64) {
        self.flows
    }
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            first: Wire::new(seed),
            second: Wire::new(seed + 1),
            volts: BATTERY.start(),
            across: BATTERY.start() / 2.,
            joined: true,
            marks: (Q::new(0.), Q::new(0.), 0),
            flows: (0., 0.),
            time: Q::new(0.),
            trace: crate::Tape::new(600),
            clock: crate::Carry::default(),
        };
        s.lay(FIRST.start().value(), SECOND.start().value());
        s
    }
    /// Both wires laid afresh, `a` and `b` sites long, of one metal: as many electrons a site.
    pub fn lay(&mut self, a: f64, b: f64) {
        let half = (self.volts / 2.).value();
        self.first.set(&[half, (WIRE_DENSITY * a).round(), a]);
        self.second.set(&[half, (WIRE_DENSITY * b).round(), b]);
        self.across = self.volts / 2.;
        self.lean();
        self.marks = (self.first.gone(), self.second.gone(), self.first.ticks);
        self.flows = (0., 0.);
        self.time = Q::new(0.);
        self.trace.clear();
        self.clock = crate::Carry::default();
    }
    pub fn lean(&mut self) {
        self.first.lean(self.across);
        self.second.lean(self.volts - self.across);
    }
    /// The law: the first wire's share of the voltage is its share of the resistance.
    pub fn law(&self) -> Q<Volt> {
        let (a, b) = (self.first.resistance(), self.second.resistance());
        self.volts * (a / (a + b))
    }
    /// The law: the current through both, V / (R₁ + R₂), electrons a step.
    pub fn law_current(&self) -> f64 {
        self.volts.value() / (self.first.resistance() + self.second.resistance())
    }
    /// Whether the reads' later half (what the rows average) began after the join had filled:
    /// each read moves the voltage across the first wire by 0.6·(I₁ − I₂), so it comes to the
    /// law at 0.6·(1/R₁ + 1/R₂) a read, within 1 % (e⁻⁵) after five of those times; twice that
    /// many reads. (Unjoined, nothing fills: read from the first.)
    pub fn filled(&self) -> bool {
        let k = 0.6 * (1. / self.first.resistance() + 1. / self.second.resistance());
        !self.trace.is_empty() && (!self.joined || self.trace.len() as f64 * k >= 10.)
    }
    /// Run `ticks` steps of both wires; every few, the join's charge moves the voltages.
    pub fn advance(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.first.tick();
            self.second.tick();
            if self.first.ticks < self.marks.2 {
                // A wire's count was started afresh beneath (an ingredient changed inside).
                self.marks = (self.first.gone(), self.second.gone(), self.first.ticks);
            }
            let passed = self.first.ticks - self.marks.2;
            if passed >= 40 {
                // The current in each wire over these steps: how far its electrons went.
                let (a, b) = (self.first.gone(), self.second.gone());
                let flow = |now: Q<Sites>, before: Q<Sites>, length: f64| {
                    (now - before).value() / length / passed as f64
                };
                self.flows = (
                    flow(a, self.marks.0, self.first.length.value()),
                    flow(b, self.marks.1, self.second.length.value()),
                );
                self.marks = (a, b, self.first.ticks);
                if self.joined {
                    // More in than out: the join fills, and takes voltage from the first wire.
                    let more = self.flows.0 - self.flows.1;
                    let moved: Q<Volt> = Q::new(0.6) * more;
                    self.across = (self.across - moved).max(self.volts * 0.).min(self.volts);
                    self.lean();
                }
                self.time = self.time + Q::<Steps>::new(1.) * passed as f64;
                self.trace.push((self.time, self.across, self.flows));
            }
        }
    }
}

impl Model for InSeries {
    fn set(&mut self, values: &[f64]) {
        let v = (
            BATTERY.read(values),
            FIRST.read(values).value(),
            SECOND.read(values).value(),
        );
        if v != (
            self.volts,
            self.first.length.value(),
            self.second.length.value(),
        ) {
            self.volts = v.0;
            self.lay(v.1, v.2);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.joined {
            self.joined = on;
            let (a, b) = (self.first.length.value(), self.second.length.value());
            self.lay(a, b);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let ticks = crate::kit::trials(&mut self.clock, dt, crate::rate!(480.));
        self.advance(ticks);
    }
    fn observables(&self) -> Vec<Observable> {
        // Averaged over the later half of what has been seen, to smooth the electrons' chance.
        let late = self.trace.to_vec().split_off(self.trace.len() / 2);
        let n = late.len().max(1) as f64;
        let mean = if late.is_empty() {
            self.across
        } else {
            late.iter().fold(self.volts * 0., |a, p| a + p.1) / n
        };
        let (i1, i2) = late
            .iter()
            .fold((0., 0.), |a, p| (a.0 + p.2.0 / n, a.1 + p.2.1 / n));
        // Each wire's resistance as measured, its voltage over its current, in ohms.
        let measured = |v: Q<Volt>, i: f64| wire_ohms(v.value() / i.max(1e-12)).to::<Ohm>();
        let both = in_series(measured(mean, i1), measured(self.volts - mean, i2));
        let law = wire_ohms(self.first.resistance() + self.second.resistance());
        let spread: Q<Volt> = Q::new(0.15);
        let rows = vec![
            Row::new("across the first wire", mean)
                .against(self.law())
                .spread(spread)
                .row(),
            Row::new("across the second wire", self.volts - mean)
                .against(self.volts - self.law())
                .spread(spread)
                .row(),
            Row::new("through the first", wire_amperes(self.flows.0))
                .against(wire_amperes(self.law_current()))
                .spread(wire_amperes(0.12))
                .row(),
            Row::new("through the second", wire_amperes(self.flows.1))
                .against(wire_amperes(self.law_current()))
                .spread(wire_amperes(0.2))
                .row(),
            Row::new("each wire's V / I, added", both.to::<Kiloohm>())
                .against(law)
                .row(),
        ];
        // No stretch of steps counted since the wires were laid, or the later half of the
        // reads still holds the join filling: nothing measured yet.
        if !self.filled() {
            rows.into_iter().map(Observable::waiting).collect()
        } else {
            rows
        }
    }
    fn draw(&self, stage: &mut Stage) {
        // The two wires end to end, each magnified and as long as it is; round them the
        // circuit: the battery, an ammeter reading the current through the first wire (a gold
        // tick at V / (R₁ + R₂)), and a voltmeter across each wire reading the voltage the
        // join's charge leaves it (a gold tick at its share of the resistance).
        let total = (self.first.length.value() + self.second.length.value()) as f32;
        let (x0, x1, y) = (0.24f32, 1.36f32, 0.3f32);
        let join = x0 + (x1 - x0) * self.first.length.value() as f32 / total;
        let full = nice(self.law_current() * 2.);
        let flow = (self.flows.0 / full).clamp(0., 1.) as f32;
        circuit_loop(stage, [x0, y], [x1, y], 0.82, flow);
        kit::Battery {
            from: [0.62, 0.82],
            to: [0.98, 0.82],
            volts: self.volts.value(),
        }
        .draw(stage);
        self.first
            .draw_wire(stage, [x0, y - 0.1], [join - 0.005, y + 0.1], ink::COOL, 2);
        self.second
            .draw_wire(stage, [join + 0.005, y - 0.1], [x1, y + 0.1], ink::WARM, 2);
        stage.line(
            [join, y - 0.13],
            [join, y + 0.13],
            0.003,
            ink::GOLD,
            1.,
            0.6,
        );
        let (now, law) = (wire_amperes(self.flows.0), wire_amperes(self.law_current()));
        kit::Dial::of(
            ([0.12, 0.56], 0.085),
            wire_amperes(full),
            now,
            Some(law),
            ink::COOL,
        )
        .named("mA")
        .draw(stage);
        for (from, to, v, law, c) in [
            (x0, join, self.across, self.law(), ink::COOL),
            (
                join,
                x1,
                self.volts - self.across,
                self.volts - self.law(),
                ink::WARM,
            ),
        ] {
            let at = [(from + to) / 2., 0.58];
            for x in [from + 0.01, to - 0.01] {
                stage.line(
                    [x, y + 0.1],
                    [at[0], at[1] - 0.08],
                    kit::pen::HAIR,
                    ink::DIM,
                    0.8,
                    0.,
                );
            }
            kit::Dial::of((at, 0.075), Q::<Volt>::new(10.), v, Some(law), c)
                .named("V")
                .draw(stage);
        }
        drift(stage, [0.8, y - 0.14], self.flows.0);
    }
    fn plot(&self) -> Plot {
        let t0 = self.trace.first().map_or(0., |p| p.0.value());
        let t1 = self.time.value().max(t0 + 1.);
        let (t0, t1) = (wire_time(t0).value(), wire_time(t1).value());
        Graph::<Picosecond, Volt>::new(
            Axis::new("time", t0, t1),
            Axis::new("across the first wire", 0., self.volts.value() * 1.05),
        )
        .level("the law", self.law())
        .measured(
            "the join's voltage",
            Trace::Line,
            self.trace.iter().map(|p| (wire_time(p.0.value()), p.1)),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        let (a, b) = (self.first.length.value(), self.second.length.value());
        self.lay(a, b);
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let total = (self.first.length.value() + self.second.length.value()) as f32;
        let join = 0.2 + 1.2 * self.first.length.value() as f32 / total;
        vec![
            Some([(0.2 + join) / 2., 0.5]),
            Some([(join + 1.4) / 2., 0.5]),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("ohm", &self.first), ("ohm", &self.second)]
    }
    crate::inside!(first, second);
}

pub const IN_SERIES: Lens = Lens {
    scale: Some(-2),
    formula: Some("ohms-law"),
    params: SERIES_PARAMS,
    switches: &[Switch::term(
        "the join's charge moving the voltages",
        &["across the first wire", "across the second wire"],
    )],
    // The collisions taken away in both wires (one part, used twice): the current runs away
    // in each; the voltages, shared alike, need not move.
    inside: &[crate::Inside::new(
        "ohm",
        0,
        &["through the first", "through the second"],
    )],
    poke: Some("Join them afresh"),
    ..crate::phys::spine::lens_of("series-wires", "4C", |seed| Box::new(InSeries::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a screen of any frame rate runs the wires 480 ticks, to one.
    #[test]
    fn a_fast_screen_ticks_the_wires_as_often_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut m = InSeries::new(1);

            let before = m.first.ticks as f64;
            for _ in 0..hz {
                m.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let ran = m.first.ticks as f64 - before;
            assert!((ran - 480.).abs() <= 1., "{hz} Hz: {ran}");
        }
    }

    #[test]
    fn two_wires_end_to_end_share_the_voltage_as_their_resistances() {
        let mut s = InSeries::new(3);
        s.advance(40_000);
        let late: Vec<f64> = s
            .trace
            .iter()
            .skip(s.trace.len() / 2)
            .map(|p| p.1.value())
            .collect();
        let mean = late.iter().sum::<f64>() / late.len() as f64;
        let law = s.law().value();
        assert!((law - 6.).abs() < 1e-9, "{law}");
        assert!((mean - law).abs() < 0.4, "{mean}");
        // Each wire's measured V / I, added by addition's own law, is the two resistances'
        // sum; with addition giving a wrong sum it is not.
        let added = |s: &InSeries| {
            let o = s.observables();
            let row = o.iter().find(|o| o.name() == "each wire's V / I, added");
            row.and_then(Observable::off).unwrap_or(1.)
        };
        assert!(added(&s) <= 0.05, "{}", added(&s));
        assert!(crate::law::wrong("addition", || added(&s)) > 0.2);
        // Without the join's charge moving them the voltages stay as they were set, and the
        // two currents differ.
        let mut loose = InSeries::new(3);
        loose.switch(0, false);
        loose.advance(8000);
        assert!((loose.across.value() - 4.).abs() < 1e-9);
        assert!(loose.flows.1 > 1.8 * loose.flows.0, "{:?}", loose.flows);
    }
}
