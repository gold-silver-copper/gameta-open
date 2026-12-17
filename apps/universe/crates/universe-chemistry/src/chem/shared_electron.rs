use crate::Switch;
use crate::chem::orbital::Orbital;
use crate::kit;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::math::vector_calculus::double_integral;
use crate::phys::constants::LIGHT;
use crate::phys::swing_rate;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// Two protons share one electron: its wave is the sum or the difference of two of the
/// hydrogen lens's 1s waves, one on each proton. Its energy at each distance is added up
/// from those waves by the double integral; with the protons' push, the sum has a lowest
/// energy at a distance, the bond, and the protons vibrate about it at simple harmonic
/// motion's rate for that curve's stiffness.
#[derive(Clone)]
pub struct SharedElectron {
    /// One atom's 1s wave.
    pub orbital: Orbital,
    /// Distance, and the energies without the protons' push (sum, difference), hartree.
    curve: Vec<[f64; 3]>,
    /// The atom's own energy: the held orbital's.
    pub atom: Q<ElectronVolt>,
    pub sum: bool,
    pub push: bool,
    /// The electron's shared wave: without it the electron's energy is the atom's at every
    /// distance (it lowers nothing as the protons near).
    pub wave: bool,
    /// The protons' distance apart and how fast it grows, how far they were pulled from rest
    /// when let go, and the time since.
    pub distance: Q<BohrRadius>,
    pub speed: Q<MetrePerSecond>,
    pub pulled: Q<BohrRadius>,
    pub time: Q<Femtosecond>,
    /// Where the in-phase curve is lowest and how low, and its stiffness.
    pub least: (Q<BohrRadius>, Q<ElectronVolt>),
    pub stiffness: Q<NewtonPerMetre>,
    /// When it last crossed its bottom going in, and the time between the last two crossings.
    pub crossed: Option<Q<Femtosecond>>,
    pub period: Option<Q<Femtosecond>>,
    /// The protons flew apart or fell together since they were last let go from outside.
    pub lost: bool,
    /// The atom's energy the curve was built on: the held orbital's, read again as it runs.
    pub built_on: Q<ElectronVolt>,
}

const OUT_OF_PHASE: Slider<Pure> =
    Slider::new(0, Range::new("waves out of phase", 0., 1., 0.).whole());
const PULLED: Slider<BohrRadius> =
    Slider::new(1, Range::new("pulled from its rest", -1., 3., 0.25));

pub const SHARED_PARAMS: &[Param] = &[OUT_OF_PHASE.param, PULLED.param];
/// The proton's mass in electron masses, and the pair's reduced mass; atomic units of time a
/// viewer's second; the curve's distances, Bohr radii; a hartree, eV; an atomic unit of time, fs.
pub const PROTON: f64 = 1_836.152_673;
pub const REDUCED: f64 = PROTON / 2.;
pub const PACE: f64 = 900.;
pub const NEAR: f64 = 0.6;
pub const FAR: f64 = 9.;
pub const POINTS: usize = 120;
pub const HARTREE: f64 = 27.211_386;
pub const AU_FS: f64 = 2.418_884e-2;
/// Strips of each of the double integral's two sides.
const STRIPS: usize = 160;

/// The three integrals of two 1s waves `r` apart: overlap S, the other proton's pull on one
/// wave J, and the exchange K (atomic units), each by the double integral in coordinates
/// riding on the protons (μ = 1 + (top − 1)q², crowding its strips near them, and ν).
pub fn integrals(orbital: &Orbital, r: f64) -> [f64; 3] {
    let half = r / 2.;
    let top = 1. + 44. / r;
    let over = |f: &dyn Fn(f64, f64, f64, f64) -> f64| {
        double_integral(
            |q, nu| {
                let mu = 1. + (top - 1.) * q * q;
                let (a, b) = (orbital.psi(half * (mu + nu)), orbital.psi(half * (mu - nu)));
                f(mu, nu, a, b) * 2. * (top - 1.) * q
            },
            [0., 1.],
            [-1., 1.],
            STRIPS,
        )
    };
    let s = over(&|mu, nu, a, b| a * b * (mu * mu - nu * nu));
    let j = over(&|mu, nu, a, _| a * a * (mu + nu));
    let k = over(&|mu, nu, a, b| a * b * (mu - nu));
    let volume = half * half * half * std::f64::consts::TAU;
    // ψ = u/r with ∫u² dr = 1 carries 4π less than a wave normalised in space: put it back.
    let norm = 1. / (4. * std::f64::consts::PI);
    [
        s * volume * norm,
        j * volume * norm / half,
        k * volume * norm / half,
    ]
}

