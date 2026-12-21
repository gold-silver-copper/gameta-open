//! What a material is to heat, fire and flow: how it conducts and stores
//! heat (`Thermal`), how it burns (`Burns`), how it flows as a liquid
//! (`Flows`), when it melts or falls out (`Gives`), and how it weakens
//! hot (`Weakens`). Each is a row's own data, its user's content, with
//! sources; the constants here are published values a user may copy (as
//! `Materials::sheet` is a rule a user may call), never a game's.

use crate::matter::{Material, MaterialId};

/// Up to 16 points (°C, value), linear between, flat past the ends.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Table16 {
    points: [(f32, f32); 16],
    len: u8,
}

impl Table16 {
    /// The same value at every temperature.
    pub const fn constant(v: f32) -> Self {
        Self {
            points: [(0.0, v); 16],
            len: 1,
        }
    }

    /// A table through `points` (°C rising); none if empty, unsorted, not
    /// finite or over 16.
    pub fn new(points: &[(f32, f32)]) -> Option<Self> {
        let len = u8::try_from(points.len())
            .ok()
            .filter(|n| (1..=16).contains(n))?;
        let finite = points.iter().all(|(t, v)| t.is_finite() && v.is_finite());
        let rising = points.windows(2).all(|w| matches!(w, [a, b] if a.0 < b.0));
        if !finite || !rising {
            return None;
        }
        let mut table = Self {
            points: [(0.0, 0.0); 16],
            len,
        };
        for (slot, p) in table.points.iter_mut().zip(points) {
            *slot = *p;
        }
        Some(table)
    }

    /// Its value at `t_c` (°C): linear between its points, flat past its
    /// ends (and at its first below a NaN).
    pub fn at(&self, t_c: f32) -> f32 {
        linear(self.knots(), t_c, |p| p.0, |p| p.1)
    }

    fn knots(&self) -> &[(f32, f32)] {
        self.points.get(..usize::from(self.len)).unwrap_or(&[])
    }

    /// The same table, every value times `k`.
    pub fn scaled(&self, k: f32) -> Self {
        let mut out = *self;
        for p in &mut out.points {
            p.1 *= k;
        }
        out
    }

    /// Whether it is one value throughout.
    pub fn is_constant(&self) -> bool {
        self.knots()
            .windows(2)
            .all(|w| matches!(w, [a, b] if a.1 == b.1))
    }

    /// Its integral from its first point to `t_c` (°C), in doubles: of a
    /// specific heat, the heat a kilogram takes (J/kg). Exact for the
    /// table: quadratic between its points, linear past its ends.
    pub fn integral(&self, t_c: f32) -> f64 {
        let t = f64::from(if t_c.is_nan() { 0.0 } else { t_c });
        let Some(&(t0, v0)) = self.knots().first() else {
            return 0.0;
        };
        let (mut e, mut ta, mut va) = (0.0, f64::from(t0), f64::from(v0));
        if t <= ta {
            return va * (t - ta);
        }
        for &(tb, vb) in self.knots().get(1..).unwrap_or(&[]) {
            let (tb, vb) = (f64::from(tb), f64::from(vb));
            let x = t.min(tb) - ta;
            e += x * (va + 0.5 * (vb - va) / (tb - ta) * x);
            if t <= tb {
                return e;
            }
            (ta, va) = (tb, vb);
        }
        e + va * (t - ta)
    }

