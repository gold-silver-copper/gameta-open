//! Whoever is named, given a seat.
use super::cello::CelloPlayer;
use super::genre::Sound;
use super::{Band, GuitarPlayer, ListedPlayer, PadPlayer, WobblePlayer};
use crate::pattern::form::Line;
use crate::pattern::score::{Desk, Strip};
use ::synth::fx::desk::{Space, Track};
use ::synth::instruments::{
    Kind::{self, *},
    node::{self, band, cello, pad},
};

pub fn plain_desk() -> Desk {
    Desk {
        master: dsp::MasterSettings::BAND,
        space: Space::default(),
        stage: None,
        room_low_cut: Some(240.0),
        echo_return: Line::new(),
        echo_time: Line::new(),
        echo_back: Line::new(),
        echoes: Vec::new(),
        room_return: Line::new(),
        room_decay: Line::new(),
        level: Line::new(),
    }
}

impl Sound {
    pub(crate) fn seat(self, band: Band, role: Kind, out: Strip, seed: u64) -> Band {
        use ::synth::instruments::node::synth;
        use Sound::*;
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
        let bowed = |name, preset| CelloPlayer {
            role,
            name,
            preset,
            seed: seed as u32,
        };
        match self {
            Wub(p) | Formant(p, _) => {
                let vowel = match self {
                    Formant(_, v) => Some((v, seed)),
                    _ => None,
                };
                let mut preset = *p;
                if role == Bass {
                    if vowel.is_none() {
                        preset.patch.sub = 1.05;
                    }
                    preset.patch.noise = 0.0;
                }
                let band = band.seat(
                    WobblePlayer {
                        name: p.name,
                        role,
                        preset,
                        vowel,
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
                        Strip::plain(Track {
                            level: -9.0,
                            room: Some(-12.0),
                            ..Track::LOW
                        }),
                    )
                } else {
                    band
                }
            }
            Guitar(g) => {
                let mut patch = g.patch;
                patch.double = 0.0;
                let mut grng = seed::Rng::stream(seed, seed::from_text("gtune"), role as u64);
                let tune = if role == Bass || role == Chords {
                    grng.range(22.0, 28.0).round()
                } else {
                    24.0
                };
                band.seat(
                    GuitarPlayer {
                        name: g.name,
                        role,
                        guitar: node::Guitar::with(patch).tuned(tune).seed(seed as u32),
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
            Violin => band.seat(bowed("violin", cello::VIOLIN), out),
            Viola => band.seat(bowed("viola", cello::VIOLA), out),
            Cello => band.seat(bowed("cello", cello::CELLO), out),
            Upright => band.seat(bowed("double bass", cello::BASS), out),
            BowedLow => band.seat(bowed("bowed low", cello::BOWED_LOW), out),
            Lute(p) => row!(p.name, node::Lutes::new(p), Some(node::Lutes::PITCH)),
            Bars(p) => row!(p.name, node::Bars::new(*p), Some(node::Bars::PITCH)),
            Clavinet => row!(
                "clavinet",
                node::Clavinet::new(),
                Some(node::Clavinet::PITCH)
            ),
            Harpsichord => row!(
                "harpsichord",
                node::Harpsichord::new(),
                Some(node::Harpsichord::PITCH)
            ),
            Tines(p) => row!(p.name, node::Tines::new(*p), Some(node::Tines::PITCH)),
            Choir(p) => row!(
                p.name,
                node::Choirs::new(*p).seed(seed as u32),
                Some(node::Choirs::PITCH)
            ),
            Tone(p) => row!(p.name, node::Band::new(p), Some(node::Band::PITCH)),
            Eight(p) => row!(p.name, node::Eights::new(p), Some(node::Eights::PITCH)),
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
            Wood(p) => row!(p.name, node::Woodwind::new(p), Some(node::Woodwind::PITCH)),
            Hand(p) => row!(p.name(), node::Hands::new(p), Some(node::Hands::PITCH)),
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
            Wave(p) => row!(p.preset.name, p, Some(node::WaveSynth::PITCH)),
            Struck(m) => row!(
                node::modelled::name_of(m),
                node::Modelled::new(m),
                Some(node::Modelled::PITCH)
            ),
            Chip(p) => row!(p.name, node::Chip::new(*p), Some(node::Chip::PITCH)),
        }
    }
}
