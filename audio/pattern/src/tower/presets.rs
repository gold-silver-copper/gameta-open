//! Example line-ups. The order of declarations within a chair is the
//! order of spill. No seat knows which writer supplied the line.
use super::cello::CelloPlayer;
use super::genre::{Palette, Sound};
use super::tape::TapePlayer;
use instruments::Kind;

use super::{Band, GuitarPlayer, KitPlayer, ListedPlayer, PadPlayer, WobblePlayer};
use crate::form::Line;
use crate::score::{Desk, Strip};
use fx::desk::{Space, Track};
use instruments::{
    Kind::*,
    node::{self, band, guitar, kit, pad, wobble},
};

pub fn plain_desk() -> Desk {
    Desk {
        master: dsp::MasterSettings::BAND,
        space: Space::default(),
        stage: None,
        room_low_cut: Some(240.0),
        echo_return: Line::new(),
        room_return: Line::new(),
        room_decay: Line::new(),
        level: Line::new(),
    }
}

fn strip(level: f32, room: Option<f32>) -> Strip {
    Strip::plain(Track {
        level,
        room,
        ..Track::LOW
    })
}

pub fn electric() -> Band {
    let guitar = |role, name, preset: node::GuitarPreset, takes| GuitarPlayer {
        role,
        name,
        guitar: node::Guitar::with(preset.patch).tuned(26.0),
        takes,
    };
    Band::with_desk("electric", plain_desk())
        .seat(KitPlayer::new(kit::TIGHT, 1), strip(-3.0, None))
        .seat(guitar(Bass, "bass", guitar::BASSGTR, 1), strip(-4.0, None))
        .seat(
            guitar(Chords, "rhythm", guitar::THALL, 2),
            strip(-5.0, None),
        )
        .seat(
            guitar(Lead, "lead", guitar::LEAD, 1),
            strip(-6.0, Some(-12.0)),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "pad",
                setting: pad::DARK.pad,
            },
            strip(-13.0, Some(-8.0)),
        )
        .seat(
            guitar(Colour, "colour", guitar::LEAD, 1),
            strip(-9.0, Some(-10.0)),
        )
}

pub fn electronic() -> Band {
    let pad = |role, name| PadPlayer {
        role,
        name,
        setting: pad::DARK.pad,
    };
    let bass = |role, name, preset| WobblePlayer { role, name, preset };
    Band::with_desk("electronic", plain_desk())
        .seat(KitPlayer::new(kit::TR909, 1), strip(-3.0, None))
        .seat(bass(Bass, "sub", wobble::WOBBLE), strip(-3.0, None))
        .seat(bass(Chords, "growl", wobble::GROWL), strip(-4.0, None))
        .seat(pad(Chords, "upper chords"), strip(-8.0, Some(-10.0)))
        .seat(pad(Lead, "lead"), strip(-6.0, Some(-9.0)))
        .seat(pad(Pad, "pad"), strip(-9.0, Some(-10.0)))
        .seat(pad(Colour, "colour"), strip(-10.0, Some(-8.0)))
        .seat(
            ListedPlayer {
                role: Colour,
                name: "sweep",
                recipe: node::Riser::new(node::riser::NOISE),
                pitch: Some(node::Riser::PITCH),
            },
            strip(-14.0, Some(-10.0)),
        )
}

pub fn eight_oh_eight() -> Band {
    let keys = |role, name| ListedPlayer {
        role,
        name,
        recipe: node::Grand::new(),
        pitch: None,
    };
    Band::with_desk("808", plain_desk())
        .seat(KitPlayer::new(kit::TR808, 1), strip(-4.0, None))
        .seat(
            ListedPlayer {
                role: Bass,
                name: "808",
                recipe: node::Band::new(band::SUB_808),
                pitch: Some(node::Band::PITCH),
            },
            strip(-3.0, None),
        )
        .seat(keys(Chords, "piano"), strip(-6.0, Some(-14.0)))
        .seat(keys(Lead, "keys"), strip(-5.0, Some(-12.0)))
        .seat(
            PadPlayer {
                role: Pad,
                name: "pad",
                setting: pad::WARM.pad,
            },
            strip(-9.0, Some(-10.0)),
        )
        .seat(keys(Colour, "colour"), strip(-10.0, Some(-12.0)))
}