/// LCAO's energy of the in-phase pair against an atom and a proton apart, hartree, at `r` Bohr
/// radii: the protons' push and the three integrals in their closed forms, worked apart
/// (S = e^(−r)(1 + r + r²/3), J = 1/r − e^(−2r)(1 + 1/r), K = e^(−r)(1 + r)).
fn lcao(r: f64) -> f64 {
    lcao_level(r, true)
}

/// [`lcao`] with the waves added (`sum`) or one taken from the other: the bonding or the
/// antibonding level of the pair against an atom and a proton apart, hartree, worked apart.
pub fn lcao_level(r: f64, sum: bool) -> f64 {
    let s = exp(-r) * (1. + r + r * r / 3.);
    let j = 1. / r - exp(-2. * r) * (1. + 1. / r);
    let k = exp(-r) * (1. + r);
    if sum {
        1. / r - (j + k) / (1. + s)
    } else {
        1. / r - (j - k) / (1. - s)
    }
}

/// LCAO's bottom, worked apart: where its curve is lowest (by golden sections), how deep
/// (hartree), and its curvature there (hartree a Bohr radius squared).
fn lcao_bottom() -> (f64, f64, f64) {
    let g = (square_root_of(5.) - 1.) / 2.;
    let (mut a, mut b) = (1.5, 4.);
    for _ in 0..80 {
        let (c, d) = (b - g * (b - a), a + g * (b - a));
        if lcao(c) < lcao(d) {
            b = d;
        } else {
            a = c;
        }
    }
    let (r, h) = ((a + b) / 2., 1e-3);
    let curve = (lcao(r - h) - 2. * lcao(r) + lcao(r + h)) / (h * h);
    (r, lcao(r), curve)
}

/// One electron volt, a Bohr radius, a femtosecond, a second's rate: the rows' units.
const EV: Q<ElectronVolt> = Q::new(1.);
const A0: Q<BohrRadius> = Q::new(1.);
const FS: Q<Femtosecond> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);

/// A rate of `omega` radians an atomic unit of time, as a wavenumber: ω/2πc.
fn wavenumber(omega: f64) -> Q<PerCentimetre> {
    let rate = PER_SECOND * (omega / (FS * AU_FS).to::<Second>().value());
    (rate / (LIGHT * std::f64::consts::TAU)).to()
}

/// A rate of `v` Bohr radii an atomic unit of time, as a speed.
fn speed_of(v: f64) -> Q<MetrePerSecond> {
    ((A0 * v).to::<Metre>() / (FS * AU_FS).to::<Second>()).to()
}

/// A speed in Bohr radii an atomic unit of time.
fn speed_au(v: Q<MetrePerSecond>) -> f64 {
    (v * (FS * AU_FS).to::<Second>()).to::<BohrRadius>().value()
}

/// A stiffness of `k` hartree a Bohr radius squared, in newtons a metre.
fn stiffness_of(k: f64) -> Q<NewtonPerMetre> {
    let a0 = A0.to::<Metre>();
    ((EV * (k * HARTREE)).to::<Joule>() / (a0 * a0)).to()
}

/// The energy curves of two of `orbital`'s waves (distance, in phase, out of phase), hartree,
/// and the atom's own energy, the orbital's.
fn curves(orbital: &Orbital) -> (Vec<[f64; 3]>, Q<ElectronVolt>) {
    let atom = orbital.energy.value() / HARTREE;
    let curve = (0..POINTS)
        .map(|i| {
            let r = NEAR + (FAR - NEAR) * i as f64 / (POINTS - 1) as f64;
            let [s, j, k] = integrals(orbital, r);
            [r, atom - (j + k) / (1. + s), atom - (j - k) / (1. - s)]
        })
        .collect();
    (curve, orbital.energy)
}