    /// The temperature (°C) a kilogram reaches from `t_c` given `e` (J/kg;
    /// taken, below nought), the table its specific heat (values above
    /// nought): `solve(integral(t_c) + e)`, walked from `t_c` across the
    /// points it passes.
    pub fn step(&self, t_c: f32, e: f64) -> f32 {
        let knots = self.knots();
        let (Some(&first), Some(&last)) = (knots.first(), knots.last()) else {
            return t_c;
        };
        let value = |t: f64| f64::from(self.at(t as f32)).max(1e-9);
        let (mut t, mut left) = (f64::from(t_c), e.abs());
        let up = e >= 0.0;
        for _ in 0..=knots.len() {
            // (The next point the way it goes, and the slope to it.)
            let next = if up {
                knots.iter().find(|k| f64::from(k.0) > t)
            } else {
                knots.iter().rev().find(|k| f64::from(k.0) < t)
            };
            let v = value(t);
            let Some(&(tk, vk)) = next else {
                let flat = if up { last.1 } else { first.1 };
                let x = left / f64::from(flat).max(1e-9);
                return (if up { t + x } else { t - x }) as f32;
            };
            let (tk, vk) = (f64::from(tk), f64::from(vk).max(1e-9));
            let width = (tk - t).abs();
            let whole = width * 0.5 * (v + vk);
            if left <= whole {
                // (½ m x² + v x = left along the way, m the slope that way.)
                let m = if width > 0.0 { (vk - v) / width } else { 0.0 };
                let root = (v * v + 2.0 * m * left).max(0.0).sqrt();
                let x = 2.0 * left / (v + root).max(1e-12);
                return (if up { t + x } else { t - x }) as f32;
            }
            left -= whole;
            t = tk;
        }
        t as f32
    }

    /// The temperature (°C) at which `integral` is `e`: its inverse, for a
    /// table of values above nought (a specific heat).
    pub fn solve(&self, e: f64) -> f32 {
        let Some(&(t0, v0)) = self.knots().first() else {
            return 0.0;
        };
        let (mut at, mut ta, mut va) = (0.0, f64::from(t0), f64::from(v0).max(1e-9));
        if e <= 0.0 {
            return (ta + e / va) as f32;
        }
        for &(tb, vb) in self.knots().get(1..).unwrap_or(&[]) {
            let (tb, vb) = (f64::from(tb), f64::from(vb).max(1e-9));
            let width = tb - ta;
            let whole = width * 0.5 * (va + vb);
            if e <= at + whole {
                // (½ m x² + va x = r, the root that is the rise.)
                let (r, m) = (e - at, (vb - va) / width);
                let root = (va * va + 2.0 * m * r).max(0.0).sqrt();
                return (ta + 2.0 * r / (va + root).max(1e-12)) as f32;
            }
            (at, ta, va) = (at + whole, tb, vb);
        }
        (ta + (e - at) / va) as f32
    }
}

/// Linear between `points` (by `x`, rising), flat past the ends; the
/// first's at a NaN; nought for none.
fn linear<P>(points: &[P], t: f32, x: impl Fn(&P) -> f32, y: impl Fn(&P) -> f32) -> f32 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    if t.is_nan() || t <= x(first) {
        return y(first);
    }
    for pair in points.windows(2) {
        let [a, b] = pair else { continue };
        if t <= x(b) {
            let (xa, xb) = (x(a), x(b));
            if t == xb {
                return y(b);
            }
            return y(a) + (y(b) - y(a)) * ((t - xa) / (xb - xa));
        }
    }
    points.last().map_or(0.0, y)
}

/// How a material conducts and stores heat: its conductivity (W/m·K) and
/// specific heat (J/kg·K) against its temperature, and its surface's
/// emissivity. Its density is its row's (`Material::density_kg_m3`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Thermal {
    pub conductivity: Table16,
    pub specific_heat: Table16,
    pub emissivity: f32,
}

/// Two points as a table.
const fn two(a: (f32, f32), b: (f32, f32)) -> Table16 {
    let mut points = [b; 16];
    points[0] = a;
    Table16 { points, len: 2 }
}