impl Palette {
    /// A shuffle bag per chair. Each successive block of N seeds hears
    /// all N choices, and adding a choice affects no other chair.
    pub(super) fn draw(&self, seed: u64) -> Band {
        let mut band = Band::with_desk(self.name, plain_desk());
        for (role, choices, level, room) in [
            (Drums, self.drums, -3.0, None),
            (Bass, self.bass, -3.0, None),
            (Chords, self.chords, -6.0, Some(-17.0)),
            (Lead, self.lead, -6.0, Some(-12.0)),
            (Pad, self.pad, -12.0, Some(-9.0)),
            (Colour, self.colour, -10.0, Some(-10.0)),
        ] {
            if choices.is_empty() {
                continue;
            }
            let n = choices.len() as u64;
            let index = seed.saturating_sub(1);
            let mut rng = seed::Rng::stream(index / n, seed::from_text("chairs"), role as u64);
            let mut bag = choices.to_vec();
            rng.shuffle(&mut bag);
            if let Some(sound) = bag.get((index % n) as usize) {
                band = sound.seat(band, role, strip(level, room), seed);
            }
        }
        band.seat(
            ListedPlayer {
                role: Colour,
                name: "noise riser",
                recipe: node::Riser::new(node::riser::NOISE),
                pitch: Some(node::Riser::PITCH),
            },
            strip(-13.0, Some(-10.0)),
        )
    }
}

impl Sound {
    fn seat(self, band: Band, role: Kind, out: Strip, seed: u64) -> Band {
        use Sound::*;
        use instruments::node::synth;
        macro_rules! row {
            ($name:expr,$recipe:expr,$pitch:expr) => {
                band.seat(
                    ListedPlayer {
                        name: $name,
                        role,
                        recipe: $recipe,
                        pitch: $pitch,
                    },
                    out,
                )
            };
        }
        match self {
            Kit(k) => band.seat(KitPlayer::new(k, seed), out),
            Reel(k, mut edits) => {
                edits.seed = seed::mix(seed, edits.seed);
                band.seat(TapePlayer::new(k, edits), out)
            }
            Wub(p) => {
                let mut preset = *p;
                if role == Bass {
                    preset.patch.sub = 1.05;
                    preset.patch.noise = 0.0;
                }
                let band = band.seat(
                    WobblePlayer {
                        name: p.name,
                        role,
                        preset,
                    },
                    out,
                );
                if role == Chords {
                    band.seat(
                        PadPlayer {
                            name: "upper chords",
                            role,
                            setting: pad::DARK.pad,
                        },
                        strip(-9.0, Some(-12.0)),
                    )
                } else {
                    band
                }
            }
            Guitar(g) => {
                let mut patch = g.patch;
                patch.double = 0.0;
                band.seat(
                    GuitarPlayer {
                        name: g.name,
                        role,
                        guitar: node::Guitar::with(patch).tuned(24.0).seed(seed as u32),
                        takes: if role == Chords { 2 } else { 1 },
                    },
                    out,
                )
            }
            Cloud(p) => band.seat(
                PadPlayer {
                    name: p.name,
                    role,
                    setting: p.pad,
                },
                out,
            ),
            Violin => band.seat(CelloPlayer::violin(role, "violin").seed(seed as u32), out),
            Viola => band.seat(CelloPlayer::viola(role, "viola").seed(seed as u32), out),
            Cello => band.seat(CelloPlayer::cello(role, "cello").seed(seed as u32), out),
            Upright => band.seat(
                CelloPlayer::bass(role, "double bass").seed(seed as u32),
                out,
            ),
            Lute(p) => row!(p.name, node::Lutes::new(p), Some(node::Lutes::PITCH)),
            Bars(p) => row!(p.name, node::Bars::new(*p), Some(node::Bars::PITCH)),
            Choir(p) => row!(p.name, node::Choirs::new(*p), Some(node::Choirs::PITCH)),
            Tone(p) => row!(p.name, node::Band::new(p), Some(node::Band::PITCH)),
            Grand => row!("grand", node::Grand::new(), None),
            Pipes => row!("pipes", node::Pipes::new(), None),
            PipePad => row!("pipe pad", node::PipePads::new(), None),
            Wheels => row!(
                "tonewheels",
                node::Tonewheels::new(),
                Some(node::Tonewheels::PITCH)
            ),
            Acid => row!(
                "acid",
                node::AcidSynth::new(synth::ACID),
                Some(node::AcidSynth::PITCH)
            ),
            SawPad => row!(
                "supersaw pad",
                node::Supersaws::new(band::SUPERSAW_PAD),
                Some(node::Supersaws::PITCH)
            ),
            SawLead => row!(
                "supersaw lead",
                node::Supersaws::new(band::SUPERSAW_LEAD),
                Some(node::Supersaws::PITCH)
            ),
            Koto => row!(
                "koto",
                node::Hands::new(instruments::Played::Koto),
                Some(node::Hands::PITCH)
            ),
            Sitar => row!(
                "sitar",
                node::FmSynth::new(synth::SITAR),
                Some(node::FmSynth::PITCH)
            ),
            Pluck => row!(
                "FM pluck",
                node::FmSynth::new(synth::PLUCK),
                Some(node::FmSynth::PITCH)
            ),
        }
    }
}
