use crate::math::Galton;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink,
};

/// A synapse with a few places where a packet of transmitter can be let go: at each nerve
/// impulse each place lets go by chance, and the answer comes in whole packets.
#[derive(Clone)]
pub struct Quantal {
    /// Each impulse a ball through as many pegs as places: a step right is a packet let go.
    pub sites: Galton,
    pub places: f64,
    pub chance: f64,
    pub packet: f64,
    /// The latest impulse's packets.
    pub last: u64,
    /// Whether each place lets go on its own; taken away, all go together on one chance,
    /// counted here impulse by impulse (packets 0 to n).
    pub independent: bool,
    pub together: Vec<u64>,
    pub dice: Dice,
}

/// The answer, mV, that lights the next cell's membrane fully.
pub const ANSWER_FULL: f64 = 5.;

pub const QUANTAL_PARAMS: &[Param] = &[
    Param::new("places a packet can leave from", 2., 12., 5.).whole(),
    Param::new("chance a place lets go", 0.05, 0.9, 0.2),
    Param::new("one packet moves the voltage by", 0.2, 1., 0.4).of::<Millivolt>(),
];

impl Quantal {
    pub fn new(seed: u64) -> Self {
        Self {
            sites: Galton::with(seed, 12, 5, 0.2),
            places: 5.,
            chance: 0.2,
            packet: 0.4,
            last: 0,
            independent: true,
            together: vec![0; 6],
            dice: Dice::new(seed ^ 0x51),
        }
    }
    /// The answers counted so far by packets, and how many impulses: the board's when the
    /// places let go on their own, else the ones counted together.
    pub fn bins(&self) -> (&[u64], u64) {
        if self.independent {
            (&self.sites.bins, self.sites.balls)
        } else {
            (&self.together, self.together.iter().sum())
        }
    }
    pub fn restart(&mut self) {
        self.sites = Galton::with(self.sites.balls ^ 0x99, 12, self.places as u64, self.chance);
        self.together = vec![0; self.places as usize + 1];
    }
    /// The law: the share of impulses that let nothing go, (1 − p)ⁿ.
    pub fn law_failures(&self) -> f64 {
        (1. - self.chance).powf(self.places)
    }
    pub fn failures(&self) -> f64 {
        let (bins, n) = self.bins();
        bins.first().copied().unwrap_or(0) as f64 / n.max(1) as f64
    }
    /// The mean answer, mV: packets counted, times a packet's size.
    pub fn mean(&self) -> f64 {
        let (bins, n) = self.bins();
        let n = n.max(1) as f64;
        let packets: f64 = bins
            .iter()
            .enumerate()
            .map(|(k, c)| k as f64 * *c as f64)
            .sum();
        packets / n * self.packet
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.sites.fall(dt) {
            let n = self.places;
            self.last = if self.independent {
                self.sites
                    .walk
                    .last
                    .first()
                    .map_or(0, |p| (p[0] + n / 2.).round().max(0.) as u64)
            } else {
                // All the places on one chance: every packet, or none.
                let k = if self.dice.range(0., 1.) < self.chance {
                    n as u64
                } else {
                    0
                };
                if let Some(c) = self.together.get_mut(k as usize) {
                    *c += 1;
                }
                k
            };
        }
    }
}

