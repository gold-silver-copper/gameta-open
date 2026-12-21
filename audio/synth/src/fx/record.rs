//! How a break goes to tape: its recording character. One value a take is
//! recorded through, after the players' sum: the room it is heard in (how
//! far the mics stand: the room's level against the kit, its decay and
//! size), how hard it is pressed, how much it is driven, the band it keeps,
//! a sampler's bits and rate where it went through one, a tape's wear, and a
//! record's dust; and the pitch a sampler's break is played at.
//!
//! ```text
//! let sound = fx::record::chain(&mut s, take, &fx::record::VINYL);
//! // the play of it: its phrase `.pitch(step, VINYL.pitch)` where not 0
//! ```
//!
//! Each of [`CHARACTERS`] is apart from every other at a break's first bar
//! (its bands, its crest, its tail, its floor between hits): the law in the
//! instruments' tests, on one kit's break through each.

use crate::fx::{Both, Compressor, Crush, Dust, HighPass, LowPass, Room, Send, StereoDrive, Tape};
use crate::song::{Curve, Pair, SongBuilder};

/// The room a take is heard in: the send into it (dB: near 0 the mics far
/// back, under -20 close), its decay (s) and size (0.1 to 2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub send: f32,
    pub decay: f32,
    pub size: f32,
}

/// How hard a take is pressed: the compressor's threshold (dB), ratio and
/// make-up (dB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    pub threshold: f32,
    pub ratio: f32,
    pub makeup: f32,
}

/// A sampler a take went through: its bits and its rate (Hz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sampler {
    pub bits: f32,
    pub rate: f32,
}

/// A record's dust: clicks a second, their loudest (dB), the hiss under
/// them (dB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub clicks: f32,
    pub level: f32,
    pub hiss: f32,
}

/// A recording character: everything between a kit and its take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    pub name: &'static str,
    pub says: &'static str,
    /// The room, none: close mics in a dead room.
    pub room: Option<Heard>,
    pub press: Press,
    /// The drive after the press (0 to 1).
    pub drive: f32,
    /// The band it keeps (Hz): its low cut and its top.
    pub low: f32,
    pub top: f32,
    pub sampler: Option<Sampler>,
    /// The tape's wear (0 to 1).
    pub wear: f32,
    pub dust: Option<Worn>,
    /// Semitones its plays are pitched (a sampler's break sped up).
    pub pitch: f32,
}

/// A tight dry break: close mics in a dead room, barely pressed.
pub const DRY: Character = Character {
    name: "dry",
    says: "a tight dry break: close mics, no room, barely pressed",
    room: None,
    press: Press {
        threshold: -16.0,
        ratio: 2.0,
        makeup: 2.0,
    },
    drive: 0.0,
    low: 30.0,
    top: 18_000.0,
    sampler: None,
    wear: 0.0,
    dust: None,
    pitch: 0.0,
};

/// The studio break: a short room, pressed and warmed.
pub const STUDIO: Character = Character {
    name: "studio",
    says: "the studio break: a short room, pressed and warmed",
    room: Some(Heard {
        send: -8.0,
        decay: 0.9,
        size: 0.7,
    }),
    press: Press {
        threshold: -22.0,
        ratio: 3.0,
        makeup: 3.0,
    },
    drive: 0.1,
    top: 13_000.0,
    wear: 0.15,
    ..DRY
};

/// A live kit heard from the back of a big room, the room pumping.
pub const LIVE: Character = Character {
    name: "live",
    says: "a roomy live kit from the back of a big room, pumping",
    room: Some(Heard {
        send: -1.0,
        decay: 1.8,
        size: 1.3,
    }),
    press: Press {
        threshold: -28.0,
        ratio: 6.0,
        makeup: 8.0,
    },
    drive: 0.05,
    low: 40.0,
    top: 10_000.0,
    ..DRY
};

/// A crunchy 12-bit sampler at 26 kHz, its break pitched up two.
pub const SAMPLER: Character = Character {
    name: "sampler",
    says: "a crunchy 12-bit sampler at 26 kHz, pitched up two semitones",
    room: Some(Heard {
        send: -18.0,
        decay: 0.4,
        size: 0.4,
    }),
    press: Press {
        threshold: -20.0,
        ratio: 4.0,
        makeup: 4.0,
    },
    drive: 0.2,
    low: 40.0,
    top: 12_000.0,
    sampler: Some(Sampler {
        bits: 12.0,
        rate: 26_040.0,
    }),
    pitch: 2.0,
    ..DRY
};

/// An 8-bit sampler at 11 kHz: grit and fold-back.
pub const CRUSHED: Character = Character {
    name: "crushed",
    says: "an 8-bit sampler at 11 kHz: grit and fold-back",
    press: Press {
        threshold: -18.0,
        ratio: 4.0,
        makeup: 4.0,
    },
    drive: 0.3,
    low: 60.0,
    top: 16_000.0,
    sampler: Some(Sampler {
        bits: 8.0,
        rate: 11_025.0,
    }),
    ..DRY
};

