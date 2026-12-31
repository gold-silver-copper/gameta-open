//! What is heard: a slow band whose fullness follows the war, guns far off
//! where it is fought, and the small sounds of a staff room.

use compose::door::{Band, DUNGEON_SYNTH, Music, Param, When, chair};
use synth::play::{Clip, Hear, Out};

/// Bars for the band to go from its quietest to its fullest.
const PACE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Click,
    Pencil,
    Stamp,
    Wire,
    Refuse,
}

pub struct Sound {
    out: Out,
    music: Music,
    clips: [Clip; 5],
    guns: Clip,
    heat: f32,
    owed: f32,
    chance: seed::Rng,
    pub volume: f32,
}

/// Noise with its highs taken off: `keep` near 1 is darker.
fn rumble(seconds: f32, keep: f32, shape: impl Fn(f32) -> f32, seed: u64) -> Clip {
    let mut rng = seed::Rng::new(seed);
    let mut low = 0.0f32;
    let mut lower = 0.0f32;
    let gain = 1.0 / (1.0 - keep).sqrt().max(0.02);
    Clip::render(seconds, move |t| {
        low = keep * low + (1.0 - keep) * rng.bipolar();
        lower = keep * lower + (1.0 - keep) * low;
        (lower * gain * gain * 0.6 * shape(t)).clamp(-0.9, 0.9)
    })
}

impl Sound {
    pub fn new(seed: u64) -> Sound {
        let out = Out::start();
        out.duck(0.25);
        let band = Band::of(&DUNGEON_SYNTH).joining(chair::BASS, 0.2).joining(chair::DRUMS, 0.45).joining(chair::LEAD, 0.65);
        let mut music = Music::start(&out, &band, seed);
        music.pace(PACE);
        let click = Clip::render(0.05, |t| (t * 5200.0).sin() * (-80.0 * t).exp() * 0.25);
        let pencil = rumble(0.22, 0.55, |t| (t * 20.0).min(1.0) * (1.0 - t / 0.22).max(0.0) * 0.10, 5);
        let stamp = Clip::render(0.25, |t| ((t * 520.0).sin() * (-26.0 * t).exp() + (t * 1900.0).sin() * (-90.0 * t).exp() * 0.4) * 0.5);
        // Three letters by wire.
        let wire = Clip::render(0.42, |t| {
            let on = [(0.0, 0.05), (0.08, 0.13), (0.16, 0.26), (0.32, 0.37)].iter().any(|(a, b)| t >= *a && t < *b);
            if on { (t * 4400.0).sin() * 0.07 } else { 0.0 }
        });
        let refuse = Clip::render(0.2, |t| (t * 700.0).sin().signum() * (-18.0 * t).exp() * 0.08);
        let guns = rumble(2.4, 0.985, |t| (t * 30.0).min(1.0) * (-2.2 * t).exp(), 9);
        Sound {
            out,
            music,
            clips: [click, pencil, stamp, wire, refuse],
            guns,
            heat: 0.0,
            owed: 0.0,
            chance: seed::Rng::new(seed ^ 77),
            volume: 1.0,
        }
    }

    pub fn play(&self, cue: Cue) {
        let k = match cue {
            Cue::Click => 0,
            Cue::Pencil => 1,
            Cue::Stamp => 2,
            Cue::Wire => 3,
            Cue::Refuse => 4,
        };
        if let Some(c) = self.clips.get(k) {
            self.out.play(c, Hear::default());
        }
    }

    /// A drum for what changes the war.
    pub fn drum(&mut self) {
        self.music.hit_drum(chair::DRUMS, &["war drum", "kettle drum", "crash"], 0.9, When::Now);
    }

    /// Once a frame: how hot the war is (0 to 1), how much of it is in view,
    /// and whether time runs.
    pub fn frame(&mut self, heat: f32, near: f32, running: bool, dt: f32) {
        self.heat += (heat - self.heat) * (dt / 8.0).min(1.0);
        self.music.set(Param::Intensity, self.heat);
        self.music.frame(dt);
        if running {
            self.owed += dt * near * 1.6;
            if self.owed > 1.0 {
                self.owed = self.chance.unit() * 0.5;
                let hear = Hear { gain: 0.25 + 0.45 * near, pan: self.chance.bipolar() * 0.8, pitch: 0.8 + 0.4 * self.chance.unit(), ..Hear::default() };
                self.out.play(&self.guns, hear);
            }
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        self.out.volume(self.volume);
    }
}