impl Model for Quantal {
    fn set(&mut self, values: &[f64]) {
        let [places, chance, packet] = crate::kit::read(values, QUANTAL_PARAMS);
        if (places, chance) != (self.places, self.chance) {
            (self.places, self.chance) = (places, chance);
            self.restart();
        }
        self.packet = packet;
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.independent {
            self.independent = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let (bins, seen) = self.bins();
        let n = seen.max(1) as f64;
        let law = self.law_failures();
        let mean = self.places * self.chance * self.packet;
        let sd = (self.places * self.chance * (1. - self.chance)).sqrt() * self.packet;
        // None of a kind (no failure; no packet at all) yet, within chance: none measured.
        let (failures, seen) = (bins.first().copied().unwrap_or(0) as f64, seen as f64);
        vec![
            Observable::new("impulses with no answer", self.failures())
                .word("share")
                .against(law)
                .spread((law * (1. - law) / n).sqrt().max(1e-4))
                .waiting_if(crate::none_yet(failures, law, seen)),
            Observable::new("mean answer", self.mean())
                .of::<Millivolt>()
                .against(mean)
                .spread((sd / n.sqrt()).max(1e-4))
                .waiting_if(crate::none_yet(seen - failures, 1. - law, seen)),
            Observable::new("impulses", seen),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The ending above, its places in a row (lit where a packet left at the latest
        // impulse); the cell below; at the right the answers so far, by packets.
        let n = self.places as usize;
        stage.rect([0.2, 0.12], [0.9, 0.42], 0.08, ink::WARM, 0.35, 0.1);
        stage.rect([0.2, 0.56], [0.9, 0.86], 0.08, ink::COOL, 0.3, 0.1);
        for i in 0..n {
            let x = 0.25 + 0.6 * (i as f32 + 0.5) / n as f32;
            let gone = (i as u64) < self.last;
            stage.disc(
                [x, 0.37],
                0.022,
                ink::GOLD,
                if gone { 0.25 } else { 1. },
                if gone { 0. } else { 0.5 },
            );
            if gone {
                for j in 0..5 {
                    stage.disc(
                        [
                            x + 0.012 * (j as f32 - 2.),
                            0.45 + 0.02 * ((j * 3 + i) % 4) as f32,
                        ],
                        0.005,
                        ink::GOLD,
                        1.,
                        0.8,
                    );
                }
            }
        }
        let (bins, _) = self.bins();
        let top = bins.iter().copied().max().unwrap_or(1).max(1) as f32;
        for (k, c) in bins.iter().enumerate() {
            let y = 0.84 - 0.7 * k as f32 / n.max(1) as f32;
            stage.rect(
                [1.05, y - 0.02],
                [1.05 + 0.4 * *c as f32 / top, y + 0.02],
                0.004,
                ink::GOLD,
                0.85,
                0.3,
            );
            if k % 2 == 0 || n <= 6 {
                stage.tag(
                    [1.03, y + 0.012],
                    format!("{} mV", crate::short(k as f64 * self.packet)),
                    ink::DIM,
                    Anchor::End,
                );
            }
        }
        stage.tag(
            [0.2, 0.07],
            format!(
                "the last impulse let go {} packet{}",
                self.last,
                if self.last == 1 { "" } else { "s" }
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The answers counted by packets against the binomial (which does not know whether
        // the places go on their own).
        let (bins, n) = self.bins();
        let n = n.max(1) as f64;
        let rows = self.places as u64;
        let bars = bins
            .iter()
            .enumerate()
            .map(|(k, c)| [k as f64, *c as f64 / n])
            .collect();
        let law: Vec<[f64; 2]> = (0..=rows)
            .map(|k| [k as f64, crate::math::binomial(rows, k, self.chance)])
            .collect();
        let peak = law.iter().map(|p| p[1]).fold(0., f64::max);
        Plot {
            x: Axis::new("packets let go", -0.5, rows as f64 + 0.5),
            y: Axis::new("share of impulses", 0., peak * 1.5),
            series: vec![
                Series::measured("impulses", Trace::Bars, bars, ink::VIOLET),
                Series::theory("binomial", Trace::Dots, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.55, 0.37])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.sites)]
    }
    crate::inside!(sites);
    /// The synapse in section: the ending's places in a row, as many of them letting their
    /// vesicle go at the latest impulse as the model counted (spread along the row), the
    /// next cell lit by the answer. `D(1)` places, `D(2)` the answer over [`ANSWER_FULL`],
    /// `D(16 + i)` 1 where place i let go.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "synapse",
            View {
                at: [0., 0.45, 0.],
                distance: 3.4,
                yaw: 0.,
                pitch: 0.12,
            },
        );
        let n = self.places as usize;
        let answer = self.last as f64 * self.packet;
        s.put(1, n as f32);
        s.put(2, (answer / ANSWER_FULL) as f32);
        s.put_scattered(16, n, &[(1., self.last as usize)]);
        s.key(&[
            (format!("{} of {n} places let go", self.last), ink::GOLD),
            (
                format!("answer {answer} mV", answer = crate::short(answer)),
                ink::COOL,
            ),
        ]);
        s.spots = vec![Some([0., 0.6, -0.1])];
        Some(s)
    }
}

pub const QUANTAL: Lens = Lens {
    scale: Some(-6),
    built_from: &["binomial"],
    params: QUANTAL_PARAMS,
    switches: &[Switch::part(
        "places letting go each on its own",
        "binomial",
        &["impulses with no answer"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "quantal-release",
        "A synapse lets go in packets",
        Level::Biology,
        "3A",
        |seed| Box::new(Quantal::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_going_together_fail_as_often_as_one_place_does() {
        let mut q = Quantal::new(3);
        q.switch(0, false);
        for _ in 0..4000 {
            q.step(crate::dt!(0.05));
        }
        let n = q.bins().1 as f64;
        assert!(n > 100., "{n}");
        // One chance for all: no answer as often as 1 − p, not (1 − p)ⁿ.
        assert!((q.failures() - (1. - q.chance)).abs() < 3. * (0.16f64 / n).sqrt() + 0.01);
        assert!((q.failures() - q.law_failures()).abs() > 0.3);
    }

    #[test]
    fn as_many_vesicles_open_as_packets_were_counted() {
        let mut q = Quantal::new(3);
        for _ in 0..100 {
            q.step(crate::dt!(0.05));
            let s = q.solid().unwrap();
            let n = q.places as usize;
            let open = s
                .data
                .get(16..16 + n)
                .unwrap_or(&[])
                .iter()
                .filter(|v| **v == 1.)
                .count();
            assert_eq!(open as u64, q.last.min(n as u64));
            assert_eq!(s.data.get(1).copied(), Some(n as f32));
        }
    }
    #[test]
    fn a_synapse_fails_as_often_as_every_place_holds_back() {
        let mut q = Quantal::new(3);
        for _ in 0..8000 {
            q.advance(crate::dt!(1. / 60.));
        }
        let n = q.sites.balls as f64;
        assert!(n > 3000.);
        let law = q.law_failures();
        assert!((law - 0.8f64.powi(5)).abs() < 1e-12);
        assert!(
            (q.failures() - law).abs() < 4. * (law * (1. - law) / n).sqrt(),
            "{}",
            q.failures()
        );
        assert!(
            (q.mean() / (5. * 0.2 * 0.4) - 1.).abs() < 0.06,
            "{}",
            q.mean()
        );
    }
}