impl Thermal {
    /// Carbon steel: λ(θ) = 54 − 0.0333θ W/m·K below 800 °C, 27.3 above
    /// (EN 1993-1-2 §3.4.1.3); c(θ) of EN 1993-1-2 §3.4.1.2 sampled at 16
    /// points, densest about its peak at 735 °C (its enthalpy from 20 °C
    /// within 2 % of the formula's at every temperature); ε 0.7 (§2.2(2)).
    pub const STEEL: Self = Self {
        conductivity: two((20.0, 53.334), (800.0, 27.3)),
        specific_heat: Table16 {
            points: [
                (20.0, 439.8),
                (300.0, 564.74),
                (500.0, 666.5),
                (600.0, 760.22),
                (650.0, 813.75),
                (700.0, 1008.16),
                (720.0, 1388.33),
                (730.0, 2291.25),
                (735.0, 5000.0),
                (740.0, 2525.0),
                (750.0, 1482.89),
                (770.0, 1001.92),
                (800.0, 803.26),
                (850.0, 694.75),
                (900.0, 650.0),
                (1200.0, 650.0),
            ],
            len: 16,
        },
        emissivity: 0.7,
    };
    /// Normal-weight concrete: λ 1.6 W/m·K, c 900 J/kg·K (EN 1992-1-2
    /// §3.3.3, between its limits at 20 °C; §3.3.2), ε 0.7 (§2.2).
    pub const CONCRETE: Self = Self {
        conductivity: Table16::constant(1.6),
        specific_heat: Table16::constant(900.0),
        emissivity: 0.7,
    };
    /// Softwood: λ 0.12 W/m·K, c 1500 J/kg·K (estimated: EN 1995-1-2
    /// Annex B's range at 20 °C); ε 0.9 (estimated).
    pub const WOOD: Self = Self {
        conductivity: Table16::constant(0.12),
        specific_heat: Table16::constant(1500.0),
        emissivity: 0.9,
    };
    /// Gypsum board: λ 0.48 W/m·K, c 840 J/kg·K (Quintiere, *Fundamentals
    /// of Fire Phenomena*, 2006, property table); ε 0.9 (estimated).
    pub const GYPSUM: Self = Self {
        conductivity: Table16::constant(0.48),
        specific_heat: Table16::constant(840.0),
        emissivity: 0.9,
    };
    /// Glass: λ 1.0 W/m·K, c 840 J/kg·K (handbook); ε 0.9 (estimated).
    pub const GLASS: Self = Self {
        conductivity: Table16::constant(1.0),
        specific_heat: Table16::constant(840.0),
        emissivity: 0.9,
    };
    /// Aluminium alloy (2024): λ 121 W/m·K, c 900 J/kg·K (handbook); ε 0.3
    /// (estimated: oxidised, between bare 0.1 and painted 0.9).
    pub const ALUMINIUM: Self = Self {
        conductivity: Table16::constant(121.0),
        specific_heat: Table16::constant(900.0),
        emissivity: 0.3,
    };
    /// Sprayed mineral-fibre insulation: λ 0.12 W/m·K, c 1200 J/kg·K
    /// (estimated: vendor ranges 0.08–0.15 W/m·K); ε 0.9 (estimated).
    pub const INSULATION: Self = Self {
        conductivity: Table16::constant(0.12),
        specific_heat: Table16::constant(1200.0),
        emissivity: 0.9,
    };
}

/// What burns of a solid, and how.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Burns {
    /// The surface temperature of piloted ignition (°C).
    pub ignites_c: f32,
    /// The least flux that ignites it at all (kW/m²).
    pub critical_kw_m2: f32,
    /// Its apparent thermal inertia for ignition, `kρc` (W²·s/m⁴·K²): the
    /// flux-time product `(π/4) kρc (T_ig − T_0)²` that lights a face. Read
    /// from ignition tests, it folds in the face's losses, moisture and
    /// pyrolysis, so it is above the row's own `kρc`.
    pub ignition_inertia: f32,
    /// Its effective heat of combustion (MJ/kg).
    pub heat_mj_kg: f32,
    /// Its heat of gasification L_g (MJ/kg, Tewarson).
    pub gasify_mj_kg: f32,
    /// Its own flame's flux on its burning faces (kW/m²): the one fitted
    /// value (the char's insulation folded in).
    pub flame_kw_m2: f32,
    /// The share of its mass left as char.
    pub char: f32,
    /// Soot made per kilogram burned (kg/kg).
    pub soot: f32,
    /// The share of its heat release radiated (χr).
    pub radiant: f32,
    /// How many burn rows `Materials::add` makes with it (none for a burn
    /// row itself).
    pub steps: u8,
}