impl SharedElectron {
    pub fn new(seed: u64) -> Self {
        let orbital = Orbital::new(seed);
        let (curve, atom) = curves(&orbital);
        let built_on = orbital.energy;
        let mut b = Self {
            orbital,
            curve,
            atom,
            sum: true,
            push: true,
            wave: true,
            distance: A0 * 3.,
            speed: speed_of(0.),
            pulled: PULLED.start(),
            time: FS * 0.,
            least: (A0 * 2.5, EV * atom.value()),
            stiffness: stiffness_of(0.1),
            crossed: None,
            period: None,
            lost: false,
            built_on,
        };
        b.shape();
        b
    }
    /// The curves built again on the held orbital as it is now.
    fn rebuild(&mut self) {
        (self.curve, self.atom) = curves(&self.orbital);
        self.built_on = self.orbital.energy;
        self.shape();
    }
    /// The rate of a small vibration about the bottom, radians an atomic unit of time: simple
    /// harmonic motion's own, √(k/μ).
    pub fn rate(&self) -> f64 {
        swing_rate(self.stiffness_au() / REDUCED)
    }
    /// The curve's stiffness at its bottom, hartree a Bohr radius squared.
    pub fn stiffness_au(&self) -> f64 {
        let a0 = A0.to::<Metre>();
        (self.stiffness * a0 * a0).to::<ElectronVolt>().value() / HARTREE
    }
    /// The atom's own energy, hartree.
    pub fn atom_au(&self) -> f64 {
        self.atom.value() / HARTREE
    }
    /// The protons' distance apart, Bohr radii.
    pub fn apart(&self) -> f64 {
        self.distance.value()
    }
    /// The energy at a distance on the chosen curve (Catmull–Rom through the points), hartree.
    pub fn energy(&self, r: f64) -> f64 {
        self.level(r, self.sum)
    }
    /// The energy at a distance with the two waves added (`sum`) or one taken from the other,
    /// the protons' push in or not as the model holds it, hartree: the one electron's level
    /// of the pair, bonding or antibonding.
    pub fn level(&self, r: f64, sum: bool) -> f64 {
        let col = if sum { 1 } else { 2 };
        let last = POINTS - 1;
        let x = ((r - NEAR) / (FAR - NEAR) * last as f64).clamp(0., last as f64 - 1e-9);
        let i = x.floor() as usize;
        let t = x - i as f64;
        let get = |k: usize| {
            self.curve
                .get(k.min(last))
                .and_then(|p| p.get(col))
                .copied()
                .unwrap_or(0.)
        };
        let (p0, p1, p2, p3) = if self.wave {
            (get(i.saturating_sub(1)), get(i), get(i + 1), get(i + 2))
        } else {
            let a = self.atom_au();
            (a, a, a, a)
        };
        let e = 0.5
            * (2. * p1
                + (p2 - p0) * t
                + (2. * p0 - 5. * p1 + 4. * p2 - p3) * t * t
                + (3. * p1 - p0 - 3. * p2 + p3) * t * t * t);
        e + if self.push { 1. / r.max(1e-9) } else { 0. }
    }
    pub fn force(&self, r: f64) -> f64 {
        let h = 1e-3;
        -(self.energy(r + h) - self.energy(r - h)) / (2. * h)
    }
    /// The bottom of the in-phase curve with the push, by a parabola through its lowest
    /// sample and the two beside it: where, how deep, how stiff.
    pub fn shape(&mut self) {
        let (sum, push, wave) = (self.sum, self.push, self.wave);
        self.sum = true;
        self.push = true;
        self.wave = true;
        let n = 400;
        let r = |i: usize| NEAR + 0.2 + (FAR - NEAR - 0.6) * i as f64 / n as f64;
        let low = (0..=n)
            .min_by(|a, b| self.energy(r(*a)).total_cmp(&self.energy(r(*b))))
            .unwrap_or(0);
        let h = r(1) - r(0);
        let (e0, e1, e2) = (
            self.energy(r(low) - h),
            self.energy(r(low)),
            self.energy(r(low) + h),
        );
        let c = ((e0 - 2. * e1 + e2) / (h * h)).max(1e-6);
        let shift = (e0 - e2) / (2. * h * c);
        self.least = (
            A0 * (r(low) + shift),
            EV * ((e1 - 0.5 * c * shift * shift) * HARTREE),
        );
        self.stiffness = stiffness_of(c);
        self.sum = sum;
        self.push = push;
        self.wave = wave;
        self.let_go();
    }
    /// [`SharedElectron::least`] in the stepper's atomic units: Bohr radii, hartrees.
    fn least_au(&self) -> (f64, f64) {
        (self.least.0.value(), self.least.1.value() / HARTREE)
    }
    pub fn let_go(&mut self) {
        self.distance = A0 * (self.least_au().0 + self.pulled.value()).clamp(NEAR + 0.1, FAR - 0.5);
        self.speed = speed_of(0.);
        self.time = FS * 0.;
        self.crossed = None;
        self.period = None;
        self.lost = false;
    }
    /// How far the bottom lies below an atom and a proton apart, eV.
    pub fn binding(&self) -> f64 {
        (self.atom_au() - self.least_au().1) * HARTREE
    }
    /// Atomic units of time: the pair stepped by the velocity Verlet rule, in atomic units.
    pub fn advance(&mut self, au: f64) {
        let n = (au / 2.).ceil().max(1.) as usize;
        let h = au / n as f64;
        let (mut x, mut v, mut t) = (
            self.apart(),
            speed_au(self.speed),
            self.time.value() / AU_FS,
        );
        for _ in 0..n {
            let before = x - self.least_au().0;
            let a0 = self.force(x) / REDUCED;
            x += v * h + 0.5 * a0 * h * h;
            if x > FAR - 0.3 || x < NEAR + 0.05 {
                // Flown apart, or fallen together with nothing to keep them apart: again.
                self.let_go();
                self.lost = true;
                return;
            }
            let a1 = self.force(x) / REDUCED;
            v += 0.5 * (a0 + a1) * h;
            t += h;
            let after = x - self.least_au().0;
            if before > 0. && after <= 0. {
                let now = FS * (t * AU_FS);
                if let Some(last) = self.crossed {
                    self.period = Some(now - last);
                }
                self.crossed = Some(now);
            }
        }
        (self.distance, self.speed, self.time) = (A0 * x, speed_of(v), FS * (t * AU_FS));
    }
}

