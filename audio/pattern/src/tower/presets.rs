//! Example line-ups. The order of declarations within a chair is the
//! order of spill. No seat knows which writer supplied the line.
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