impl Burns {
    /// Softwood: piloted ignition at 350 °C above 12 kW/m² (Babrauskas,
    /// *Ignition Handbook*, 2003: 250–400 °C, mid estimated); an apparent
    /// ignition `kρc` of 8e5 W²·s/m⁴·K² (fitted: it lights at 76 s under 30
    /// kW/m², Babrauskas' softwoods 60–100 s; the handbook's apparent
    /// inertias of woods span about 3e5–1e6, where the row's own kρc is
    /// 8.1e4); 17.5 MJ/kg
    /// (EN 1991-1-2 Table E.3); L_g 1.8 MJ/kg and soot 0.015 kg/kg
    /// (Tewarson, SFPE Handbook: Douglas fir, red oak); char 0.25
    /// (estimated); χr 0.30 (estimated, SFPE range 0.2–0.4); its flame's
    /// flux 5 kW/m², fitted once on EN 1995-1-2's charring rate β0 = 0.65
    /// mm/min at 30 minutes in the ISO gas (T21: 19.8 mm against 19.5; it
    /// folds in the char's insulation, so it is under Tewarson's 20–40 for
    /// small flames on bare solids: started from 25).
    pub const WOOD: Self = Self {
        ignites_c: 350.0,
        critical_kw_m2: 12.0,
        ignition_inertia: 8.0e5,
        heat_mj_kg: 17.5,
        gasify_mj_kg: 1.8,
        flame_kw_m2: 5.0,
        char: 0.25,
        soot: 0.015,
        radiant: 0.30,
        steps: 4,
    };
    /// A room's mixed contents (upholstery, papers, plastics over wood):
    /// lit alone they burn on and grow, as wood's thick faces do not.
    /// Ignition 300 °C at a critical 9 kW/m² and the apparent `kρc` of thin
    /// mixed solids 1e5; ΔH 20 MJ/kg, L_g 1.5 MJ/kg, soot 0.05 kg/kg and χr
    /// 0.35 (Tewarson, SFPE Handbook: foams, fabrics and cellulosics); its
    /// flame's flux 22 kW/m² (Tewarson's 20–40 for small flames); char 0.15
    /// (estimated). One fire test's worth of a row, not any one room's.
    pub const FURNISHINGS: Self = Self {
        ignites_c: 300.0,
        critical_kw_m2: 9.0,
        ignition_inertia: 1.0e5,
        heat_mj_kg: 20.0,
        gasify_mj_kg: 1.5,
        flame_kw_m2: 22.0,
        char: 0.15,
        soot: 0.05,
        radiant: 0.35,
        steps: 4,
    };
}

/// A liquid: how it flows, boils and burns.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Flows {
    /// The depth it stops spreading at on a dry floor (m).
    pub film_m: f32,
    /// The roughness of the floor it flows over (Manning n, s/m^⅓).
    pub manning: f32,
    /// Its surface tension (N/m): its drops' size when sprayed.
    pub surface_tension: f32,
    /// Its boiling point (°C) and latent heat of vaporisation (J/kg).
    pub boils_c: f32,
    pub latent_j_kg: f32,
    /// The film's own conductivity (W/m·K) and specific heat (J/kg·K).
    pub conductivity: f32,
    pub specific_heat: f32,
    /// Its bulk modulus (MPa): how stiff it is confined, its row's modulus
    /// (`Material::liquid`).
    pub bulk_mpa: f32,
    /// Its kinematic viscosity (m²/s): the laminar part of a film's friction,
    /// `3ν u / h²`, which brings a thin film to rest.
    pub viscosity: f32,
    /// A drop's delay before it lights near a pilot (s; estimated, logged).
    pub ignition_delay_s: f32,
    /// The volume fraction a spray disperses to, for its drag (estimated,
    /// logged).
    pub cloud_fraction: f32,
    /// How it burns as a pool, if it burns.
    pub pool: Option<PoolFire>,
}

