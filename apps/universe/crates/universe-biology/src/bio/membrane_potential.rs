//! A nerve cell's membrane: potassium and sodium each hopping through their
//! own channels, one shared charge, one voltage. Where the currents balance
//! is the resting potential (Goldman's equation); open the sodium channels
//! fast and the potassium ones slowly (Hodgkin and Huxley's gates) and the
//! voltage fires.

use crate::Switch;
use crate::chem::nernst::{Ion, Nernst, TICK, VOLTS_AN_ION, draw_membrane, marks};
use crate::units::*;
use crate::{
    AVOGADRO, Axis, CHARGE, GAS, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};

pub const KELVIN: f64 = 310.;

/// The resting membrane: two Nernst cells sharing one charge.
#[derive(Clone)]
pub struct Membrane {
    pub k: Nernst,
    pub na: Nernst,
    pub v: f64,
    pub k_out: f64,
    pub ratio: f64,
    pub pumping: bool,
    pub trace: Tape,
    pub owed: f64,
}

pub const MEM_PARAMS: &[Param] = &[
    Param::new("K⁺ outside", 2., 20., 5.).of::<Millimolar>(),
    Param::new("Na⁺ over K⁺ permeability", 0.01, 0.3, 0.04).log(),
];
pub const K_PERM: f64 = 2.;
/// What the cell is filled with: K⁺ inside, Na⁺ inside and outside, mM.
pub const K_IN: f64 = 140.;
pub const NA_IN: f64 = 15.;
pub const NA_OUT: f64 = 145.;

impl Membrane {
    pub fn new(seed: u64) -> Self {
        let mut na = Nernst::new(seed ^ 3);
        na.ion = Ion::new(seed ^ 5, "Na⁺", ink::WARM, NA_IN, NA_OUT, K_PERM * 0.04);
        na.shared = true;
        let mut k = Nernst::new(seed);
        k.shared = true;
        let mut m = Self {
            k,
            na,
            v: 0.,
            k_out: 5.,
            ratio: 0.04,
            pumping: true,
            trace: Tape::new(600),
            owed: 0.,
        };
        m.fill();
        m
    }
    pub fn fill(&mut self) {
        self.owed = 0.;
        self.k.ion.refill(K_IN, self.k_out);
        self.na.ion.refill(NA_IN, NA_OUT);
        self.na.ion.perm = Q::<PerSecond>::new(1.) * (K_PERM * self.ratio);
        self.trace.clear();
    }
    /// Goldman's equation from the counts now, volts.
    pub fn goldman(&self) -> f64 {
        let (k, na, r) = (&self.k.ion, &self.na.ion, self.ratio);
        let rt_f = GAS * KELVIN / (CHARGE * AVOGADRO);
        rt_f * ((k.outside() + r * na.outside()) / (k.inside() + r * na.inside())).ln()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.owed += crate::bounded(dt, crate::step!(TICK)).s();
        while self.owed >= TICK {
            self.owed -= TICK;
            self.v = (self.k.ion.moved_in() + self.na.ion.moved_in()) * VOLTS_AN_ION;
            for n in [&mut self.k, &mut self.na] {
                n.ion.rates(self.v, KELVIN);
                n.ion.m.advance(crate::dt!(TICK));
            }
            if self.pumping {
                self.k.ion.pump(self.k_out);
                self.na.ion.pump(NA_OUT);
            }
        }
        self.v = (self.k.ion.moved_in() + self.na.ion.moved_in()) * VOLTS_AN_ION;
        self.k.v = Q::<Volt>::new(1.) * self.v;
        self.na.v = Q::<Volt>::new(1.) * self.v;
        self.trace.push_timed([self.k.ion.m.e.time, self.v * 1000.]);
    }
}

use crate::chem::nernst::{FULL_MM, K_CHANNEL, NA_CHANNEL};
/// Where the pump stands in the membrane (x, z), beside the channels.
pub const PUMP: [f32; 2] = [0., 0.55];