impl Model for SharedElectron {
    fn set(&mut self, values: &[f64]) {
        let sum = OUT_OF_PHASE.read(values).value() < 0.5;
        let pulled = PULLED.read(values);
        if (sum, pulled) != (self.sum, self.pulled) {
            (self.sum, self.pulled) = (sum, pulled);
            self.let_go();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let held = match index {
            0 => &mut self.push,
            1 => &mut self.wave,
            _ => return,
        };
        if *held != on {
            *held = on;
            self.let_go();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance((dt.at_most(0.1) * PACE).s());
        self.orbital.step(dt);
        // The atom the curves stand on is the held orbital's: changed there, built again.
        if self.orbital.energy != self.built_on {
            self.rebuild();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The bottom against LCAO's closed forms, worked apart: where, how deep, how fast a
        // small vibration about it goes, and the ion's whole energy there against Bohr's
        // lowest level less that depth.
        let (r, depth, curve) = lcao_bottom();
        let mut out = vec![
            Row::new("distance", self.distance).row(),
            Row::new("lowest energy at", A0 * self.least_au().0)
                .against(A0 * r)
                .row(),
            Row::new("bond energy", EV * self.binding())
                .against(EV * (-depth * HARTREE))
                .row(),
            Row::new(
                "the ion's energy at the bottom",
                EV * (self.least_au().1 * HARTREE),
            )
            .against(EV * ((depth - 0.5) * HARTREE))
            .row(),
            Row::new(
                "a small vibration, as a wavenumber",
                wavenumber(self.rate()),
            )
            .against(wavenumber(square_root_of(curve / REDUCED)))
            .row(),
        ];
        // The time between the last two passes inward through the bottom, against a spring of
        // the in-phase curve's stiffness there, 2π√(μ/k), worked apart. Waiting while the first
        // vibration since they were let go is not yet timed; once they have flown apart or
        // fallen together, none is found. Out of phase the curve has no bottom to vibrate
        // about: the spring's law says nothing there.
        let spring = std::f64::consts::TAU * square_root_of(REDUCED / self.stiffness_au());
        let row = Row::new("one vibration", self.period.unwrap_or(FS * 0.))
            .against(FS * (spring * AU_FS))
            .row();
        out.push(match (self.sum, self.period, self.lost) {
            (false, _, _) => row.unscored(),
            (true, Some(_), _) => row,
            (true, None, false) => row.waiting(),
            (true, None, true) => row.found_none(),
        });
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The electron's cloud about the two protons, a slice through their axis.
        let centre = [0.8f32, 0.4];
        let scale = 0.055f32;
        let half = self.apart() / 2.;
        let sign = if self.sum { 1. } else { -1. };
        let (nx, ny) = (64, 30);
        let mut cells = Vec::with_capacity(nx * ny);
        let mut peak: f64 = 1e-12;
        for iy in 0..ny {
            for ix in 0..nx {
                let x = (ix as f64 - nx as f64 / 2. + 0.5) * 0.22;
                let y = (iy as f64 - ny as f64 / 2. + 0.5) * 0.22;
                let ra = ((x + half).powi(2) + y * y).sqrt();
                let rb = ((x - half).powi(2) + y * y).sqrt();
                let psi = self.orbital.psi(ra) + sign * self.orbital.psi(rb);
                let d = psi * psi;
                peak = peak.max(d);
                cells.push((x, y, d));
            }
        }
        for (x, y, d) in cells {
            let k = (d / peak).sqrt() as f32;
            if k > 0.12 {
                stage.disc(
                    [centre[0] + x as f32 * scale, centre[1] - y as f32 * scale],
                    0.009,
                    ink::mix(ink::COOL, ink::INK, k * 0.5),
                    0.8 * k * k,
                    0.8 * k * k,
                );
            }
        }
        for s in [-1f32, 1.] {
            stage.disc(
                [centre[0] + s * half as f32 * scale, centre[1]],
                0.014,
                ink::GOLD,
                1.,
                1.5,
            );
        }
        // The energy curve below, and where the pair is on it.
        let (gx0, gx1, gy0, gy1) = (0.3f32, 1.3f32, 0.66f32, 0.95f32);
        let (emin, emax) = (self.least_au().1 - 0.02, self.atom_au() + 0.12);
        let gx = |r: f64| gx0 + ((r - NEAR) / (FAR - NEAR)) as f32 * (gx1 - gx0);
        let gy =
            |e: f64| gy1 - (((e - emin) / (emax - emin)) as f32).clamp(-0.1, 1.05) * (gy1 - gy0);
        stage.line(
            [gx0, gy(self.atom_au())],
            [gx1, gy(self.atom_au())],
            0.0012,
            ink::DIM,
            0.8,
            0.,
        );
        let pts: Vec<[f32; 2]> = (0..=200)
            .map(|i| {
                let r = NEAR + 0.15 + (FAR - NEAR - 0.15) * f64::from(i) / 200.;
                [gx(r), gy(self.energy(r))]
            })
            .collect();
        let col = if self.sum { ink::GREEN } else { ink::HOT };
        stage.path(&pts, 0.003, col, 0.95, 0.5);
        stage.disc(
            [gx(self.apart()), gy(self.energy(self.apart()))],
            0.011,
            ink::INK,
            1.,
            1.4,
        );
        stage.tag(
            [gx1, gy(self.atom_au()) - 0.015],
            "an atom and a proton apart",
            ink::DIM,
            Anchor::End,
        );
        stage.tag(
            [0.1, 0.08],
            if self.sum {
                "the two 1s waves added"
            } else {
                "one 1s wave taken from the other"
            },
            ink::COOL,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let curve = |sum: bool| {
            let mut me = self.clone();
            me.sum = sum;
            (0..=150)
                .map(|i| {
                    let r = NEAR + 0.15 + (FAR - NEAR - 0.15) * f64::from(i) / 150.;
                    [r, (me.energy(r) - self.atom_au()) * HARTREE]
                })
                .collect::<Vec<_>>()
        };
        Plot {
            x: Axis::new("distance", NEAR, FAR).of::<crate::units::BohrRadius>(),
            y: Axis::new("energy against apart", -4., 6.).of::<crate::units::ElectronVolt>(),
            series: vec![
                Series::theory("waves added", Trace::Line, curve(true)),
                Series::measured(
                    "one taken from the other",
                    Trace::Line,
                    curve(false),
                    ink::HOT,
                ),
                Series::measured(
                    "the pair now",
                    Trace::Dots,
                    vec![[
                        self.apart(),
                        (self.energy(self.apart()) - self.atom_au()) * HARTREE,
                    ]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.let_go();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[1] < 0.62).then(|| {
            let r = 2. * f64::from((at[0] - 0.8) / 0.055).abs();
            (1, (r - self.least_au().0).clamp(-1., 3.))
        })
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let x = 0.8 + (self.apart() / 2.) as f32 * 0.055;
        vec![Some([x.min(1.55), 0.4])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("orbital", &self.orbital)]
    }
    crate::inside!(orbital);
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.molecule().solid(super::mol3d::view(5.2));
        s.view.at = [0., 0.4, -0.8];
        s.view.distance = 6.2;
        let (_, at) = self.panel();
        s.label(
            super::mol3d::panel_point(0.02, 1.02),
            "energy against the distance apart",
            ink::VIOLET,
        );
        s.label(super::mol3d::panel_point(at[0], at[1]), "now", ink::GOLD);
        let half = (self.apart() / 2.) as f32 * SCENE_BOHR;
        s.label([-half, 0.16, 0.], "proton", ink::HOT);
        s.label([half, 0.16, 0.], "proton", ink::HOT);
        kit::note(
            &mut s.flat,
            if self.sum {
                "in phase: ψa + ψb"
            } else {
                "out of phase: ψa − ψb"
            },
        );
        s.flat.tag(
            [1.54, 0.07],
            format!("{} Bohr radii apart", crate::short(self.apart())),
            ink::INK,
            Anchor::End,
        );
        s.flat.tag([0.06, 0.93], "ψ > 0", ink::COOL, Anchor::Start);
        s.flat.tag([0.2, 0.93], "ψ < 0", ink::GOLD, Anchor::Start);
        s.flat.tag(
            [1.54, 0.93],
            format!("bond energy {} eV", crate::short(self.binding())),
            ink::MUTED,
            Anchor::End,
        );
        s.spots = vec![Some([half, -0.5, 0.])];
        Some(s)
    }
}

/// The scene's lengths a Bohr radius, how far out the wave is sampled, and how many samples.
const SCENE_BOHR: f32 = 0.45;
const CLOUD_REACH: f64 = 6.;
const CLOUD_SAMPLES: usize = 96;

impl SharedElectron {
    /// The two protons where the model holds them now, and the electron they share as a
    /// glowing cloud: ψ = ψ1s(r_a) ± ψ1s(r_b) from the orbital's own stepped wave (in phase
    /// or out of phase as the model takes it), coloured by ψ's sign.
    pub fn molecule(&self) -> super::mol3d::Mol {
        use super::mol3d::{Atom, Cloud, Mol, mat};
        let half = (self.apart() / 2.) as f32 * SCENE_BOHR;
        let psi: Vec<f64> = (0..CLOUD_SAMPLES)
            .map(|i| {
                self.orbital
                    .psi(CLOUD_REACH * (i as f64 + 0.5) / CLOUD_SAMPLES as f64)
            })
            .collect();
        let top = psi.iter().fold(0f64, |a, v| a.max(v.abs())).max(1e-300);
        let proton = |x: f32| Atom {
            at: [x, 0., 0.],
            radius: 0.05,
            material: mat::HOT,
            charge: 0.,
        };
        let (curve, at) = self.panel();
        Mol {
            curve: Some((curve, at)),
            atoms: vec![proton(-half), proton(half)],
            cloud: Some(Cloud {
                sum: self.sum,
                apart: half * 2.,
                reach: CLOUD_REACH as f32 * SCENE_BOHR,
                psi: psi.iter().map(|v| (v / top) as f32).collect(),
            }),
            floor: -60.,
            ..Mol::default()
        }
    }
    /// The panel: the energy against the protons' distance on the curve the model takes
    /// (in phase or out, with or without their push), over its own range, and where the
    /// protons are now.
    pub fn panel(&self) -> (Vec<f32>, [f32; 2]) {
        let (r0, r1) = (NEAR + 0.2, FAR - 0.5);
        let (lo, hi) = (self.least_au().1 - 0.02, self.atom_au() + 0.06);
        let up = |e: f64| ((e - lo) / (hi - lo)).clamp(0., 1.) as f32;
        let n = super::mol3d::MAX_CURVE;
        let curve = (0..n)
            .map(|i| up(self.energy(r0 + (r1 - r0) * i as f64 / (n - 1) as f64)))
            .collect();
        let across = ((self.apart() - r0) / (r1 - r0)).clamp(0., 1.) as f32;
        (curve, [across, up(self.energy(self.apart()))])
    }
}

pub const SHARED_ELECTRON: Lens = Lens {
    scale: Some(-10),
    params: SHARED_PARAMS,
    switches: &[
        Switch::term("the protons' push on each other", &["one vibration"]),
        Switch::part("the electron's shared wave", "orbital", &["one vibration"]),
    ],
    poke: Some("Let go again"),
    ..super::spine::lens_of("shared-electron", "5B", |seed| {
        Box::new(SharedElectron::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    /// Protons flown apart before a vibration was timed: none was found, not one of 0 fs.
    #[test]
    fn a_vibration_never_timed_is_none_found() {
        let mut m = SharedElectron::new(1);
        (m.lost, m.period) = (true, None);
        let row = m
            .observables()
            .into_iter()
            .find(|o| o.name() == "one vibration");
        assert!(
            row.is_some_and(|o| o.seen() == crate::Seen::None),
            "{row:?}"
        );
    }
    #[test]
    fn a_small_vibration_keeps_the_springs_time() {
        let mut b = SharedElectron::new(2);
        b.set(&[0., 0.05]);
        for _ in 0..600 {
            b.advance((crate::dt!(PACE / 60.)).s());
        }
        let p = b.period.map_or(0., |p| p.value() / AU_FS);
        let law = std::f64::consts::TAU / (b.stiffness_au() / REDUCED).sqrt();
        assert!((p / law - 1.).abs() < 0.05, "{p} {law}");
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_cloud_is_the_orbitals_wave_round_protons_where_the_model_holds_them() {
        let mut b = SharedElectron::new(2);
        b.advance((crate::dt!(40.)).s());
        let s = b.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let half = (b.apart() / 2.) as f32 * SCENE_BOHR;
        let first = crate::chem::mol3d::ATOMS;
        assert!((d(first) + half).abs() < 1e-6 && (d(first + 6) - half).abs() < 1e-6);
        assert!((d(4) - 2. * half).abs() < 1e-6);
        assert_eq!(d(3), if b.sum { 1. } else { -1. });
        let psi = crate::chem::mol3d::PSI;
        let top = (0..CLOUD_SAMPLES)
            .map(|i| {
                b.orbital
                    .psi(CLOUD_REACH * (i as f64 + 0.5) / CLOUD_SAMPLES as f64)
                    .abs()
            })
            .fold(0., f64::max);
        for i in [0, 10, 40] {
            let want = b
                .orbital
                .psi(CLOUD_REACH * (i as f64 + 0.5) / CLOUD_SAMPLES as f64)
                / top;
            assert!((f64::from(d(psi + i)) - want).abs() < 1e-5);
        }
        // A 1s wave falls away from the proton.
        assert!(d(psi) > d(psi + 40));
        // The panel's ball is on the curve, at the protons' distance.
        let (curve, at) = b.panel();
        let curve_at = crate::chem::mol3d::CURVE;
        assert_eq!(d(curve_at + 5), curve[5]);
        let lo = b.least_au().1 - 0.02;
        let hi = b.atom_au() + 0.06;
        let want = ((b.energy(b.apart()) - lo) / (hi - lo)).clamp(0., 1.) as f32;
        assert!((at[1] - want).abs() < 1e-6 && d(12) == at[1]);
    }
}
