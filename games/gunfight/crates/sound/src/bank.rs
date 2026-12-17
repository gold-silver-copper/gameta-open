//! Physically-based procedural sound synthesis for Gunfight.
//!
//! Grounded in published small-arms acoustics and physical sound modeling:
//! - **Friedlander muzzle blast shockwave** (Maher 2006/2007, IEEE WASPAA / AES;
//!   Beck, Nakasone & Marr 2011, JASA): asymmetric supersonic pressure impulse
//!   `p(t) = P_s * (1 - t/t_+) * exp(-b * t/t_+)` paired with nonlinear air
//!   steepening (`dsp::AdaaTanh`) and expanding turbulent propellant gas jet.
//! - **Multi-stage gunfire synthesis** (Farnell 2010, *Designing Sound*, MIT Press):
//!   decoupled mechanical action, primary blast shock, propellant jet turbulence,
//!   barrel cavity formant, and multi-variant pools (6 variations per class) to
//!   eliminate repetitive machine-gunning.
//! - **Supersonic ballistic N-wave** (Maher 2006): microsecond asymmetric pressure
//!   N-wave for supersonic near-misses (`v >= 343 m/s`), distinct from subsonic
//!   aerodynamic whiz.
//! - **Modal synthesis** (van den Doel, Kry & Pai, SIGGRAPH 2001, *FoleyAutomatic*):
//!   inharmonic damped resonator banks (`dsp::Modal`) for steel actions, brass
//!   casings, armor trauma plates, glass shards, and metallic impacts.

use std::f32::consts::TAU;

use dsp::{AdaaTanh, Biquad, Modal, Part, Pink, Svf, White};
use gunfight_sim::{BreakKind, CalloutKind, Handling, content::items::GunClass};

/// Handle into [`Bank`]'s immutable pre-synthesized waveform table (zero-copy `Copy` POD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipId(pub u16);

/// Footstep surface family sampled from the still ground voxel under a foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepSurface {
    Hard,
    Wood,
    Soft,
    Gravel,
    Metal,
    Glass,
    Snow,
}

/// Number of distinct procedural variations per weapon class (eliminates machine-gunning).
pub const SHOT_VARIANTS: usize = 6;

pub struct Bank {
    clips: Vec<Box<[f32]>>,
    pistol: [ClipId; SHOT_VARIANTS],
    revolver: [ClipId; SHOT_VARIANTS],
    smg: [ClipId; SHOT_VARIANTS],
    carbine: [ClipId; SHOT_VARIANTS],
    rifle: [ClipId; SHOT_VARIANTS],
    battle: [ClipId; SHOT_VARIANTS],
    bolt_rifle: [ClipId; SHOT_VARIANTS],
    shotgun: [ClipId; SHOT_VARIANTS],
    lmg: [ClipId; SHOT_VARIANTS],
    suppressed_pistol: [ClipId; SHOT_VARIANTS],
    suppressed_rifle: [ClipId; SHOT_VARIANTS],
    pub roar: ClipId,
    pub roar_far: ClipId,
    pub smoke_pop: ClipId,
    ping: [ClipId; 3],
    strike_glass: [ClipId; 3],
    strike_wood: [ClipId; 3],
    strike_stone: [ClipId; 3],
    pub thud: ClipId,
    pub tick: ClipId,
    pub hurt: ClipId,
    pub armor_plate: ClipId,
    pub armor_vest: ClipId,
    pub body_fall: ClipId,
    step_hard: [ClipId; 3],
    step_wood: [ClipId; 3],
    step_soft: [ClipId; 3],
    step_gravel: [ClipId; 3],
    step_metal: [ClipId; 3],
    step_glass: [ClipId; 3],
    step_snow: [ClipId; 3],
    mag_out: ClipId,
    mag_in: ClipId,
    round_in: ClipId,
    shell_in: ClipId,
    bolt: ClipId,
    pump_rack: ClipId,
    bolt_turn: ClipId,
    slide_rack: ClipId,
    cylinder_click: ClipId,
    selector: ClipId,
    dry_fire: ClipId,
    pin_pull: ClipId,
    bandage: ClipId,
    tourniquet: ClipId,
    pub door_open: ClipId,
    pub door_slam: ClipId,
    shout_alert: [ClipId; 2],
    shout_urgent: [ClipId; 2],
    shout_low: [ClipId; 2],
    break_glass: [ClipId; 3],
    break_wood: [ClipId; 3],
    break_plaster: [ClipId; 3],
    break_masonry: [ClipId; 3],
    break_metal: ClipId,
    break_soft: ClipId,
    crack_super: [ClipId; 3],
    pub whiz_sub: ClipId,
    ricochet: [ClipId; 3],
    casing_hard: [ClipId; 3],
    pub casing_soft: ClipId,
    shell_hull: [ClipId; 2],
}

/// Physical parameters for a firearm class's dry acoustic signature.
#[derive(Clone, Copy)]
struct ShotProfile {
    /// Friedlander positive pressure phase duration (ms).
    t_plus_ms: f32,
    /// Friedlander exponential decay shape factor `b`.
    decay_b: f32,
    /// Primary shockwave pressure amplitude.
    shock_amp: f32,
    /// Supersonic turbulent propellant gas jet amplitude.
    jet_amp: f32,
    /// Propellant gas jet decay rate (1/s).
    jet_decay: f32,
    /// Gas jet SVF cutoff sweep (high Hz -> low Hz).
    jet_hz: (f32, f32),
    /// Barrel/chamber cavity resonance center (Hz) and gain.
    barrel_hz: f32,
    barrel_amp: f32,
    /// Mechanical bolt/slide/hammer modal impulse gain.
    mech_amp: f32,
    /// Nonlinear air-steepening drive through `AdaaTanh`.
    drive: f32,
    /// Dry waveform duration (s); room acoustics are added by the acoustic engine.
    seconds: f32,
}

const PISTOL: ShotProfile = ShotProfile {
    t_plus_ms: 0.46,
    decay_b: 1.75,
    shock_amp: 1.32,
    jet_amp: 1.16,
    jet_decay: 66.0,
    jet_hz: (7800.0, 1180.0),
    barrel_hz: 470.0,
    barrel_amp: 0.38,
    mech_amp: 0.34,
    drive: 1.85,
    seconds: 0.22,
};

const REVOLVER: ShotProfile = ShotProfile {
    t_plus_ms: 0.62,
    decay_b: 1.58,
    shock_amp: 1.62,
    jet_amp: 1.24,
    jet_decay: 52.0,
    jet_hz: (8400.0, 860.0),
    barrel_hz: 350.0,
    barrel_amp: 0.50,
    mech_amp: 0.50, // crisp cylinder-gap blast + hammer bite
    drive: 2.15,
    seconds: 0.28,
};

const SMG: ShotProfile = ShotProfile {
    t_plus_ms: 0.40,
    decay_b: 1.95,
    shock_amp: 1.12,
    jet_amp: 0.86,
    jet_decay: 96.0,
    jet_hz: (4400.0, 620.0),
    barrel_hz: 320.0,
    barrel_amp: 0.48,
    mech_amp: 0.70, // heavy open/closed bolt chug
    drive: 1.68,
    seconds: 0.18,
};

const CARBINE: ShotProfile = ShotProfile {
    t_plus_ms: 0.76,
    decay_b: 1.55,
    shock_amp: 1.60,
    jet_amp: 1.12,
    jet_decay: 52.0,
    jet_hz: (8200.0, 740.0),
    barrel_hz: 335.0,
    barrel_amp: 0.40,
    mech_amp: 0.32,
    drive: 2.35,
    seconds: 0.28,
};

const RIFLE: ShotProfile = ShotProfile {
    t_plus_ms: 0.88,
    decay_b: 1.48,
    shock_amp: 1.72,
    jet_amp: 1.22,
    jet_decay: 46.0,
    jet_hz: (8600.0, 680.0),
    barrel_hz: 295.0,
    barrel_amp: 0.44,
    mech_amp: 0.30,
    drive: 2.45,
    seconds: 0.31,
};

const BATTLE: ShotProfile = ShotProfile {
    t_plus_ms: 1.20,
    decay_b: 1.38,
    shock_amp: 1.95,
    jet_amp: 1.38,
    jet_decay: 38.0,
    jet_hz: (8800.0, 520.0),
    barrel_hz: 235.0,
    barrel_amp: 0.54,
    mech_amp: 0.34,
    drive: 2.75,
    seconds: 0.36,
};

const BOLT_RIFLE: ShotProfile = ShotProfile {
    t_plus_ms: 1.30,
    decay_b: 1.32,
    shock_amp: 2.05,
    jet_amp: 1.35,
    jet_decay: 36.0,
    jet_hz: (9200.0, 560.0),
    barrel_hz: 250.0,
    barrel_amp: 0.50,
    mech_amp: 0.20, // locked bolt, no semi-auto carrier slap
    drive: 2.85,
    seconds: 0.37,
};

const SHOTGUN: ShotProfile = ShotProfile {
    t_plus_ms: 1.68,
    decay_b: 1.28,
    shock_amp: 2.00,
    jet_amp: 1.45,
    jet_decay: 32.0,
    jet_hz: (5600.0, 340.0),
    barrel_hz: 185.0,
    barrel_amp: 0.66,
    mech_amp: 0.24,
    drive: 2.65,
    seconds: 0.40,
};

const LMG: ShotProfile = ShotProfile {
    t_plus_ms: 1.05,
    decay_b: 1.44,
    shock_amp: 1.82,
    jet_amp: 1.28,
    jet_decay: 44.0,
    jet_hz: (8000.0, 620.0),
    barrel_hz: 270.0,
    barrel_amp: 0.46,
    mech_amp: 0.46, // prominent heavy open-bolt clack
    drive: 2.55,
    seconds: 0.32,
};

fn push_clip(clips: &mut Vec<Box<[f32]>>, data: Vec<f32>) -> ClipId {
    let id = ClipId(clips.len() as u16);
    clips.push(data.into_boxed_slice());
    id
}

fn shot_pool(clips: &mut Vec<Box<[f32]>>, rate: f32, p: &ShotProfile, base_seed: u32) -> [ClipId; SHOT_VARIANTS] {
    std::array::from_fn(|i| {
        let seed = base_seed.wrapping_add((i as u32).wrapping_mul(0x9e37_79b9));
        push_clip(clips, friedlander_shot(rate, p, seed, i as u32))
    })
}

fn suppressed_pool(clips: &mut Vec<Box<[f32]>>, rate: f32, rifle: bool, base_seed: u32) -> [ClipId; SHOT_VARIANTS] {
    std::array::from_fn(|i| {
        let seed = base_seed.wrapping_add((i as u32).wrapping_mul(0x9e37_79b9));
        push_clip(clips, suppressed_shot(rate, rifle, seed, i as u32))
    })
}

