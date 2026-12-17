//! The birds, by the numbers. Each species is one parameter set for the same
//! flight model: nothing here is a stat sheet, every number is a measurement
//! or a stated target, and the drag polar is solved from them.
//!
//! Morphology (mass, span, wing area) is published measurement unless marked
//! `T` (a target chosen where no matching measurement was found). Best-glide
//! speed and L/D are calibration targets (`T`) except where noted. Sources:
//! Alerstam et al. 2007 (PLoS Biol, Protocol S1), Mills, Taylor & Hemelrijk
//! 2019 (J. Avian Biol.), Cheney et al. 2019 (J. Exp. Biol.), Pennycuick's
//! compilations via the research notes. See the game's report for the table.

use crate::world::{G, RHO};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tail {
    /// Square or slightly rounded: falcons, skuas, pigeons.
    Square,
    /// Long wedge: ravens, eagles.
    Wedge,
    /// Deep fork: kites.
    Fork,
    /// Short and round: owls, crows.
    Round,
}

#[derive(Clone, Copy, Debug)]
pub struct Species {
    pub name: &'static str,
    pub latin: &'static str,
    /// kg
    pub mass: f32,
    /// Wing span, m.
    pub span: f32,
    /// Both wings plus the body between them, m^2 (tail excluded).
    pub area: f32,
    /// Best-glide airspeed, m/s, and the L/D there.
    pub v_best: f32,
    pub ld: f32,
    pub cl_max: f32,
    /// Sustained climb target in still air, m/s.
    pub climb: f32,
    /// Short sprint target in level flight, m/s.
    pub sprint: f32,
    /// Load factor the assisted controller will not exceed.
    pub g_cap: f32,
    /// Parasite drag area of the body alone (wings folded away), m^2:
    /// what sets the terminal speed of a full stoop.
    pub body_cda: f32,
    /// Fraction of wing area left at a full tuck.
    pub tuck_area: f32,
    /// Wingbeats per second.
    pub flap_hz: f32,
    /// Roll authority: how hard this wing can roll per unit dynamic pressure.
    pub roll: f32,
    pub tail: Tail,
    /// Primary "fingers" spread at the wingtip (0 for a pointed falcon wing).
    pub fingers: u8,
    /// Tail length as a fraction of span.
    pub tail_len: f32,
    pub head: f32,
    /// Soft-edged feathers: its wingbeats cannot be heard.
    pub silent: bool,
    /// What its feet can hold in a talon lock, N (0: it cannot grapple). A
    /// game value, tuned so that only eagles hold.
    pub grip: f32,
    pub dorsal: u32,
    pub ventral: u32,
    pub accent: u32,
    /// Where the numbers come from.
    pub source: &'static str,
}

/// The drag polar and power budget, solved from a species' numbers.
#[derive(Clone, Copy, Debug)]
pub struct Polar {
    pub weight: f32,
    /// Lift coefficient at best glide.
    pub cl_best: f32,
    /// Zero-lift drag coefficient of the whole bird (on wing area).
    pub cd0: f32,
    /// Induced drag factor: CD = CD0 + k CL^2.
    pub k: f32,
    pub aspect: f32,
    /// Profile drag coefficient of the wing alone (cd0 minus the body).
    pub cd_wing: f32,
    /// Flapping overhead, W.
    pub p0: f32,
    /// Continuous and burst mechanical power, W.
    pub p_cont: f32,
    pub p_burst: f32,
    /// Stall speed at 1 g, wings spread.
    pub v_stall: f32,
    pub v_min_power: f32,
}

impl Species {
    pub fn weight(&self) -> f32 {
        self.mass * G
    }

    pub fn polar(&self) -> Polar {
        let w = self.weight();
        let s = self.area;
        let cl_best = 2.0 * w / (RHO * s * self.v_best * self.v_best);
        let cd0 = cl_best / (2.0 * self.ld);
        let k = 1.0 / (2.0 * self.ld * cl_best);
        let cd_wing = (cd0 - self.body_cda / s).max(0.002);
        let p0 = 0.15 * w * self.v_best / self.ld;
        let a = 2.0 * k * w * w / (RHO * s);
        let b = 0.5 * RHO * s * cd0;
        let required = |v: f32| a / v + b * v * v * v + p0;
        let v_stall = (2.0 * w / (RHO * s * self.cl_max)).sqrt();
        let v_min_power = (self.v_best / 3f32.powf(0.25)).max(v_stall * 1.05);
        Polar {
            weight: w,
            cl_best,
            cd0,
            k,
            aspect: self.span * self.span / s,
            cd_wing,
            p0,
            p_cont: required(v_min_power) + w * self.climb,
            p_burst: required(self.sprint),
            v_stall,
            v_min_power,
        }
    }

