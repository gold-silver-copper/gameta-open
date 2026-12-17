//! Two polar molecules, each a pair of opposite partial charges a bond apart, tumble near each
//! other. Their energy is what each charge keeps against the others' push (Coulomb's law,
//! summed by potential energy's own law). Lined up head to tail they hold each other; tumbling,
//! every turn is taken or refused by the Boltzmann factor of the energy it costs, so the
//! turns that hold them are kept more often, and on the whole they still attract: weaker than
//! lined up, and weaker the warmer they are. The same pull, with larger charges at a shorter
//! reach, is the hydrogen bond.
//!
//! Each molecule also holds its electrons in a cloud, held to it as by a spring: as stiff as
//! makes the molecule as polarisable as it is. Even at rest the two clouds ring, keeping half a
//! photon of each way they ring (line spectra's own law); Coulomb's push between them couples
//! their springs, so they ring at shifted rates (simple harmonic motion's own law), and together
//! they keep less than apart. That drop is the dispersion (London) force every molecule feels.

use crate::kit::{self, LawPlot};
use crate::law::Law;
use crate::math::trigonometry::long_side;
use crate::phys::atoms::line_photon;
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, LIGHT, PERMITTIVITY, PLANCK};
use crate::phys::electricity::push;
use crate::phys::energy::kept_along;
use crate::phys::swing_rate;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, BOLTZMANN, CHARGE as E_CHARGE, Dice, Lens, Model, Observable, Param,
    Plot, Range, Row, Slider, Stage, Switch, Tape, Trace, ink,
};
use std::f64::consts::TAU;

const CHARGE: Slider<ElementaryCharge> =
    Slider::new(0, Range::new("charge at each end", 0.1, 0.4, 0.3));
const APART: Slider<Picometre> = Slider::new(
    1,
    Range::new("distance between them", 350., 900., 400.).sym("r"),
);
const WARMTH: Slider<Kelvin> = Slider::new(2, Range::new("temperature", 200., 500., 300.).sym("T"));
const POLARISABLE: Slider<CubicNanometre> = Slider::new(
    3,
    Range::new("each molecule's polarisability", 0.0005, 0.005, 0.00164),
);
const PARAMS: &[Param] = &[CHARGE.param, APART.param, WARMTH.param, POLARISABLE.param];
/// The length of each molecule's bond, between its two charges.
const BOND: Q<Picometre> = Q::new(100.);
const MEAN: &str = "mean energy, tumbling";
const LINED: &str = "energy, lined up head to tail";
const DISPERSION: &str = "dispersion (London) energy";
/// Turns tried a second, and how many turns apart the energies are kept.
const TURNS_A_SECOND: f64 = 6000.;
const EVERY: u32 = 20;
/// The points the energy kept between two charges is tabled at, evenly from half the nearest
/// the charges come to twice the farthest.
const TABLED: usize = 512;
const DOUBLINGS: i32 = 36;
/// The grid the mean is worked apart on: points in each molecule's tilt and in their twist.
const GRID: usize = 24;
const JOULE: Q<Joule> = Q::new(1.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);
const NM: Q<Nanometre> = Q::new(1.);

type Vec3 = [f64; 3];

/// The energy two charges keep against each other's push at each distance: Coulomb's law
/// summed by potential energy's own law, from far away in.
#[derive(Clone)]
struct Table {
    /// The distances it is tabled at, metres, evenly from the nearest to the farthest.
    points: Vec<f64>,
    like: Vec<f64>,
    unlike: Vec<f64>,
}