/// A dusty vinyl break: crackle and hiss, its top and bottom gone.
pub const VINYL: Character = Character {
    name: "vinyl",
    says: "a dusty vinyl break: crackle and hiss, its top and bottom gone",
    room: Some(Heard {
        send: -20.0,
        decay: 0.5,
        size: 0.5,
    }),
    press: Press {
        threshold: -22.0,
        ratio: 3.0,
        makeup: 3.0,
    },
    drive: 0.15,
    low: 70.0,
    top: 8_000.0,
    wear: 0.35,
    dust: Some(Worn {
        clicks: 12.0,
        level: -24.0,
        hiss: -54.0,
    }),
    ..DRY
};

/// A dubbed cassette: dull, warm, squashed.
pub const CASSETTE: Character = Character {
    name: "cassette",
    says: "a dubbed cassette: dull, warm and squashed",
    press: Press {
        threshold: -24.0,
        ratio: 4.0,
        makeup: 5.0,
    },
    drive: 0.2,
    low: 50.0,
    top: 6_000.0,
    wear: 0.8,
    ..DRY
};

/// A break driven into the red: pressed flat and distorted.
pub const BLOWN: Character = Character {
    name: "blown",
    says: "a break driven into the red: pressed flat and distorted",
    press: Press {
        threshold: -34.0,
        ratio: 12.0,
        makeup: 14.0,
    },
    drive: 1.0,
    low: 40.0,
    top: 14_000.0,
    wear: 0.1,
    ..DRY
};

/// Every recording character.
pub const CHARACTERS: &[Character] = &[DRY, STUDIO, LIVE, SAMPLER, CRUSHED, VINYL, CASSETTE, BLOWN];

/// The character named `name`.
pub fn named(name: &str) -> Option<&'static Character> {
    CHARACTERS.iter().find(|c| c.name == name)
}

/// `take` recorded through `c`: the take and its room into the press, then
/// the drive, the band, the sampler, the tape and the dust (only the stages
/// the character has). Its sound, to capture.
pub fn chain(s: &mut SongBuilder, take: Pair, c: &Character) -> Pair {
    let press = s.add(Compressor::new());
    s.bind(
        press,
        Compressor::THRESHOLD,
        Curve::constant(c.press.threshold),
    );
    s.bind(press, Compressor::RATIO, Curve::constant(c.press.ratio));
    s.bind(press, Compressor::MAKEUP, Curve::constant(c.press.makeup));
    s.bind(press, Compressor::ATTACK, Curve::constant(0.003));
    s.bind(press, Compressor::RELEASE, Curve::constant(0.08));
    s.wire(take, press.pair());
    if let Some(h) = c.room {
        let send = s.add(Send::new());
        s.bind(send, Send::GAIN, Curve::constant(h.send));
        let room = s.add(Room::new());
        s.bind(room, Room::DECAY, Curve::constant(h.decay));
        s.bind(room, Room::SIZE, Curve::constant(h.size));
        s.bind(room, Room::DAMP, Curve::constant(0.4));
        s.bind(room, Room::LOW_CUT, Curve::constant(250.0));
        let sent = s.chain(take, send);
        let wet = s.chain(sent, room);
        s.wire(wet, press.pair());
    }
    let mut sound = press.pair();
    if c.drive > 0.0 {
        let d = s.add(StereoDrive::new());
        s.bind(d, StereoDrive::DRIVE, Curve::constant(c.drive));
        sound = s.chain(sound, d);
    }
    let low = s.add(HighPass::new());
    s.bind(low, HighPass::CUTOFF, Curve::constant(c.low));
    sound = s.chain(sound, low);
    let top = s.add(LowPass::new());
    s.bind(top, LowPass::CUTOFF, Curve::constant(c.top));
    sound = s.chain(sound, top);
    if let Some(sp) = c.sampler {
        let crush = s.add(Both::<Crush>::new());
        s.bind(crush, Both::port(Crush::BITS), Curve::constant(sp.bits));
        s.bind(crush, Both::port(Crush::RATE), Curve::constant(sp.rate));
        sound = s.chain(sound, crush);
    }
    if c.wear > 0.0 {
        let t = s.add(Both::<Tape>::new());
        s.bind(t, Both::port(Tape::AMOUNT), Curve::constant(c.wear));
        sound = s.chain(sound, t);
    }
    if let Some(w) = c.dust {
        let d = s.add(Both::<Dust>::new());
        s.bind(d, Both::port(Dust::DENSITY), Curve::constant(w.clicks));
        s.bind(d, Both::port(Dust::LEVEL), Curve::constant(w.level));
        s.bind(d, Both::port(Dust::HISS), Curve::constant(w.hiss));
        sound = s.chain(sound, d);
    }
    sound
}