impl Bank {
    pub fn new(rate: f32) -> Self {
        let mut clips = Vec::with_capacity(128);
        let pistol = shot_pool(&mut clips, rate, &PISTOL, 0x1234_5678);
        let revolver = shot_pool(&mut clips, rate, &REVOLVER, 0x1734_5678);
        let smg = shot_pool(&mut clips, rate, &SMG, 0x2234_5678);
        let carbine = shot_pool(&mut clips, rate, &CARBINE, 0x3234_5678);
        let rifle = shot_pool(&mut clips, rate, &RIFLE, 0x4234_5678);
        let battle = shot_pool(&mut clips, rate, &BATTLE, 0x4734_5678);
        let bolt_rifle = shot_pool(&mut clips, rate, &BOLT_RIFLE, 0x4b34_5678);
        let shotgun = shot_pool(&mut clips, rate, &SHOTGUN, 0x5234_5678);
        let lmg = shot_pool(&mut clips, rate, &LMG, 0x6234_5678);
        let suppressed_pistol = suppressed_pool(&mut clips, rate, false, 0x7234_5678);
        let suppressed_rifle = suppressed_pool(&mut clips, rate, true, 0x7234_5679);
        let roar = push_clip(&mut clips, blast_friedlander(rate, false, 0x0b1a_57ed));
        let roar_far = push_clip(&mut clips, blast_friedlander(rate, true, 0x0b1a_57ee));
        let smoke_pop = push_clip(&mut clips, smoke_canister(rate, 0x05a0_0001));
        let ping = [
            push_clip(&mut clips, metal_strike_modal(rate, 0xfeed_beef, 1.00)),
            push_clip(&mut clips, metal_strike_modal(rate, 0xfeed_bef1, 1.07)),
            push_clip(&mut clips, metal_strike_modal(rate, 0xfeed_bef2, 0.93)),
        ];
        let strike_glass = [
            push_clip(&mut clips, strike_glass_clip(rate, 0x7a00_0001, 1.00)),
            push_clip(&mut clips, strike_glass_clip(rate, 0x7a00_0011, 1.08)),
            push_clip(&mut clips, strike_glass_clip(rate, 0x7a00_0021, 0.93)),
        ];
        let strike_wood = [
            push_clip(&mut clips, strike_wood_clip(rate, 0x7a00_0002, 1.00)),
            push_clip(&mut clips, strike_wood_clip(rate, 0x7a00_0012, 1.08)),
            push_clip(&mut clips, strike_wood_clip(rate, 0x7a00_0022, 0.92)),
        ];
        let strike_stone = [
            push_clip(&mut clips, strike_stone_clip(rate, 0x7a00_0003, 1.00)),
            push_clip(&mut clips, strike_stone_clip(rate, 0x7a00_0013, 1.06)),
            push_clip(&mut clips, strike_stone_clip(rate, 0x7a00_0023, 0.94)),
        ];
        let thud = push_clip(&mut clips, soft_strike_clip(rate, 0xdead_2bad));
        let tick = push_clip(&mut clips, flesh_hit_clip(rate, 0x71c4_0001));
        let hurt = push_clip(&mut clips, player_hurt_clip(rate, 0x4a5b_0c3d));
        let armor_plate = push_clip(&mut clips, armor_plate_clip(rate, 0x7b00_0001));
        let armor_vest = push_clip(&mut clips, armor_vest_clip(rate, 0x7b00_0002));
        let body_fall = push_clip(&mut clips, body_fall_clip(rate, 0x7b00_0003));
        let step_hard = [
            push_clip(&mut clips, hard_step(rate, 0x5eed)),
            push_clip(&mut clips, hard_step(rate, 0x5eee)),
            push_clip(&mut clips, hard_step(rate, 0x5eef)),
        ];
        let step_wood = [
            push_clip(&mut clips, wood_step(rate, 0x6a01)),
            push_clip(&mut clips, wood_step(rate, 0x6a02)),
            push_clip(&mut clips, wood_step(rate, 0x6a03)),
        ];
        let step_soft = [
            push_clip(&mut clips, soft_step(rate, 0x6b01)),
            push_clip(&mut clips, soft_step(rate, 0x6b02)),
            push_clip(&mut clips, soft_step(rate, 0x6b03)),
        ];
        let step_gravel = [
            push_clip(&mut clips, gravel_step(rate, 0x6c01)),
            push_clip(&mut clips, gravel_step(rate, 0x6c02)),
            push_clip(&mut clips, gravel_step(rate, 0x6c03)),
        ];
        let step_metal = [
            push_clip(&mut clips, metal_step(rate, 0x6d01)),
            push_clip(&mut clips, metal_step(rate, 0x6d02)),
            push_clip(&mut clips, metal_step(rate, 0x6d03)),
        ];
        let step_glass = [
            push_clip(&mut clips, glass_step(rate, 0x6e01)),
            push_clip(&mut clips, glass_step(rate, 0x6e02)),
            push_clip(&mut clips, glass_step(rate, 0x6e03)),
        ];
        let step_snow = [
            push_clip(&mut clips, snow_step(rate, 0x6f01)),
            push_clip(&mut clips, snow_step(rate, 0x6f02)),
            push_clip(&mut clips, snow_step(rate, 0x6f03)),
        ];
        let mag_out = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 1480.0, 0.72, 0.022), (0.036, 860.0, 0.62, 0.030)],
            0x1a2b_3c4d,
        ));
        let mag_in = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 980.0, 0.85, 0.028), (0.048, 2240.0, 0.90, 0.020)],
            0x2b3c_4d5e,
        ));
        let round_in = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 2380.0, 0.65, 0.016), (0.024, 1520.0, 0.78, 0.022)],
            0x2f3c_4d5e,
        ));
        let shell_in = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 640.0, 0.88, 0.026), (0.028, 2180.0, 0.72, 0.016)],
            0x2f3c_4d6e,
        ));
        let bolt = push_clip(&mut clips, modal_handling(
            rate,
            &[
                (0.0, 1960.0, 0.88, 0.024),
                (0.088, 1280.0, 1.0, 0.032),
                (0.104, 2850.0, 0.62, 0.018),
            ],
            0x3c4d_5e6f,
        ));
        let pump_rack = push_clip(&mut clips, shotgun_pump_rack(rate, 0x3c4d_5e7f));
        let bolt_turn = push_clip(&mut clips, modal_handling(
            rate,
            &[
                (0.0, 2480.0, 0.76, 0.018),
                (0.068, 1620.0, 0.86, 0.026),
                (0.155, 1240.0, 0.98, 0.028),
                (0.185, 2920.0, 0.68, 0.016),
            ],
            0x3c4d_5e8f,
        ));
        let slide_rack = push_clip(&mut clips, modal_handling(
            rate,
            &[
                (0.0, 2860.0, 0.82, 0.018),
                (0.062, 2140.0, 0.96, 0.022),
                (0.074, 3680.0, 0.58, 0.014),
            ],
            0x3c4d_5e9f,
        ));
        let cylinder_click = push_clip(&mut clips, modal_handling(
            rate,
            &[
                (0.0, 3420.0, 0.72, 0.014),
                (0.026, 2680.0, 0.68, 0.015),
                (0.054, 1840.0, 0.92, 0.022),
            ],
            0x3c4d_5eaf,
        ));
        let selector = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 3240.0, 0.58, 0.012)],
            0x4d5e_6f70,
        ));
        let dry_fire = push_clip(&mut clips, modal_handling(
            rate,
            &[(0.0, 4150.0, 0.95, 0.014), (0.007, 1780.0, 0.72, 0.022)],
            0x4d5e_6f71,
        ));
        let pin_pull = push_clip(&mut clips, modal_handling(
            rate,
            &[
                (0.0, 3680.0, 0.85, 0.018),
                (0.034, 2720.0, 0.75, 0.020),
                (0.070, 4520.0, 0.68, 0.016),
            ],
            0x4d5e_6f72,
        ));
        let bandage = push_clip(&mut clips, bandage_wrap(rate, 0x4d5e_6f73));
        let tourniquet = push_clip(&mut clips, tourniquet_cinch(rate, 0x4d5e_6f74));
        let door_open = push_clip(&mut clips, door_creak(rate, 0x5e6f_7081));
        let door_slam = push_clip(&mut clips, door_bang(rate, 0x5e6f_7082));
        let shout_alert = [
            push_clip(&mut clips, bark(rate, (148.0, 204.0), 0.17, 0x61c8_8647)),
            push_clip(&mut clips, bark(rate, (166.0, 224.0), 0.15, 0x61c8_8657)),
        ];
        let shout_urgent = [
            push_clip(&mut clips, bark(rate, (178.0, 252.0), 0.22, 0x71c8_8647)),
            push_clip(&mut clips, bark(rate, (196.0, 272.0), 0.20, 0x71c8_8657)),
        ];
        let shout_low = [
            push_clip(&mut clips, bark(rate, (124.0, 108.0), 0.19, 0x81c8_8647)),
            push_clip(&mut clips, bark(rate, (138.0, 118.0), 0.18, 0x81c8_8657)),
        ];
        let break_glass = [
            push_clip(&mut clips, glass_shatter(rate, 0x9100_0001, 1.00)),
            push_clip(&mut clips, glass_shatter(rate, 0x9100_0011, 1.07)),
            push_clip(&mut clips, glass_shatter(rate, 0x9100_0021, 0.94)),
        ];
        let break_wood = [
            push_clip(&mut clips, wood_snap(rate, 0x9100_0002, 1.00)),
            push_clip(&mut clips, wood_snap(rate, 0x9100_0012, 1.09)),
            push_clip(&mut clips, wood_snap(rate, 0x9100_0022, 0.91)),
        ];
        let break_plaster = [
            push_clip(&mut clips, plaster_break(rate, 0x9100_0003, 1.00)),
            push_clip(&mut clips, plaster_break(rate, 0x9100_0013, 1.08)),
            push_clip(&mut clips, plaster_break(rate, 0x9100_0023, 0.93)),
        ];
        let break_masonry = [
            push_clip(&mut clips, masonry_break(rate, 0x9100_0004, 1.00)),
            push_clip(&mut clips, masonry_break(rate, 0x9100_0014, 1.06)),
            push_clip(&mut clips, masonry_break(rate, 0x9100_0024, 0.93)),
        ];
        let break_metal = push_clip(&mut clips, metal_break(rate, 0x9100_0005));
        let break_soft = push_clip(&mut clips, soft_break(rate, 0x9100_0006));
        let crack_super = [
            push_clip(&mut clips, supersonic_nwave(rate, 0.34, 0xa200_0001)),
            push_clip(&mut clips, supersonic_nwave(rate, 0.39, 0xa200_0011)),
            push_clip(&mut clips, supersonic_nwave(rate, 0.44, 0xa200_0021)),
        ];
        let whiz_sub = push_clip(&mut clips, subsonic_whiz(rate, 0xa200_0002));
        let ricochet = [
            push_clip(&mut clips, ricochet_zing(rate, 2850.0, 1120.0, 0xa200_0003)),
            push_clip(&mut clips, ricochet_zing(rate, 3420.0, 1460.0, 0xa200_0004)),
            push_clip(&mut clips, ricochet_zing(rate, 3980.0, 1780.0, 0xa200_0009)),
        ];
        let casing_hard = [
            push_clip(&mut clips, casing_clink_modal(rate, 0xa200_0005, 1.00)),
            push_clip(&mut clips, casing_clink_modal(rate, 0xa200_0015, 1.04)),
            push_clip(&mut clips, casing_clink_modal(rate, 0xa200_0025, 0.96)),
        ];
        let casing_soft = push_clip(&mut clips, casing_soft_clip(rate, 0xa200_0006));
        let shell_hull = [
            push_clip(&mut clips, shotshell_clatter(rate, 0xa200_0007)),
            push_clip(&mut clips, shotshell_clatter(rate, 0xa200_0017)),
        ];
        Self {
            clips,
            pistol,
            revolver,
            smg,
            carbine,
            rifle,
            battle,
            bolt_rifle,
            shotgun,
            lmg,
            suppressed_pistol,
            suppressed_rifle,
            roar,
            roar_far,
            smoke_pop,
            ping,
            strike_glass,
            strike_wood,
            strike_stone,
            thud,
            tick,
            hurt,
            armor_plate,
            armor_vest,
            body_fall,
            step_hard,
            step_wood,
            step_soft,
            step_gravel,
            step_metal,
            step_glass,
            step_snow,
            mag_out,
            mag_in,
            round_in,
            shell_in,
            bolt,
            pump_rack,
            bolt_turn,
            slide_rack,
            cylinder_click,
            selector,
            dry_fire,
            pin_pull,
            bandage,
            tourniquet,
            door_open,
            door_slam,
            shout_alert,
            shout_urgent,
            shout_low,
            break_glass,
            break_wood,
            break_plaster,
            break_masonry,
            break_metal,
            break_soft,
            crack_super,
            whiz_sub,
            ricochet,
            casing_hard,
            casing_soft,
            shell_hull,
        }
    }

    /// O(1) audio-thread lookup of immutable pre-synthesized PCM samples.
    #[inline]
    pub fn samples(&self, id: ClipId) -> &[f32] {
        self.clips.get(usize::from(id.0)).map_or(&[], Box::as_ref)
    }

    /// Baffled suppressed report variant for `class`, cycling by `seq`.
    pub fn suppressed_report(&self, class: GunClass, seq: u32) -> ClipId {
        let pool = match class {
            GunClass::Pistol | GunClass::Revolver | GunClass::Smg => &self.suppressed_pistol,
            _ => &self.suppressed_rifle,
        };
        pool.get((seq as usize) % pool.len()).copied().unwrap_or(self.suppressed_pistol[0])
    }

    /// Physically synthesized report variant for `class`, cycling by `seq`.
    pub fn report(&self, class: GunClass, seq: u32) -> ClipId {
        let pool = match class {
            GunClass::Pistol => &self.pistol,
            GunClass::Revolver => &self.revolver,
            GunClass::Smg => &self.smg,
            GunClass::Carbine => &self.carbine,
            GunClass::Rifle => &self.rifle,
            GunClass::Battle | GunClass::Dmr => &self.battle,
            GunClass::Bolt => &self.bolt_rifle,
            GunClass::Shotgun => &self.shotgun,
            GunClass::Lmg => &self.lmg,
        };
        pool.get((seq as usize) % pool.len()).copied().unwrap_or(self.rifle[0])
    }

    /// Supersonic ballistic N-wave crack variant.
    pub fn crack_super(&self, seq: u32) -> ClipId {
        self.crack_super
            .get((seq as usize) % self.crack_super.len())
            .copied()
            .unwrap_or(self.crack_super[0])
    }

    /// What the hands at a gun sound like (weapon-class aware for cycling & loading).
    pub fn handled_for(&self, what: Handling, class: Option<GunClass>) -> ClipId {
        match what {
            Handling::MagOut => self.mag_out,
            Handling::MagIn => self.mag_in,
            Handling::RoundIn => match class {
                Some(GunClass::Shotgun) => self.shell_in,
                _ => self.round_in,
            },
            Handling::Bolt => match class {
                Some(GunClass::Shotgun) => self.pump_rack,
                Some(GunClass::Bolt) => self.bolt_turn,
                Some(GunClass::Pistol) => self.slide_rack,
                Some(GunClass::Revolver) => self.cylinder_click,
                _ => self.bolt,
            },
            Handling::Selector => self.selector,
            Handling::DryFire => self.dry_fire,
            Handling::PinPull => self.pin_pull,
            Handling::Bandage => self.bandage,
            Handling::Tourniquet => self.tourniquet,
        }
    }

    /// Default weapon-agnostic handling sound.
    #[allow(dead_code)]
    pub fn handled(&self, what: Handling) -> ClipId {
        self.handled_for(what, None)
    }

    /// Short formant-shaped vocal bark for a tactical callout, cycling across 2 voice variants.
    pub fn callout(&self, kind: CalloutKind, seq: u32) -> ClipId {
        let pool = match kind {
            CalloutKind::Spotted | CalloutKind::Flanking => &self.shout_alert,
            CalloutKind::UnderFire | CalloutKind::FragOut => &self.shout_urgent,
            CalloutKind::Reloading | CalloutKind::ManDown => &self.shout_low,
        };
        pool.get((seq as usize) % pool.len()).copied().unwrap_or(self.shout_alert[0])
    }

    /// Material-aware footstep clip cycling across pre-synthesized variants.
    pub fn footstep(&self, surface: StepSurface, seq: u32) -> ClipId {
        let set = match surface {
            StepSurface::Hard => &self.step_hard,
            StepSurface::Wood => &self.step_wood,
            StepSurface::Soft => &self.step_soft,
            StepSurface::Gravel => &self.step_gravel,
            StepSurface::Metal => &self.step_metal,
            StepSurface::Glass => &self.step_glass,
            StepSurface::Snow => &self.step_snow,
        };
        set.get((seq as usize) % set.len()).copied().unwrap_or(self.step_hard[0])
    }

    /// Metallic strike ping cycling across modal variants.
    pub fn ping(&self, seq: u32) -> ClipId {
        self.ping
            .get((seq as usize) % self.ping.len())
            .copied()
            .unwrap_or(self.ping[0])
    }

    /// Material-aware bullet strike clip cycling across multi-variant pools.
    pub fn struck(&self, kind: BreakKind, seq: u32) -> ClipId {
        let idx = (seq as usize) % 3;
        match kind {
            BreakKind::Metal => self.ping.get(idx).copied().unwrap_or(self.ping[0]),
            BreakKind::Glass => self.strike_glass.get(idx).copied().unwrap_or(self.strike_glass[0]),
            BreakKind::Wood => self.strike_wood.get(idx).copied().unwrap_or(self.strike_wood[0]),
            BreakKind::Masonry | BreakKind::Plaster => {
                self.strike_stone.get(idx).copied().unwrap_or(self.strike_stone[0])
            }
            BreakKind::Soft => self.thud,
        }
    }

    /// Pre-synthesized breakage sound for a material family, cycling across variants.
    pub fn broke(&self, kind: BreakKind, seq: u32) -> ClipId {
        let idx = (seq as usize) % 3;
        match kind {
            BreakKind::Glass => self.break_glass.get(idx).copied().unwrap_or(self.break_glass[0]),
            BreakKind::Wood => self.break_wood.get(idx).copied().unwrap_or(self.break_wood[0]),
            BreakKind::Plaster => {
                self.break_plaster.get(idx).copied().unwrap_or(self.break_plaster[0])
            }
            BreakKind::Masonry => {
                self.break_masonry.get(idx).copied().unwrap_or(self.break_masonry[0])
            }
            BreakKind::Metal => self.break_metal,
            BreakKind::Soft => self.break_soft,
        }
    }

    /// Grazing metallic ricochet whine variant.
    pub fn ricochet(&self, seq: u32) -> ClipId {
        self.ricochet
            .get((seq as usize) % self.ricochet.len())
            .copied()
            .unwrap_or(self.ricochet[0])
    }

    /// Ejected brass casing or shotgun hull landing on `surface`.
    pub fn casing(&self, surface: StepSurface, shotgun: bool, seq: u32) -> ClipId {
        if shotgun {
            self.shell_hull
                .get((seq as usize) % self.shell_hull.len())
                .copied()
                .unwrap_or(self.shell_hull[0])
        } else if matches!(surface, StepSurface::Soft | StepSurface::Snow) {
            self.casing_soft
        } else {
            self.casing_hard
                .get((seq as usize) % self.casing_hard.len())
                .copied()
                .unwrap_or(self.casing_hard[0])
        }
    }
}

