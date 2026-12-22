//! Composable StyleLens, HybridMode, and ProductionLens desk automation.
//!
//! A subgenre, dialect, or recording era is a small declarative shift of taste
//! (`StyleLens`) applied to any parent `GenreSpec`, never a copied monolith or a
//! branch in the composer. Cross-genre hybridization (`GenreSpec::hybrid`) mixes
//! orthogonal axes from any two traditions.

use super::Plan;
use super::genre::{
    Counterpoint, Feel, FillStyle, GenreSpec, Idiom, Modulation, Palette, ProductionLens, Pulse,
    SectionSpec, Shape,
};
use crate::pattern::score::{Desk, Role};
use crate::pattern::time::Q;
use seed::Rng;

/// A compact, composable shift of taste applicable to any `GenreSpec`.
#[derive(Clone, Copy, Debug)]
pub struct StyleLens {
    pub name: &'static str,
    pub voices: Option<&'static super::genre::VoiceSpec>,
    pub fill: Option<f32>,
    pub tempo: Option<(f32, f32)>,
    pub tempo_scale: f32,
    pub pocket: Option<&'static super::genre::Pocket>,
    pub hook: Option<super::genre::Figure>,
    pub stabs: Option<[u16; 2]>,
    pub lead_range: Option<(u8, u8)>,
    pub echo_db: Option<f32>,
    pub room_secs: Option<f32>,
    pub archetypes: Option<&'static [&'static [SectionSpec]]>,
    pub scales: Option<&'static [super::Scale]>,
    pub progressions: Option<&'static [&'static [i32]]>,
    pub shapes: Option<&'static [Shape]>,
    pub rhythm_bars: Option<&'static [u8]>,
    pub borrow: Option<f32>,
    pub modulation: Option<Modulation>,
    pub feel: Option<Feel>,
    pub grid: Option<u8>,
    pub grooves: Option<&'static [&'static [Pulse]]>,
    pub swing: Option<(f32, f32)>,
    pub riff_cycles: Option<&'static [u8]>,
    pub fills: Option<&'static [FillStyle]>,
    pub roll: Option<f32>,
    pub idioms: Option<&'static [Idiom]>,
    pub counterpoint: Option<Counterpoint>,
    pub voice_cycles: Option<&'static [u8]>,
    pub palette: Option<Palette>,
    pub production: Option<&'static [ProductionLens]>,
    pub decay_scale: f32,
    pub drive_delta: f32,
    /// Reachable by name only, never drawn by a song's number.
    pub by_name: bool,
}

impl StyleLens {
    pub const IDENTITY: Self = Self {
        name: "default",
        voices: None,
        fill: None,
        tempo: None,
        tempo_scale: 1.0,
        pocket: None,
        hook: None,
        stabs: None,
        lead_range: None,
        echo_db: None,
        room_secs: None,
        archetypes: None,
        scales: None,
        progressions: None,
        shapes: None,
        rhythm_bars: None,
        borrow: None,
        modulation: None,
        feel: None,
        grid: None,
        grooves: None,
        swing: None,
        riff_cycles: None,
        fills: None,
        roll: None,
        idioms: None,
        counterpoint: None,
        voice_cycles: None,
        palette: None,
        production: None,
        decay_scale: 1.0,
        drive_delta: 0.0,
        by_name: false,
    };
}

/// How two parent traditions combine in [`GenreSpec::hybrid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HybridMode {
    #[default]
    None,
    /// Primary form & rhythm; secondary harmony, scales & melodic idioms.
    HarmonyAndVoices,
    /// Primary harmony, voices & band; secondary form, grooves & polymeter.
    RhythmAndForm,
    /// Primary composition; secondary band palette & production space.
    BandAndSpace,
    /// Seed-drawn orthogonal crossover across all four musical axes.
    Wild,
}

impl HybridMode {
    pub const ALL: &'static [Self] = &[
        Self::None,
        Self::HarmonyAndVoices,
        Self::RhythmAndForm,
        Self::BandAndSpace,
        Self::Wild,
    ];
    pub const NAMES: &'static [&'static str] = &[
        "none",
        "harmony+voices",
        "rhythm+form",
        "band+space",
        "wild",
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::HarmonyAndVoices => "harmony+voices",
            Self::RhythmAndForm => "rhythm+form",
            Self::BandAndSpace => "band+space",
            Self::Wild => "wild",
        }
    }
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|m| m.name() == name)
    }
}