impl Table {
    /// From `near` to `far` metres, for charges of `q` each.
    fn new(q: Q<Coulomb>, near: f64, far: f64) -> Self {
        let points: Vec<f64> = (0..TABLED)
            .map(|i| near + (far - near) * i as f64 / (TABLED - 1) as f64)
            .collect();
        let kept = |a: Q<Coulomb>, b: Q<Coulomb>| -> Vec<f64> {
            let force = |x: f64| push(a, b, METRE * x).value();
            let mut out = vec![kept_between(a, b, far); TABLED];
            for i in (0..TABLED - 1).rev() {
                let before = out.get(i + 1).copied().unwrap_or(0.);
                if let (Some(u), Some(from), Some(to)) =
                    (out.get_mut(i), points.get(i + 1), points.get(i))
                {
                    *u = before + kept_along(force, *from, *to);
                }
            }
            out
        };
        Self {
            like: kept(q, q),
            unlike: kept(q, q * -1.),
            points,
        }
    }
    /// The energy at `r` metres, between the points either side.
    fn at(&self, r: f64, like: bool) -> f64 {
        let list = if like { &self.like } else { &self.unlike };
        let k = self.points.partition_point(|p| *p < r).clamp(1, TABLED - 1);
        let get = |v: &Vec<f64>, j: usize| v.get(j).copied().unwrap_or(0.);
        let (x0, x1) = (get(&self.points, k - 1), get(&self.points, k));
        let (a, b) = (get(list, k - 1), get(list, k));
        a + ((r - x0) / (x1 - x0)).clamp(0., 1.) * (b - a)
    }
}

/// Each molecule's two charges: + at the head, − at the tail, about its centre `at`, along `u`.
fn ends(at: Vec3, u: Vec3, d: f64) -> [(bool, Vec3); 2] {
    let h = u.map(|x| x * d / 2.);
    [
        (true, [at[0] + h[0], at[1] + h[1], at[2] + h[2]]),
        (false, [at[0] - h[0], at[1] - h[1], at[2] - h[2]]),
    ]
}

/// How far apart two points are: the long side of their right triangles (Pythagoras's own
/// law, twice).
fn distance(a: Vec3, b: Vec3) -> f64 {
    long_side(long_side(a[0] - b[0], a[1] - b[1]), a[2] - b[2])
}

/// How far apart two points are, apart.
fn distance_apart(a: Vec3, b: Vec3) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (x * x + y * y + z * z).sqrt()
}

/// The energy two point charges keep against each other's push `d` metres apart: Coulomb's
/// law summed by potential energy's own law from far away in, stretch by stretch, each twice
/// as far out as the last.
fn kept_between(a: Q<Coulomb>, b: Q<Coulomb>, d: f64) -> f64 {
    let force = |x: f64| push(a, b, METRE * x).value();
    (0..DOUBLINGS)
        .map(|k| {
            let near = d * 2f64.powi(k);
            kept_along(force, 2. * near, near)
        })
        .sum()
}

static LAW: Law = Law::new("intermolecular-forces");

/// The dispersion (London) energy of two molecules of `polarisability` (α/4πε₀, a volume)
/// `r` apart, as a law called. Each holds an electron's cloud on a spring as stiff as makes it
/// that polarisable, k = e²/(4πε₀α): Coulomb's push between two electrons a metre apart over
/// the volume. The clouds' energy moved together, along the line between them and across it,
/// is what the four charges keep against each other's push (potential energy's own law); its
/// mixed second difference couples the springs. Each of the six ways they then ring (simple
/// harmonic motion's own rate) keeps half a photon (line spectra's own law); the drop from
/// what the two clouds keep apart is the energy, a mole of pairs' worth.
pub fn dispersion(polarisability: Q<CubicNanometre>, r: Q<Nanometre>) -> Q<KilojoulePerMole> {
    let (e, r) = (ELEMENTARY, r.to::<Metre>().value());
    let spring = push(e, e, METRE).value() / polarisability.to::<CubicMetre>().value();
    let apart = |p: Vec3, q: Vec3| long_side(long_side(p[0] - q[0], p[1] - q[1]), p[2] - q[2]);
    // Cloud A moved by `u` from its nucleus at the origin, cloud B by `w` from its at r: what
    // the charges of one keep against those of the other.
    let energy = |u: Vec3, w: Vec3| -> f64 {
        let (nucleus, cloud) = ([r, 0., 0.], [r + w[0], w[1], w[2]]);
        kept_between(e, e * -1., apart([0.; 3], cloud))
            + kept_between(e * -1., e, apart(u, nucleus))
            + kept_between(e * -1., e * -1., apart(u, cloud))
    };
    let h = r * 1e-3;
    let coupling = |along: bool| {
        let moved = |s: f64| {
            if along {
                [s * h, 0., 0.]
            } else {
                [0., s * h, 0.]
            }
        };
        let at = |s: f64, t: f64| energy(moved(s), moved(t));
        (at(1., 1.) - at(1., -1.) - at(-1., 1.) + at(-1., -1.)) / (4. * h * h)
    };
    let (along, across) = (coupling(true), coupling(false));
    let mass = ELECTRON_MASS.value();
    let half_photon = |stiffness: f64| {
        let omega = swing_rate(stiffness / mass);
        line_photon(NM * (TAU * LIGHT.value() / omega * 1e9)).value() / 2.
    };
    let kept = half_photon(spring + along)
        + half_photon(spring - along)
        + 2. * (half_photon(spring + across) + half_photon(spring - across));
    LAW.gives(molar(JOULE * (kept - 6. * half_photon(spring))))
}

