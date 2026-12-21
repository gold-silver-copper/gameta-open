//! Choreographed 5-scene timeline, HUD typography, and interactive Explore mode for RUSHNYK.
//!
//! 96 bars at 120 BPM (192.0 s / 3:12):
//! 1. `0:00–0:36` (bars 0..18)  — HOMESPUN LINEN (`POLOTNO`)
//! 2. `0:36–1:16` (bars 18..38) — WALLPAPER SYMMETRIES (`VYSHYVANKA`)
//! 3. `1:16–1:56` (bars 38..58) — DEREVO ZHYTTIA (Tree of Life)
//! 4. `1:56–2:36` (bars 58..78) — KYLYM LOOM (`KYLYM`)
//! 5. `2:36–3:12` (bars 78..96) — THE RITUAL CLOTH (`OBEREH`)

use crate::rushnyk::gfx::{FrameDesc, LogoU, MotesU, RushnykU};
use crate::rushnyk::music::{self, BAR_SECONDS, BARS, S1_BAR, S2_BAR, S3_BAR, S4_BAR, S5_BAR};
use crate::rushnyk::weave::{Motif, Palette, PaletteColors};
use engine::clock::Clock;
use engine::gfx::{PostU, Stage, View};
use engine::hud::{Hud, Line};
use engine::music::Levels;
use engine::world::{Camera, Geodetic, Space, lerp, lerp32, smooth, smooth32};
use glam::DVec3;

