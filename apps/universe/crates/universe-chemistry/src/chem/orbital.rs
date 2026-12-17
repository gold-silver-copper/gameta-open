//! Where hydrogen's electron is found: the level's radial wave as the hydrogen atom's own
//! search finds it, and places drawn by chance from its square.

use crate::kit;
use crate::math::fourier_pde::laguerre_of;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::phys::atoms::{hydrogen_level, laguerre_overlap, level_of};
use crate::phys::{HBAR2_2M, KE2};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Switch, Trace, ink,
};

/// A distance in nm, or in fm when it is below a thousandth of a nm.
fn length(nm: f64) -> String {
    if nm < 1e-3 {
        format!("{} fm", crate::short(nm * 1e6))
    } else {
        format!("{nm} nm", nm = crate::short(nm))
    }
}

/// Bohr's radius, nm: ħ²/(m k e²).
pub const BOHR: f64 = 2. * HBAR2_2M / KE2;
/// The proton's radius, nm (its charge radius, 0.8414 fm, CODATA 2018).
pub const PROTON_RADIUS: f64 = 8.414e-7;
/// A point electron with no wave: nothing holds it off the proton, so its lowest energy is
/// the pull's at the proton's surface, eV.
pub fn fallen() -> f64 {
    -KE2 / PROTON_RADIUS
}

/// Hydrogen's electron in one of its lowest states with no turning: its level and wave as the
/// hydrogen atom's own search finds them, and where it puts the electron.
#[derive(Clone)]
pub struct Orbital {
    pub n: usize,
    /// The wave of the chosen level out to where it has died away: (distance, height).
    wave: Vec<[f64; 2]>,
    /// Places the electron is found: distance and direction, drawn by chance from the wave.
    cloud: Vec<[f64; 2]>,
    /// The chosen level's energy as the search found it, eV.
    pub energy: Q<ElectronVolt>,
    /// √(∫u² dr) of the wave, with r in Bohr radii.
    pub norm: Q<Pure>,
    /// How many of the cloud's places have been seen so far, and the draw it came from.
    pub seen: Q<count::Points>,
    pub draw: u64,
    /// Whether the electron is a wave; without it, it has fallen onto the proton.
    pub waving: bool,
}

const LEVEL: Slider<Pure> = Slider::new(0, Range::new("level", 1., 3., 1.).whole());

pub const ORBITAL_PARAMS: &[Param] = &[LEVEL.param];

/// A nanometre, a node, an electron volt, one: the rows' units.
const NM: Q<Nanometre> = Q::new(1.);
const NODE: Q<count::Nodes> = Q::new(1.);
const EV: Q<ElectronVolt> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const POINT: Q<count::Points> = Q::new(1.);

