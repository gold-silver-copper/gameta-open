use crate::Row;
use crate::Switch;
use crate::algebra::{Build, Form, N};
use crate::kit;
use crate::kit::Graph;
use crate::law::Law;
use crate::math::probability::{mean, mean_so_far_of};
use crate::phys::energy::momentum;
use crate::phys::fluids::density_from;
use crate::phys::*;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Slider, Stage, Trace, ink};

/// The volume `n` moles of a gas at `t` fill at the pressure `p`: V = n·R·T/p.
fn volume_in<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, Amount>,
    t: N<'b, Temperature>,
    p: N<'b, crate::units::Pressure>,
) -> N<'b, Volume> {
    let r = b.constant::<JoulePerMoleKelvin>(constants::GAS.value(), "R");
    b.mul3(n, r, t) / p
}

/// The ideal gas law, as a part of another lens's form: the volume `n` moles of a gas at `t`
/// fill under the pressure `p`, V = n·R·T/p, marked there as this lens.
pub fn ideal_volume<'b, T: Unit>(
    b: &'b Build<T>,
    n: N<'b, Amount>,
    t: N<'b, Temperature>,
    p: N<'b, crate::units::Pressure>,
) -> N<'b, Volume> {
    b.part("pressure", "the gas's volume, n·R·T/p", 0., || {
        volume_in(b, n, t, p)
    })
}

/// [`ideal_volume`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let (n, t) = (
        b.constant::<Mole>(0.04, "n"),
        b.constant::<Kelvin>(300., "T"),
    );
    ideal_volume(&b, n, t, b.constant::<Kilopascal>(100., "p"));
    b.finish()
}

static LAW: Law = Law::new("pressure");

/// The ideal gas law, as a law called: the pressure (Pa) of `n` moles of a gas at `t` (K) in
/// the volume `v` (m³), n·R·T/V.
pub fn ideal_pressure(n: f64, t: f64, v: f64) -> f64 {
    LAW.gives(n * constants::GAS.value() * t / v)
}

/// A gas pushing on a wall it can move: pressure from impacts.
#[derive(Clone)]
pub struct Pressure {
    pub gas: GasSpeeds,
    pub moving: bool,
    /// The pressure on the lid each step since the settings last changed.
    pub felt: crate::Tape<Q<Megapascal>>,
}

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(0, Range::new("temperature", 100., 1000., 300.).sym("T"));
const VOLUME: Slider<CubicNanometre> =
    Slider::new(1, Range::new("volume", 220., 690., 456.533).sym("V"));

pub const PRESS_PARAMS: &[Param] = &[TEMPERATURE.param, VOLUME.param];