/// How a liquid burns: as a pool, by Babrauskas' rate `m'' = m''∞ (1 −
/// e^(−kβ D))`, and as drops, by the d² law.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PoolFire {
    /// Its flash point, and the temperature of a surface that lights it (°C).
    pub flash_c: f32,
    pub hot_surface_c: f32,
    /// Its deep pool's burning rate m''∞ (kg/m²·s) and kβ (1/m).
    pub burn_kg_m2s: f32,
    pub k_beta: f32,
    /// Its heat of combustion and of gasification (MJ/kg).
    pub heat_mj_kg: f32,
    pub gasify_mj_kg: f32,
    /// The share of its heat release radiated, and soot per kg burned.
    pub radiant: f32,
    pub soot: f32,
    /// Its droplet burning constant K (mm²/s, the d² law).
    pub burn_k_mm2_s: f32,
}

impl Flows {
    /// Kerosene (Jet A): flash ≥ 38 °C (ASTM D1655); m''∞ 0.039 kg/m²·s,
    /// kβ 3.5 1/m, 43.2 MJ/kg (Babrauskas, SFPE Handbook, pool table); K
    /// 0.96 mm²/s (Turns, *An Introduction to Combustion*, d² law tables);
    /// soot 0.042 kg/kg (Tewarson, SFPE Handbook, kerosene). Estimated:
    /// k 0.12 W/m·K, c 2000 J/kg·K (handbook ranges 0.11–0.15, 1.9–2.1
    /// kJ/kg·K); boiling 200 °C (range 150–300), latent 0.29 MJ/kg,
    /// gasification 0.67 MJ/kg; hot-surface ignition 500 °C; χr 0.35;
    /// surface tension 0.025 N/m (hydrocarbons 0.023–0.028); a spill's
    /// film 1 mm (SFPE "Liquid fuel fires": unconfined spills 0.5–3 mm);
    /// Manning n 0.012 (concrete: Chow, *Open-Channel Hydraulics*, 1959);
    /// bulk modulus 1390 MPa (ρc², sound at 1320 m/s); ν 2.0e-6 m²/s
    /// (handbook, Jet A at 20 °C: 1.5–2.5e-6); a spray's delay 20 ms and
    /// cloud fraction 0.01.
    pub const KEROSENE: Self = Self {
        film_m: 0.001,
        manning: 0.012,
        surface_tension: 0.025,
        boils_c: 200.0,
        latent_j_kg: 0.29e6,
        conductivity: 0.12,
        specific_heat: 2000.0,
        bulk_mpa: 1390.0,
        viscosity: 2.0e-6,
        ignition_delay_s: 0.02,
        cloud_fraction: 0.01,
        pool: Some(PoolFire {
            flash_c: 38.0,
            hot_surface_c: 500.0,
            burn_kg_m2s: 0.039,
            k_beta: 3.5,
            heat_mj_kg: 43.2,
            gasify_mj_kg: 0.67,
            radiant: 0.35,
            soot: 0.042,
            burn_k_mm2_s: 0.96,
        }),
    };
    /// Water: k 0.6 W/m·K, c 4186 J/kg·K, boiling 100 °C taking 2.26 MJ/kg,
    /// surface tension 0.072 N/m, bulk modulus 2200 MPa, ν 1.0e-6 m²/s
    /// (handbook); film
    /// and floor as kerosene's (estimated). It does not burn.
    pub const WATER: Self = Self {
        film_m: 0.001,
        manning: 0.012,
        surface_tension: 0.072,
        boils_c: 100.0,
        latent_j_kg: 2.26e6,
        conductivity: 0.6,
        specific_heat: 4186.0,
        bulk_mpa: 2200.0,
        viscosity: 1.0e-6,
        ignition_delay_s: 0.0,
        cloud_fraction: 0.01,
        pool: None,
    };
    /// Molten aluminium: k 90 W/m·K, c 1180 J/kg·K, boiling 2470 °C taking
    /// 10.9 MJ/kg, surface tension 0.87 N/m (handbook, near its melting
    /// point), ν 5e-7 m²/s (handbook, liquid aluminium); bulk modulus
    /// 50,000 MPa (ρc², sound at 4600 m/s); a film of
    /// 5 mm (estimated). It does not burn.
    pub const MOLTEN_ALUMINIUM: Self = Self {
        film_m: 0.005,
        manning: 0.012,
        surface_tension: 0.87,
        boils_c: 2470.0,
        latent_j_kg: 10.9e6,
        conductivity: 90.0,
        specific_heat: 1180.0,
        bulk_mpa: 50_000.0,
        viscosity: 5.0e-7,
        ignition_delay_s: 0.0,
        cloud_fraction: 0.01,
        pool: None,
    };
}

