use crate::kit;
use crate::math::number::square_root_of;
use crate::phys::GasSpeeds;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape,
    Trace, ink,
};

/// Two gases leaking through a pinhole.
#[derive(Clone)]
pub struct Effusion {
    pub gas: GasSpeeds,
    pub light: Q<GramPerMole>,
    pub heavy: Q<GramPerMole>,
    pub ratio: Tape,
    /// The molecules that have just met the pinhole, flying on out of it, and how many of
    /// each kind have met it since it was watched.
    pub jet: Vec<Jet>,
    pub out: [u64; 2],
    /// Whether the gas's molecules met each other when it was last put in.
    pub filled_meeting: bool,
}

/// A molecule that met the pinhole: where on the hole it met it (nm, the box's corner at
/// the origin), the velocity it met it with turned outward (nm/ps), when (ps), its kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jet {
    at: [f64; 3],
    v: [f64; 3],
    pub born: Q<Picosecond>,
    pub kind: usize,
}

/// Picoseconds a molecule that met the pinhole is followed out of it, and at most so many.
pub const JET_PS: Q<Picosecond> = Q::new(5.);
pub const MAX_JET: usize = 64;

/// The sliders, each in its unit.
const LIGHT: Slider<GramPerMole> =
    Slider::new(0, Range::new("light gas", 2., 40., 4.).log().sym("M_A"));
const HEAVY: Slider<GramPerMole> =
    Slider::new(1, Range::new("heavy gas", 20., 150., 40.).log().sym("M_B"));

pub const EFF_PARAMS: &[Param] = &[LIGHT.param, HEAVY.param];

/// A ratio, a pure number; a picosecond, the kernel's time.
const ONE: Q<Pure> = Q::new(1.);
const PS: Q<Picosecond> = Q::new(1.);

/// Picoseconds the gases meet before the pinhole is watched: their temperatures part by
/// e-folds of about 30 ps from one speed for all.
pub const SETTLE: f64 = 150.;

impl Effusion {
    pub fn new(seed: u64) -> Self {
        let mut gas = GasSpeeds::new(seed);
        for (i, b) in gas.mm().balls.iter_mut().enumerate() {
            b.kind = i % 2;
        }
        gas.mm().hole = Some(2.);
        let mut e = Self {
            gas,
            light: LIGHT.start(),
            heavy: HEAVY.start(),
            ratio: Tape::new(600),
            jet: Vec::new(),
            out: [0; 2],
            filled_meeting: true,
        };
        e.fill();
        e
    }
    pub fn fill(&mut self) {
        self.filled_meeting = self.gas.m().collide;
        let (l, h) = (self.light.value(), self.heavy.value());
        let t = self.gas.temperature().value();
        let m = self.gas.mm();
        // Every molecule at one speed, light and heavy alike (the speed of their mean mass
        // at the temperature): only their meetings share the energy out by mass, and they
        // do so before the pinhole is watched.
        m.mass = [(l + h) / 2.; 2];
        m.one_speed(t, None);
        m.mass = [l, h];
        self.gas.advance(crate::dt!(SETTLE));
        self.gas.mm().escaped = [0.; 2];
        self.ratio.clear();
        self.jet.clear();
        self.out = [0; 2];
    }
    /// One tick of the gas, counting the molecules that meet the pinhole: each that crosses
    /// the plane of the far wall (where the wall turns it back) inside the hole's ring is
    /// counted once, and flies on out of the hole in free flight at the velocity it met it
    /// with (the leak is too small to empty the box, so the box keeps its molecules; what
    /// flies is what met the hole). Those followed longer than [`JET_PS`] are let go.
    pub fn tick(&mut self, h: crate::Dt) {
        let m = self.gas.mm();
        let (t0, r) = (m.time, m.radius);
        let before: Vec<([f64; 3], [f64; 3], usize)> =
            m.balls.iter().map(|b| (b.p, b.v, b.kind)).collect();
        m.tick(h);
        let now = m.time;
        if let (Some(hole), [lx, ly, lz]) = (m.hole, m.size) {
            let hi = lx - r;
            let (cy, cz) = (ly / 2., lz / 2.);
            for (p, v, kind) in before {
                if v[0] <= 0. || p[0] > hi || p[0] + v[0] * h.s() <= hi {
                    continue;
                }
                let t = (hi - p[0]) / v[0];
                let at = [lx, p[1] + v[1] * t, p[2] + v[2] * t];
                let (dy, dz) = (at[1] - cy, at[2] - cz);
                if dy * dy + dz * dz >= hole * hole {
                    continue;
                }
                if let Some(o) = self.out.get_mut(kind) {
                    *o += 1;
                }
                self.jet.push(Jet {
                    at,
                    v,
                    born: PS * (t0 + t),
                    kind,
                });
            }
        }
        self.jet.retain(|j| PS * now - j.born < JET_PS);
        let extra = self.jet.len().saturating_sub(MAX_JET);
        self.jet.drain(..extra);
    }
    /// Where a molecule that met the pinhole is now, nm.
    pub fn jet_at(&self, j: &Jet) -> [f64; 3] {
        let t = (PS * self.gas.m().time - j.born).value();
        [
            j.at[0] + j.v[0] * t,
            j.at[1] + j.v[1] * t,
            j.at[2] + j.v[2] * t,
        ]
    }
    pub fn measured(&self) -> Q<Pure> {
        let [a, b] = self.out;
        ONE * a as f64 / b.max(1) as f64
    }
    /// Whether a kind has none out yet, within chance (by the law's share of the light among
    /// those out).
    pub fn unseen(&self) -> bool {
        let [a, b] = self.out.map(|n| n as f64);
        let law = self.law().value();
        let light = law / (1. + law);
        crate::none_yet(a, light, a + b) || crate::none_yet(b, 1. - light, a + b)
    }
    /// Graham's law: rates as the inverse square roots of the molar masses.
    pub fn law(&self) -> Q<Pure> {
        ONE * (self.heavy.value() / self.light.value()).sqrt()
    }
}