    /// Wing loading, N/m^2.
    pub fn loading(&self) -> f32 {
        self.weight() / self.area
    }
}

pub const PEREGRINE: Species = Species {
    name: "PEREGRINE FALCON",
    latin: "Falco peregrinus",
    mass: 0.771,
    span: 0.984,
    area: 0.1183,
    v_best: 13.5,
    ld: 11.0,
    cl_max: 1.6,
    climb: 2.0,
    sprint: 29.0,
    g_cap: 6.0,
    body_cda: 0.0011,
    tuck_area: 0.22,
    flap_hz: 4.6,
    roll: 1.0,
    tail: Tail::Square,
    fingers: 0,
    tail_len: 0.17,
    head: 0.055,
    silent: false,
    grip: 0.0,
    dorsal: 0x4A5664,
    ventral: 0xE6DCCB,
    accent: 0x202428,
    source: "Mills et al. 2019 female; cruise Alerstam 2007",
};

pub const GOLDEN_EAGLE: Species = Species {
    name: "GOLDEN EAGLE",
    latin: "Aquila chrysaetos",
    mass: 4.069,
    span: 2.03,
    area: 0.597,
    v_best: 15.0,
    ld: 13.0,
    cl_max: 1.7,
    climb: 1.2,
    sprint: 23.0,
    g_cap: 3.5,
    body_cda: 0.0062,
    tuck_area: 0.3,
    flap_hz: 2.7,
    roll: 0.55,
    tail: Tail::Wedge,
    fingers: 6,
    tail_len: 0.16,
    head: 0.06,
    silent: false,
    grip: 300.0,
    dorsal: 0x4A3424,
    ventral: 0x5A402C,
    accent: 0xC89A4A,
    source: "Alerstam 2007 (morphology, one radar track)",
};

pub const CROW: Species = Species {
    name: "CARRION CROW",
    latin: "Corvus corone",
    mass: 0.566,
    span: 0.91,
    area: 0.1378,
    v_best: 11.0,
    ld: 9.0,
    cl_max: 1.7,
    climb: 1.5,
    sprint: 20.0,
    g_cap: 5.0,
    body_cda: 0.0014,
    tuck_area: 0.4,
    flap_hz: 4.0,
    roll: 1.15,
    tail: Tail::Round,
    fingers: 5,
    tail_len: 0.2,
    head: 0.06,
    silent: false,
    grip: 0.0,
    dorsal: 0x15161A,
    ventral: 0x1C1D22,
    accent: 0x3A4458,
    source: "Alerstam 2007",
};

pub const RAVEN: Species = Species {
    name: "COMMON RAVEN",
    latin: "Corvus corax",
    mass: 1.149,
    span: 1.21,
    area: 0.2472,
    v_best: 12.0,
    ld: 10.0,
    cl_max: 1.7,
    climb: 1.5,
    sprint: 22.0,
    g_cap: 4.0,
    body_cda: 0.0024,
    tuck_area: 0.35,
    flap_hz: 3.3,
    roll: 1.1,
    tail: Tail::Wedge,
    fingers: 5,
    tail_len: 0.2,
    head: 0.065,
    silent: false,
    grip: 0.0,
    dorsal: 0x101116,
    ventral: 0x16171C,
    accent: 0x404A68,
    source: "Alerstam 2007",
};

pub const SKUA: Species = Species {
    name: "GREAT SKUA",
    latin: "Stercorarius skua",
    mass: 1.40,
    span: 1.36,
    area: 0.22,
    v_best: 14.0,
    ld: 11.0,
    cl_max: 1.6,
    climb: 1.5,
    sprint: 24.0,
    g_cap: 4.5,
    body_cda: 0.0022,
    tuck_area: 0.3,
    flap_hz: 3.4,
    roll: 0.95,
    tail: Tail::Square,
    fingers: 0,
    tail_len: 0.14,
    head: 0.06,
    silent: false,
    grip: 0.0,
    dorsal: 0x4A3A2C,
    ventral: 0x6A5440,
    accent: 0xF0E8D8,
    source: "mass BTO 1.4 kg; span and area T",
};

pub const BARN_OWL: Species = Species {
    name: "BARN OWL",
    latin: "Tyto alba",
    mass: 0.312,
    span: 0.864,
    area: 0.126,
    v_best: 8.0,
    ld: 9.0,
    cl_max: 1.8,
    climb: 1.0,
    sprint: 14.0,
    g_cap: 3.0,
    body_cda: 0.0012,
    tuck_area: 0.4,
    flap_hz: 3.0,
    roll: 1.2,
    tail: Tail::Round,
    fingers: 4,
    tail_len: 0.13,
    head: 0.085,
    silent: true,
    grip: 0.0,
    dorsal: 0xC8A06A,
    ventral: 0xF6F0E6,
    accent: 0x8A6A48,
    source: "Cheney et al. 2019 configuration O2; cruise T",
};