/// It gives way when hot: past `at_c`, once it has taken `latent_j_kg`, it
/// becomes `into` (a liquid row: it melts), or with none it is knocked out
/// (it falls out: glass).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Gives {
    pub at_c: f32,
    pub latent_j_kg: f32,
    pub into: Option<MaterialId>,
}

/// Up to 13 points (°C, k_strength, k_modulus), linear between, flat past
/// the ends: a material's strength and stiffness hot, as shares of cold.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Weakens {
    points: [(f32, f32, f32); 13],
    len: u8,
}

/// The temperatures EN 1993-1-2 and EN 1992-1-2 tabulate at (°C).
const KNOTS: [f32; 13] = [
    20.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1100.0, 1200.0,
];

/// The tables' knots with their strength and modulus factors.
const fn knots(s: [f32; 13], m: [f32; 13]) -> Weakens {
    let k = KNOTS;
    let points = [
        (k[0], s[0], m[0]),
        (k[1], s[1], m[1]),
        (k[2], s[2], m[2]),
        (k[3], s[3], m[3]),
        (k[4], s[4], m[4]),
        (k[5], s[5], m[5]),
        (k[6], s[6], m[6]),
        (k[7], s[7], m[7]),
        (k[8], s[8], m[8]),
        (k[9], s[9], m[9]),
        (k[10], s[10], m[10]),
        (k[11], s[11], m[11]),
        (k[12], s[12], m[12]),
    ];
    Weakens { points, len: 13 }
}

/// EN 1992-1-2 Table 3.1's strain at peak stress ε_c1,θ at the knots.
const EPS_C1: [f32; 13] = [
    0.0025, 0.004, 0.0055, 0.007, 0.01, 0.015, 0.025, 0.025, 0.025, 0.025, 0.025, 0.025, 0.025,
];

/// Concrete's modulus factor: its strength factor times 0.0025 / ε_c1,θ
/// (the secant to the peak).
const fn secant(c: [f32; 13]) -> [f32; 13] {
    let e = EPS_C1;
    [
        c[0] * (0.0025 / e[0]),
        c[1] * (0.0025 / e[1]),
        c[2] * (0.0025 / e[2]),
        c[3] * (0.0025 / e[3]),
        c[4] * (0.0025 / e[4]),
        c[5] * (0.0025 / e[5]),
        c[6] * (0.0025 / e[6]),
        c[7] * (0.0025 / e[7]),
        c[8] * (0.0025 / e[8]),
        c[9] * (0.0025 / e[9]),
        c[10] * (0.0025 / e[10]),
        c[11] * (0.0025 / e[11]),
        c[12] * (0.0025 / e[12]),
    ]
}

const SILICEOUS: [f32; 13] = [
    1.0, 1.0, 0.95, 0.85, 0.75, 0.60, 0.45, 0.30, 0.15, 0.08, 0.04, 0.01, 0.0,
];
const CALCAREOUS: [f32; 13] = [
    1.0, 1.0, 0.97, 0.91, 0.85, 0.74, 0.60, 0.43, 0.27, 0.15, 0.06, 0.02, 0.0,
];