/// Evaluates the physical Friedlander blast wave at time `t` (seconds):
/// instantaneous shock rise (`0..rise_s`), positive overpressure phase (`0..t_plus`),
/// and smooth negative rarefaction trough (`t > t_plus`).
fn friedlander(t: f32, t_plus: f32, b: f32, rise_s: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let u = t / t_plus.max(1e-5);
    let rise = if t < rise_s {
        // Steep cubic shock front (avoids single-sample aliasing click while staying sub-0.15ms).
        let r = t / rise_s.max(1e-6);
        r * r * (3.0 - 2.0 * r)
    } else {
        1.0
    };
    rise * (1.0 - u) * (-b * u).exp()
}

/// Physically modeled dry firearm report combining:
/// 1. Modal metallic action click (`0..5 ms`)
/// 2. Friedlander N-wave muzzle pressure shock (`0..14 ms`)
/// 3. Expanding supersonic propellant gas jet (sweeping SVF + barrel resonance + micro-crackle)
/// 4. Near-ground immediate reflection (`~4.5 ms`, shooter height `1.5 m` over ground)
/// 5. Anti-aliased nonlinear air-steepening saturation (`AdaaTanh`) + DC block
fn friedlander_shot(rate: f32, p: &ShotProfile, seed: u32, variant: u32) -> Vec<f32> {
    let n_samples = ((p.seconds * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(11) ^ 0x55aa_1357);
    let mut crackle_rng = White::from_state(seed.rotate_left(19) ^ 0x1357_9bdf);

    // Subtle physical shot-to-shot micro-variation (±4–6%) across variants.
    let v_jit = ((variant as f32 / (SHOT_VARIANTS as f32 - 1.0)) - 0.5) * 2.0;
    let t_plus = (p.t_plus_ms * 0.001) * (1.0 + 0.05 * v_jit);
    let rise_s = (0.000_09 + 0.000_03 * (p.t_plus_ms - 0.4).max(0.0)).clamp(0.000_07, 0.000_22);
    let barrel_hz = p.barrel_hz * (1.0 - 0.04 * v_jit);

    // Mechanical bolt/hammer/slide modal bank (inharmonic hardened steel modes).
    let mut mech = Modal::new(
        rate,
        [
            (1380.0 * (1.0 + 0.03 * v_jit), 0.018, 0.35),
            (2640.0 * (1.0 - 0.02 * v_jit), 0.014, 0.42),
            (4120.0, 0.011, 0.32),
            (5890.0, 0.008, 0.22),
            (8140.0, 0.006, 0.14),
        ],
    );
    mech.strike(p.mech_amp);

    let mut jet_lp = Svf::new(rate, p.jet_hz.0, 0.85);
    let mut jet_hp = Biquad::highpass(rate, 42.0, 0.707);
    let mut barrel_bp = Biquad::bandpass(rate, barrel_hz, 1.9);
    // Mid-high muzzle crack presence filter (gives crisp rifle/pistol whip without harsh hiss).
    let crack_hz = (p.jet_hz.0 * 0.34).clamp(1650.0, 3200.0);
    let mut crack_bp = Biquad::bandpass(rate, crack_hz, 1.15);
    let mut crackle_lp = Biquad::lowpass(rate, 380.0, 0.707);
    // Low-pass the late pressure dissipation tail so it stays atmospheric instead of hissy.
    let mut tail_lp = Biquad::lowpass(rate, (720.0 + 260.0 / p.t_plus_ms.max(0.4)).clamp(760.0, 1300.0), 0.707);
    let mut shaper = AdaaTanh::default();
    let mut dc_block = Biquad::highpass(rate, 24.0, 0.707);
    // Caliber-scaled physical sub-bass chest-thump body synced to Friedlander pressure drop.
    let sub_amp = (0.10 + 0.24 * ((p.t_plus_ms - 0.40) / 0.92).clamp(0.0, 1.35)) * (1.0 - 0.03 * v_jit);
    let mut sub_phase = 0.0f32;

    let mut dry = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;

        // 1. Mechanical transient (starts right as firing pin drops, 0..1 ms before blast peak).
        let m = mech.run(0.0);

        // 2. Primary Friedlander shockwave (delayed ~0.35 ms after firing-pin click).
        let shock = p.shock_amp * friedlander(t - 0.000_35, t_plus, p.decay_b, rise_s);

        // 3. Expanding supersonic gas jet with downward spectral cooling sweep.
        let jet_t = (t - 0.000_4).max(0.0);
        let jet_env = if t >= 0.000_4 {
            let attack = (jet_t / 0.000_6).min(1.0);
            attack * (-jet_t * p.jet_decay).exp()
        } else {
            0.0
        };
        let sweep_hz = p.jet_hz.1 + (p.jet_hz.0 - p.jet_hz.1) * (-jet_t * 62.0).exp();
        if i % 8 == 0 {
            jet_lp.set(&[sweep_hz, 0.92]);
        }
        let raw_noise = 0.62 * white.sample() + 0.38 * pink.sample();
        // Micro-crackle modulation mimics hot turbulent gas eddies bursting from the bore.
        let eddy = 0.74 + 0.45 * crackle_lp.run(crackle_rng.sample()).abs();
        let jet = p.jet_amp * jet_lp.run(raw_noise * jet_env * eddy);
        let jet = jet_hp.run(jet);

        // 4. Acoustic bore/chamber resonance excited by shock + early gas pulse.
        let bore = p.barrel_amp * 1.25 * barrel_bp.run(shock * 0.72 + jet * 0.62);

        // 4a. Tight muzzle-exit supersonic crack presence (keeps rifle bite alive beside sub-bass).
        let crack_env = if t >= 0.000_35 {
            (-(t - 0.000_35) * 105.0).exp()
        } else {
            0.0
        };
        let crack_scale = ((p.jet_hz.0 - 4000.0) / 4800.0).clamp(0.18, 1.0);
        let crack = 0.62 * crack_scale * crack_bp.run(shock * 0.35 + raw_noise * crack_env * 1.25);

        // 4b. Sub-bass chest-thump body wave (155 Hz -> 48 Hz exponential pressure sweep).
        let body_t = (t - 0.000_35).max(0.0);
        let body_hz = 48.0 + 108.0 * (-body_t * 52.0).exp();
        sub_phase += TAU * body_hz / rate;
        let body_env = if t >= 0.000_35 {
            (body_t / 0.0012).min(1.0) * (-body_t * (28.0 + 10.0 / p.t_plus_ms.max(0.4))).exp()
        } else {
            0.0
        };
        let body = sub_amp * sub_phase.sin() * body_env;

        // 5. Low-passed dry atmospheric pressure dissipation tail (room reverb adds space).
        let tail_env = if t > 0.006 {
            let dt = t - 0.006;
            (-dt * (16.0 + 4.0 / p.t_plus_ms.max(0.4))).exp()
        } else {
            0.0
        };
        let dry_tail = tail_lp.run(0.15 * pink.sample() * tail_env);

        let sum = m + shock + jet + bore + body + dry_tail;
        // Mix part of the crisp crack transient post-saturation so sub-bass doesn't duck its bite.
        let shaped = shaper.run((sum + crack * 0.45) * p.drive) + crack * 0.32;
        dry.push(dc_block.run(shaped));
    }

    // Add realistic immediate ground-bounce reflection (~4.4–5.6 ms for shooter height ~1.5 m,
    // phase-softened through a low-pass so ground interference feels grounded and natural).
    let bounce_delay = ((0.004_6 + 0.000_5 * v_jit) * rate) as usize;
    let mut ground_lp = Biquad::lowpass(rate, 2400.0, 0.707);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let base = dry.get(i).copied().unwrap_or(0.0);
        let bounced = if i >= bounce_delay {
            ground_lp.run(dry.get(i - bounce_delay).copied().unwrap_or(0.0)) * 0.24
        } else {
            0.0
        };
        out.push(base + bounced);
    }

    normal(out)
}