impl Model for Effusion {
    fn set(&mut self, values: &[f64]) {
        let (l, h) = (LIGHT.read(values), HEAVY.read(values));
        if (l, h) != (self.light, self.heavy) {
            (self.light, self.heavy) = (l, h);
            self.fill();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // The meetings taken away inside the gas, or given back: the gases put in again at
        // one speed, so nothing but the meetings shares their energy out by mass.
        if self.gas.m().collide != self.filled_meeting {
            self.fill();
        }
        for h in crate::ticks(dt.at_most(0.1) * 8., crate::step!(crate::phys::TICK)) {
            self.tick(h);
        }
        self.gas.read();
        // The gas kept at the temperature as a whole; how the two kinds share it is the
        // meetings' doing.
        let t = self.gas.temperature().value();
        self.gas.mm().thermostat(t, None);
        if self.out[1] >= 3 {
            self.ratio
                .push_timed([self.gas.m().time, self.measured().value()]);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [a, b] = self.out;
        // Two counts' ratio: its share of chance is the root of the sum of their inverses.
        let chance = square_root_of(1. / a.max(1) as f64 + 1. / b.max(1) as f64);
        let ratio = Row::new("light out over heavy out", self.measured())
            .against(self.law())
            .spread(self.measured() * chance)
            .row();
        vec![
            // A kind with none out yet, within chance: no ratio measured.
            ratio.waiting_if(self.unseen()),
            Count::new("light gas out", a, "molecules").row(),
            Count::new("heavy gas out", b, "molecules").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.gas.m().draw_box(stage, 0.105, |b, _| {
            if b.kind == 0 { ink::COOL } else { ink::WARM }
        });
        kit::note(stage, "blue light, orange heavy; the ring a pinhole");
    }
    fn plot(&self) -> Plot {
        let pts = self.ratio.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.gas.m().time.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Picosecond>(),
            y: Axis::new("light out over heavy out", 0., self.law().value() * 2.),
            series: vec![
                Series::measured("measured", Trace::Line, pts, ink::COOL),
                Series::theory("the law", Trace::Level, vec![[0., self.law().value()]]),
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
        vec![("gas-speeds", &self.gas)]
    }
    /// The two gases in their box in three dimensions, each molecule where it is (light
    /// blue, heavy orange), the pinhole in the far wall, and out of it, into the vacuum,
    /// the molecules that have just met it, each in free flight at the velocity it met it
    /// with: more light ones than heavy, and faster.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use super::box3d::{JETS, place};
        let m = self.gas.m();
        let [a, b] = self.out;
        let mut s = super::box3d::solid(
            m,
            |b| (if b.kind == 0 { 2. } else { 3. }, 0.),
            &[],
            0.5,
            crate::solid::View {
                at: [1.5, -0.1, 0.],
                distance: 6.4,
                yaw: 0.3,
                pitch: 0.28,
            },
        );
        // Out of the pinhole into the vacuum: each molecule that met it where it is now in
        // its free flight, and the way it flies (as far as it goes in a picosecond).
        let k = super::box3d::scale(m) as f32;
        let shown = self.jet.len().min(super::box3d::MAX_JETS);
        s.put(10, shown as f32);
        for (i, j) in self.jet.iter().rev().take(shown).enumerate() {
            let at = place(m, self.jet_at(j));
            let ink = if j.kind == 0 { 2. } else { 3. };
            let v = j.v.map(|c| c as f32 * k);
            for (n, x) in [at[0], at[1], at[2], ink, v[0], v[1], v[2]]
                .into_iter()
                .enumerate()
            {
                s.put(JETS + 7 * i + n, x);
            }
        }
        let w = s.data.get(1).copied().unwrap_or(1.);
        s.label([w, 0.22, 0.], "pinhole", ink::GOLD);
        s.label([w + 1.6, -0.6, 0.], "vacuum", ink::MUTED);
        s.flat.tag(
            [0.06, 0.07],
            format!("light {} g/mol out {a}", crate::short(self.light.value())),
            ink::COOL,
            Anchor::Start,
        );
        s.flat.tag(
            [1.54, 0.07],
            format!("heavy {} g/mol out {b}", crate::short(self.heavy.value())),
            ink::WARM,
            Anchor::End,
        );
        s.flat.tag(
            [0.06, 0.93],
            format!("light over heavy {}", crate::short(self.measured().value())),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.gas as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Set)
    }
}

pub const EFFUSION: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("graham"),
    params: EFF_PARAMS,
    inside: &[crate::Inside::new(
        "gas-speeds",
        0,
        &["light out over heavy out"],
    )],
    poke: Some("Count again"),
    ..super::spine::lens_of("effusion", "4B", |seed| Box::new(Effusion::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn without_meetings_both_kinds_keep_one_speed_and_leak_alike() {
        let mut e = Effusion::new(4);
        e.set(&[4., 64.]);
        assert!(crate::change_inside(
            &mut e,
            &[0],
            crate::Change::Switch {
                index: 0,
                on: false
            }
        ));
        for _ in 0..1000 {
            e.step(crate::dt!(0.1));
        }
        assert!(
            (e.measured().value() - 1.).abs() < 0.25,
            "{:?}",
            e.measured()
        );
    }
    #[test]
    fn light_gas_leaks_faster_by_the_square_root_of_the_masses() {
        let mut e = Effusion::new(4);
        e.set(&[4., 64.]);
        for _ in 0..1000 {
            e.step(crate::dt!(0.1));
        }
        assert!(e.out[1] > 75, "{:?} {}", e.out, e.gas.m().time);
        assert!(
            (e.measured().value() / e.law().value() - 1.).abs() < 0.2,
            "{:?} {:?}",
            e.measured(),
            e.law()
        );
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_jet_is_the_molecules_that_met_the_pinhole_and_the_pinhole_is_the_models() {
        let mut e = Effusion::new(3);
        for _ in 0..240 {
            let (before, t0) = (e.out, e.gas.m().time);
            e.step(crate::dt!(1. / 60.));
            // A molecule flies out for every meeting with the pinhole counted, and only then.
            let new: Vec<&Jet> = e.jet.iter().filter(|j| j.born.value() > t0).collect();
            let counted = (e.out[0] - before[0]) + (e.out[1] - before[1]);
            assert_eq!(new.len() as u64, counted.min(MAX_JET as u64));
            for j in new {
                // Each flies out of the box, from inside the hole's ring.
                let m = e.gas.m();
                let (dy, dz) = (j.at[1] - m.size[1] / 2., j.at[2] - m.size[2] / 2.);
                assert!(j.v[0] > 0. && (j.at[0] - m.size[0]).abs() < 1e-9);
                assert!(dy * dy + dz * dz < m.hole.unwrap_or(0.).powi(2));
            }
        }
        // The light gas meets the hole more often.
        assert!(e.out[0] > e.out[1] && e.out[1] > 5, "{:?}", e.out);
        let s = e.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let jets = crate::chem::box3d::JETS;
        assert_eq!(
            d(10) as usize,
            e.jet.len().min(crate::chem::box3d::MAX_JETS)
        );
        for (i, j) in e.jet.iter().rev().take(d(10) as usize).enumerate() {
            let at = crate::chem::box3d::place(e.gas.m(), e.jet_at(j));
            assert_eq!(
                [d(jets + 7 * i), d(jets + 7 * i + 1), d(jets + 7 * i + 2)],
                at
            );
        }
        let hole = e.gas.m().hole.unwrap_or(0.) * crate::chem::box3d::scale(e.gas.m());
        assert!((f64::from(d(6)) - hole).abs() < 1e-6 && hole > 0.);
    }
}