/// The same, apart: the springs k = e²/(4πε₀α) coupled by −2e²/(4πε₀r³) along the line and
/// e²/(4πε₀r³) across it, each of the six ways ringing at √((k ± c)/m), keeping ½ħω.
fn dispersion_apart(polarisability: Q<CubicNanometre>, r: Q<Nanometre>) -> Q<KilojoulePerMole> {
    let k = coulomb_apart() * E_CHARGE * E_CHARGE;
    let spring = k / polarisability.to::<CubicMetre>().value();
    let c = k / r.to::<Metre>().value().powi(3);
    let hbar = PLANCK.value() / TAU;
    let w = |s: f64| (s / ELECTRON_MASS.value()).sqrt();
    let rings = w(spring - 2. * c) + w(spring + 2. * c) + 2. * (w(spring + c) + w(spring - c));
    molar(JOULE * (hbar / 2. * (rings - 6. * w(spring))))
}

/// London's far law, apart: −(3/4)ħω₀α²/r⁶, ω₀ the cloud's own rate.
fn london(polarisability: Q<CubicNanometre>, r: f64) -> f64 {
    let alpha = polarisability.to::<CubicMetre>().value();
    let omega = (coulomb_apart() * E_CHARGE * E_CHARGE / alpha / ELECTRON_MASS.value()).sqrt();
    -0.75 * PLANCK.value() / TAU * omega * alpha * alpha / r.powi(6)
}

/// Coulomb's constant, 1/(4πε₀), apart.
fn coulomb_apart() -> f64 {
    1. / (4. * std::f64::consts::PI * PERMITTIVITY.value())
}

struct Pair {
    q: Q<ElementaryCharge>,
    r: Q<Picometre>,
    t: Q<Kelvin>,
    alpha: Q<CubicNanometre>,
    /// The two clouds' dispersion energy at this distance.
    london: Q<KilojoulePerMole>,
    table: Table,
    /// Each molecule's direction, head first.
    a: Vec3,
    b: Vec3,
    dice: Dice,
    warm: bool,
    tried: u32,
    owed: Q<Second>,
    energies: Vec<Q<Joule>>,
    trace: Tape,
    /// The mean worked apart for these settings.
    apart: Q<Joule>,
}

impl Pair {
    fn new(seed: u64) -> Self {
        let mut m = Self {
            q: CHARGE.start(),
            r: APART.start(),
            t: WARMTH.start(),
            alpha: POLARISABLE.start(),
            london: Q::new(0.),
            table: Table::new(Q::new(1.), 1., 2.),
            a: [1., 0., 0.],
            b: [1., 0., 0.],
            dice: Dice::new(seed),
            warm: true,
            tried: 0,
            owed: Q::new(0.),
            energies: Vec::new(),
            trace: Tape::new(400),
            apart: Q::new(0.),
        };
        m.again();
        m
    }

    fn again(&mut self) {
        let (r, d) = (self.r.to::<Metre>().value(), BOND.to::<Metre>().value());
        self.table = Table::new(self.q.to(), (r - d) / 2., 2. * (r + d));
        self.apart = mean_apart(self.q, self.r, self.t);
        self.london = dispersion(self.alpha, self.r.to());
        self.energies.clear();
        self.trace.clear();
    }

    /// The pair's energy with the molecules along `a` and `b`, the second `r` along x.
    fn energy(&self, a: Vec3, b: Vec3) -> f64 {
        let (r, d) = (self.r.to::<Metre>().value(), BOND.to::<Metre>().value());
        let mut u = 0.;
        for (pa, xa) in ends([0.; 3], a, d) {
            for (pb, xb) in ends([r, 0., 0.], b, d) {
                u += self.table.at(distance(xa, xb), pa == pb);
            }
        }
        u
    }