/// Physically modeled baffled suppressor shot:
/// - Strongly elongated, low-pressure damped Friedlander baffle puff
/// - High-velocity turbulent vent hiss (2.5–7.5 kHz SVF bandpass)
/// - Crisp two-stage metallic bolt/slide cycle (`Modal<5>`: recoil back + forward lock)
fn suppressed_shot(rate: f32, rifle: bool, seed: u32, variant: u32) -> Vec<f32> {
    let seconds = if rifle { 0.17 } else { 0.13 };
    let n_samples = ((seconds * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(9));
    let v_jit = ((variant as f32 / (SHOT_VARIANTS as f32 - 1.0)) - 0.5) * 2.0;

    let mut mech_open = Modal::new(
        rate,
        [
            (1680.0 * (1.0 + 0.03 * v_jit), 0.016, 0.45),
            (2940.0, 0.012, 0.52),
            (4620.0, 0.009, 0.36),
            (6840.0, 0.007, 0.22),
            (9120.0, 0.005, 0.14),
        ],
    );
    let mut mech_close = Modal::new(
        rate,
        [
            (1320.0 * (1.0 - 0.02 * v_jit), 0.020, 0.42),
            (2360.0, 0.015, 0.48),
            (3890.0, 0.010, 0.28),
            (5710.0, 0.008, 0.18),
            (7800.0, 0.006, 0.10),
        ],
    );
    mech_open.strike(if rifle { 0.75 } else { 0.68 });
    let close_at = ((if rifle { 0.028 } else { 0.022 } + 0.0015 * v_jit) * rate) as usize;

    let mut vent_bp = Biquad::bandpass(rate, if rifle { 2150.0 } else { 2400.0 }, 1.25);
    let mut puff_lp = Biquad::lowpass(rate, if rifle { 680.0 } else { 780.0 }, 0.85);
    let mut bolt_lp = Biquad::lowpass(rate, 3400.0, 0.707);
    let mut shaper = AdaaTanh::default();
    let mut dc = Biquad::highpass(rate, 35.0, 0.707);

    let t_plus = if rifle { 0.001_8 } else { 0.001_4 };
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if i == close_at {
            mech_close.strike(if rifle { 0.58 } else { 0.48 });
        }
        let puff = puff_lp.run(
            (if rifle { 1.45 } else { 1.15 }) * friedlander(t - 0.000_5, t_plus, 2.0, 0.000_4)
                + 0.58 * pink.sample() * (-t * 46.0).exp(),
        );
        let vent = (if rifle { 0.32 } else { 0.25 })
            * vent_bp.run(white.sample() * (t / 0.001_5).min(1.0) * (-t * 72.0).exp());
        let bolt = bolt_lp.run(mech_open.run(0.0) + mech_close.run(0.0));
        out.push(dc.run(shaper.run((puff + vent + bolt) * 1.45)));
    }
    normal(out)
}

/// True acoustic supersonic ballistic N-wave crack (Maher 2006):
/// instantaneous shock rise -> linear ramp from +1 to -1 -> instantaneous shock return,
/// followed by a tight high-frequency turbulent air tear.
fn supersonic_nwave(rate: f32, duration_ms: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut air_bp = Biquad::bandpass(rate, 5200.0, 0.85);
    let mut shaper = AdaaTanh::default();
    let mut dc = Biquad::highpass(rate, 40.0, 0.707);

    let dur = duration_ms * 0.001;
    let edge = 0.000_055; // ~2.4 samples at 44.1 kHz (sharp without harsh aliasing)
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let n_wave = if t < edge {
            t / edge
        } else if t < dur - edge {
            let u = (t - edge) / (dur - 2.0 * edge).max(1e-6);
            1.0 - 2.0 * u
        } else if t < dur {
            -1.0 + (t - (dur - edge)) / edge
        } else {
            0.0
        };
        let tear = if t >= dur * 0.5 {
            let dt = t - dur * 0.5;
            0.55 * air_bp.run(white.sample()) * (-dt * 85.0).exp()
        } else {
            0.0
        };
        let s = shaper.run((1.55 * n_wave + tear) * 1.35);
        out.push(dc.run(s));
    }
    normal(out)
}

/// Large-charge Friedlander detonation (frag grenades & fuel drum/tank blasts).
fn blast_friedlander(rate: f32, far: bool, seed: u32) -> Vec<f32> {
    let seconds = if far { 1.85 } else { 1.45 };
    let n_samples = ((seconds * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(7));
    let mut crackle_rng = White::from_state(seed.rotate_left(13));

    let mut sub_lp = Biquad::lowpass(rate, if far { 115.0 } else { 160.0 }, 0.85);
    let mut body_svf = Svf::new(rate, if far { 950.0 } else { 4800.0 }, 0.80);
    let mut crack_bp = Biquad::bandpass(rate, 2600.0, 0.95);
    let mut crackle_hp = Biquad::highpass(rate, 1600.0, 0.707);
    let mut debris_bp = Biquad::bandpass(rate, 1850.0, 1.2);
    let mut shaper = AdaaTanh::default();
    let mut dc = Biquad::highpass(rate, 22.0, 0.707);
    let mut sub_phase = 0.0f32;
    let mut debris_rng = White::from_state(seed.rotate_left(23) ^ 0x51a7_3319);

    let t_plus = if far { 0.022 } else { 0.011 };
    let rise = if far { 0.008 } else { 0.000_5 };
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let shock = 2.2 * friedlander(t, t_plus, 1.35, rise);
        // Sub-bass pressure drop sweep (84 Hz -> 26 Hz) for visceral detonation weight.
        let sub_hz = 26.0 + 58.0 * (-t * 12.0).exp();
        sub_phase += TAU * sub_hz / rate;
        let sub_wave = 0.62 * sub_phase.sin() * (t / 0.004).min(1.0) * (-t * (if far { 3.4 } else { 5.2 })).exp();
        let cutoff = if far {
            180.0 + 720.0 * (-t * 2.8).exp()
        } else {
            240.0 + 4600.0 * (-t * 14.0).exp()
        };
        if i % 16 == 0 {
            body_svf.set(&[cutoff, 0.80]);
        }
        let rumble_env = (t / (if far { 0.03 } else { 0.003 })).min(1.0)
            * (0.78 * (-t * 5.2).exp() + 0.36 * (-t * 1.75).exp());
        let pressure = sub_lp.run(shock + sub_wave + 0.95 * pink.sample() * rumble_env);
        let w = white.sample();
        let roar = body_svf.run((0.65 * pink.sample() + 0.35 * w) * rumble_env);
        let det_crack = if !far {
            0.78 * crack_bp.run(w) * (-t * 120.0).exp()
        } else {
            0.0
        };
        let crackle = if !far {
            let burst = crackle_rng.sample();
            let spark = if burst.abs() > 0.82 { burst } else { 0.0 };
            0.35 * crackle_hp.run(spark) * (-t * 6.5).exp()
        } else {
            0.0
        };
        // Post-blast falling grit and debris patter (0.22..1.18 s).
        let fallout = if !far && (0.22..1.18).contains(&t) {
            let d = debris_rng.sample();
            let hit = if d.abs() > 0.965 { d } else { 0.0 };
            let dt = t - 0.22;
            0.42 * debris_bp.run(hit) * (-dt * 2.4).exp()
        } else {
            0.0
        };
        let mixed = shaper.run((pressure * 1.4 + roar * 1.15 + det_crack + crackle + fallout) * 1.65);
        out.push(dc.run(mixed));
    }
    normal(out)
}