/// The Dusk Courts' woodland bird: stockier than the barn owl, a broad
/// round wing. Mass and span typical adult (female-leaning), area `T`.
pub const TAWNY_OWL: Species = Species {
    name: "TAWNY OWL",
    latin: "Strix aluco",
    mass: 0.47,
    span: 0.98,
    area: 0.158,
    v_best: 8.8,
    ld: 8.5,
    cl_max: 1.8,
    climb: 1.1,
    sprint: 15.0,
    g_cap: 3.5,
    body_cda: 0.0016,
    tuck_area: 0.45,
    flap_hz: 3.3,
    roll: 1.25,
    tail: Tail::Round,
    fingers: 5,
    tail_len: 0.16,
    head: 0.095,
    silent: true,
    grip: 0.0,
    dorsal: 0x6E5238,
    ventral: 0xC8AE88,
    accent: 0x3A2A1C,
    source: "mass and span typical adult; area and cruise T",
};

pub const RED_KITE: Species = Species {
    name: "RED KITE",
    latin: "Milvus milvus",
    mass: 1.012,
    span: 1.66,
    area: 0.3248,
    v_best: 11.0,
    ld: 13.0,
    cl_max: 1.8,
    climb: 1.0,
    sprint: 20.0,
    g_cap: 4.0,
    body_cda: 0.0022,
    tuck_area: 0.3,
    flap_hz: 2.8,
    roll: 0.9,
    tail: Tail::Fork,
    fingers: 5,
    tail_len: 0.22,
    head: 0.05,
    silent: false,
    grip: 0.0,
    dorsal: 0x8A3E1E,
    ventral: 0xA85A30,
    accent: 0xE8E2DA,
    source: "Alerstam 2007 (two radar tracks)",
};

pub const OSPREY: Species = Species {
    name: "OSPREY",
    latin: "Pandion haliaetus",
    mass: 1.578,
    span: 1.60,
    area: 0.3201,
    v_best: 13.0,
    ld: 12.0,
    cl_max: 1.7,
    climb: 1.3,
    sprint: 22.0,
    g_cap: 4.0,
    body_cda: 0.0026,
    tuck_area: 0.3,
    flap_hz: 2.9,
    roll: 0.8,
    tail: Tail::Square,
    fingers: 4,
    tail_len: 0.15,
    head: 0.055,
    silent: false,
    grip: 0.0,
    dorsal: 0x3A2E26,
    ventral: 0xF2EEE6,
    accent: 0x2A2420,
    source: "Alerstam 2007",
};

/// Prey for hunting sorties: a feral pigeon. Mass and span measured
/// (typical adult), area `T`.
pub const PIGEON: Species = Species {
    name: "ROCK DOVE",
    latin: "Columba livia",
    mass: 0.35,
    span: 0.67,
    area: 0.063,
    v_best: 12.0,
    ld: 7.0,
    cl_max: 1.5,
    climb: 2.0,
    sprint: 22.0,
    g_cap: 5.0,
    body_cda: 0.0009,
    tuck_area: 0.4,
    flap_hz: 7.0,
    roll: 1.4,
    tail: Tail::Square,
    fingers: 0,
    tail_len: 0.18,
    head: 0.05,
    silent: false,
    grip: 0.0,
    dorsal: 0x8890A0,
    ventral: 0xA0A8B8,
    accent: 0x405060,
    source: "mass and span typical adult; area T",
};

/// A herring gull, for fishing carriers. Morphology `T` from typical values.
pub const GULL: Species = Species {
    name: "HERRING GULL",
    latin: "Larus argentatus",
    mass: 1.0,
    span: 1.40,
    area: 0.20,
    v_best: 12.0,
    ld: 11.0,
    cl_max: 1.6,
    climb: 1.4,
    sprint: 20.0,
    g_cap: 4.0,
    body_cda: 0.0019,
    tuck_area: 0.3,
    flap_hz: 3.0,
    roll: 0.9,
    tail: Tail::Square,
    fingers: 0,
    tail_len: 0.13,
    head: 0.05,
    silent: false,
    grip: 0.0,
    dorsal: 0xB8C0C8,
    ventral: 0xF4F4F2,
    accent: 0x202020,
    source: "typical adult, T",
};

/// Every species the game flies, playable or not.
#[cfg(test)]
pub const ALL: [Species; 11] = [
    PEREGRINE,
    GOLDEN_EAGLE,
    CROW,
    RAVEN,
    SKUA,
    BARN_OWL,
    TAWNY_OWL,
    RED_KITE,
    OSPREY,
    PIGEON,
    GULL,
];