    fn kt(&self) -> f64 {
        BOLTZMANN * self.t.value()
    }

    /// One turn tried: a molecule given a direction at random, kept if it costs nothing, or
    /// by the chance the Boltzmann factor of what it costs gives (every turn kept with the
    /// factor taken away).
    fn turn(&mut self) {
        let first = self.dice.chance(0.5);
        let new = self.dice.direction();
        let (a, b) = if first { (new, self.b) } else { (self.a, new) };
        let cost = self.energy(a, b) - self.energy(self.a, self.b);
        let keep = !self.warm || cost <= 0. || self.dice.chance(boltzmann(cost, self.kt()));
        if keep {
            (self.a, self.b) = (a, b);
        }
    }

    fn mean(&self) -> Option<Q<Joule>> {
        (!self.energies.is_empty()).then(|| {
            self.energies.iter().copied().fold(Q::new(0.), |s, e| s + e)
                / self.energies.len() as f64
        })
    }
}

/// An energy a pair has, as a mole of pairs has it.
fn molar(e: Q<Joule>) -> Q<KilojoulePerMole> {
    KJ_MOL * (e.value() * AVOGADRO / 1e3)
}

/// The two molecules lined up head to tail, by Coulomb's law, apart:
/// kq²(2/r − 1/(r − d) − 1/(r + d)).
fn lined_apart(q: Q<ElementaryCharge>, r: Q<Picometre>) -> Q<Joule> {
    let (q, r, d) = (
        q.to::<Coulomb>().value(),
        r.to::<Metre>().value(),
        BOND.to::<Metre>().value(),
    );
    let k = coulomb_apart();
    JOULE * (k * q * q * (2. / r - 1. / (r - d) - 1. / (r + d)))
}

/// The mean energy of the tumbling pair, apart: every pair of directions on a grid, each
/// weighed by e^(−U/kT), the energies by Coulomb's law between the four pairs of charges.
fn mean_apart(q: Q<ElementaryCharge>, r: Q<Picometre>, t: Q<Kelvin>) -> Q<Joule> {
    let (q, r, d) = (
        q.to::<Coulomb>().value(),
        r.to::<Metre>().value(),
        BOND.to::<Metre>().value(),
    );
    let k = coulomb_apart();
    let kt = BOLTZMANN * t.value();
    let n = GRID as f64;
    let (mut num, mut den) = (0., 0.);
    for i in 0..GRID {
        let ca = -1. + (2. * i as f64 + 1.) / n;
        let a = [ca, (1. - ca * ca).sqrt(), 0.];
        for j in 0..GRID {
            let cb = -1. + (2. * j as f64 + 1.) / n;
            let sb = (1. - cb * cb).sqrt();
            for m in 0..GRID {
                let phi = std::f64::consts::TAU * (m as f64 + 0.5) / n;
                let b = [cb, sb * phi.cos(), sb * phi.sin()];
                let mut u = 0.;
                for (pa, xa) in ends([0.; 3], a, d) {
                    for (pb, xb) in ends([r, 0., 0.], b, d) {
                        let sign = if pa == pb { 1. } else { -1. };
                        u += sign * k * q * q / distance_apart(xa, xb);
                    }
                }
                let w = (-u / kt).exp();
                num += u * w;
                den += w;
            }
        }
    }
    JOULE * (num / den)
}

/// The mean energy of two point dipoles tumbling far apart, Keesom's: −(2/3)p⁴/((4πε₀)²kT r⁶).
fn keesom(q: Q<ElementaryCharge>, r: f64, t: Q<Kelvin>) -> f64 {
    let p = q.to::<Coulomb>().value() * BOND.to::<Metre>().value();
    let k = coulomb_apart();
    -(2. / 3.) * p.powi(4) * k * k / (BOLTZMANN * t.value() * r.powi(6))
}