/// Multi-event modal synthesis for steel/polymer firearm handling actions.
fn modal_handling(rate: f32, hits: &[(f32, f32, f32, f32)], seed: u32) -> Vec<f32> {
    let last = hits.iter().map(|h| h.0 + h.3).fold(0.0f32, f32::max);
    let n_samples = (((last + 0.05) * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut out = vec![0.0f32; n_samples];

    for &(when, base_hz, loud, t60) in hits {
        let start = (when * rate) as usize;
        let mut modal = Modal::new(
            rate,
            [
                (base_hz, t60, 0.45),
                (base_hz * 1.58, t60 * 0.78, 0.38),
                (base_hz * 2.31, t60 * 0.62, 0.28),
                (base_hz * 3.17, t60 * 0.45, 0.18),
                (base_hz * 4.41, t60 * 0.32, 0.10),
            ],
        );
        let mut click_bp = Biquad::bandpass(rate, (base_hz * 1.2).min(rate * 0.4), 1.4);
        modal.strike(loud);
        let span = ((t60 * 2.2 + 0.025) * rate) as usize;
        for k in 0..span {
            let idx = start + k;
            let Some(slot) = out.get_mut(idx) else {
                break;
            };
            let t = k as f32 / rate;
            let scrape = loud * 0.32 * click_bp.run(white.sample()) * (-t * 280.0).exp();
            *slot += modal.run(scrape * 0.35) + scrape;
        }
    }
    normal(out)
}

/// Metallic bullet impact on hard steel (inharmonic modal clang + hot impact spark).
fn metal_strike_modal(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.30 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (1140.0 * pitch, 0.18, 0.32),
            (2290.0 * pitch, 0.22, 0.48),
            (3180.0 * pitch, 0.16, 0.40),
            (4760.0 * pitch, 0.11, 0.28),
            (6410.0 * pitch, 0.07, 0.18),
            (8920.0 * pitch, 0.04, 0.10),
        ],
    );
    modal.strike(1.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let snap = 0.55 * white.sample() * (-t * 260.0).exp();
        out.push(modal.run(snap * 0.2) + snap);
    }
    normal(out)
}

/// Hard trauma-plate bullet stop: ceramic/AR500 modal strike + dense chest shock.
fn armor_plate_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.16 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (1180.0, 0.055, 0.36),
            (1890.0, 0.045, 0.45),
            (2740.0, 0.036, 0.38),
            (3910.0, 0.025, 0.26),
            (5420.0, 0.018, 0.16),
            (7250.0, 0.012, 0.10),
        ],
    );
    let mut body_bp = Biquad::bandpass(rate, 195.0, 1.3);
    modal.strike(1.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let snap = 0.72 * white.sample() * (-t * 310.0).exp();
        let body = 0.65 * body_bp.run(white.sample() * (-t * 52.0).exp());
        out.push(modal.run(snap * 0.25) + snap * 0.6 + body);
    }
    normal(out)
}

/// Soft aramid/Kevlar vest bullet stop: dense punchy fabric + blunt chest impulse.
fn armor_vest_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut white = White::from_state(seed.rotate_left(5));
    let mut thump_lp = Biquad::lowpass(rate, 210.0, 1.15);
    let mut weave_bp = Biquad::bandpass(rate, 1850.0, 1.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let blunt = thump_lp.run(1.4 * friedlander(t, 0.004_5, 2.0, 0.000_5) + pink.sample() * (-t * 34.0).exp());
        let weave = 0.45 * weave_bp.run(white.sample()) * (-t * 140.0).exp();
        out.push(blunt + weave);
    }
    normal(out)
}

/// Bullet strike on soft earth/flesh/foliage.
fn soft_strike_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.12 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut lp = Biquad::lowpass(rate, 380.0, 0.85);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        out.push(lp.run(pink.sample() * (-t * 48.0).exp() + 0.6 * friedlander(t, 0.003, 2.2, 0.000_4)));
    }
    normal(out)
}

/// Crisp tactile flesh hit confirmation cue (filtered blunt snap, no sine beep).
fn flesh_hit_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.065 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut bp = Biquad::bandpass(rate, 950.0, 1.1);
    let mut lp = Biquad::lowpass(rate, 260.0, 0.9);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let s = white.sample();
        let snap = 0.75 * bp.run(s) * (-t * 180.0).exp();
        let meat = 0.85 * lp.run(s) * (-t * 75.0).exp();
        out.push(snap + meat);
    }
    normal(out)
}

/// Heavy visceral hit on the player (blunt low-frequency shock + fabric slap).
fn player_hurt_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.26 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut lp = Biquad::lowpass(rate, 180.0, 1.1);
    let mut bp = Biquad::bandpass(rate, 720.0, 0.9);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let p = pink.sample();
        let shock = lp.run(1.3 * friedlander(t, 0.007, 1.8, 0.000_6) + p * (-t * 18.0).exp());
        let slap = 0.45 * bp.run(p) * (-t * 85.0).exp();
        out.push(shock + slap);
    }
    normal(out)
}

/// Heavy body collapse onto ground: two-stage damped impact + brief kit/weapon settle.
fn body_fall_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.36 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut white = White::from_state(seed.rotate_left(7));
    let mut lp = Biquad::lowpass(rate, 220.0, 0.95);
    let mut gear = Modal::new(
        rate,
        [(1340.0, 0.035, 0.25), (2180.0, 0.024, 0.20), (3620.0, 0.015, 0.12)],
    );
    let gear_at = (0.15 * rate) as usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if i == gear_at {
            gear.strike(0.55);
        }
        let knee = friedlander(t, 0.006, 2.0, 0.001) * 0.55 + pink.sample() * 0.25 * (-t * 42.0).exp();
        let dt = t - 0.085;
        let torso = if dt > 0.0 {
            friedlander(dt, 0.010, 1.8, 0.0015) * 1.05 + pink.sample() * 0.55 * (-dt * 20.0).exp()
        } else {
            0.0
        };
        let rustle = if t > 0.12 {
            0.18 * white.sample() * (-(t - 0.12) * 32.0).exp()
        } else {
            0.0
        };
        out.push(lp.run(knee + torso) + gear.run(0.0) + rustle);
    }
    normal(out)
}

/// Brass casing bounce sequence using 6 real thin-walled brass cylinder modes.
fn casing_clink_modal(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.24 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (4120.0 * pitch, 0.065, 0.42),
            (5890.0 * pitch, 0.052, 0.46),
            (7410.0 * pitch, 0.042, 0.34),
            (9230.0 * pitch, 0.032, 0.24),
            (11400.0 * pitch, 0.022, 0.16),
            (13600.0 * pitch, 0.015, 0.10),
        ],
    );
    let bounces = [(0.0, 1.0f32), (0.066, 0.58), (0.124, 0.34), (0.168, 0.18)];
    let mut next_b = 0usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp)) = bounces.get(next_b)
            && t >= at
        {
            modal.strike(amp);
            next_b += 1;
        }
        let grit = 0.06 * white.sample() * (-t * 35.0).exp();
        out.push(modal.run(grit * 0.05));
    }
    normal(out)
}

/// Brass casing landing softly on turf/carpet/snow.
fn casing_soft_clip(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [(3950.0, 0.014, 0.22), (5620.0, 0.011, 0.18), (7280.0, 0.008, 0.12)],
    );
    modal.strike(0.5);
    let mut lp = Biquad::lowpass(rate, 2200.0, 0.8);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let rustle = lp.run(white.sample()) * 0.45 * (-t * 65.0).exp();
        out.push(modal.run(0.0) + rustle);
    }
    normal(out)
}

/// Hollow plastic shotgun hull bouncing with brass-head rim tap.
fn shotshell_clatter(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.22 * rate) as usize).max(1);
    let pitch = 1.0 + 0.05 * (((seed & 15) as f32 / 15.0) - 0.5);
    let mut modal = Modal::new(
        rate,
        [
            (620.0 * pitch, 0.022, 0.48),
            (1180.0 * pitch, 0.018, 0.42),
            (2340.0 * pitch, 0.014, 0.28),
            (4850.0 * pitch, 0.025, 0.22), // brass base rim
        ],
    );
    let bounces = [(0.0, 1.0f32), (0.072, 0.56), (0.132, 0.30)];
    let mut next_b = 0usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp)) = bounces.get(next_b)
            && t >= at
        {
            modal.strike(amp);
            next_b += 1;
        }
        out.push(modal.run(0.0));
    }
    normal(out)
}

/// Muffled crisp snow footstep: soft heel compression + snow-crystal crunch.
fn snow_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.16 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut bp = Biquad::bandpass(rate, 1650.0, 0.75);
    let mut lp = Biquad::lowpass(rate, 160.0, 0.85);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let env = (t / 0.025).min(1.0) * (-t * 20.0).exp();
        let s = white.sample();
        let crunch = 0.85 * bp.run(s) * env * (0.65 + 0.35 * (TAU * 34.0 * t).sin());
        let heel = 0.40 * lp.run(s) * (-t * 28.0).exp();
        out.push(crunch + heel);
    }
    normal(out)
}

/// Cloth gauze tear & wrap during wound treatment.
fn bandage_wrap(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.24 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut bp = Biquad::bandpass(rate, 2400.0, 0.75);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let b1 = (t / 0.02).min(1.0) * (-t * 14.0).exp();
        let dt = (t - 0.10).max(0.0);
        let b2 = if t > 0.10 {
            (dt / 0.025).min(1.0) * (-dt * 16.0).exp()
        } else {
            0.0
        };
        out.push(bp.run(white.sample()) * (0.7 * b1 + 0.85 * b2));
    }
    normal(out)
}

/// Nylon strap cinch + crisp polymer windlass click for a tourniquet.
fn tourniquet_cinch(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.22 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut strap_bp = Biquad::bandpass(rate, 2800.0, 0.9);
    let mut latch = Modal::new(
        rate,
        [(2150.0, 0.014, 0.55), (3480.0, 0.010, 0.38), (5200.0, 0.008, 0.22)],
    );
    let latch_at = (0.11 * rate) as usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if i == latch_at {
            latch.strike(0.95);
        }
        let strap = 0.65 * strap_bp.run(white.sample()) * (t / 0.02).min(1.0) * (-t * 15.0).exp();
        out.push(strap + latch.run(0.0));
    }
    normal(out)
}

