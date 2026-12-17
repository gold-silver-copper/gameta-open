//! An ion crossing a membrane that holds charge: ions hop through a channel
//! by chance, each hop moves a charge, the charge is a voltage, and the
//! voltage makes hops one way likelier than the other: a hop in against a hop
//! out, by the Boltzmann factor of the energy z·e·V it gains going in (its
//! own law, called), split evenly between the two ways. Where the hops balance
//! is the Nernst potential.

use crate::Row;
use crate::Switch;
use crate::kit::LawPlot;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::number::square_root_of;
use crate::phys::law;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, BOLTZMANN, CHARGE, GAS, Model, Observable, Param, Plot, Range, Rgb,
    Slider, Stage, Tape, Trace, ink,
};

/// FARADAY / R in 1/(K V).
const SECOND: Q<Second> = Q::new(1.);
pub const F_OVER_R: f64 = CHARGE * AVOGADRO / GAS;
/// Volts a net ion moved in (the membrane's capacitance, in ions).
pub const VOLTS_AN_ION: f64 = 0.0005;
/// Ions a millimolar inside, and outside (twenty times the volume).
pub const PER_MM: f64 = 100.;
pub const PER_MM_OUT: f64 = 2000.;
/// The membrane's step, s.
pub const TICK: f64 = 2e-4;
/// The membrane's seconds in each of the viewer's.
pub const PACE: f64 = 0.05;

/// One ion's two pools and its channel.
#[derive(Clone)]
pub struct Ion {
    pub m: MassAction,
    pub name: &'static str,
    pub z: f64,
    /// Hops a second for each ion at no voltage.
    pub perm: Q<PerSecond>,
    /// Ions inside when it was last filled.
    pub start_in: u64,
    pub field: bool,
    /// Its time when it was last filled: the voltage builds toward its balance from then.
    pub filled_at: Q<Second>,
}