impl Pressure {
    /// The gas's temperature set to `t`: its molecules sped or slowed to it while they move,
    /// only its mark while the motion is taken away. Whether it changed.
    pub fn retune(&mut self, t: Q<Kelvin>) -> bool {
        let changed = t != self.gas.t;
        if self.moving {
            self.gas.set_t(t);
        } else {
            self.gas.t = t;
        }
        changed
    }
    /// Every molecule at the speed of the temperature for its mass, none moving while the
    /// motion is taken away.
    pub fn speed_all(&mut self) {
        let (t, moving) = (self.gas.t.value(), self.moving);
        let m = self.gas.mm();
        m.one_speed(t, None);
        if !moving {
            for b in &mut m.balls {
                b.v = [0.; 3];
            }
        }
    }
    pub fn new(seed: u64) -> Self {
        // The gas has settled into its speeds before the lid is watched.
        let mut gas = GasSpeeds::new(seed);
        gas.advance(crate::dt!(60.));
        Self {
            gas,
            moving: true,
            felt: crate::Tape::new(1200),
        }
    }
    /// The ideal gas law's pressure at the temperature asked for.
    pub fn law(&self) -> Q<Megapascal> {
        let m = self.gas.m();
        // At the temperature of the motion (a holder may warm or cool the gas); with the
        // motion taken away, at the temperature asked for.
        let t = if self.moving {
            m.motion_temperature(None)
        } else {
            self.gas.temperature()
        }
        .value();
        match m.membrane {
            // A membrane across the box: the lid feels only what is between it and the lid.
            Some(x) => {
                let n = m.balls.iter().filter(|b| b.p[0] > x).count();
                let r2 = 2. * m.radius;
                let v = (m.size[0] - x - r2).max(1e-9) * (m.size[1] - r2) * (m.size[2] - r2);
                m.ideal(n, t, v)
            }
            None => m.ideal(m.balls.len(), t, m.volume()),
        }
    }
    /// The gauge: the pressure on the lid, a gold tick at the ideal gas law, a scale to the
    /// plot's top.
    pub fn dial(&self) -> kit::Dial {
        let m = self.gas.m();
        let v_of = |l: f64| {
            (l - 2. * m.radius) * (m.size[1] - 2. * m.radius) * (m.size[2] - 2. * m.radius)
        };
        let top = nice_end(m.ideal(m.balls.len(), 1000., v_of(4.)) * 0.6);
        let at = ([PRESS_LEFT + 0.16, 0.18], 0.13);
        kit::Dial::of(at, top, m.lid_pressure(), Some(self.law()), ink::COOL)
    }
}

/// The cylinder's fixed end and top on the stage, and stage units a nanometre.
const PRESS_LEFT: f32 = 0.3;
const PRESS_TOP: f32 = 0.36;
const PRESS_SCALE: f64 = 0.07;