/// Smoke grenade canister fuse pop followed by a pressurized chemical hiss.
fn smoke_canister(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((1.35 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut hiss_bp = Biquad::bandpass(rate, 3600.0, 0.65);
    let mut pop_lp = Biquad::lowpass(rate, 680.0, 1.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let pop = pop_lp.run(1.2 * friedlander(t, 0.002_2, 2.1, 0.000_2) + 0.5 * white.sample() * (-t * 120.0).exp());
        let hiss = if t > 0.015 {
            let dt = t - 0.015;
            let env = (dt / 0.08).min(1.0) * (-dt * 1.65).exp();
            0.48 * hiss_bp.run(white.sample()) * env
        } else {
            0.0
        };
        out.push(pop + hiss);
    }
    normal(out)
}

/// Subsonic round passing nearby: aerodynamic Doppler whoosh.
fn subsonic_whiz(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.16 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut bp = Svf::new(rate, 1200.0, 1.8);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let u = (t / 0.16).clamp(0.0, 1.0);
        let env = (u / 0.25).min(1.0) * (1.0 - u).powf(1.3);
        let freq = 1450.0 - 900.0 * u;
        if i % 8 == 0 {
            bp.set(&[freq, 1.9]);
        }
        out.push(bp.outputs(white.sample()).band * env);
    }
    normal(out)
}

/// Grazing bullet ricochet: hot metallic graze scrape + tumbling turbulent air-shear
/// bandpass blended with deformed-bullet harmonic flutter (gritty, never cartoon sine).
fn ricochet_zing(rate: f32, f0: f32, f1: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.28 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut spark = Modal::new(
        rate,
        [(2850.0, 0.022, 0.45), (4920.0, 0.016, 0.38), (7640.0, 0.011, 0.26)],
    );
    spark.strike(0.95);
    let mut air_bp = Svf::new(rate, f0, 3.2);
    let mut phase = 0.0f32;
    let mut shaper = AdaaTanh::default();
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let u = (t / 0.28).clamp(0.0, 1.0);
        let f = f1 + (f0 - f1) * (-u * 4.2).exp();
        if i % 8 == 0 {
            air_bp.set(&[f.clamp(450.0, 7500.0), 3.4]);
        }
        phase += TAU * f / rate;
        let w = white.sample();
        // Irregular deformed-jacket tumble flutter (52 Hz + 79 Hz beat).
        let flutter = 0.64 + 0.24 * (TAU * 52.0 * t).sin() + 0.12 * (TAU * 79.0 * t).sin();
        let env = (t / 0.004).min(1.0) * (-t * 11.5).exp();
        let air_shear = air_bp.outputs(w).band * 1.15 * flutter * env;
        let harmonic = (0.48 * phase.sin() + 0.28 * (1.98 * phase).sin() + 0.14 * (3.03 * phase).sin())
            * flutter
            * env
            * 0.42;
        let graze = 0.48 * w * (-t * 165.0).exp();
        out.push(shaper.run((spark.run(graze * 0.18) * 0.58 + air_shear + harmonic + graze) * 1.35));
    }
    normal(out)
}

fn strike_glass_clip(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (3850.0 * pitch, 0.065, 0.42),
            (5420.0 * pitch, 0.055, 0.45),
            (7240.0 * pitch, 0.042, 0.32),
            (9680.0 * pitch, 0.028, 0.20),
        ],
    );
    modal.strike(0.95);
    let mut hp = Biquad::highpass(rate, 2400.0, 0.707);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let snap = 0.55 * hp.run(white.sample()) * (-t * 210.0).exp();
        out.push(modal.run(0.0) + snap);
    }
    normal(out)
}

fn strike_wood_clip(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.11 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (260.0 * pitch, 0.032, 0.52),
            (540.0 * pitch, 0.024, 0.40),
            (980.0 * pitch, 0.016, 0.25),
        ],
    );
    modal.strike(0.95);
    let mut bp = Biquad::bandpass(rate, 820.0, 0.9);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let crack = 0.65 * bp.run(white.sample()) * (-t * 140.0).exp();
        out.push(modal.run(0.0) + crack);
    }
    normal(out)
}

fn strike_stone_clip(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(4));
    let mut snap_bp = Biquad::bandpass(rate, (1450.0 * pitch).clamp(950.0, 2200.0), 0.8);
    let mut grit_hp = Biquad::highpass(rate, (2600.0 * pitch).clamp(1800.0, 3600.0), 0.707);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let chip = 0.90 * snap_bp.run(white.sample()) * (-t * 165.0).exp();
        let body = 0.55 * pink.sample() * (-t * 42.0).exp();
        let grit = if t > 0.018 {
            let dt = t - 0.018;
            0.22 * grit_hp.run(white.sample()) * (-dt * 42.0).exp()
        } else {
            0.0
        };
        out.push(chip + body + grit);
    }
    normal(out)
}

fn hard_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.13 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(5));
    let mut heel_lp = Biquad::lowpass(rate, 340.0, 0.9);
    let mut grit_bp = Biquad::bandpass(rate, 2150.0, 0.9);
    // Two-phase boot gait: heel impact at t=0, ball/toe contact & grit scuff at ~36–42 ms.
    let toe_at = 0.036 + 0.006 * ((seed & 7) as f32 / 7.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let p = pink.sample();
        let w = white.sample();
        let heel = heel_lp.run(0.82 * friedlander(t, 0.002_2, 2.2, 0.000_4) + p * (-t * 62.0).exp());
        let dt = (t - toe_at).max(0.0);
        let toe = if t >= toe_at {
            0.48 * friedlander(dt, 0.001_8, 2.4, 0.000_4) + 0.42 * p * (-dt * 72.0).exp()
        } else {
            0.0
        };
        let sole_env = (-t * 95.0).exp() + if t >= toe_at { 0.72 * (-dt * 82.0).exp() } else { 0.0 };
        let sole = 0.44 * grit_bp.run(w) * sole_env;
        out.push(heel + toe * 0.55 + sole);
    }
    normal(out)
}

fn gravel_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.17 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut bp = Biquad::bandpass(rate, 2650.0, 0.75);
    let mut lp = Biquad::lowpass(rate, 240.0, 0.85);
    let toe_at = 0.042 + 0.008 * ((seed & 7) as f32 / 7.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let w = white.sample();
        let dt = (t - toe_at).max(0.0);
        let env1 = (t / 0.014).min(1.0) * (-t * 32.0).exp();
        let env2 = if t >= toe_at {
            0.78 * (dt / 0.012).min(1.0) * (-dt * 26.0).exp()
        } else {
            0.0
        };
        let grit = if w.abs() > 0.54 { w } else { w * 0.32 };
        out.push(0.85 * bp.run(grit) * (env1 + env2) + 0.35 * lp.run(w) * (env1 + 0.6 * env2));
    }
    normal(out)
}

fn wood_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut white = White::from_state(seed.rotate_left(9));
    let pitch = 1.0 + 0.06 * (((seed & 7) as f32 / 7.0) - 0.5);
    let mut modal = Modal::new(
        rate,
        [
            (132.0 * pitch, 0.044, 0.55),
            (262.0 * pitch, 0.030, 0.38),
            (445.0 * pitch, 0.020, 0.22),
        ],
    );
    modal.strike(0.85);
    let toe_idx = ((0.038 + 0.006 * ((seed & 7) as f32 / 7.0)) * rate) as usize;
    let mut lp = Biquad::lowpass(rate, 920.0, 0.8);
    let mut scuff_bp = Biquad::bandpass(rate, 1650.0, 1.1);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if i == toe_idx {
            modal.strike(0.54);
        }
        let dt = (t - (toe_idx as f32 / rate)).max(0.0);
        let scuff = if i >= toe_idx {
            0.26 * scuff_bp.run(white.sample()) * (-dt * 75.0).exp()
        } else {
            0.0
        };
        out.push(modal.run(0.0) + 0.52 * lp.run(pink.sample()) * (-t * 58.0).exp() + scuff);
    }
    normal(out)
}

fn soft_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.12 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut lp = Biquad::lowpass(rate, 620.0, 0.75);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let env = (t / 0.018).min(1.0) * (-t * 28.0).exp();
        out.push(lp.run(pink.sample()) * env);
    }
    normal(out)
}

fn metal_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.15 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [(460.0, 0.065, 0.45), (1080.0, 0.050, 0.35), (1890.0, 0.035, 0.22)],
    );
    modal.strike(0.85);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        out.push(modal.run(0.0) + 0.42 * white.sample() * (-t * 110.0).exp());
    }
    normal(out)
}

fn glass_step(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.14 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut shards = Modal::new(
        rate,
        [
            (4120.0, 0.045, 0.38),
            (5840.0, 0.038, 0.35),
            (7890.0, 0.028, 0.28),
            (10200.0, 0.020, 0.18),
        ],
    );
    let crunches = [(0.0, 0.9f32), (0.018, 0.75), (0.042, 0.55), (0.072, 0.35)];
    let mut next = 0usize;
    let mut hp = Biquad::highpass(rate, 2600.0, 0.707);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp)) = crunches.get(next)
            && t >= at
        {
            shards.strike(amp);
            next += 1;
        }
        out.push(shards.run(0.0) + 0.38 * hp.run(white.sample()) * (-t * 36.0).exp());
    }
    normal(out)
}

/// Glass shatter: brittle rupture snap + staggered multi-shard crystal tinkle cascade.
fn glass_shatter(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.52 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut hp = Biquad::highpass(rate, 2400.0, 0.707);
    let mut shards_a = Modal::new(
        rate,
        [
            (3250.0 * pitch, 0.095, 0.36),
            (4680.0 * pitch, 0.085, 0.42),
            (6190.0 * pitch, 0.072, 0.38),
            (7940.0 * pitch, 0.055, 0.30),
            (9850.0 * pitch, 0.040, 0.22),
            (11900.0 * pitch, 0.028, 0.14),
        ],
    );
    let mut shards_b = Modal::new(
        rate,
        [
            (3890.0 * pitch, 0.082, 0.34),
            (5410.0 * pitch, 0.070, 0.40),
            (7120.0 * pitch, 0.058, 0.34),
            (9180.0 * pitch, 0.042, 0.24),
        ],
    );
    let taps = [
        (0.000, 1.00f32, true),
        (0.024, 0.72, false),
        (0.058, 0.60, true),
        (0.096, 0.48, false),
        (0.142, 0.42, true),
        (0.194, 0.34, false),
        (0.252, 0.26, true),
        (0.315, 0.18, false),
        (0.382, 0.12, true),
    ];
    let skew = 1.0 + 0.14 * (pitch - 1.0);
    let mut next_t = 0usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp, bank_a)) = taps.get(next_t)
            && t >= at * skew
        {
            if bank_a {
                shards_a.strike(amp);
            } else {
                shards_b.strike(amp);
            }
            next_t += 1;
        }
        let w = white.sample();
        let burst = 0.78 * hp.run(w) * (-t * 40.0).exp();
        out.push(shards_a.run(0.0) * 0.7 + shards_b.run(0.0) * 0.65 + burst);
    }
    normal(out)
}

/// Wood fracture: resonant timber snap + staggered splinter fiber cracks.
fn wood_snap(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.32 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (220.0 * pitch, 0.065, 0.55),
            (485.0 * pitch, 0.048, 0.45),
            (890.0 * pitch, 0.032, 0.32),
            (1480.0 * pitch, 0.022, 0.20),
        ],
    );
    let skew = 1.0 + 0.15 * (pitch - 1.0);
    let cracks = [(0.0, 1.0f32), (0.028 * skew, 0.68), (0.066 * skew, 0.44), (0.118 * skew, 0.24)];
    let mut next = 0usize;
    let mut bp = Biquad::bandpass(rate, (1180.0 * pitch).clamp(800.0, 1800.0), 0.85);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp)) = cracks.get(next)
            && t >= at
        {
            modal.strike(amp);
            next += 1;
        }
        let tear = 0.65 * bp.run(white.sample()) * (-t * 28.0).exp();
        out.push(modal.run(0.0) + tear);
    }
    normal(out)
}

