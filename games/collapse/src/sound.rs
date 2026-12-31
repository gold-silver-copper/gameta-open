//! What is heard: a slow band that fills as the world empties, a seal pressed, a kiln, a fall.

use compose::door::{Band, DUNGEON_SYNTH, Music, Param, When, chair};
use synth::play::{Clip, Hear, Out};

/// Bars a change of mood takes.
const PACE: f32 = 16.0;

pub struct Sound {
    out: Out,
    music: Music,
    seal: Clip,
    kiln: Clip,
    fall: Clip,
    brush: Clip,
    pub on: bool,
}

/// A noise of its own, the same each time.
fn hiss(t: f32) -> f32 {
    2.0 * seed::unit(seed::mix(9, (t * 44_100.0) as u64)) - 1.0
}

impl Sound {
    pub fn new(seed: u64) -> Sound {
        let out = Out::start();
        out.duck(0.3);
        let band = Band::of(&DUNGEON_SYNTH)
            .joining(chair::BASS, 0.25)
            .joining(chair::DRUMS, 0.55)
            .joining(chair::LEAD, 0.4);
        let mut music = Music::start(&out, &band, seed);
        music.pace(PACE);
        // A stone rolled into clay: a low thump with a wet edge.
        let seal = Clip::render(0.28, |t| {
            ((t * 520.0).sin() * (-22.0 * t).exp() * 0.5 + hiss(t) * (-60.0 * t).exp() * 0.14)
                .clamp(-1.0, 1.0)
        });
        let kiln = Clip::render(1.6, |t| {
            hiss(t) * (t * 5.0).min(1.0) * (-2.2 * t).exp() * 0.2
                + (t * 300.0).sin() * (-3.0 * t).exp() * 0.12
        });
        let fall = Clip::render(2.4, |t| {
            ((t * 240.0 - t * t * 30.0).sin() * (-1.8 * t).exp() * 0.5
                + hiss(t) * (-3.5 * t).exp() * 0.22)
                .clamp(-1.0, 1.0)
        });
        let brush = Clip::render(0.12, |t| {
            hiss(t) * (t * 40.0).min(1.0) * (-26.0 * t).exp() * 0.09
        });
        Sound {
            out,
            music,
            seal,
            kiln,
            fall,
            brush,
            on: true,
        }
    }

    pub fn seal(&self) {
        self.out.play(&self.seal, Hear::default());
    }

    pub fn kiln(&self) {
        self.out.play(&self.kiln, Hear::default());
    }

    pub fn brush(&self) {
        self.out.play(&self.brush, Hear::default());
    }

    pub fn fall(&mut self) {
        self.out.play(&self.fall, Hear::default());
        self.music.hit_drum(
            chair::DRUMS,
            &["war drum", "kettle drum", "crash"],
            0.9,
            When::Bar,
        );
    }

    pub fn toggle(&mut self) {
        self.on = !self.on;
        self.out.music_volume(if self.on { 1.0 } else { 0.0 });
    }

    /// Once a frame: `dread` 0..1 is how much of the world has gone, `room` how empty it is.
    pub fn frame(&mut self, dread: f32, room: f32, dt: f32) {
        self.music.set(Param::Intensity, dread.clamp(0.0, 1.0));
        self.music
            .set(Param::Place, 0.35 + 0.5 * room.clamp(0.0, 1.0));
        self.music.frame(dt);
    }
}