impl Model for Membrane {
    fn set(&mut self, values: &[f64]) {
        let [ko, r] = crate::kit::read(values, MEM_PARAMS);
        if (ko, r) != (self.k_out, self.ratio) {
            (self.k_out, self.ratio) = (ko, r);
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let held = match index {
            0 => self.k.ion.field,
            1 => self.pumping,
            _ => return,
        };
        if held == on {
            return;
        }
        match index {
            0 => {
                self.k.ion.field = on;
                self.na.ion.field = on;
            }
            _ => self.pumping = on,
        }
        self.fill();
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 0.05);
    }
    fn observables(&self) -> Vec<Observable> {
        let v = Observable::new("voltage inside", self.v * 1000.)
            .of::<Millivolt>()
            .against(self.goldman() * 1000.);
        // Both ions pull the one voltage toward its balance together: it has come there once
        // five times of their pulls added have passed since the cell was filled (with the
        // field taken away, nothing pulls it: at once).
        let pull = self.k.ion.pull(self.v, KELVIN) + self.na.ion.pull(self.v, KELVIN);
        let charging = self.k.ion.field && !self.k.ion.charged(pull);
        vec![
            // No ion has crossed since the cell was filled: no voltage measured.
            v.waiting_if((self.k.ion.still() && self.na.ion.still()) || charging),
            // The pump holds each side where the cell was filled.
            Observable::new("Na⁺ inside", self.na.ion.inside())
                .of::<Millimolar>()
                .against(NA_IN),
            Observable::new("E for K⁺", self.k.ion.nernst(KELVIN) * 1000.).of::<Millivolt>(),
            Observable::new("E for Na⁺", self.na.ion.nernst(KELVIN) * 1000.).of::<Millivolt>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        draw_membrane(stage, &[&self.k.ion, &self.na.ion], self.v);
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.k.ion.m.e.time.max(t0 + 0.01);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::new("voltage inside", -110., 70.).of::<crate::units::Millivolt>(),
            series: vec![
                Series::measured("voltage", Trace::Line, pts, ink::WARM),
                Series::theory("Goldman", Trace::Level, vec![[t0, self.goldman() * 1000.]]),
                Series::theory(
                    "E K⁺",
                    Trace::Level,
                    vec![[t0, self.k.ion.nernst(KELVIN) * 1000.]],
                ),
                Series::theory(
                    "E Na⁺",
                    Trace::Level,
                    vec![[t0, self.na.ion.nernst(KELVIN) * 1000.]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.15]), Some([0.8, 0.57])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("nernst", &self.k), ("nernst", &self.na)]
    }
    /// The membrane in three dimensions, inside below and outside above: the bilayer with a
    /// K⁺ channel, an Na⁺ channel and, while it runs, the pump; each side's K⁺ and Na⁺ as
    /// dense as the model's counts; the charge held on its two faces. `D(0)`..`D(3)` K⁺ in,
    /// K⁺ out, Na⁺ in, Na⁺ out over [`FULL_MM`]; `D(4)` the voltage inside, mV; `D(5)` the
    /// charge marks the 2D picture draws (one a twenty ions moved); `D(6)` 1 while pumping;
    /// `D(7)` and `D(8)` how open the Na⁺ and the K⁺ channel stand, 0 to 1; `D(9)` and
    /// `D(10)` 1 where there is an Na⁺ and a K⁺ channel.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let (k, na) = (&self.k.ion, &self.na.ion);
        let mut s = Solid::new(
            "membrane",
            View {
                at: [0., 0., 0.],
                distance: 6.0,
                yaw: 0.3,
                pitch: 0.48,
            },
        );
        for (i, c) in [k.inside(), k.outside(), na.inside(), na.outside()]
            .into_iter()
            .enumerate()
        {
            s.put(i, (c / FULL_MM) as f32);
        }
        s.put(4, (self.v * 1000.) as f32);
        s.put(5, marks(self.v));
        s.put(6, if self.pumping { 1. } else { 0. });
        // The channels stand open: ions hop through them at their permeabilities.
        s.put(7, 1.);
        s.put(8, 1.);
        s.put(9, 1.);
        s.put(10, 1.);
        let at = |xz: [f32; 2], y: f32| [xz[0], y, xz[1]];
        s.label(at(K_CHANNEL, 0.45), "K⁺ channel", ink::GREEN);
        s.label(at(NA_CHANNEL, 0.45), "Na⁺ channel", ink::WARM);
        if self.pumping {
            s.label(at(PUMP, 0.5), "Na⁺/K⁺ pump", ink::VIOLET);
        }
        s.flat
            .tag([0.06, 0.07], "outside", ink::MUTED, crate::Anchor::Start);
        s.flat
            .tag([0.06, 0.93], "inside", ink::MUTED, crate::Anchor::Start);
        s.flat.tag(
            [1.54, 0.07],
            format!(
                "K⁺ in {} mM, out {} mM · Na⁺ in {} mM, out {} mM",
                crate::short(k.inside()),
                crate::short(k.outside()),
                crate::short(na.inside()),
                crate::short(na.outside())
            ),
            ink::MUTED,
            crate::Anchor::End,
        );
        s.flat.tag(
            [1.54, 0.84],
            format!("voltage inside {} mV", crate::short(self.v * 1000.)),
            ink::INK,
            crate::Anchor::End,
        );
        s.spots = vec![Some(at(K_CHANNEL, 0.0)), Some(at(NA_CHANNEL, 0.0))];
        Some(s)
    }
    crate::inside!(k, na);
}