/// A scale's end: `v` rounded up to 1, 2 or 5 times a power of ten.
pub fn nice(v: f64) -> f64 {
    if v <= 0. || !v.is_finite() {
        return 1.;
    }
    let e = 10f64.powf(v.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .map(|k| k * e)
        .find(|x| *x >= v)
        .unwrap_or(10. * e)
}

fn press_x(nm: f64) -> f32 {
    PRESS_LEFT + (nm * PRESS_SCALE) as f32
}

/// The box's length that gives the centres `v` to move in, its other sides as they are.
fn length_for(m: &Molecules, v: Q<CubicNanometre>) -> f64 {
    let r2 = 2. * m.radius;
    v.value() / ((m.size[1] - r2) * (m.size[2] - r2)) + r2
}

impl Model for Pressure {
    fn set(&mut self, values: &[f64]) {
        if self.retune(TEMPERATURE.read(values)) {
            self.felt.clear();
        }
        let l = length_for(self.gas.m(), VOLUME.read(values));
        if (l - self.gas.m().size[0]).abs() > 1e-9 {
            self.felt.clear();
            let m = self.gas.mm();
            m.size[0] = l;
            let hi = l - m.radius;
            for b in &mut m.balls {
                if b.p[0] > hi {
                    b.p[0] = hi;
                }
            }
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.moving {
            self.moving = on;
            self.felt.clear();
            if on {
                let t = self.gas.t;
                self.gas.t = Q::new(0.);
                self.gas.mm().one_speed(t.value(), None);
                self.gas.set_t(t);
            } else {
                for b in &mut self.gas.mm().balls {
                    b.v = [0.; 3];
                }
            }
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.gas.advance(dt.at_most(0.1) * 6.);
        // A frame of no time feels nothing more.
        if dt > crate::Dt::ZERO {
            let felt = self.gas.m().lid_pressure();
            self.felt.push(felt);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let m = self.gas.m();
        // Each molecule's momentum along the lid's way (momentum's own law) times its speed that
        // way, their mean (expectation's own), times how many there are a cubic metre (the
        // gas's density over a molecule's mass, density's own law): the push on the lid.
        let kg = |b: &crate::phys::Ball| m.mass_of(b) / 1000. / crate::phys::AVOGADRO;
        let each: Vec<f64> = m
            .balls
            .iter()
            .map(|b| {
                let vx = m.along(b, 0).value();
                let [px] = momentum(Q::from_si(kg(b)), QV::new([vx])).values();
                px * vx
            })
            .collect();
        let masses: Vec<f64> = m.balls.iter().map(kg).collect();
        let volume = m.space().to::<CubicMetre>().value();
        // A molecule's mass, the gas's over their count.
        let one = masses.iter().sum::<f64>() / masses.len().max(1) as f64;
        let per_m3 = density_from(masses.iter().sum(), volume) / one.max(1e-40);
        let kinetic = Q::<Pascal>::from_si(per_m3 * mean(&each)).to::<Megapascal>();
        // The pressure felt step by step, its mean so far (the law of large numbers' own):
        // nothing felt yet (started or set, not stepped since) is no mean.
        let so_far = Row::new(
            "pressure on the lid, its mean so far",
            // The law's number, in megapascals (SI by construction: 1e6 Pa each).
            Q::<Megapascal>::from_si(
                mean_so_far_of(&self.felt.iter().map(|p| p.value()).collect::<Vec<_>>()) * 1e6,
            ),
        )
        .against(self.law())
        .row();
        vec![
            Row::new("pressure on the lid", m.lid_pressure())
                .against(self.law())
                .row(),
            Row::new("pressure, by the molecules' momentum", kinetic)
                .against(self.law())
                .row(),
            if self.felt.is_empty() {
                so_far.waiting()
            } else {
                so_far
            },
            Row::new("molecules", m.molecules(None)).row(),
            Row::new("temperature of the motion", m.motion_temperature(None)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A glass cylinder seen from the side, its left end fixed and its right end the
        // piston at the model's lid; the molecules where the model has them, nearer ones
        // larger and brighter; a gauge on the cylinder reading the pressure on the lid.
        let m = self.gas.m();
        let top = top_speed(self.gas.t, m.first_mass());
        let (y0, y1) = (PRESS_TOP, PRESS_TOP + (m.size[1] * PRESS_SCALE) as f32);
        let lid = press_x(m.size[0]);
        let end = press_x(12.) + 0.02;
        kit::glass(stage, [PRESS_LEFT - 0.01, y0 - 0.01], [end, y1 + 0.01]);
        kit::support(
            stage,
            [PRESS_LEFT - 0.012, y0 - 0.03],
            [PRESS_LEFT - 0.012, y1 + 0.03],
            -1.,
        );
        let mut order: Vec<&Ball> = m.balls.iter().collect();
        order.sort_by(|a, b| b.p[2].total_cmp(&a.p[2]));
        for b in order {
            let near = 1. - (b.p[2] / m.size[2].max(1e-9)) as f32;
            let at = [press_x(b.p[0]), y0 + (b.p[1] * PRESS_SCALE) as f32];
            let speed = dot(b.v, b.v).sqrt();
            let r = (m.radius * PRESS_SCALE) as f32 * (0.8 + 0.4 * near);
            stage.disc(
                at,
                r,
                ink::heat((speed / top) as f32),
                0.35 + 0.65 * near,
                0.25,
            );
        }
        // The piston and its rod.
        kit::block(
            stage,
            [lid, y0 - 0.004],
            [lid + 0.035, y1 + 0.004],
            ink::MUTED,
            0.,
        );
        let mid = (y0 + y1) / 2.;
        stage.line(
            [lid + 0.035, mid],
            [1.56, mid],
            kit::pen::BOLD * 1.6,
            kit::shade(ink::MUTED, 0.3),
            1.,
            0.,
        );
        stage.line(
            [lid + 0.035, mid - 0.004],
            [1.56, mid - 0.004],
            kit::pen::HAIR,
            kit::light(ink::MUTED, 0.5),
            0.7,
            0.,
        );
        // The gauge on its stem, reading the lid's pressure, a gold tick at the ideal gas law.
        let dial = self.dial();
        stage.line(
            [dial.at[0], dial.at[1] + 0.12],
            [dial.at[0], y0 - 0.01],
            kit::pen::BOLD,
            kit::shade(ink::MUTED, 0.35),
            1.,
            0.,
        );
        dial.draw(stage);
        kit::readout(
            stage,
            [(PRESS_LEFT + lid) / 2., y1 + 0.05],
            format!("{} nm³", crate::short(m.volume())),
            ink::MUTED,
        );
        stage.tag([1.54, 0.07], "drag the lid", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        // Pressure against volume: the law's hyperbola at this temperature, and now.
        let m = self.gas.m();
        let n = m.balls.len();
        let t = if self.moving {
            m.motion_temperature(None)
        } else {
            self.gas.temperature()
        }
        .value();
        let v_of = |l: f64| {
            (l - 2. * m.radius) * (m.size[1] - 2. * m.radius) * (m.size[2] - 2. * m.radius)
        };
        let (v0, v1) = (v_of(4.), v_of(12.));
        let top = m.ideal(n, 1000., v0).value();
        Graph::<CubicNanometre, Megapascal>::new(
            Axis::new("volume", v0 * 0.9, v1 * 1.05),
            Axis::new("pressure", 0., top * 0.6),
        )
        .law(|v| m.ideal(n, t, v.value()))
        .measured(
            "measured",
            Trace::Dots,
            [(m.space(), m.lid_pressure())],
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.gas.poke();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        let m = self.gas.m();
        // The lid follows the pointer along the cylinder; the slider is the volume it leaves.
        let l = f64::from(at[0] - PRESS_LEFT) / PRESS_SCALE;
        let y1 = PRESS_TOP + (m.size[1] * PRESS_SCALE) as f32;
        let r2 = 2. * m.radius;
        let v = (l - r2) * (m.size[1] - r2) * (m.size[2] - r2);
        (l > 3. && (PRESS_TOP - 0.05..y1 + 0.05).contains(&at[1])).then_some((1, v))
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gas-speeds", &self.gas)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let m = self.gas.m();
        let y = PRESS_TOP + (m.size[1] * PRESS_SCALE / 2.) as f32;
        vec![Some([(PRESS_LEFT + press_x(m.size[0])) / 2., y])]
    }
    crate::inside!(gas);
}

pub const PRESSURE: crate::Lens = crate::Lens {
    scale: Some(-8),
    formula: Some("ideal-gas"),
    params: PRESS_PARAMS,
    switches: &[Switch::part("thermal motion", "gas-speeds", &["pressure on the lid"]).after(40.)],
    binds: &[crate::Bind::same("gas-speeds", 0, 0)],
    offer: Some(offered),
    poke: Some("One speed for all"),
    ..crate::phys::spine::lens_of("pressure", "4B", |seed| Box::new(Pressure::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of no time feels nothing more on the lid.
    #[test]
    fn a_frame_of_no_time_feels_nothing_more() {
        let mut p = Pressure::new(3);
        p.step(crate::dt!(1. / 60.));
        let n = p.felt.len();
        p.step(crate::dt!(0.));
        assert_eq!(p.felt.len(), n);
    }
    #[test]
    fn the_lid_feels_the_ideal_gas_law_and_nothing_without_motion() {
        let mut p = Pressure::new(3);
        p.set(&[500., 7.7 * 7.7 * 5.7]);
        p.gas.advance(crate::dt!(300.));
        assert!((p.gas.m().size[0] - 6.).abs() < 1e-9);
        let (got, law) = (p.gas.m().piston_pressure(), p.law().value());
        assert!(got > law * 0.9 && got < law * 1.15, "{got} against {law}");
        let dial = p.dial();
        assert_eq!(dial.value, got);
        assert_eq!(dial.law, Some(law));
        assert!(dial.max >= law && dial.angle(dial.value) < dial.angle(0.));
        p.switch(0, false);
        p.gas.advance(crate::dt!(300.));
        assert!(p.gas.m().piston_pressure() < law * 0.01);
    }
}