impl GenreSpec {
    /// Applies a declarative [`StyleLens`] to this genre without mutating the parent.
    pub fn apply(&self, lens: &StyleLens) -> GenreSpec {
        let mut out = *self;
        if let Some(voices) = lens.voices {
            out.voices = *voices;
        }
        if let Some(fill) = lens.fill {
            out.rhythm.fill = fill;
        }
        if let Some(t) = lens.tempo {
            out.form.tempo = t;
        } else if (lens.tempo_scale - 1.0).abs() > 1e-4 {
            let lo = (out.form.tempo.0 * lens.tempo_scale).clamp(45.0, 260.0);
            let hi = (out.form.tempo.1 * lens.tempo_scale).clamp(lo, 280.0);
            out.form.tempo = (lo, hi);
        }
        if let Some(a) = lens.archetypes {
            out.form.archetypes = a;
            if let Some(first) = a.first() {
                out.form.sections = first;
            }
        }
        if let Some(s) = lens.scales {
            out.harmony.scales = s;
        }
        if let Some(p) = lens.progressions {
            out.harmony.progressions = p;
        }
        if let Some(sh) = lens.shapes {
            out.harmony.shapes = sh;
        }
        if let Some(rb) = lens.rhythm_bars {
            out.harmony.rhythm_bars = rb;
        }
        if let Some(b) = lens.borrow {
            out.harmony.borrow = b.clamp(0.0, 1.0);
        }
        if let Some(m) = lens.modulation {
            out.harmony.modulation = m;
        }
        if let Some(f) = lens.feel {
            out.rhythm.feel = f;
        }
        if let Some(g) = lens.grid {
            out.rhythm.grid = g;
        }
        if let Some(gr) = lens.grooves {
            out.rhythm.grooves = gr;
            if let Some(first) = gr.first() {
                out.rhythm.groove = first;
            }
        }
        if let Some(sw) = lens.swing {
            out.rhythm.swing = sw;
        }
        if let Some(rc) = lens.riff_cycles {
            out.rhythm.riff_cycles = rc;
        }
        if let Some(fl) = lens.fills {
            out.rhythm.fills = fl;
        }
        if let Some(r) = lens.roll {
            out.rhythm.roll = r.clamp(0.0, 1.0);
        }
        if let Some(id) = lens.idioms {
            out.voices.idioms = id;
        }
        if let Some(cp) = lens.counterpoint {
            out.voices.counterpoint = cp;
        }
        if let Some(vc) = lens.voice_cycles {
            out.voices.riff_cycles = vc;
        }
        if let Some(pocket) = lens.pocket {
            out.band.pockets = std::slice::from_ref(pocket);
        }
        if let Some(hook) = lens.hook {
            out.voices.lead.figure = hook;
        }
        if let Some(masks) = lens.stabs {
            out.voices.chords.figure = super::genre::Figure::Stabs;
            out.voices.chords.masks = masks;
            out.voices.chords.short = 0.0;
            out.voices.chords.density = 1.0;
        }
        if let Some(range) = lens.lead_range {
            out.voices.lead.range = range;
        }
        if let Some(echo) = lens.echo_db {
            out.band.lead_echo_db = Some(echo);
        }
        if let Some(room) = lens.room_secs {
            out.band.room_secs = Some(room);
        }
        if let Some(pal) = lens.palette {
            out.band.palette = pal;
        }
        if let Some(prod) = lens.production {
            out.band.production = prod;
        }
        if (lens.decay_scale - 1.0).abs() > 1e-4 {
            out.band.decay = (out.band.decay * lens.decay_scale).clamp(0.35, 7.5);
            if out.band.decay_range.1 > out.band.decay_range.0 {
                out.band.decay_range = (
                    (out.band.decay_range.0 * lens.decay_scale).clamp(0.35, 7.0),
                    (out.band.decay_range.1 * lens.decay_scale).clamp(0.45, 7.5),
                );
            }
        }
        if lens.drive_delta.abs() > 1e-4 {
            out.band.drive = (out.band.drive + lens.drive_delta).clamp(0.0, 0.92);
            if out.band.drive_range.1 > out.band.drive_range.0 {
                out.band.drive_range = (
                    (out.band.drive_range.0 + lens.drive_delta).clamp(0.0, 0.85),
                    (out.band.drive_range.1 + lens.drive_delta).clamp(0.05, 0.92),
                );
            }
        }
        out
    }