/// Drywall/plaster punch-through: hollow gypsum stud-cavity thump + brittle paper-board pop
/// + powdery gypsum chunk drops.
fn plaster_break(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.36 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut pink = Pink::new(seed.rotate_left(7));
    let mut cavity = Modal::new(
        rate,
        [
            (175.0 * pitch, 0.048, 0.58),
            (370.0 * pitch, 0.032, 0.42),
            (760.0 * pitch, 0.018, 0.24),
        ],
    );
    let drops = [(0.0, 0.95f32), (0.055, 0.42), (0.115, 0.28), (0.185, 0.18)];
    let mut next = 0usize;
    let mut lp = Biquad::lowpass(rate, 1650.0, 0.8);
    let mut paper_bp = Biquad::bandpass(rate, 2400.0 * pitch, 1.1);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp)) = drops.get(next)
            && t >= at
        {
            cavity.strike(amp);
            next += 1;
        }
        let w = white.sample();
        let pop = 0.88 * friedlander(t, 0.002_5, 2.2, 0.000_3);
        let paper = 0.34 * paper_bp.run(w) * (-t * 58.0).exp();
        let crumble = lp.run(0.65 * pink.sample() + 0.35 * w) * (-t * 11.5).exp();
        out.push(pop + cavity.run(0.0) * 0.65 + paper + crumble * 0.72);
    }
    normal(out)
}

/// Masonry/brick/concrete chunk break: heavy fracture snap + distinct tumbling rubble
/// chunks clattering onto the floor across two stone modal banks.
fn masonry_break(rate: f32, seed: u32, pitch: f32) -> Vec<f32> {
    let n_samples = ((0.54 * rate) as usize).max(1);
    let mut pink = Pink::new(seed.rotate_left(11));
    let mut stone_lp = Biquad::lowpass(rate, 1380.0, 0.85);
    let mut heavy_chunk = Modal::new(
        rate,
        [
            (390.0 * pitch, 0.028, 0.48),
            (820.0 * pitch, 0.020, 0.38),
            (1480.0 * pitch, 0.014, 0.24),
        ],
    );
    let mut small_chip = Modal::new(
        rate,
        [
            (760.0 * pitch, 0.018, 0.42),
            (1540.0 * pitch, 0.013, 0.34),
            (2680.0 * pitch, 0.009, 0.20),
        ],
    );
    let skew = 1.0 + 0.16 * (pitch - 1.0);
    let bounces = [
        (0.000, 1.00f32, true),
        (0.048, 0.72, false),
        (0.108, 0.62, true),
        (0.164, 0.48, false),
        (0.228, 0.40, true),
        (0.296, 0.30, false),
        (0.368, 0.22, true),
        (0.434, 0.14, false),
    ];
    let mut next_b = 0usize;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if let Some(&(at, amp, heavy)) = bounces.get(next_b)
            && t >= at * skew
        {
            if heavy {
                heavy_chunk.strike(amp);
            } else {
                small_chip.strike(amp);
            }
            next_b += 1;
        }
        let crack = 1.05 * friedlander(t, 0.003_2, 2.0, 0.000_3)
            + 0.72 * stone_lp.run(pink.sample()) * (-t * 16.0).exp();
        out.push(crack + heavy_chunk.run(0.0) * 0.62 + small_chip.run(0.0) * 0.48);
    }
    normal(out)
}

/// Sheet metal/steel rupture: multi-mode metallic clang + shear noise.
fn metal_break(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.42 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut modal = Modal::new(
        rate,
        [
            (720.0, 0.24, 0.38),
            (1410.0, 0.20, 0.45),
            (2380.0, 0.16, 0.40),
            (3640.0, 0.12, 0.28),
            (5120.0, 0.08, 0.18),
            (6940.0, 0.05, 0.10),
        ],
    );
    modal.strike(1.0);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let shear = 0.48 * white.sample() * (-t * 75.0).exp();
        out.push(modal.run(shear * 0.2) + shear);
    }
    normal(out)
}

fn soft_break(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.22 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut lp = Biquad::lowpass(rate, 850.0, 0.75);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        out.push(lp.run(pink.sample()) * (-t * 18.0).exp());
    }
    normal(out)
}

/// Hinged door latch click + low wooden hinge creak.
fn door_creak(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.28 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut latch = Modal::new(rate, [(1680.0, 0.018, 0.45), (2890.0, 0.012, 0.32)]);
    latch.strike(0.8);
    let mut bp = Biquad::bandpass(rate, 420.0, 3.2);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let groans = if t > 0.04 {
            let dt = t - 0.04;
            0.55 * bp.run(white.sample()) * (dt / 0.04).min(1.0) * (-dt * 8.5).exp()
        } else {
            0.0
        };
        out.push(latch.run(0.0) * 0.55 + groans);
    }
    normal(out)
}

/// Iconic twin-stroke pump-action shotgun forend rack (back-slide + lifter + forward lock).
fn shotgun_pump_rack(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.28 * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut slide_bp = Svf::new(rate, 1250.0, 2.0);
    let mut lifter = Modal::new(
        rate,
        [(1420.0, 0.022, 0.45), (2680.0, 0.015, 0.42), (4120.0, 0.010, 0.28)],
    );
    let mut lockup = Modal::new(
        rate,
        [(960.0, 0.032, 0.55), (1890.0, 0.024, 0.48), (3240.0, 0.016, 0.34)],
    );
    let back_click = (0.072 * rate) as usize;
    let fwd_lock = (0.208 * rate) as usize;
    let mut shaper = AdaaTanh::default();
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        if i == back_click {
            lifter.strike(0.95);
        }
        if i == fwd_lock {
            lockup.strike(1.0);
        }
        // Twin slide-rail friction envelopes: rear pull (0.00..0.088 s) and forward push (0.132..0.220 s).
        let back_env = if t < 0.088 {
            let u = t / 0.088;
            (u / 0.18).min(1.0) * (1.0 - u).powf(0.8)
        } else {
            0.0
        };
        let fwd_env = if (0.132..0.222).contains(&t) {
            let u = (t - 0.132) / 0.090;
            (u / 0.18).min(1.0) * (1.0 - u).powf(0.8)
        } else {
            0.0
        };
        if i % 16 == 0 {
            let hz = if t < 0.11 { 1520.0 } else { 1120.0 };
            slide_bp.set(&[hz, 2.2]);
        }
        let rail = slide_bp.outputs(white.sample()).band * (back_env * 0.65 + fwd_env * 0.78);
        out.push(shaper.run((rail + lifter.run(0.0) * 0.75 + lockup.run(0.0) * 0.90) * 1.4));
    }
    normal(out)
}

/// Heavy wooden door slam / breach kick bang.
fn door_bang(rate: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((0.30 * rate) as usize).max(1);
    let mut pink = Pink::new(seed);
    let mut modal = Modal::new(
        rate,
        [(98.0, 0.095, 0.65), (215.0, 0.065, 0.48), (460.0, 0.040, 0.30)],
    );
    modal.strike(1.0);
    let mut lp = Biquad::lowpass(rate, 1100.0, 0.85);
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let slam = friedlander(t, 0.005, 1.9, 0.000_5) * 0.95
            + 0.70 * lp.run(pink.sample()) * (-t * 32.0).exp();
        out.push(modal.run(0.0) * 0.65 + slam);
    }
    normal(out)
}

/// Rugged 3-formant vocal bark with aspirated consonant onset and glottal roughness.
fn bark(rate: f32, (f0, f1): (f32, f32), seconds: f32, seed: u32) -> Vec<f32> {
    let n_samples = ((seconds * rate) as usize).max(1);
    let mut white = White::from_state(seed);
    let mut rough_rng = White::from_state(seed.rotate_left(13) ^ 0x3b12_7e51);
    let mut f1_svf = Svf::new(rate, 640.0, 3.2);
    let mut f2_svf = Svf::new(rate, 1320.0, 3.6);
    let mut f3_bp = Biquad::bandpass(rate, 2540.0, 4.0);
    let mut asp_bp = Biquad::bandpass(rate, 2200.0, 1.1);
    let mut shaper = AdaaTanh::default();
    let mut phase = 0.0f32;
    let mut out = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let t = i as f32 / rate;
        let u = (t / seconds).clamp(0.0, 1.0);
        let env = (u / 0.14).min(1.0) * (1.0 - u).powf(1.35);
        // Subtle pitch roughness/vocal strain avoids smooth synth-horn artifacts.
        let grit_mod = 1.0 + 0.025 * rough_rng.sample();
        let f = (f0 + (f1 - f0) * u) * grit_mod;
        phase += TAU * f / rate;
        if i % 16 == 0 {
            f1_svf.set(&[620.0 + 130.0 * u, 3.2]);
            f2_svf.set(&[1280.0 + 210.0 * (1.0 - u), 3.6]);
        }
        let w = white.sample();
        // Brief aspirated consonant burst (0..18 ms) before the stressed vowel.
        let onset = if t < 0.024 {
            0.52 * asp_bp.run(w) * (-t * 115.0).exp()
        } else {
            0.0
        };
        let glottal = 0.48 * phase.sin()
            + 0.32 * (2.0 * phase).sin()
            + 0.20 * (3.0 * phase).sin()
            + 0.12 * (4.0 * phase).sin()
            + 0.28 * w;
        let vocal = 0.58 * f1_svf.outputs(glottal).band
            + 0.42 * f2_svf.outputs(glottal).band
            + 0.22 * f3_bp.run(glottal);
        out.push(shaper.run((vocal * env + onset) * 1.45));
    }
    normal(out)
}