impl Ion {
    pub fn new(
        seed: u64,
        name: &'static str,
        color: Rgb,
        inside: f64,
        outside: f64,
        perm: f64,
    ) -> Self {
        let (i, o) = (
            (inside * PER_MM).round() as u64,
            (outside * PER_MM_OUT).round() as u64,
        );
        Self {
            m: MassAction::new(
                seed,
                &[("in", color), ("out", ink::mix(color, ink::DIM, 0.5))],
                &[i, o],
                vec![
                    Reaction::new(&[0], &[1], perm),
                    Reaction::new(&[1], &[0], perm),
                ],
            ),
            name,
            z: 1.,
            perm: Q::<PerSecond>::new(1.) * perm,
            start_in: i,
            field: true,
            filled_at: SECOND * 0.,
        }
    }
    pub fn inside(&self) -> f64 {
        self.m.count(0) as f64 / PER_MM
    }
    pub fn outside(&self) -> f64 {
        self.m.count(1) as f64 / PER_MM_OUT
    }
    /// Ions moved in through the channel since the start.
    pub fn moved_in(&self) -> f64 {
        let f = |i: usize| self.m.e.fired.get(i).copied().unwrap_or(0) as f64;
        f(1) - f(0)
    }
    /// The voltage inside the charge moved in holds, V: each ion its z charges.
    pub fn held_volts(&self) -> f64 {
        self.z * self.moved_in() * VOLTS_AN_ION
    }
    /// Whether no ion has crossed since it was filled: no voltage measured yet.
    pub fn still(&self) -> bool {
        self.m.e.fired.iter().all(|f| *f == 0)
    }
    /// The pump: both sides back to where they started (the charge that crossed stays).
    pub fn pump(&mut self, outside: f64) {
        let want_out = (outside * PER_MM_OUT).round() as i64;
        let (i, o) = (self.m.count(0) as i64, self.m.count(1) as i64);
        self.m.add(0, self.start_in as i64 - i);
        self.m.add(1, want_out - o);
    }
    /// Each ion's hops a second, out and in, at `v` volts across (inside minus outside), at
    /// `t` kelvin.
    fn hops(&self, v: f64, t: f64) -> (f64, f64) {
        // A hop in against a hop out: the Boltzmann factor of the energy an ion gains going in,
        // z·e·V (J), in touch with the water at k·T.
        let gained = if self.field { self.z * CHARGE * v } else { 0. };
        let leaning = square_root_of(boltzmann(gained, BOLTZMANN * t));
        // Through the same channel, an ion outside finds it as often as its concentration says.
        (
            self.perm.value() / leaning,
            self.perm.value() * PER_MM / PER_MM_OUT * leaning,
        )
    }
    /// The hop rates at `v` volts across (inside minus outside), at `t` kelvin.
    pub fn rates(&mut self, v: f64, t: f64) {
        let (out, inn) = self.hops(v, t);
        self.m.e.set_rate(0, out);
        self.m.e.set_rate(1, inn);
    }
    /// Whether the voltage `v` (at `t` kelvin) has had its time to come to its balance since
    /// the membrane was filled: a volt more slows the net hop by z·e/(2kT) of both ways' paces
    /// (each leaned by half the energy), and each ion moved is VOLTS_AN_ION, so it comes in at
    /// λ = VOLTS_AN_ION·z²·e/(2kT)·(hops out + hops in) a second; five of those times. With
    /// the field taken away nothing pulls it to a balance: read at once.
    pub fn settled(&self, v: f64, t: f64) -> bool {
        !self.field || self.charged(self.pull(v, t))
    }
    /// How fast this ion's hops pull the voltage `v` (at `t` kelvin) back to its balance, a
    /// second (see [`Ion::settled`]); several ions across one membrane pull it together.
    pub fn pull(&self, v: f64, t: f64) -> f64 {
        let (out, inn) = self.hops(v, t);
        let pace = out * self.m.count(0) as f64 + inn * self.m.count(1) as f64;
        VOLTS_AN_ION * self.z * self.z * CHARGE / (2. * BOLTZMANN * t) * pace
    }
    /// Whether five times of a pull `rate` have passed since the membrane was filled.
    pub fn charged(&self, rate: f64) -> bool {
        rate > 0. && self.m.e.time - self.filled_at.value() >= 5. / rate
    }
    /// The Nernst potential from the counts now, at `t` K, by the sourced law.
    pub fn nernst_law(&self, t: f64) -> Q<Volt> {
        law::nernst(
            self.z,
            KELVIN * t,
            MM * self.outside().max(1e-9),
            MM * self.inside().max(1e-9),
        )
    }
    /// The same, volts.
    pub fn nernst(&self, t: f64) -> f64 {
        self.nernst_law(t).value()
    }
    pub fn refill(&mut self, inside: f64, outside: f64) {
        let (i, o) = (
            (inside * PER_MM).round() as u64,
            (outside * PER_MM_OUT).round() as u64,
        );
        self.m.refill(&[i, o]);
        self.start_in = i;
        self.filled_at = SECOND * self.m.e.time;
    }
}

/// One ion, one channel: the Nernst potential.
#[derive(Clone)]
pub struct Nernst {
    pub ion: Ion,
    pub kelvin: Q<Kelvin>,
    pub v: Q<Volt>,
    pub trace: Tape,
    /// Time owed to the membrane's steps.
    pub owed: Q<Second>,
    pub want: (Q<Millimolar>, Q<Millimolar>),
    /// One of several ions across one membrane: the voltage is theirs together, so this
    /// ion's Nernst potential is a level it is pulled toward, not the voltage's law.
    pub shared: bool,
}

const K_IN: Slider<Millimolar> = Slider::new(0, Range::new("K⁺ inside", 20., 150., 140.));
const K_OUT: Slider<Millimolar> = Slider::new(1, Range::new("K⁺ outside", 2., 40., 5.));
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(2, Range::new("temperature", 273., 320., 310.).sym("T"));
pub const NERNST_PARAMS: &[Param] = &[K_IN.param, K_OUT.param, TEMPERATURE.param];

const PER_ION: Q<count::Charges> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const VOLT: Q<Volt> = Q::new(1.);
const MM: Q<Millimolar> = Q::new(1.);
const KELVIN: Q<Kelvin> = Q::new(1.);

impl Nernst {
    pub fn new(seed: u64) -> Self {
        Self {
            ion: Ion::new(
                seed,
                "K⁺",
                ink::GREEN,
                K_IN.start().value(),
                K_OUT.start().value(),
                2.,
            ),
            kelvin: TEMPERATURE.start(),
            v: VOLT * 0.,
            trace: Tape::new(600),
            owed: SECOND * 0.,
            want: (K_IN.start(), K_OUT.start()),
            shared: false,
        }
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.owed = self.owed + SECOND * crate::bounded(dt, crate::step!(TICK)).s();
        while self.owed.value() >= TICK {
            self.owed = self.owed - SECOND * TICK;
            self.v = VOLT * self.ion.held_volts();
            self.ion.rates(self.v.value(), self.kelvin.value());
            self.ion.m.advance(crate::dt!(TICK));
        }
        self.v = VOLT * self.ion.held_volts();
        self.trace
            .push_timed([self.ion.m.e.time, self.v.to::<Millivolt>().value()]);
    }
}