    /// Combines two traditions orthogonally according to `mode`.
    pub fn hybrid(
        primary: &GenreSpec,
        secondary: &GenreSpec,
        mode: HybridMode,
        seed: u64,
    ) -> GenreSpec {
        match mode {
            HybridMode::None => *primary,
            HybridMode::HarmonyAndVoices => GenreSpec {
                harmony: secondary.harmony,
                voices: secondary.voices,
                ..*primary
            },
            HybridMode::RhythmAndForm => GenreSpec {
                form: secondary.form,
                rhythm: secondary.rhythm,
                ..*primary
            },
            HybridMode::BandAndSpace => GenreSpec {
                band: secondary.band,
                ..*primary
            },
            HybridMode::Wild => {
                let mut rng = Rng::stream(seed, seed::from_text("hybrid"), 0);
                let mut out = *primary;
                let mut took = 0u8;
                if rng.chance(0.45) {
                    out.harmony = secondary.harmony;
                    took += 1;
                }
                if rng.chance(0.50) {
                    out.rhythm = secondary.rhythm;
                    took += 1;
                }
                if rng.chance(0.50) {
                    out.voices = secondary.voices;
                    took += 1;
                }
                if rng.chance(0.45) || took == 0 {
                    out.band = secondary.band;
                }
                out
            }
        }
    }
}

impl ProductionLens {
    /// Shapes static room/echo/master tone character of `desk` for this recording aesthetic.
    pub fn apply_space(self, desk: &mut Desk, seed: u64) {
        let mut rng = Rng::stream(seed, seed::from_text("prod"), self as u64);
        match self {
            Self::ModernClean => {
                desk.space.damp = rng.range(0.28, 0.48);
                desk.space.size = rng.range(0.85, 1.15);
                desk.space.predelay = rng.range(0.012, 0.028);
                desk.space.feedback = rng.range(0.22, 0.36);
                desk.master.shelf_db = rng.range(-0.6, 0.4);
            }
            Self::WarmTape => {
                desk.space.decay = (desk.space.decay * rng.range(0.95, 1.25)).clamp(0.6, 6.0);
                desk.space.damp = rng.range(0.55, 0.78);
                desk.space.size = rng.range(0.9, 1.25);
                desk.space.feedback = rng.range(0.32, 0.48);
                desk.master.drive = (desk.master.drive + rng.range(0.06, 0.14)).clamp(0.05, 0.85);
                desk.master.shelf_db = rng.range(-0.4, 0.6);
            }
            Self::RawRoom => {
                desk.space.decay = (desk.space.decay * rng.range(0.75, 1.15)).clamp(0.5, 3.8);
                desk.space.damp = rng.range(0.22, 0.44);
                desk.space.size = rng.range(0.55, 0.90);
                desk.space.predelay = rng.range(0.005, 0.014);
                desk.master.drive = (desk.master.drive + rng.range(0.08, 0.20)).clamp(0.10, 0.88);
                desk.master.shelf_db = rng.range(-1.4, -0.3);
            }
            Self::Cathedral => {
                desk.space.decay = (desk.space.decay * rng.range(1.45, 2.1)).clamp(2.4, 7.5);
                desk.space.size = rng.range(1.45, 1.95);
                desk.space.damp = rng.range(0.32, 0.52);
                desk.space.predelay = rng.range(0.030, 0.055);
                desk.space.feedback = rng.range(0.38, 0.56);
                desk.master.drive = (desk.master.drive * 0.65).clamp(0.0, 0.55);
            }
            Self::LoFiSampler => {
                desk.space.decay = (desk.space.decay * rng.range(0.75, 1.1)).clamp(0.5, 3.5);
                desk.space.damp = rng.range(0.68, 0.88);
                desk.space.size = rng.range(0.65, 1.0);
                desk.space.feedback = rng.range(0.38, 0.56);
                desk.master.drive = (desk.master.drive + rng.range(0.10, 0.20)).clamp(0.10, 0.88);
                desk.master.shelf_db = rng.range(-1.5, -0.2);
            }
            Self::ClubSlam => {
                desk.space.decay = (desk.space.decay * rng.range(0.65, 0.95)).clamp(0.45, 2.8);
                desk.space.damp = rng.range(0.45, 0.66);
                desk.space.predelay = rng.range(0.018, 0.036);
                desk.master.drive = (desk.master.drive + rng.range(0.08, 0.18)).clamp(0.15, 0.88);
                desk.master.shelf_db = rng.range(-0.6, 0.3);
            }
            Self::IntimateDry => {
                desk.space.decay = (desk.space.decay * rng.range(0.45, 0.72)).clamp(0.35, 1.6);
                desk.space.size = rng.range(0.35, 0.65);
                desk.space.damp = rng.range(0.45, 0.68);
                desk.space.predelay = rng.range(0.004, 0.012);
                desk.space.feedback = rng.range(0.15, 0.28);
            }
        }
    }