impl Weakens {
    /// No change with temperature.
    pub const NONE: Self = Self {
        points: [(0.0, 1.0, 1.0); 13],
        len: 0,
    };
    /// Carbon steel: k_y,θ and k_E,θ (EN 1993-1-2 Table 3.1).
    pub const STEEL: Self = knots(
        [
            1.0, 1.0, 1.0, 1.0, 1.0, 0.78, 0.47, 0.23, 0.11, 0.06, 0.04, 0.02, 0.0,
        ],
        [
            1.0, 1.0, 0.90, 0.80, 0.70, 0.60, 0.31, 0.13, 0.09, 0.0675, 0.045, 0.0225, 0.0,
        ],
    );
    /// Normal-weight concrete of siliceous aggregate: k_c,θ (EN 1992-1-2
    /// Table 3.1), its modulus the secant to the peak.
    pub const CONCRETE_SILICEOUS: Self = knots(SILICEOUS, secant(SILICEOUS));
    /// The same of calcareous aggregate.
    pub const CONCRETE_CALCAREOUS: Self = knots(CALCAREOUS, secant(CALCAREOUS));

    /// A table through `points` (°C rising, k_strength, k_modulus); none if
    /// empty, unsorted, not finite or over 13.
    pub fn table(points: &[(f32, f32, f32)]) -> Option<Self> {
        let len = u8::try_from(points.len())
            .ok()
            .filter(|n| (1..=13).contains(n))?;
        let finite = points
            .iter()
            .all(|(t, a, b)| t.is_finite() && a.is_finite() && b.is_finite());
        let rising = points.windows(2).all(|w| matches!(w, [a, b] if a.0 < b.0));
        if !finite || !rising {
            return None;
        }
        let mut table = Self {
            points: [(0.0, 0.0, 0.0); 13],
            len,
        };
        for (slot, p) in table.points.iter_mut().zip(points) {
            *slot = *p;
        }
        Some(table)
    }

    fn points(&self) -> &[(f32, f32, f32)] {
        self.points.get(..usize::from(self.len)).unwrap_or(&[])
    }

    /// Whether it changes nothing (`NONE`).
    pub fn is_none(&self) -> bool {
        self.len == 0
    }

    /// Its strength factor at `t_c` (°C): 1 for `NONE`.
    pub fn strength(&self, t_c: f32) -> f32 {
        if self.is_none() {
            1.0
        } else {
            linear(self.points(), t_c, |p| p.0, |p| p.1)
        }
    }

    /// Its modulus factor at `t_c` (°C): 1 for `NONE`.
    pub fn modulus(&self, t_c: f32) -> f32 {
        if self.is_none() {
            1.0
        } else {
            linear(self.points(), t_c, |p| p.0, |p| p.2)
        }
    }
}