/// Uzhhorod, Transcarpathia (Carpathian Rus') — local coordinate origin for the camera stage.
const CARPATHIA: Geodetic = Geodetic::new(48.62, 22.30, 500.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SceneKind {
    HomespunLinen,
    WallpaperSymmetries,
    DerevoZhyttia,
    KylymLoom,
    RitualCloth,
}

pub struct SceneDef {
    pub bar: f64,
    pub bars: f64,
    pub kind: SceneKind,
    pub act: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

pub const SCENES: [SceneDef; 5] = [
    SceneDef {
        bar: S1_BAR,
        bars: S2_BAR - S1_BAR,
        kind: SceneKind::HomespunLinen,
        act: "I / POLOTNO",
        title: "HOMESPUN LINEN",
        subtitle: "KRYVULKA RIVER MEANDER IN CROSS-STITCH",
    },
    SceneDef {
        bar: S2_BAR,
        bars: S3_BAR - S2_BAR,
        kind: SceneKind::WallpaperSymmetries,
        act: "II / VYSHYVANKA",
        title: "WALLPAPER SYMMETRIES",
        subtitle: "TRANSCARPATHIAN, LEMKO & HUTSUL LATTICES",
    },
    SceneDef {
        bar: S3_BAR,
        bars: S4_BAR - S3_BAR,
        kind: SceneKind::DerevoZhyttia,
        act: "III / DEREVO ZHYTTIA",
        title: "TREE OF LIFE",
        subtitle: "VAZON, MIRRORED SONGBIRDS & SOLAR CROWN",
    },
    SceneDef {
        bar: S4_BAR,
        bars: S5_BAR - S4_BAR,
        kind: SceneKind::KylymLoom,
        act: "IV / KYLYM LOOM",
        title: "CARPATHIAN TAPESTRY",
        subtitle: "STEPPED NATURAL-DYE FLAT WEAVE",
    },
    SceneDef {
        bar: S5_BAR,
        bars: BARS - S5_BAR,
        kind: SceneKind::RitualCloth,
        act: "V / OBEREH",
        title: "THE RITUAL CLOTH",
        subtitle: "CARPATHIAN TWILIGHT PANORAMA",
    },
];

/// Total demo length in seconds (192.0 s).
pub fn length() -> f64 {
    BARS * BAR_SECONDS
}

/// Start time in seconds of each of the 5 scenes.
pub fn scene_starts() -> Vec<f64> {
    SCENES.iter().map(|s| s.bar * BAR_SECONDS).collect()
}

fn scene_at(bar: f64) -> (&'static SceneDef, f64) {
    let clamped = bar.clamp(0.0, BARS - 1e-6);
    for s in &SCENES {
        if clamped >= s.bar && clamped < s.bar + s.bars {
            return (s, (clamped - s.bar) / s.bars);
        }
    }
    (&SCENES[4], 1.0)
}

/// Condenses gameta's 12 spectral bands into `(bass, mid, high)` in `0..1`.
fn spectral_bands(levels: &Levels) -> (f32, f32, f32) {
    let avg = |range: std::ops::Range<usize>| -> f32 {
        let slice = levels.get(range).unwrap_or(&[]);
        if slice.is_empty() {
            return 0.0;
        }
        let sum: f32 = slice.iter().copied().sum();
        (sum / slice.len() as f32).clamp(0.0, 1.5)
    };
    (avg(0..3), avg(3..8), avg(8..12))
}

fn mix_rgb(a: [f32; 3], b: [f32; 3], u: f32) -> [f32; 3] {
    [
        lerp32(a[0], b[0], u),
        lerp32(a[1], b[1], u),
        lerp32(a[2], b[2], u),
    ]
}

fn mix_palette(a: PaletteColors, b: PaletteColors, u: f32) -> PaletteColors {
    PaletteColors {
        primary: mix_rgb(a.primary, b.primary, u),
        secondary: mix_rgb(a.secondary, b.secondary, u),
        ochre: mix_rgb(a.ochre, b.ochre, u),
        pine: mix_rgb(a.pine, b.pine, u),
        ivory: mix_rgb(a.ivory, b.ivory, u),
        linen: mix_rgb(a.linen, b.linen, u),
    }
}

fn apply_palette(
    u: &mut RushnykU,
    p: PaletteColors,
    metallic_glint: f32,
    gold_boost: f32,
    exposure: f32,
) {
    u.pal_a = [p.primary[0], p.primary[1], p.primary[2], metallic_glint];
    u.pal_b = [p.secondary[0], p.secondary[1], p.secondary[2], 1.0];
    u.pal_c = [p.ochre[0], p.ochre[1], p.ochre[2], gold_boost];
    u.pal_d = [p.pine[0], p.pine[1], p.pine[2], 1.0];
    u.pal_e = [p.ivory[0], p.ivory[1], p.ivory[2], 0.0];
    u.linen = [p.linen[0], p.linen[1], p.linen[2], exposure];
}

fn make_camera(eye: DVec3, target: DVec3, up: DVec3, fov: f64) -> Camera {
    Camera::look(Space::Local(CARPATHIA), eye, target, up, fov, 0.05, None)
}

fn warm_gold(f: f32) -> [f32; 3] {
    let t = f.clamp(0.0, 1.0);
    [
        lerp32(0.85, 1.0, t),
        lerp32(0.18, 0.78, t),
        lerp32(0.16, 0.24, t),
    ]
}

/// Builds a choreographed frame for demo playback at `clock`.
pub fn frame(clock: Clock, size: [u32; 2], levels: &Levels) -> FrameDesc {
    let t = clock.t as f32;
    let bar = clock.bar;
    let (sc, u) = scene_at(bar);
    let scene_start_s = sc.bar * BAR_SECONDS;
    let scene_t = (clock.t - scene_start_s).max(0.0) as f32;

    let (bass, mid, high) = spectral_bands(levels);
    let p = music::pulse(clock.t);
    let beat_pulse = (clock.pulse * 0.55 + p.drum * 0.65).clamp(0.0, 1.25);

    let mut cloth = RushnykU {
        audio: [bass, mid, high, beat_pulse],
        ..RushnykU::default()
    };

    let motes: Option<MotesU>;
    let mut logo: Option<LogoU> = None;
    let sun_local;
    let mut glyphs = Vec::new();

    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);

    let camera = match sc.kind {
        // -------------------------------------------------------- Scene 1: Homespun Linen
        SceneKind::HomespunLinen => {
            // Smooth zoom from macro individual 6-strand linen fibers out across the Kryvulka meander!
            let zoom_out = smooth(0.18, 0.92, u);
            let z = lerp(0.54, 1.48, zoom_out);
            let glide_x = lerp(-0.22, 0.62, u) + (clock.t * 0.14).sin() * 0.04;
            let tilt_y = lerp(-0.26, -0.14, zoom_out);
            let eye = DVec3::new(glide_x, tilt_y, z);
            let target = DVec3::new(glide_x + 0.06, 0.02, 0.0);

            // Live beat-coupled stitching along the Kryvulka river wave (starts visible by t=1.5s!)
            let stitch_base = lerp(0.14, 1.18, smooth(0.0, 0.88, u)) as f32;
            let stitch_prog = stitch_base + beat_pulse * 0.025;

            cloth.scene = [0.0, scene_t, 0.0, 0.0];
            cloth.stitch = [stitch_prog, 44.0, 0.028, 0.65];
            cloth.env = [scene_t * 0.032, 0.0, 0.032, 0.0];
            apply_palette(&mut cloth, Palette::Transcarpathian.colors(), 1.15, 0.55, 0.88);

            sun_local = DVec3::new(-0.66, 0.42, 0.62).normalize();

            // 3D embroidered RUSHNYK title rising over bars 1.0..6.5 (t=2s..13s)
            let logo_in = smooth32(1.4, 4.2, scene_t);
            let logo_out = 1.0 - smooth32(9.2, 12.6, scene_t);
            let logo_amt = logo_in * logo_out;
            if logo_amt > 0.002 {
                logo = Some(LogoU {
                    a: [logo_amt, beat_pulse * 0.7, (scene_t - 5.5) * 0.035, 1.18],
                    b: [3.2, 0.35 + 0.3 * mid, 0.0, 0.0],
                });
            }

            motes = Some(MotesU {
                style: [0.38, 12.0, 0.55, beat_pulse],
                colour: [1.15, 0.78, 0.36, 2.0],
            });

            make_camera(eye, target, DVec3::Y, 44.0)
        }

        // -------------------------------------------------------- Scene 2: Wallpaper Symmetries
        SceneKind::WallpaperSymmetries => {
            // Phrase-locked morphs:
            // u in 0.00..0.33 -> p2mm (Transcarpathian Romb)
            // u in 0.33..0.67 -> cmm  (Lemko Oak-Leaf Medallion)
            // u in 0.67..1.00 -> p4m  (Hutsul Rozha Solar Star)
            let morph_ab = smooth32(0.30, 0.42, u as f32);
            let morph_bc = smooth32(0.64, 0.76, u as f32);

            // Dramatic zoom-in macro opening -> panoramic rhythmic pull-back across the tiled tapestry!
            let pull_out = smooth(0.0, 0.28, u);
            let pulse_zoom = -0.05 * f64::from(bass);
            let z = lerp(0.58, 2.48, pull_out) + 0.25 * (u * std::f64::consts::TAU).sin() + pulse_zoom;
            let orbit_x = (scene_t as f64 * 0.22).sin() * 0.45 * pull_out;
            let orbit_y = -0.32 * pull_out + (scene_t as f64 * 0.17).cos() * 0.22;
            let eye = DVec3::new(orbit_x, orbit_y, z);
            let target = DVec3::new(orbit_x * 0.35, orbit_y * 0.25, 0.0);

            let pal_ab = mix_palette(
                Palette::Transcarpathian.colors(),
                Palette::Lemko.colors(),
                morph_ab,
            );
            let pal = mix_palette(pal_ab, Palette::Hutsul.colors(), morph_bc);

            cloth.scene = [1.0, scene_t, morph_ab, morph_bc];
            cloth.stitch = [1.30, 48.0, 0.042, 0.95];
            cloth.env = [scene_t * 0.045, scene_t * 0.022, 0.04, 0.0];
            apply_palette(&mut cloth, pal, 1.25, 0.70, 0.86);

            sun_local = DVec3::new(
                -0.52 + 0.22 * (scene_t as f64 * 0.25).sin(),
                0.48,
                0.68,
            )
            .normalize();

            motes = Some(MotesU {
                style: [0.34, 10.0, 0.65, beat_pulse],
                colour: [1.10, 0.72, 0.32, 2.8],
            });

            make_camera(eye, target, DVec3::Y, 45.0)
        }

        // -------------------------------------------------------- Scene 3: Derevo Zhyttia
        SceneKind::DerevoZhyttia => {
            // Ceremonial three-tier ascent:
            // Tier 1 (vazon roots, y = -1.2) -> Tier 2 (trunk & mirrored songbirds, y = 0.05) -> Tier 3 (full rushnyk + solar crown!)
            let rise_1 = smooth(0.0, 0.48, u);
            let rise_2 = smooth(0.45, 0.92, u);

            let ty = lerp(-1.12, 0.06, rise_1) + lerp(0.0, 0.08, rise_2);
            let dist = lerp(2.45, 2.95, rise_1) + lerp(0.0, 1.45, rise_2);
            let sway_x = lerp(-0.52, 0.46, rise_1) + lerp(0.0, -0.68, rise_2);
            let eye = DVec3::new(sway_x, ty - 0.14, dist);
            let target = DVec3::new(0.0, ty, 0.0);

            // Live bottom-to-top stitching reveal synchronized to the 3 musical tiers!
            let reveal = lerp32(0.18, 1.18, smooth32(0.0, 0.88, u as f32));

            cloth.scene = [2.0, scene_t, 0.0, 0.0];
            cloth.stitch = [reveal, 64.0, 0.135, 1.05];
            cloth.env = [0.0, 0.0, 0.0, 0.0];
            apply_palette(&mut cloth, Palette::Transcarpathian.colors(), 1.35, 0.85, 0.92);

            // Raking warm afternoon sunlight skimming across the billowing Tree of Life
            sun_local = DVec3::new(-0.72, 0.36, 0.58).normalize();

            motes = Some(MotesU {
                style: [0.52, 13.0, 0.48, beat_pulse],
                colour: [1.28, 0.84, 0.34, 3.2],
            });

            make_camera(eye, target, DVec3::Y, 44.0)
        }

        // -------------------------------------------------------- Scene 4: Kylym Loom
        SceneKind::KylymLoom => {
            // Dynamic flight through the 3D stepped geometric Carpathian kylym tapestry tunnel!
            let sway_x = (scene_t as f64 * 0.55).sin() * 0.24;
            let sway_y = (scene_t as f64 * 0.42).cos() * 0.16;
            let roll = (scene_t as f64 * 0.32).sin() * 0.14;
            let eye = DVec3::new(sway_x, sway_y, 0.0);
            let target = DVec3::new(
                (scene_t as f64 * 0.38).sin() * 0.35,
                (scene_t as f64 * 0.31).cos() * 0.24,
                -4.0,
            );
            let up = DVec3::new(roll.sin(), roll.cos(), 0.0);

            // Cycle natural dye palette gently between Hutsul and Boyko richness
            let pal_mix = (0.5 - 0.5 * (u * std::f64::consts::TAU).cos()) as f32;
            let pal = mix_palette(Palette::Hutsul.colors(), Palette::Boyko.colors(), pal_mix * 0.45);

            cloth.scene = [3.0, scene_t, 0.0, 0.0];
            cloth.stitch = [1.4, 32.0, 0.0, 1.0];
            cloth.env = [0.0, 0.0, 1.65, 0.0];
            apply_palette(&mut cloth, pal, 1.45, 0.95, 0.88);

            sun_local = DVec3::new(0.0, 0.4, 0.9).normalize();

            motes = Some(MotesU {
                style: [0.46, 11.0, 1.15, beat_pulse],
                colour: [1.35, 0.82, 0.28, 2.5],
            });

            make_camera(eye, target, up, 58.0)
        }

        // -------------------------------------------------------- Scene 5: The Ritual Cloth
        SceneKind::RitualCloth => {
            // Golden-hour panoramic sweep across the finished ritual rushnyk floating over
            // misty Carpathian indigo twilight mountain ridges!
            let sweep = smooth(0.0, 1.0, u);
            let angle = lerp(0.46, -0.34, sweep);
            let dist = lerp(3.75, 4.95, sweep);
            let eye = DVec3::new(
                angle.sin() * dist,
                lerp(-0.42, 0.34, sweep),
                angle.cos() * dist,
            );
            let target = DVec3::new(lerp(0.12, -0.10, sweep), 0.12, 0.0);

            cloth.scene = [4.0, scene_t, 0.0, 0.0];
            cloth.stitch = [1.30, 64.0, 0.185, 0.88];
            cloth.env = [0.0, 0.0, 0.0, 1.0]; // twilight = 1.0!
            apply_palette(&mut cloth, Palette::Transcarpathian.colors(), 1.65, 1.15, 0.92);

            // Low golden-hour Carpathian sunset light raking across the raised gold & crimson threads!
            sun_local = DVec3::new(-0.78, 0.18, 0.60).normalize();

            motes = Some(MotesU {
                style: [0.64, 14.0, 0.42, beat_pulse],
                colour: [1.45, 0.92, 0.34, 4.0],
            });

            make_camera(eye, target, DVec3::Y, 46.0)
        }
    };

    // -------------------------------------------------------- HUD typography
    {
        let mut hud = Hud::new(&mut glyphs, t, size);
        let hu = hud.unit;
        let warm_ivory = [0.98, 0.92, 0.80, 0.92];
        let gold_txt = [1.0, 0.74, 0.28, 0.92];
        let crimson_dim = [0.95, 0.32, 0.26, 0.86];

        // Top-left act label
        hud.text_at(sc.act, 56.0 * hu, 48.0 * hu, 3.0, gold_txt, scene_start_s as f32, 0.22);

        // Scene title reveal during the first 8.5s of each scene (except during Scene 1 logo crest)
        let title_start = if sc.kind == SceneKind::HomespunLinen { 12.2 } else { 0.8 };
        let title_end = title_start + 7.5;
        let title_alpha = smooth32(title_start, title_start + 1.0, scene_t)
            * (1.0 - smooth32(title_end - 1.4, title_end, scene_t));
        if title_alpha > 0.02 {
            let tc = [warm_ivory[0], warm_ivory[1], warm_ivory[2], warm_ivory[3] * title_alpha];
            let subc = [gold_txt[0], gold_txt[1], gold_txt[2], gold_txt[3] * title_alpha];
            hud.centred(sc.title, hud.h - 142.0 * hu, 5.2, tc, (scene_start_s as f32) + title_start, 0.30);
            hud.centred(sc.subtitle, hud.h - 86.0 * hu, 2.7, subc, (scene_start_s as f32) + title_start + 0.3, 0.18);
        }

        // Scene-specific live mathematical / folk-art annotations (top-right)
        match sc.kind {
            SceneKind::WallpaperSymmetries => {
                let (grp, motif_lbl) = if u < 0.35 {
                    ("WALLPAPER GROUP P2MM", "TRANSCARPATHIAN ROMB LATTICE")
                } else if u < 0.69 {
                    ("WALLPAPER GROUP CMM", "LEMKO OAK-LEAF MEDALLION")
                } else {
                    ("WALLPAPER GROUP P4M", "HUTSUL ROZHA 8-FOLD STAR")
                };
                hud.right(grp, 48.0 * hu, 3.0, gold_txt, scene_start_s as f32);
                hud.right(motif_lbl, 82.0 * hu, 2.4, warm_ivory, scene_start_s as f32);
            }
            SceneKind::DerevoZhyttia => {
                let tier_lbl = if u < 0.32 {
                    "TIER I / VAZON EARTHEN VESSEL"
                } else if u < 0.68 {
                    "TIER II / PTAKHY SONGBIRD AXIS"
                } else {
                    "TIER III / ROZHA SOLAR CROWN"
                };
                hud.right(tier_lbl, 48.0 * hu, 2.8, gold_txt, scene_start_s as f32);
            }
            SceneKind::KylymLoom => {
                hud.right("FLAT-WEAVE NATURAL DYES", 48.0 * hu, 2.8, crimson_dim, scene_start_s as f32);
                hud.spectrum(levels, 0.85, 56.0 * hu, warm_gold);
            }
            SceneKind::RitualCloth => {
                // Authentic folk-art attribution outro over the final 16 seconds!
                let outro_in = smooth32(18.0, 20.5, scene_t);
                let outro_out = 1.0 - smooth32(33.0, 35.5, scene_t);
                let oa = outro_in * outro_out;
                if oa > 0.02 {
                    let c1 = [1.0, 0.88, 0.64, oa * 0.95];
                    let c2 = [0.96, 0.90, 0.80, oa * 0.86];
                    hud.centred("RUSHNYK  /  THREAD & LOOM", hud.h - 170.0 * hu, 4.6, c1, (scene_start_s as f32) + 18.0, 0.35);
                    hud.centred(
                        "DEDICATED TO CARPATHO-RUSYN, LEMKO, BOYKO & HUTSUL WEAVERS",
                        hud.h - 118.0 * hu,
                        2.5,
                        c2,
                        (scene_start_s as f32) + 18.6,
                        0.18,
                    );
                    hud.centred(
                        "100% PROCEDURAL LINEN, CRYSTALLOGRAPHIC SYMMETRY & KOLOMYIKA SCORE",
                        hud.h - 82.0 * hu,
                        2.2,
                        [gold_txt[0], gold_txt[1], gold_txt[2], oa * 0.82],
                        (scene_start_s as f32) + 19.2,
                        0.15,
                    );
                }
            }
            SceneKind::HomespunLinen => {
                let mut line = Line::new();
                let pct = ((cloth.stitch[0].clamp(0.0, 1.0)) * 100.0).round() as i32;
                let s = line.fmt(format_args!("KHRESTYK STITCH {pct:3}%"));
                hud.right(s, 48.0 * hu, 2.8, warm_ivory, 0.0);
            }
        }
    }

    // Crisp fade-in (complete by 0.8s so smoke at 1.5s is vividly lit!) and smooth fade-out at end
    let fade_in = smooth32(0.0, 0.8, t);
    let fade_out = 1.0 - smooth32((length() - 2.6) as f32, length() as f32, t);
    let fade = (fade_in * fade_out).clamp(0.0, 1.0);

    // Subtle warm bloom lift on beat hits
    let flash = if sc.kind == SceneKind::KylymLoom {
        (beat_pulse * 0.05).min(0.08)
    } else {
        0.0
    };

    let sun_globe = Stage::sun_from(Space::Local(CARPATHIA), sun_local);

    FrameDesc {
        stage: Stage {
            clock,
            sun: (sun_globe, 1.0),
            views: vec![View::full(camera)],
        },
        cloth,
        motes,
        logo,
        glyphs,
        post: PostU {
            a: [fade, flash, 0.02 + beat_pulse * 0.03, 0.03],
            b: [t, 0.14, 0.30, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

// ------------------------------------------------------------------ Explore Mode

/// Interactive Explore state: orbit/pan, macro-to-tapestry zoom, motif/palette switching,
/// wind billow toggle, and stitching pause.
pub struct Explore {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub motif: Motif,
    pub palette: Palette,
    pub wind: bool,
    pub paused: bool,
    pub sim_t: f32,
    pub last_t: f32,
}

impl engine::Explore for Explore {
    fn new(t: f32) -> Explore {
        Explore {
            yaw: -0.18,
            pitch: 0.08,
            dist: 2.85,
            pan_x: 0.0,
            pan_y: 0.0,
            motif: Motif::DerevoZhyttia,
            palette: Palette::Transcarpathian,
            wind: true,
            paused: false,
            sim_t: 0.0,
            last_t: t,
        }
    }

    fn key(&mut self, key: &str, _t: f32) {
        if key.eq_ignore_ascii_case("m") {
            self.motif = self.motif.next();
            // Reset comfortable framing distance when jumping to/from Kylym or Derevo Zhyttia
            self.pan_x = 0.0;
            self.pan_y = 0.0;
            self.dist = match self.motif {
                Motif::DerevoZhyttia => 3.4,
                Motif::Kryvulka => 1.15,
                Motif::Kylym => 1.8,
                _ => 1.65,
            };
        } else if key.eq_ignore_ascii_case("p") {
            self.palette = self.palette.next();
        } else if key.eq_ignore_ascii_case("w") {
            self.wind = !self.wind;
        } else if key == " " {
            self.paused = !self.paused;
        }
    }

    fn drag(&mut self, dx: f32, dy: f32, h: f32) {
        let scale = 1.0 / h.max(1.0);
        if matches!(self.motif, Motif::DerevoZhyttia | Motif::Kylym) {
            self.yaw = (self.yaw - dx * scale * 2.6).clamp(-1.15, 1.15);
            self.pitch = (self.pitch + dy * scale * 2.2).clamp(-0.95, 0.95);
        } else {
            // Flat cloth modes: pan smoothly across the weave AND tilt slightly
            let pan_speed = self.dist * 1.45 * scale;
            self.pan_x -= dx * pan_speed;
            self.pan_y += dy * pan_speed;
            self.yaw = (self.yaw - dx * scale * 0.4).clamp(-0.65, 0.65);
            self.pitch = (self.pitch + dy * scale * 0.4).clamp(-0.55, 0.55);
        }
    }

    fn wheel(&mut self, steps: f32) {
        // Exponential zoom: from individual twisted linen fibers (0.24) to full tapestry (5.4)!
        let factor = 0.88_f32.powf(steps);
        self.dist = (self.dist * factor).clamp(0.24, 5.4);
    }
}

/// Renders one interactive Explore-mode frame.
pub fn explore(
    e: &mut Explore,
    clock: Clock,
    song: Clock,
    size: [u32; 2],
    levels: &Levels,
) -> FrameDesc {
    let raw_t = clock.t as f32;
    let dt = (raw_t - e.last_t).clamp(0.0, 0.1);
    e.last_t = raw_t;
    if !e.paused {
        e.sim_t += dt;
    }

    let (bass, mid, high) = spectral_bands(levels);
    let p = music::pulse(song.t);
    let beat_pulse = (song.pulse * 0.55 + p.drum * 0.65).clamp(0.0, 1.25);

    let (mode, morph_ab, morph_bc, cells_per_unit) = match e.motif {
        Motif::Kryvulka => (0.0, 0.0, 0.0, 44.0),
        Motif::RombP2mm => (1.0, 0.0, 0.0, 48.0),
        Motif::OakCmm => (1.0, 1.0, 0.0, 48.0),
        Motif::RozhaP4m => (1.0, 1.0, 1.0, 48.0),
        Motif::DerevoZhyttia => (4.0, 0.0, 0.0, 64.0),
        Motif::Kylym => (3.0, 0.0, 0.0, 32.0),
    };

    let billow_amp = if !e.wind {
        0.0
    } else if e.motif == Motif::DerevoZhyttia {
        0.16
    } else {
        0.04
    };

    // Animated stitching loop for Kryvulka & Tree of Life when unpaused
    let reveal = if e.motif == Motif::Kryvulka {
        let cyc = (e.sim_t * 0.08).fract();
        0.22 + cyc * 1.05
    } else {
        1.25
    };

    let mut cloth = RushnykU {
        scene: [mode, e.sim_t, morph_ab, morph_bc],
        stitch: [reveal, cells_per_unit, billow_amp, 0.95],
        audio: [bass, mid, high, beat_pulse],
        env: [
            e.pan_x,
            e.pan_y,
            0.0,
            if e.motif == Motif::DerevoZhyttia { 0.85 } else { 0.0 },
        ],
        ..RushnykU::default()
    };
    apply_palette(&mut cloth, e.palette.colors(), 1.35, 0.85, 0.90);

    let camera = if e.motif == Motif::Kylym {
        let eye = DVec3::new(f64::from(e.yaw) * 0.5, f64::from(e.pitch) * 0.5, 0.0);
        let target = DVec3::new(f64::from(e.yaw) * 1.4, f64::from(e.pitch) * 1.4, -4.0);
        make_camera(eye, target, DVec3::Y, (58.0 * f64::from(e.dist / 1.8)).clamp(28.0, 78.0))
    } else {
        let cy = f64::from(e.yaw.cos());
        let sy = f64::from(e.yaw.sin());
        let cp = f64::from(e.pitch.cos());
        let sp = f64::from(e.pitch.sin());
        let d = f64::from(e.dist);
        let eye = DVec3::new(d * cp * sy, d * sp, d * cp * cy);
        make_camera(eye, DVec3::ZERO, DVec3::Y, 45.0)
    };

    let sun_local = DVec3::new(-0.68, 0.34, 0.64).normalize();
    let sun_globe = Stage::sun_from(Space::Local(CARPATHIA), sun_local);

    let mut glyphs = Vec::new();
    {
        let mut hud = Hud::new(&mut glyphs, raw_t, size);
        let hu = hud.unit;
        let gold = [1.0, 0.78, 0.30, 0.94];
        let ivory = [0.96, 0.92, 0.84, 0.88];

        hud.text_at("EXPLORE / RUSHNYK", 48.0 * hu, 44.0 * hu, 3.0, gold, 0.0, 0.25);
        hud.right(e.motif.title(), 44.0 * hu, 2.8, gold, 0.0);
        hud.right(e.palette.name(), 78.0 * hu, 2.3, ivory, 0.0);

        let mut status = Line::new();
        let wind_str = if e.wind { "ON" } else { "OFF" };
        let play_str = if e.paused { "PAUSED" } else { "LIVE" };
        let line = status.fmt(format_args!(
            "DRAG PAN/ORBIT  WHEEL ZOOM  [M] MOTIF  [P] PALETTE  [W] WIND:{wind_str}  [SPACE] {play_str}  [R] REPLAY"
        ));
        hud.centred(line, hud.h - 46.0 * hu, 2.0, ivory, 0.0, 0.12);
    }

    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut sim_clock = clock;
    sim_clock.t = f64::from(e.sim_t);

    FrameDesc {
        stage: Stage {
            clock: sim_clock,
            sun: (sun_globe, 1.0),
            views: vec![View::full(camera)],
        },
        cloth,
        motes: Some(MotesU {
            style: [0.42, 12.0, 0.5, beat_pulse],
            colour: [1.30, 0.85, 0.34, 3.2],
        }),
        logo: None,
        glyphs,
        post: PostU {
            a: [1.0, 0.0, 0.02, 0.03],
            b: [e.sim_t, 0.14, 0.30, 0.0],
            c: [1.0 / w, 1.0 / h, 0.0, 0.0],
            d: [0.0; 4],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::music::Score;

    #[test]
    fn scenes_are_monotone_and_tile_the_song() {
        let mut cursor = 0.0;
        for s in SCENES {
            assert_eq!(s.bar, cursor, "{:?} should start at bar {cursor}", s.kind);
            assert!(s.bars > 0.0);
            cursor += s.bars;
        }
        assert_eq!(cursor, BARS);
        assert!((engine::music::length(&music::Music) - length()).abs() < 1e-6);

        let starts = scene_starts();
        assert_eq!(starts.len(), 5);
        for win in starts.windows(2) {
            assert!(win[0] < win[1], "scene starts must be strictly increasing");
        }
    }

    #[test]
    fn every_scene_frame_is_lit_at_smoke_sample_times() {
        let tempo = music::Music.tempo();
        for start in scene_starts() {
            let t = (start + 1.5).min(length());
            let f = frame(tempo.clock(t), [640, 400], &[0.3; engine::music::BANDS]);
            assert!(
                f.post.a[0] >= 0.85,
                "fade at t={t:.1}s must be brightly lit, got {}",
                f.post.a[0]
            );
            assert_eq!(f.stage.views.len(), 1);
            assert!(f.cloth.linen[3] > 0.8, "exposure too low at t={t:.1}s");
        }
    }

    #[test]
    fn explore_controls_cycle_motifs_palettes_and_clamp_zoom() {
        use engine::Explore as _;
        let mut e = Explore::new(0.0);
        let initial_motif = e.motif;
        for _ in 0..6 {
            e.key("m", 0.0);
        }
        assert_eq!(e.motif, initial_motif, "6 motif presses return to start");

        let initial_pal = e.palette;
        for _ in 0..4 {
            e.key("p", 0.0);
        }
        assert_eq!(e.palette, initial_pal, "4 palette presses return to start");

        assert!(e.wind);
        e.key("w", 0.0);
        assert!(!e.wind);

        assert!(!e.paused);
        e.key(" ", 0.0);
        assert!(e.paused);

        e.wheel(100.0);
        assert!((e.dist - 0.24).abs() < 1e-5, "zoom-in clamped to macro fiber distance");
        e.wheel(-100.0);
        assert!((e.dist - 5.4).abs() < 1e-5, "zoom-out clamped to full tapestry distance");
    }
}