impl Orbital {
    pub fn new(seed: u64) -> Self {
        let mut o = Self {
            n: 1,
            wave: Vec::new(),
            cloud: Vec::new(),
            energy: EV * 0.,
            norm: ONE,
            seen: POINT * 0.,
            draw: seed,
            waving: true,
        };
        o.find();
        o.scatter(seed);
        o
    }
    /// The chosen level and its wave, as the hydrogen atom's own search finds them (l = 0);
    /// the wave cut where it has died away (past that the stepping only grows the error).
    pub fn find(&mut self) {
        let all = if self.waving {
            let (e, wave) = level_of(self.n as u32, 0);
            self.energy = e;
            wave
        } else {
            // No wave: the electron is a point, found only where it has fallen, at the
            // proton's surface.
            self.energy = EV * fallen();
            vec![[0., 0.], [PROTON_RADIUS, 1.]]
        };
        // Its last hump: the farthest place where the wave is as large as it gets after
        // its last crossing of nothing.
        let mut last_cross = 0;
        for (i, w) in all.windows(2).enumerate() {
            if let [a, b] = w
                && a[1] * b[1] < 0.
                && a[0] < 0.1 * (self.n * self.n) as f64 * 2.5
            {
                last_cross = i;
            }
        }
        let peak = all
            .iter()
            .enumerate()
            .skip(last_cross)
            .take_while(|(_, p)| p[0] < BOHR * 3.2 * (self.n * self.n) as f64 + 0.05)
            .max_by(|a, b| a.1[1].abs().total_cmp(&b.1[1].abs()))
            .map_or(0, |(i, _)| i);
        let top = all.get(peak).map_or(1., |p| p[1].abs());
        let end = all
            .iter()
            .enumerate()
            .skip(peak)
            .find(|(_, p)| p[1].abs() < 0.004 * top)
            .map_or(all.len(), |(i, _)| i);
        self.wave = all.into_iter().take(end).collect();
        let dr = match self.wave.as_slice() {
            [a, b, ..] => (b[0] - a[0]) / BOHR,
            _ => 1.,
        };
        self.norm = ONE
            * square_root_of(self.wave.iter().map(|p| p[1] * p[1]).sum::<f64>() * dr).max(1e-300);
    }
    /// The cloud: distances drawn by chance in proportion to the wave squared.
    pub fn scatter(&mut self, seed: u64) {
        let total: f64 = self.wave.iter().map(|p| p[1] * p[1]).sum();
        let mut dice = Dice::new(seed ^ self.n as u64);
        self.cloud = (0..900)
            .map(|_| {
                let mut pick = dice.unit() * total;
                let mut r = 0.;
                for p in &self.wave {
                    pick -= p[1] * p[1];
                    if pick <= 0. {
                        r = p[0];
                        break;
                    }
                }
                [r, dice.range(0., std::f64::consts::TAU)]
            })
            .collect();
    }
    /// How far out the pictures reach, nm: to where the wave has died away; with no wave,
    /// six times the law's mean distance, so the fallen electron is seen on the proton at
    /// the atom's scale.
    pub fn reach(&self) -> f64 {
        if self.waving {
            self.wave.last().map_or(1., |p| p[0])
        } else {
            6. * self.law()
        }
    }
    /// The mean distance of the electron, nm, from the wave stepped out.
    pub fn mean(&self) -> f64 {
        let (mut up, mut down) = (0., 0.);
        for p in &self.wave {
            up += p[0] * p[1] * p[1];
            down += p[1] * p[1];
        }
        up / down.max(1e-300)
    }
    /// The law: the mean distance with no turning, 1.5 n² Bohr radii.
    pub fn law(&self) -> f64 {
        1.5 * (self.n * self.n) as f64 * BOHR
    }
    /// The shells where the electron is never found: the wave's crossings of nothing.
    pub fn nodes(&self) -> usize {
        self.wave
            .windows(2)
            .filter(|w| matches!(w, [a, b] if a[1] * b[1] < 0.))
            .count()
    }
    /// Where it is most often found, nm: the top of the parabola through the wave's largest
    /// square and its two neighbours.
    pub fn most(&self) -> f64 {
        let sq = |i: usize| self.wave.get(i).map(|p| (p[0], p[1] * p[1]));
        let Some(top) = (0..self.wave.len()).max_by(|&a, &b| {
            let (x, y) = (sq(a).map_or(0., |p| p.1), sq(b).map_or(0., |p| p.1));
            x.total_cmp(&y)
        }) else {
            return 0.;
        };
        match (top.checked_sub(1).and_then(sq), sq(top), sq(top + 1)) {
            (Some((x0, y0)), Some((x1, y1)), Some((_, y2))) => {
                let curve = y0 - 2. * y1 + y2;
                if curve.abs() < 1e-300 {
                    x1
                } else {
                    x1 + 0.5 * (x1 - x0) * (y0 - y2) / curve
                }
            }
            (_, Some((x1, _)), _) => x1,
            _ => 0.,
        }
    }
    /// The wave as ψ = u/r at `r` Bohr radii, with ∫u² dr = 1 (r in Bohr radii): read off
    /// the wave stepped out, between its samples by a straight line; nothing past its end.
    pub fn psi(&self, r: f64) -> f64 {
        let (Some(a), Some(b)) = (self.wave.first(), self.wave.get(1)) else {
            return 0.;
        };
        let x = r * BOHR;
        let dx = (b[0] - a[0]).max(1e-12);
        let f = (x - a[0]) / dx;
        let u = if f < 0. {
            a[1] * (x / a[0].max(1e-12))
        } else {
            let i = f.floor() as usize;
            match (self.wave.get(i), self.wave.get(i + 1)) {
                (Some(p), Some(q)) => p[1] + (q[1] - p[1]) * (f - i as f64),
                _ => 0.,
            }
        };
        u / self.norm.value() / r.max(1e-9)
    }
    /// The law's wave for the level (not to any scale), at distance r nm: x·e^(−x)·L_(n−1)¹(2x),
    /// x = r/na₀, by Laguerre's own law.
    pub fn law_wave(n: usize, r: f64) -> f64 {
        let x = r / BOHR / n.max(1) as f64;
        x * exp(-x) * laguerre_of(n.saturating_sub(1), 1., 2. * x)
    }
}