pub const MEMBRANE: crate::Lens = crate::Lens {
    scale: Some(-8),
    built_from: &["nernst"],
    formula: Some("goldman"),
    params: MEM_PARAMS,
    switches: &[
        Switch::part("voltage pulls on ions", "nernst", &["voltage inside"]),
        Switch::term("the Na⁺/K⁺ pump", &["Na⁺ inside"]),
    ],
    poke: Some("Uncharge"),
    ..crate::Lens::new(
        "membrane-potential",
        "A membrane finds its resting voltage",
        crate::Level::Biology,
        "3A",
        |seed| Box::new(Membrane::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_reads_the_membrane_as_it_is() {
        let mut m = Membrane::new(5);
        for round in 0..3 {
            m.advance(crate::dt!(0.05));
            if round == 1 {
                m.switch(1, false);
            }
            let s = m.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            let (k, na) = (&m.k.ion, &m.na.ion);
            for (i, c) in [k.inside(), k.outside(), na.inside(), na.outside()]
                .into_iter()
                .enumerate()
            {
                assert!((d(i) - c / FULL_MM).abs() < 1e-6, "{i}");
            }
            assert!((d(4) - m.v * 1000.).abs() < 1e-3);
            assert_eq!(d(6) == 1., m.pumping);
            assert_eq!(s.labels.iter().any(|l| l.text.contains("pump")), m.pumping);
        }
    }

    #[test]
    fn the_membrane_rests_where_goldman_says_and_more_potassium_outside_depolarises() {
        let mut m = Membrane::new(1);
        m.advance(crate::dt!(0.5));
        let mut v = 0.;
        for _ in 0..100 {
            m.advance(crate::dt!(0.005));
            v += m.v / 100.;
        }
        let law = m.goldman();
        assert!((law * 1000. + 68.).abs() < 3., "{}", law * 1000.);
        assert!((v - law).abs() < 0.004, "{v} {law}");
        let mut high = Membrane::new(1);
        high.set(&[15., 0.04]);
        high.advance(crate::dt!(0.5));
        assert!(high.goldman() > law + 0.015);
        assert!(high.v > v + 0.01);
    }
}

#[cfg(test)]
mod nernst_solid_tests {
    use crate::Model;

    #[test]
    fn one_ion_shows_in_its_own_places_through_its_own_channel() {
        let membrane = crate::bio::membrane_potential::Membrane::new(2);
        for (ion, first, other) in [(&membrane.k, 0, 2), (&membrane.na, 2, 0)] {
            let s = ion.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(0.));
            let full = crate::chem::nernst::FULL_MM;
            assert!((d(first) - ion.ion.inside() / full).abs() < 1e-6);
            assert!((d(first + 1) - ion.ion.outside() / full).abs() < 1e-6);
            assert_eq!((d(other), d(other + 1)), (0., 0.));
            let sodium = first == 2;
            assert_eq!((d(9) == 1., d(10) == 1.), (sodium, !sodium));
            assert_eq!(d(6), 0.);
            assert!((d(4) - ion.v.value() * 1000.).abs() < 1e-3);
        }
    }
}