impl Model for Pair {
    fn set(&mut self, values: &[f64]) {
        let v = (CHARGE.read(values), APART.read(values), WARMTH.read(values));
        let alpha = POLARISABLE.read(values);
        if v != (self.q, self.r, self.t) || alpha != self.alpha {
            (self.q, self.r, self.t) = v;
            self.alpha = alpha;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.warm {
            self.warm = on;
            self.energies.clear();
            self.trace.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.owed = self.owed + Q::<Second>::new(1.) * (dt.at_most(0.1).s() * TURNS_A_SECOND);
        while self.owed.value() >= 1. {
            self.owed = self.owed - Q::new(1.);
            self.turn();
            self.tried += 1;
            if self.tried.is_multiple_of(EVERY) {
                let e = JOULE * self.energy(self.a, self.b);
                self.energies.push(e);
                self.trace
                    .push([self.energies.len() as f64, molar(e).value()]);
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let lined = JOULE * self.energy([1., 0., 0.], [1., 0., 0.]);
        let samples: Vec<Q<KilojoulePerMole>> = self.energies.iter().map(|e| molar(*e)).collect();
        vec![
            Row::new(LINED, molar(lined))
                .against(molar(lined_apart(self.q, self.r)))
                .row(),
            Row::mean(MEAN, &samples)
                .against(molar(self.apart))
                .row()
                .waiting_if(samples.len() < 50),
            Row::new(DISPERSION, self.london)
                .against(dispersion_apart(self.alpha, self.r.to()))
                .row(),
        ]
    }
    /// The warmth each turn is weighed against, as a mole of pairs has it.
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("thermal energy, kT", molar(JOULE * self.kt())).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        // The two molecules as the model turns them, seen from above (the nearer end
        // brighter), the distance between their centres drawn to scale.
        let scale = 0.0011_f32;
        let r = self.r.value() as f32;
        let d = BOND.value() as f32;
        let centre_a = [0.32_f32, 0.42_f32];
        let centre_b = [centre_a[0] + r * scale, centre_a[1]];
        for (c, u) in [(centre_a, self.a), (centre_b, self.b)] {
            let h = [u[0] as f32 * d * scale / 2., -u[1] as f32 * d * scale / 2.];
            let head = [c[0] + h[0], c[1] + h[1]];
            let tail = [c[0] - h[0], c[1] - h[1]];
            let near = (0.6 + 0.4 * u[2] as f32).clamp(0.2, 1.);
            stage.line(tail, head, 0.008, ink::MUTED, 0.9, 0.);
            stage.disc(head, 0.022, ink::WARM, near, 0.4);
            stage.disc(tail, 0.022, ink::COOL, 1.2 - near, 0.4);
            stage.tag([head[0], head[1] - 0.035], "δ+", ink::WARM, Anchor::Middle);
            stage.tag([tail[0], tail[1] - 0.035], "δ−", ink::COOL, Anchor::Middle);
        }
        stage.line(
            [centre_a[0], 0.62],
            [centre_b[0], 0.62],
            kit::pen::HAIR,
            ink::MUTED,
            0.9,
            0.,
        );
        stage.tag(
            [(centre_a[0] + centre_b[0]) / 2., 0.66],
            format!("{} pm", crate::short(self.r.value())),
            ink::MUTED,
            Anchor::Middle,
        );
        // The energy now, a mole's worth, traced over the turns kept.
        let (x0, x1, y0, y1) = (0.1_f32, 1.5_f32, 0.74_f32, 0.94_f32);
        let pts = self.trace.to_vec();
        let low = molar(JOULE * self.energy([1., 0., 0.], [1., 0., 0.])).value();
        let high = -low;
        let first = pts.first().map_or(0., |p| p[0]);
        let last = pts.last().map_or(1., |p| p[0]).max(first + 1.);
        let at = |p: &[f64; 2]| {
            [
                x0 + (x1 - x0) * ((p[0] - first) / (last - first)) as f32,
                y1 - (y1 - y0) * ((p[1] - low) / (high - low)).clamp(0., 1.) as f32,
            ]
        };
        let zero = y1 - (y1 - y0) * ((0. - low) / (high - low)) as f32;
        stage.line([x0, zero], [x1, zero], kit::pen::HAIR, ink::DIM, 0.8, 0.);
        let line: Vec<[f32; 2]> = pts.iter().map(at).collect();
        stage.path(&line, kit::pen::FINE, ink::GOLD, 0.9, 0.3);
        if let Some(m) = self.mean() {
            stage.tag(
                [1.5, 0.12],
                format!("on the whole {} kJ/mol", crate::short(molar(m).value())),
                ink::GOLD,
                Anchor::End,
            );
        }
        stage.tag(
            [1.5, 0.2],
            format!(
                "lined up {} kJ/mol, kT {}",
                crate::short(low),
                crate::short(molar(JOULE * self.kt()).value())
            ),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag([x0, y0 - 0.02], "energy now", ink::MUTED, Anchor::Start);
        stage.tag(
            [1.5, 0.28],
            format!(
                "dispersion {} kJ/mol (far law {})",
                crate::short(self.london.value()),
                crate::short(
                    molar(JOULE * london(self.alpha, self.r.to::<Metre>().value())).value()
                )
            ),
            ink::VIOLET,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let (q, t) = (self.q, self.t);
        let measured: Vec<[f64; 2]> = self
            .mean()
            .map(|m| [self.r.value(), molar(m).value()])
            .into_iter()
            .collect();
        let bottom = molar(JOULE * keesom(q, APART.param.min() * 1e-12, t)).value();
        LawPlot::new(
            Axis::new(
                "distance between them",
                APART.param.min(),
                APART.param.max(),
            )
            .of::<Picometre>(),
            Axis::new("mean energy", bottom * 1.1, 0.).of::<KilojoulePerMole>(),
        )
        .measured("tumbling, measured", Trace::Dots, measured, ink::GOLD)
        .law(move |r| molar(JOULE * keesom(q, r * 1e-12, t)).value())
        .done()
    }
    fn poke(&mut self) {
        self.energies.clear();
        self.trace.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        Vec::new()
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("keesom-energy"),
    params: PARAMS,
    switches: &[Switch::part("the Boltzmann factor", "boltzmann-factor", &[MEAN]).after(20.)],
    poke: Some("Measure again"),
    ..super::spine::lens_of("intermolecular-forces", "5B", |seed| {
        Box::new(Pair::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Lined up, the pair's energy from the table of Coulomb's law is the four charges' sum,
    /// apart; tumbling with the Boltzmann factor, the pair holds, near the mean worked apart;
    /// without it, it does not.
    #[test]
    fn tumbling_polar_molecules_still_attract() {
        let mut m = Pair::new(5);
        let lined = m.energy([1., 0., 0.], [1., 0., 0.]);
        let law = lined_apart(m.q, m.r).value();
        assert!(((lined - law) / law).abs() < 1e-3, "{lined} {law}");
        for _ in 0..600 {
            m.step(crate::dt!(0.05));
        }
        let mean = m.mean().map_or(f64::NAN, |e| e.value());
        let apart = m.apart.value();
        assert!(
            apart < 0. && ((mean - apart) / apart).abs() < 0.1,
            "{mean} {apart}"
        );
        m.switch(0, false);
        for _ in 0..600 {
            m.step(crate::dt!(0.05));
        }
        let free = m.mean().map_or(f64::NAN, |e| e.value());
        assert!(free.abs() < 0.25 * apart.abs(), "{free} {apart}");
    }

    /// The clouds' coupled ringing keeps less than apart, as London's far law has it, and as the
    /// springs' rates worked apart have it to a part in a thousand.
    #[test]
    fn coupled_clouds_keep_less_than_apart() {
        let alpha = POLARISABLE.start();
        for r in [0.4, 0.8] {
            let d = dispersion(alpha, NM * r).value();
            let apart = dispersion_apart(alpha, NM * r).value();
            let far = molar(JOULE * london(alpha, r * 1e-9)).value();
            assert!(
                d < 0. && ((d - apart) / apart).abs() < 1e-3,
                "{r}: {d} {apart}"
            );
            assert!(((d - far) / far).abs() < 0.03, "{r}: {d} {far}");
        }
    }

    /// Far apart, the mean worked apart is Keesom's r⁻⁶ law.
    #[test]
    fn far_apart_the_mean_falls_as_the_sixth_power() {
        let (q, t) = (CHARGE.min(), WARMTH.max());
        let r = APART.max();
        let mean = mean_apart(q, r, t).value();
        let far = keesom(q, 900e-12, t);
        assert!(((mean - far) / far).abs() < 0.05, "{mean} {far}");
    }
}