/// Samples of the wave the three-dimensional picture reads, from the proton out to its reach,
/// and the scene's radius for that reach.
pub const SAMPLES: usize = 96;
pub const RADIUS: f32 = 1.6;
pub const FIRST: usize = 8;

impl Model for Orbital {
    fn set(&mut self, values: &[f64]) {
        let n = LEVEL.read(values).value() as usize;
        if n != self.n {
            self.n = n;
            self.find();
            self.scatter(self.draw);
            self.seen = POINT * 0.;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.waving {
            self.waving = on;
            self.find();
            self.scatter(self.draw);
            self.seen = POINT * 0.;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        // Places are seen one by one; when all are seen, a fresh draw begins.
        self.seen = self.seen + POINT * (dt.s() * 150.);
        if self.seen.value() >= self.cloud.len() as f64 {
            self.draw += 1;
            self.scatter(self.draw);
            self.seen = POINT * 0.;
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Row::new("mean distance from the proton", NM * self.mean())
                .against(NM * self.law())
                .row(),
            Row::new("shells where it is never found", NODE * self.nodes() as f64)
                .against(NODE * (self.n as f64 - 1.))
                .row(),
            Row::new("the level's energy", self.energy)
                .against(hydrogen_level(ONE * self.n as f64))
                .row(),
            // The wave found, against Laguerre's for its n: their overlap over both sizes.
            Row::new(
                "the wave, as Laguerre's",
                ONE * laguerre_overlap(&self.wave, self.n, 0),
            )
            .against(ONE)
            .row(),
        ];
        let most = Row::new("most often found at", NM * self.most());
        out.push(if self.n == 1 {
            most.against(NM * BOHR).row()
        } else {
            most.row()
        });
        // The places seen so far: their mean distance, judged by the spread of a mean of so many.
        let seen: Vec<f64> = self
            .cloud
            .iter()
            .take(self.seen.value() as usize)
            .map(|p| p[0])
            .collect();
        if seen.len() >= 10 {
            let n = seen.len() as f64;
            let (mut up, mut down) = (0., 0.);
            for p in &self.wave {
                up += p[0] * p[0] * p[1] * p[1];
                down += p[1] * p[1];
            }
            let sd = (up / down.max(1e-300) - self.mean().powi(2)).max(0.).sqrt();
            out.push(
                Row::new(
                    "mean distance of the places seen",
                    NM * (seen.iter().sum::<f64>() / n),
                )
                .against(NM * self.law())
                .spread(NM * (sd / n.sqrt()))
                .row(),
            );
        }
        out.push(Count::new("places seen", seen.len() as u64, "points").row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The electron's places, each at its true distance from the proton in the middle.
        let reach = self.reach().max(1e-6);
        let k = 0.4 / reach as f32;
        for p in self.cloud.iter().take(self.seen.value() as usize) {
            let (r, a) = (p[0] as f32 * k, p[1] as f32);
            stage.disc(
                [0.6 + r * a.cos(), 0.52 + r * a.sin()],
                0.004,
                ink::COOL,
                0.8,
                0.3,
            );
        }
        stage.disc([0.6, 0.52], 0.008, ink::HOT, 1., 1.);
        let ring = self.law() as f32 * k;
        stage.ring([0.6, 0.52], ring, 0.003, ink::WARM, 1., 0.4);
        // Beside it, the wave squared against distance.
        let top = self
            .wave
            .iter()
            .map(|p| p[1] * p[1])
            .fold(0., f64::max)
            .max(1e-300);
        let pts: Vec<[f32; 2]> = self
            .wave
            .iter()
            .map(|p| {
                [
                    1.1 + 0.42 * (p[0] / reach) as f32,
                    0.88 - 0.5 * (p[1] * p[1] / top) as f32,
                ]
            })
            .collect();
        stage.line([1.1, 0.88], [1.52, 0.88], 0.0015, ink::WALL, 1., 0.);
        stage.path(&pts, 0.003, ink::COOL, 1., 0.5);
        stage.tag(
            [0.1, 0.08],
            "each dot a place the electron is found; ring: the law's mean distance",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [1.08, 0.88],
            format!("out to {reach} nm", reach = crate::short(reach)),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let reach = self.reach();
        let top = self
            .wave
            .iter()
            .map(|p| p[1] * p[1])
            .fold(0., f64::max)
            .max(1e-300);
        let pts: Vec<[f64; 2]> = self
            .wave
            .iter()
            .map(|p| [p[0], p[1] * p[1] / top])
            .collect();
        let n = self.n;
        let law_top = (0..=400)
            .map(|i| Self::law_wave(n, reach * f64::from(i) / 400.).powi(2))
            .fold(0., f64::max)
            .max(1e-300);
        Plot {
            x: Axis::new("distance from the proton", 0., reach).of::<crate::units::Nanometre>(),
            y: Axis::new("how often found there, of the most", 0., 1.05),
            series: vec![
                Series::measured("the wave stepped out, squared", Trace::Line, pts, ink::COOL),
                Series::law("the law", 0., reach, 300, move |r| {
                    Self::law_wave(n, r).powi(2) / law_top
                }),
            ],
        }
    }
    /// The electron's cloud in three dimensions: ψ at [`SAMPLES`] distances from the proton
    /// out to the wave's reach (`D(FIRST + i)`, signed, over its largest size), drawn as a ball
    /// glowing as ψ² with a quarter cut away. `D(0)` the level, `D(1)` the samples, `D(2)`
    /// the radius, `D(3)` where it is most often found, `D(4)` its mean distance and `D(5)`
    /// the law's, `D(6)` the ball's radius (where ψ² falls to 10⁻⁵ of its largest), in the
    /// scene's lengths.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let reach = self.reach().max(1e-9);
        let scene = |nm: f64| (nm / reach) as f32 * RADIUS;
        let psi: Vec<f64> = (0..SAMPLES)
            .map(|i| self.psi(reach * (i as f64 + 0.5) / SAMPLES as f64 / BOHR))
            .collect();
        let top = psi.iter().fold(0., |a: f64, v| a.max(v.abs())).max(1e-300);
        let mut s = Solid::new(
            "orbital",
            View {
                at: [0., 0., 0.],
                distance: 3.9,
                yaw: 0.32,
                pitch: 0.62,
            },
        );
        s.put(0, self.n as f32);
        s.put(1, SAMPLES as f32);
        s.put(2, RADIUS);
        s.put(3, scene(self.most()));
        s.put(4, scene(self.mean()));
        s.put(5, scene(self.law()));
        // The ball out to the farthest sample where ψ² is still 10⁻⁵ of its largest.
        let shown = psi
            .iter()
            .rposition(|v| (v / top).powi(2) >= 1e-5)
            .map_or(SAMPLES, |i| i + 1);
        // No wave to show (it has been taken away): no ball, only the proton.
        let ball = if psi.iter().all(|v| *v == 0.) {
            0.
        } else {
            RADIUS * shown as f32 / SAMPLES as f32
        };
        s.put(6, ball);
        s.view.distance = (if ball > 0. { ball } else { RADIUS }) * 3.2;
        for (i, v) in psi.iter().enumerate() {
            s.put(FIRST + i, (v / top) as f32);
        }
        let most = scene(self.most());
        s.label(
            [
                most * std::f32::consts::FRAC_1_SQRT_2,
                0.0,
                most * std::f32::consts::FRAC_1_SQRT_2,
            ],
            format!("most often found at {}", length(self.most())),
            ink::WARM,
        );
        kit::note(
            &mut s.flat,
            format!(
                "level {}: ψ² out to {}, a quarter cut away; brightness: log ψ² over 10⁵",
                self.n,
                length(reach)
            ),
        );
        s.flat.tag([0.06, 0.93], "ψ > 0", ink::COOL, Anchor::Start);
        s.flat.tag([0.22, 0.93], "ψ < 0", ink::GOLD, Anchor::Start);
        s.flat.tag([0.38, 0.93], "proton", ink::HOT, Anchor::Start);
        Some(s)
    }
}

pub const ORBITAL: Lens = Lens {
    scale: Some(-10),
    params: ORBITAL_PARAMS,
    switches: &[Switch::part(
        "the electron's wave",
        "hydrogen-atom",
        &[
            "mean distance from the proton",
            "most often found at",
            "the level's energy",
        ],
    )],
    ..super::spine::lens_of("orbital", "4E", |seed| Box::new(Orbital::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::shared_electron::SharedElectron;
    use crate::chem::shared_electron::integrals;

    #[test]
    fn the_electrons_mean_distance_is_one_and_a_half_n_squared_bohr_radii() {
        assert!((BOHR - 0.052_918).abs() < 1e-5, "{BOHR}");
        let mut o = Orbital::new(3);
        for n in 1..=3usize {
            o.set(&[n as f64]);
            assert!(
                (o.mean() / o.law() - 1.).abs() < 0.02,
                "{n}: {} {}",
                o.mean(),
                o.law()
            );
            assert_eq!(o.nodes(), n - 1, "{n}");
        }
        o.set(&[1.]);
        assert!((o.most() / BOHR - 1.).abs() < 0.03, "{}", o.most());
        // Without its wave the electron falls onto the proton: found only at its surface,
        // its energy the pull's there; with the wave back, the atom is whole again.
        o.switch(0, false);
        assert!((o.mean() - PROTON_RADIUS).abs() < 1e-12 && o.nodes() == 0);
        assert!((o.energy.value() - fallen()).abs() < 1e-6 && fallen() < -1e6);
        // The picture: no cloud round the proton, at the atom's scale.
        assert_eq!(o.solid().unwrap().data.get(6).copied(), Some(0.));
        assert!((o.reach() - 6. * o.law()).abs() < 1e-12);
        o.switch(0, true);
        assert!((o.mean() / o.law() - 1.).abs() < 0.02 && (o.energy.value() + 13.6).abs() < 0.3);
    }

    #[test]
    fn the_sum_binds_near_the_lcao_distance_and_the_difference_does_not() {
        let o = Orbital::new(1);
        // The grid's overlap of two 1s waves against its closed form, e^(−r)(1 + r + r²/3).
        for r in [1., 2.5, 4.] {
            let [s, ..] = integrals(&o, r);
            let s0 = (-r).exp() * (1. + r + r * r / 3.);
            assert!((s - s0).abs() < 0.02, "S at {r}: {s} {s0}");
        }
        let b = SharedElectron::new(1);
        // LCAO for H₂⁺: about 2.5 Bohr radii and 1.8 eV.
        let r0 = b.least.0.value();
        assert!((r0 - 2.49).abs() < 0.12, "{r0}");
        assert!((b.binding() - 1.76).abs() < 0.15, "{}", b.binding());
        let mut apart = b;
        apart.sum = false;
        let mut last = f64::INFINITY;
        for i in 0..60 {
            let e = apart.energy(1. + 0.12 * f64::from(i));
            assert!(e <= last + 1e-6, "{i}");
            last = e;
        }
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_cloud_the_shader_reads_is_the_wave_stepped_out() {
        for n in 1..=3 {
            let mut o = Orbital::new(3);
            o.set(&[n as f64]);
            let s = o.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(0) as usize, n);
            assert_eq!(d(1) as usize, SAMPLES);
            let reach = o.wave.last().map_or(1., |p| p[0]);
            assert!((f64::from(d(3)) - o.most() / reach * f64::from(RADIUS)).abs() < 1e-5);
            assert!((f64::from(d(4)) - o.mean() / reach * f64::from(RADIUS)).abs() < 1e-5);
            // The ball ends where ψ² has fallen to 10⁻⁵ of its largest, no sooner.
            let ball = d(6) / RADIUS * SAMPLES as f32;
            let last = (ball.round() as usize).saturating_sub(1);
            let edge = d(FIRST + last);
            assert!(edge * edge >= 1e-5, "n {n}: {edge}");
            let past = s.data.get(FIRST + last + 1..FIRST + SAMPLES).unwrap_or(&[]);
            assert!(past.iter().all(|v| v * v < 1e-5), "n {n}");
            let psi: Vec<f64> = (0..SAMPLES)
                .map(|i| o.psi(reach * (i as f64 + 0.5) / SAMPLES as f64 / BOHR))
                .collect();
            let top = psi.iter().fold(0., |a: f64, v| a.max(v.abs()));
            for (i, v) in psi.iter().enumerate() {
                assert!(
                    (f64::from(d(FIRST + i)) - v / top).abs() < 1e-5,
                    "n {n} at {i}"
                );
            }
            // As many shells of no ψ in what the shader reads as the wave has nodes.
            let crossings = s
                .data
                .get(FIRST..FIRST + SAMPLES)
                .unwrap_or(&[])
                .windows(2)
                .filter(|w| matches!(w, [a, b] if a * b < 0.))
                .count();
            assert_eq!(crossings, o.nodes(), "n {n}");
        }
    }
}