/// The burn rows a row that burns brings to its table (`Materials::add`):
/// a burning voxel loses mass, and its mass is its row's fill, so it steps
/// down through rows of the same solid made with it. For `n` steps, char
/// share `c` and fill `f`, the rows at fills `f (c + (1 − c) j/n)` for
/// `j = n − 1 … 0`, the last (j = 0) its char (none with no char: a voxel
/// that burns through is knocked out). They burn as it does and make no
/// rows of their own.
pub(crate) fn burn_rows(row: &Material, solid: MaterialId) -> Vec<Material> {
    let Some(burns) = row.burns.filter(|b| b.steps > 0) else {
        return Vec::new();
    };
    let (n, c) = (burns.steps, burns.char.clamp(0.0, 1.0));
    let last = if c > 0.0 { 0 } else { 1 };
    (last..n)
        .rev()
        .map(|j| {
            let fill = row.fill * (c + (1.0 - c) * f32::from(j) / f32::from(n));
            let name = match j {
                0 => format!("{}, char", row.name),
                _ => format!("{}, burnt {}/{n}", row.name, n - j),
            };
            // (What burns off is mass, not the voxel's section: a burn row
            // conducts across the whole of it as its solid does, so its
            // conductivity is its solid's over its share of the fill.)
            let thermal = row.thermal.map(|t| Thermal {
                conductivity: t
                    .conductivity
                    .scaled(if fill > 0.0 { row.fill / fill } else { 1.0 }),
                ..t
            });
            // (Char carries nothing: EN 1995-1-2's reduced cross-section.)
            let shear_mpa = if j == 0 { 0.0 } else { row.shear_mpa };
            Material {
                name,
                fill,
                of: Some(solid),
                burns: Some(Burns { steps: 0, ..burns }),
                thermal,
                shear_mpa,
                ..row.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T4: the hot strength and stiffness of steel and concrete are
    /// EN 1993-1-2 Table 3.1's and EN 1992-1-2 Table 3.1's.
    #[test]
    fn steel_and_concrete_weaken_as_the_eurocodes_tabulate() {
        let s = Weakens::STEEL;
        for (t, k_y, k_e) in [
            (500.0, 0.78, 0.60),
            (600.0, 0.47, 0.31),
            (700.0, 0.23, 0.13),
        ] {
            assert!(
                (s.strength(t) - k_y).abs() < 1e-6,
                "k_y at {t}: {}",
                s.strength(t)
            );
            assert!(
                (s.modulus(t) - k_e).abs() < 1e-6,
                "k_E at {t}: {}",
                s.modulus(t)
            );
        }
        let c = Weakens::CONCRETE_SILICEOUS.strength(600.0);
        assert!((c - 0.45).abs() < 1e-6, "k_c at 600: {c}");
        // Linear between the knots, flat past the ends; none is none.
        assert!((s.strength(550.0) - 0.625).abs() < 1e-6);
        assert_eq!((s.strength(-40.0), s.strength(1500.0)), (1.0, 0.0));
        assert_eq!(
            (Weakens::NONE.strength(900.0), Weakens::NONE.modulus(900.0)),
            (1.0, 1.0)
        );
    }

    /// A content contract: a table is its points, linear between and flat
    /// past them; one out of order, empty or too long is none.
    #[test]
    fn a_table_is_linear_between_its_points() {
        let t = Table16::new(&[(0.0, 10.0), (100.0, 20.0)]).unwrap();
        assert_eq!(
            (t.at(-5.0), t.at(50.0), t.at(100.0), t.at(1e4)),
            (10.0, 15.0, 20.0, 20.0)
        );
        assert_eq!(t.at(f32::NAN), 10.0);
        assert_eq!(Table16::constant(3.0).at(700.0), 3.0);
        assert!(Table16::new(&[]).is_none());
        assert!(Table16::new(&[(5.0, 1.0), (5.0, 2.0)]).is_none());
        assert!(Table16::new(&[(0.0, 1.0); 17]).is_none());
        let steel = Thermal::STEEL.conductivity;
        assert!((steel.at(400.0) - (54.0 - 0.0333 * 400.0)).abs() < 0.05);
        assert_eq!(steel.at(1000.0), 27.3);
    }

    /// A content contract: a table's integral is the area under it, and
    /// `solve` gives back the temperature it was taken to, inside and
    /// past its points.
    #[test]
    fn a_tables_integral_solves_back() {
        let t = Table16::new(&[(0.0, 10.0), (100.0, 20.0)]).unwrap();
        assert!((t.integral(100.0) - 1500.0).abs() < 1e-9);
        assert!((t.integral(150.0) - 2500.0).abs() < 1e-9);
        assert!((t.integral(-10.0) + 100.0).abs() < 1e-9);
        let c = Thermal::STEEL.specific_heat;
        for temp in [-30.0, 20.0, 400.0, 733.0, 735.0, 736.5, 899.0, 1500.0] {
            let back = c.solve(c.integral(temp));
            assert!((back - temp).abs() < 1e-3, "{temp} came back {back}");
            for e in [-4e5, -1e3, 0.0, 50.0, 2e5, 9e5] {
                let (stepped, solved) = (c.step(temp, e), c.solve(c.integral(temp) + e));
                assert!(
                    (stepped - solved).abs() < 1e-3,
                    "{temp} + {e}: {stepped}, {solved}"
                );
            }
        }
        assert!(Table16::constant(3.0).is_constant() && !c.is_constant());
    }
}