impl Model for Nernst {
    fn set(&mut self, values: &[f64]) {
        let (i, o) = (K_IN.read(values), K_OUT.read(values));
        self.kelvin = TEMPERATURE.read(values);
        if (i, o) != self.want {
            self.want = (i, o);
            self.ion.refill(i.value(), o.value());
            self.trace.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.ion.field {
            self.ion.field = on;
            self.ion.refill(self.want.0.value(), self.want.1.value());
            self.trace.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
    }
    fn observables(&self) -> Vec<Observable> {
        let e = self.ion.nernst_law(self.kelvin.value()).to::<Millivolt>();
        let v = Row::new("voltage inside", self.v.to::<Millivolt>());
        vec![
            if self.shared {
                v.row()
            } else {
                v.against(e).row().waiting_if(
                    self.ion.still() || !self.ion.settled(self.v.value(), self.kelvin.value()),
                )
            },
            Row::new("ions moved out", PER_ION * -self.ion.moved_in()).row(),
            Row::new("concentration inside", MM * self.ion.inside()).row(),
            Row::new("this ion's Nernst potential", e).row(),
        ]
    }
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("ion's charge", ONE * self.ion.z).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        draw_membrane(stage, &[&self.ion], self.v.value());
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.ion.m.e.time.max(t0 + 0.01);
        let e = self.ion.nernst(self.kelvin.value()) * 1000.;
        LawPlot::new(
            Axis::new("time", t0, t1).of::<crate::units::Second>(),
            Axis::new("voltage inside", e.min(0.) * 1.5 - 10., 20.).of::<crate::units::Millivolt>(),
        )
        .measured("voltage", Trace::Line, pts, ink::GREEN)
        .level("Nernst", e)
        .done()
    }
    fn poke(&mut self) {
        self.ion.refill(self.want.0.value(), self.want.1.value());
        self.trace.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.2])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.ion.m)]
    }
    /// One ion and its channel in three dimensions, in the membrane scene: the ion on each
    /// side as dense as its count (over 160 mM, in the places of its kind), its own channel
    /// only (`D(9)`, `D(10)`), no pump; the charge on the faces from the voltage.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "membrane",
            View {
                at: [0., 0., 0.],
                distance: 5.4,
                yaw: 0.3,
                pitch: 0.48,
            },
        );
        let full = FULL_MM;
        // Sodium in sodium's places and through its channel; any other ion as potassium.
        let sodium = self.ion.name.starts_with("Na");
        let (first, channel) = if sodium {
            (2, NA_CHANNEL)
        } else {
            (0, K_CHANNEL)
        };
        s.put(first, (self.ion.inside() / full) as f32);
        s.put(first + 1, (self.ion.outside() / full) as f32);
        s.put(4, self.v.to::<Millivolt>().value() as f32);
        s.put(5, marks(self.v.value()));
        s.put(if sodium { 7 } else { 8 }, 1.);
        s.put(9, if sodium { 1. } else { 0. });
        s.put(10, if sodium { 0. } else { 1. });
        let color = self.ion.m.e.names.first().map_or(ink::GREEN, |n| n.1);
        s.label(
            [channel[0], 0.45, channel[1]],
            format!("{} channel", self.ion.name),
            color,
        );
        s.view.at = [channel[0] * 0.5, 0., 0.];
        s.flat
            .tag([0.06, 0.07], "outside", ink::MUTED, Anchor::Start);
        s.flat
            .tag([0.06, 0.93], "inside", ink::MUTED, Anchor::Start);
        s.flat.tag(
            [1.54, 0.07],
            format!(
                "{} in {} mM, out {} mM",
                self.ion.name,
                crate::short(self.ion.inside()),
                crate::short(self.ion.outside())
            ),
            ink::MUTED,
            Anchor::End,
        );
        s.flat.tag(
            [1.54, 0.84],
            format!(
                "voltage inside {} mV",
                crate::short(self.v.to::<Millivolt>().value())
            ),
            ink::INK,
            Anchor::End,
        );
        s.spots = vec![Some([channel[0], 0., channel[1]])];
        Some(s)
    }
}