/// `samples` scaled so peak magnitude is 1.0 (finite, never NaN).
fn normal(mut samples: Vec<f32>) -> Vec<f32> {
    let peak = samples
        .iter()
        .filter(|s| s.is_finite())
        .fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 1e-9 {
        let inv = 1.0 / peak;
        for s in &mut samples {
            *s = if s.is_finite() { *s * inv } else { 0.0 };
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple band energy measurement via cascaded biquads (low < 250 Hz, high > 2 kHz).
    fn band_rms(samples: &[f32], rate: f32, highpass_hz: Option<f32>, lowpass_hz: Option<f32>) -> f32 {
        let mut hp = highpass_hz.map(|f| Biquad::highpass(rate, f, 0.707));
        let mut lp = lowpass_hz.map(|f| Biquad::lowpass(rate, f, 0.707));
        let mut sum = 0.0f64;
        for &x in samples {
            let mut y = x;
            if let Some(f) = hp.as_mut() {
                y = f.run(y);
            }
            if let Some(f) = lp.as_mut() {
                y = f.run(y);
            }
            sum += f64::from(y) * f64::from(y);
        }
        (sum / samples.len().max(1) as f64).sqrt() as f32
    }

    #[test]
    fn friedlander_wave_has_asymmetric_positive_shock_and_negative_rarefaction() {
        let t_plus = 0.001;
        let peak_pos = (0..200)
            .map(|i| friedlander(i as f32 / play::SR, t_plus, 1.5, 0.000_1))
            .fold(0.0f32, f32::max);
        let peak_neg = (0..400)
            .map(|i| friedlander(i as f32 / play::SR, t_plus, 1.5, 0.000_1))
            .fold(0.0f32, f32::min);
        assert!(peak_pos > 0.75, "expected steep positive shock peak, got {peak_pos}");
        assert!(peak_neg < -0.05 && peak_neg > -peak_pos, "expected negative rarefaction trough, got {peak_neg}");
    }

    #[test]
    fn gunshots_differ_by_caliber_and_variants_eliminate_machine_gunning() {
        let pistol0 = friedlander_shot(play::SR, &PISTOL, 0x1234_5678, 0);
        let pistol1 = friedlander_shot(play::SR, &PISTOL, 0x1234_5678u32.wrapping_add(0x9e37_79b9), 1);
        let shotgun = friedlander_shot(play::SR, &SHOTGUN, 0x5234_5678, 0);
        let rifle = friedlander_shot(play::SR, &RIFLE, 0x4234_5678, 0);
        let supp = suppressed_shot(play::SR, false, 0x7234_5678, 0);

        for clip in [&pistol0, &pistol1, &shotgun, &rifle, &supp] {
            assert!(!clip.is_empty() && clip.iter().all(|s| s.is_finite() && s.abs() <= 1.001));
        }
        // Variants are distinct (no frozen identical machine-gun buffer).
        let diff: f32 = pistol0
            .iter()
            .zip(&pistol1)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / pistol0.len() as f32;
        assert!(diff > 0.01, "shot variants must differ measurably (mean abs diff={diff})");

        // Shotgun carries substantially more sub-250 Hz acoustic bass energy than 9 mm pistol.
        let low_pistol = band_rms(&pistol0, play::SR, None, Some(250.0));
        let low_shotgun = band_rms(&shotgun, play::SR, None, Some(250.0));
        assert!(
            low_shotgun > low_pistol * 1.35,
            "shotgun should have heavier low-end than pistol (shotgun={low_shotgun:.4}, pistol={low_pistol:.4})"
        );
        // Suppressed pistol is shorter and carries less low-end blast energy than unsuppressed rifle.
        let low_rifle = band_rms(&rifle, play::SR, None, Some(250.0));
        let low_supp = band_rms(&supp, play::SR, None, Some(250.0));
        assert!(
            low_rifle > low_supp * 1.15,
            "unsuppressed rifle should have stronger low blast than suppressed pistol ({low_rifle:.4} vs {low_supp:.4})"
        );
    }

    #[test]
    fn supersonic_nwave_and_all_modal_clips_are_finite_and_bounded() {
        let nwave = supersonic_nwave(play::SR, 0.36, 0x1111);
        let max_v = nwave.iter().copied().fold(0.0f32, f32::max);
        let min_v = nwave.iter().copied().fold(0.0f32, f32::min);
        assert!(max_v > 0.8 && min_v < -0.6, "supersonic N-wave must swing sharply positive and negative ({max_v:.2}, {min_v:.2})");

        for clip in [
            nwave,
            blast_friedlander(play::SR, false, 0x2222),
            blast_friedlander(play::SR, true, 0x2223),
            metal_strike_modal(play::SR, 0x3333, 1.0),
            armor_plate_clip(play::SR, 0x4444),
            armor_vest_clip(play::SR, 0x5555),
            body_fall_clip(play::SR, 0x6666),
            casing_clink_modal(play::SR, 0x7777, 1.0),
            shotshell_clatter(play::SR, 0x8888),
            glass_shatter(play::SR, 0x9999, 1.0),
            wood_snap(play::SR, 0xaaaa, 1.0),
            plaster_break(play::SR, 0xaaab, 1.0),
            masonry_break(play::SR, 0xbbbb, 1.0),
            metal_break(play::SR, 0xcccc),
            ricochet_zing(play::SR, 3200.0, 1200.0, 0xdddd),
            modal_handling(play::SR, &[(0.0, 1960.0, 0.9, 0.025)], 0xeeee),
        ] {
            assert!(!clip.is_empty() && clip.iter().all(|s| s.is_finite() && s.abs() <= 1.001));
        }
    }

    #[test]
    fn wall_breakage_pools_have_distinct_variants_and_material_spectra() {
        let bank = Bank::new(play::SR);
        for kind in [BreakKind::Glass, BreakKind::Wood, BreakKind::Plaster, BreakKind::Masonry] {
            let a = bank.samples(bank.broke(kind, 0));
            let b = bank.samples(bank.broke(kind, 1));
            let diff: f32 = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len().max(1) as f32;
            assert!(diff > 0.008, "{kind:?} breakage variants must differ (diff={diff:.4})");
        }
        // Glass shatter carries substantially more high-frequency energy (>3 kHz) than masonry.
        let glass = bank.samples(bank.broke(BreakKind::Glass, 0));
        let masonry = bank.samples(bank.broke(BreakKind::Masonry, 0));
        let hi_glass = band_rms(glass, play::SR, Some(3000.0), None);
        let hi_masonry = band_rms(masonry, play::SR, Some(3000.0), None);
        assert!(
            hi_glass > hi_masonry * 1.8,
            "glass shatter HF ({hi_glass:.4}) must strongly exceed masonry ({hi_masonry:.4})"
        );
    }

    #[test]
    fn gunshot_crest_factors_and_spectral_profiles_stay_realistic() {
        let bank = Bank::new(play::SR);
        let classes = [
            ("Pistol", bank.report(GunClass::Pistol, 0)),
            ("Revolver", bank.report(GunClass::Revolver, 0)),
            ("Smg", bank.report(GunClass::Smg, 0)),
            ("Carbine", bank.report(GunClass::Carbine, 0)),
            ("Rifle", bank.report(GunClass::Rifle, 0)),
            ("Battle", bank.report(GunClass::Battle, 0)),
            ("Bolt", bank.report(GunClass::Bolt, 0)),
            ("Shotgun", bank.report(GunClass::Shotgun, 0)),
            ("Lmg", bank.report(GunClass::Lmg, 0)),
            ("SuppPistol", bank.suppressed_report(GunClass::Pistol, 0)),
            ("SuppRifle", bank.suppressed_report(GunClass::Rifle, 0)),
        ];
        for (name, id) in classes {
            let s = bank.samples(id);
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let rms = band_rms(s, play::SR, None, None);
            let crest_db = 20.0 * (peak / rms.max(1e-6)).log10();
            let sub = band_rms(s, play::SR, Some(30.0), Some(160.0));
            let punch = band_rms(s, play::SR, Some(160.0), Some(600.0));
            let mid = band_rms(s, play::SR, Some(600.0), Some(2500.0));
            let bite = band_rms(s, play::SR, Some(2500.0), Some(8000.0));
            let air = band_rms(s, play::SR, Some(8000.0), Some(16000.0));
            eprintln!(
                "{name:11} crest={crest_db:5.1}dB rms={rms:.3} | sub={sub:.3} punch={punch:.3} mid={mid:.3} bite={bite:.3} air={air:.3}"
            );
            // Real small-arms impulses have high transient crest factors (>11 dB) rather than brickwalled noise.
            assert!(
                (11.0..=26.0).contains(&crest_db),
                "{name} crest factor out of realistic transient range: {crest_db:.1} dB"
            );
        }
        // Pistol vs SMG must be acoustically distinct (pistol snappier high-end crack, SMG tighter bolt chug).
        let pistol_bite = band_rms(bank.samples(bank.report(GunClass::Pistol, 0)), play::SR, Some(2500.0), Some(8000.0));
        let smg_bite = band_rms(bank.samples(bank.report(GunClass::Smg, 0)), play::SR, Some(2500.0), Some(8000.0));
        assert!(
            pistol_bite > smg_bite * 1.18,
            "Pistol should carry snappier HF crack than deeper bolt-heavy SMG ({pistol_bite:.4} vs {smg_bite:.4})"
        );
        // Suppressed shots must tame harsh 2.5-8 kHz bite relative to unsuppressed rifle cracks.
        let rifle_bite = band_rms(bank.samples(bank.report(GunClass::Rifle, 0)), play::SR, Some(2500.0), Some(8000.0));
        let supp_bite = band_rms(bank.samples(bank.suppressed_report(GunClass::Pistol, 0)), play::SR, Some(2500.0), Some(8000.0));
        assert!(
            supp_bite < rifle_bite * 0.92,
            "Suppressed pistol HF bite ({supp_bite:.4}) should be calmer than unsuppressed rifle ({rifle_bite:.4})"
        );
        // Sub-bass authority hierarchy: Shotgun > Rifle > Pistol.
        let sub_pistol = band_rms(bank.samples(bank.report(GunClass::Pistol, 0)), play::SR, Some(30.0), Some(160.0));
        let sub_rifle = band_rms(bank.samples(bank.report(GunClass::Rifle, 0)), play::SR, Some(30.0), Some(160.0));
        let sub_shotgun = band_rms(bank.samples(bank.report(GunClass::Shotgun, 0)), play::SR, Some(30.0), Some(160.0));
        assert!(
            sub_shotgun > sub_rifle && sub_rifle > sub_pistol * 1.2,
            "Sub-bass hierarchy expected Shotgun ({sub_shotgun:.4}) > Rifle ({sub_rifle:.4}) > Pistol ({sub_pistol:.4})"
        );
        // Class-specific bolt/action handling clips must be distinct and bounded.
        let pump = bank.handled_for(Handling::Bolt, Some(GunClass::Shotgun));
        let turn = bank.handled_for(Handling::Bolt, Some(GunClass::Bolt));
        let slide = bank.handled_for(Handling::Bolt, Some(GunClass::Pistol));
        let rifle_bolt = bank.handled_for(Handling::Bolt, Some(GunClass::Rifle));
        assert_ne!(pump, rifle_bolt);
        assert_ne!(turn, rifle_bolt);
        let cyl = bank.handled_for(Handling::Bolt, Some(GunClass::Revolver));
        assert_ne!(slide, rifle_bolt);
        assert_ne!(cyl, rifle_bolt);
        assert_ne!(bank.struck(BreakKind::Glass, 0), bank.struck(BreakKind::Glass, 1));
        for id in [pump, turn, slide, cyl, bank.handled_for(Handling::RoundIn, Some(GunClass::Shotgun))] {
            let s = bank.samples(id);
            assert!(!s.is_empty() && s.iter().all(|x| x.is_finite() && x.abs() <= 1.001));
        }
        // Two-phase heel-to-toe footsteps carry clear secondary roll energy past 36 ms.
        let step = bank.samples(bank.footstep(StepSurface::Hard, 0));
        let toe_lo = (play::SR * 0.036) as usize;
        let toe_hi = (play::SR * 0.085) as usize;
        let toe_rms = band_rms(&step[toe_lo..toe_hi.min(step.len())], play::SR, None, None);
        assert!(toe_rms > 0.04, "heel-to-toe footstep must carry clear secondary roll energy ({toe_rms:.4})");
        // Squad callout voice pools have distinct variants.
        let c0 = bank.callout(CalloutKind::Spotted, 0);
        let c1 = bank.callout(CalloutKind::Spotted, 1);
        assert_ne!(c0, c1, "callout pools must alternate distinct voice variants");
    }
}