    /// Writes section-responsive room bloom, echo throw, and dynamic level curves
    /// onto `desk` whenever those curves are empty, giving every piece breathing space
    /// across Quiet, Lift, Pass 1, and Final Hard climax.
    pub fn automate_desk(self, desk: &mut Desk, plan: &Plan) {
        let edge = Q::sixteenths(2);
        let base_decay = desk.space.decay.max(0.35);
        let (quiet_room, hard_room, echo_lift) = match self {
            Self::Cathedral => (2.5, -0.5, -6.0),
            Self::WarmTape | Self::LoFiSampler => (1.5, -1.5, -7.0),
            Self::ClubSlam => (0.5, -3.5, -9.0),
            Self::IntimateDry => (-1.5, -4.5, -12.0),
            Self::RawRoom => (0.5, -1.0, -10.0),
            Self::ModernClean => (1.2, -2.0, -8.5),
        };
        let fill_room = desk.room_return.points().is_empty();
        let fill_decay = desk.room_decay.points().is_empty();
        let fill_echo = desk.echo_return.points().is_empty();
        let fill_level = desk.level.points().is_empty();
        let mut hard_seen = 0usize;
        let hard_total = plan
            .sections
            .iter()
            .filter(|s| s.role == Role::Hard)
            .count();

        for (i, s) in plan.sections.iter().enumerate() {
            let throwing = s.throw();
            let to_throw = s.role == Role::Lift
                && plan
                    .sections
                    .get(i + 1)
                    .is_some_and(super::PlannedSection::throw);
            let t0 = s.span.from();
            let t1 = s.span.to();
            let is_hard = s.role == Role::Hard;
            if is_hard {
                hard_seen += 1;
            }
            let climax = is_hard && hard_total > 1 && hard_seen == hard_total;
            let (rm_db, dec_mul, ec_db, lvl_db) = match s.role {
                Role::Open => (quiet_room, 1.15, echo_lift - 2.0, -2.0),
                Role::Quiet => (quiet_room + 1.2, 1.32, echo_lift + 1.5, -2.4),
                Role::Gap if throwing => (-24.0, 0.35, 0.0, -11.0),
                Role::Lift if to_throw => (quiet_room, 1.10, echo_lift, -12.0),
                Role::Gap => (quiet_room + 2.0, 1.40, echo_lift + 3.0, -3.5),
                Role::Lift => (quiet_room * 0.5, 1.10, echo_lift + 2.0, -1.0),
                Role::Hard if climax => (hard_room + 0.8, 1.05, echo_lift - 2.5, 0.8),
                Role::Hard => (hard_room, 0.88, echo_lift - 4.0, 0.0),
                Role::Close => (quiet_room + 1.5, 1.35, echo_lift + 1.0, -2.2),
            };
            if throwing {
                let tick = Q::ratio::<1, 2048>();
                let cut = t0.plus(Q::sixteenths(1)).unwrap_or(t1);
                let last = t1.minus(tick).unwrap_or(t1);
                for (ride, write, open, shut) in [
                    (&mut desk.room_return, fill_room, 0.0, -96.0),
                    (&mut desk.room_decay, fill_decay, base_decay, 0.1),
                ] {
                    if write {
                        let _ = ride.to(cut, open);
                        let _ = ride.to(cut.plus(tick).unwrap_or(t1), shut);
                        let _ = ride.to(last, shut);
                    }
                }
                if fill_echo {
                    let _ = desk.echo_return.reach(t0, 0.0, edge);
                    let _ = desk
                        .echo_return
                        .to(t0.plus(Q::sixteenths(5)).unwrap_or(t1), 0.0);
                    let _ = desk
                        .echo_return
                        .to(t0.plus(Q::sixteenths(6)).unwrap_or(t1), -96.0);
                    let _ = desk.echo_return.to(last, -96.0);
                }
            }
            if fill_room && !throwing {
                let _ = desk.room_return.reach(t0, rm_db, edge);
            }
            if fill_decay && !throwing {
                let _ = desk
                    .room_decay
                    .reach(t0, (base_decay * dec_mul).clamp(0.3, 8.0), edge);
            }
            if fill_echo && !throwing {
                let _ = desk.echo_return.reach(t0, ec_db, edge);
            }
            if fill_level {
                let _ = desk.level.reach(t0, lvl_db, edge);
                if throwing {
                    // Let one dotted eighth through, then shut even the returns.
                    let _ = desk
                        .level
                        .reach(t0.plus(Q::ratio::<1, 3>()).unwrap_or(t1), -6.0, edge);
                    let _ =
                        desk.level
                            .reach(t0.plus(Q::ratio::<1, 2>()).unwrap_or(t1), -96.0, edge);
                    let _ =
                        desk.level
                            .reach(t1.minus(Q::ratio::<1, 128>()).unwrap_or(t1), -96.0, edge);
                } else if s.role == Role::Lift && !to_throw {
                    let _ = desk.level.reach(t1, 0.0, edge);
                }
            }
        }
    }
}