/// The charge marks on each face of a membrane at `v` volts, as the 2D picture draws them:
/// one a twenty ions moved across, forty at most.
pub fn marks(v: f64) -> f32 {
    ((v.abs() / VOLTS_AN_ION) / 20.).round().min(40.) as f32
}

/// A membrane with its ions on either side, a channel for each, and the charge it holds.
pub fn draw_membrane(stage: &mut Stage, ions: &[&Ion], v: f64) {
    use crate::kit::{Membrane, scatter, wash};
    let x = 0.8;
    wash(stage, [0.04, 0.1], [x, 0.95], ink::WARM, 0.08);
    wash(stage, [x, 0.1], [1.56, 0.95], ink::COOL, 0.08);
    stage.tag([0.4, 0.07], "inside", ink::MUTED, Anchor::Middle);
    stage.tag([1.2, 0.07], "outside", ink::MUTED, Anchor::Middle);
    let rows = ions.len().max(1) as f32;
    let mut membrane = Membrane::new(x, 0.1, 0.95);
    for (k, ion) in ions.iter().enumerate() {
        let (y0, y1) = (
            0.14 + 0.81 * k as f32 / rows,
            0.12 + 0.81 * (k + 1) as f32 / rows - 0.03,
        );
        membrane.channels.push((y0 + y1) / 2.);
        // A dot a millimolar on each side.
        let color = ion.m.e.names.first().map_or(ink::GREEN, |n| n.1);
        let r = if ions.len() > 1 { 0.0055 } else { 0.007 };
        let side = Membrane::HALF + 0.03;
        let inside = ion.inside().round() as usize;
        scatter(
            stage,
            [0.08, y0 + 0.02],
            [x - side, y1],
            inside,
            r,
            color,
            0.4,
        );
        let outside = ion.outside().round() as usize;
        scatter(
            stage,
            [x + side, y0 + 0.02],
            [1.52, y1],
            outside,
            r,
            color,
            0.4,
        );
        stage.tag(
            [0.08, y0 - 0.005],
            format!(
                "{} in {} mM, out {} mM",
                ion.name,
                crate::short(ion.inside()),
                crate::short(ion.outside())
            ),
            color,
            Anchor::Start,
        );
    }
    // The charge on the membrane: one sign pair a few ions, the inside's sign the voltage's.
    let n = marks(v) as i32;
    membrane.charge = if v < 0. { -n } else { n };
    membrane.draw(stage);
    stage.tag(
        [x, 0.985],
        format!("{} mV", crate::short(v * 1000.)),
        ink::INK,
        Anchor::Middle,
    );
}

pub const NERNST: crate::Lens = crate::Lens {
    scale: Some(-8),
    formula: Some(law::NERNST_MEMBRANE.key),
    params: NERNST_PARAMS,
    switches: &[Switch::term("voltage pulls on ions", &["voltage inside"])],
    poke: Some("Uncharge"),
    ..super::spine::lens_of("nernst", "4C", |seed| Box::new(Nernst::new(seed)))
};

/// The concentration that fills every place on a side of the membrane in three dimensions, mM.
pub const FULL_MM: f64 = 160.;
/// Where the K⁺ channel and the Na⁺ channel stand in the membrane (x, z).
pub const K_CHANNEL: [f32; 2] = [-1.1, 0.2];
pub const NA_CHANNEL: [f32; 2] = [1.1, -0.2];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hops_balance_at_the_nernst_potential_and_run_away_without_the_field() {
        let mut n = Nernst::new(1);
        let mut v = 0.;
        n.advance(crate::dt!(0.5));
        for _ in 0..100 {
            n.advance(crate::dt!(0.005));
            v += n.v.value() / 100.;
        }
        let law = n.ion.nernst(310.);
        // 140 mM in, 5 mM out at body temperature: about −89 mV.
        assert!((law * 1000. + 89.).abs() < 1.5, "{}", law * 1000.);
        assert!((v - law).abs() < 0.004, "{v} {law}");
        n.switch(0, false);
        n.advance(crate::dt!(0.5));
        assert!(n.v.value() < law * 3., "{}", n.v.value());
    }
}
