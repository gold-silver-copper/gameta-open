//! What the cable room sounds like: a small band that thickens as a day of
//! settlement nears, and the instruments on the desk.

use compose::door::{BAROQUE, Band, DUNGEON_SYNTH, Music, Param, chair};
use synth::play::{Clip, Hear, Out};

/// A thing that happened, to be heard once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A sounder clicks: something came in, or a card was laid down.
    Key,
    /// A line of Morse going out.
    Morse,
    Bell,
    Coin,
    Guns,
    Dull,
    Year,
    End,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mood {
    pub tension: f32,
    /// How far into the campaign, 0 to 1.
    pub late: f32,
}

pub struct Sound {
    out: Out,
    music: Music,
    clips: Vec<(Cue, Clip, f32)>,
    level: f32,
}

fn noise(i: &mut u32) -> f32 {
    *i = i.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*i >> 16) as f32 / 32768.0 - 1.0
}

fn click(t: f32) -> f32 {
    ((t * 2600.0 * 6.283).sin() * 0.6 + (t * 910.0 * 6.283).sin() * 0.4) * (-t * 190.0).exp()
}

fn morse() -> Clip {
    // C Q, then the hand lifts.
    let mut times = vec![0.0];
    let mut t = 0.0;
    for d in [3.0, 1.0, 3.0, 1.0, 0.0, 3.0, 3.0, 1.0, 3.0] {
        t += 0.045 * (d + 1.0);
        times.push(t);
    }
    Clip::render(t + 0.12, move |now| {
        times
            .iter()
            .filter(|s| now >= **s)
            .map(|s| click(now - s))
            .sum::<f32>()
            * 0.5
    })
}

fn bell(high: f32, long: f32) -> Clip {
    Clip::render(long, move |t| {
        [(1.0, 1.0), (2.76, 0.5), (5.4, 0.25), (8.9, 0.12)]
            .iter()
            .map(|(k, a)| a * (t * high * k * 6.283).sin() * (-t * (2.5 + k)).exp())
            .sum::<f32>()
            * 0.3
    })
}

impl Sound {
    pub fn new(seed: u64) -> Sound {
        let out = Out::start();
        out.duck(0.25);
        let band = Band::of(&BAROQUE)
            .borrow(&DUNGEON_SYNTH, &[chair::PAD])
            .joining(chair::BASS, 0.25)
            .joining(chair::LEAD, 0.4)
            .joining(chair::DRUMS, 0.7);
        let mut music = Music::start(&out, &band, seed);
        music.pace(16.0);
        let mut n = 7;
        let mut low = 0.0;
        let guns = Clip::render(2.6, move |t| {
            low += (noise(&mut n) - low) * 0.06;
            let two = if t > 0.7 {
                (-(t - 0.7) * 3.0).exp()
            } else {
                0.0
            };
            low * ((-t * 3.0).exp() + two * 0.7) * 2.2
        });
        let clips = vec![
            (Cue::Key, Clip::render(0.05, click), 0.35),
            (Cue::Morse, morse(), 0.5),
            (Cue::Bell, bell(880.0, 1.4), 0.6),
            (Cue::Coin, bell(2100.0, 0.5), 0.4),
            (Cue::Guns, guns, 0.9),
            (
                Cue::Dull,
                Clip::render(0.12, |t| {
                    (t * 120.0 * 6.283).sin() * (-t * 40.0).exp() * 0.5
                }),
                0.6,
            ),
            (Cue::Year, bell(392.0, 3.0), 0.8),
            (Cue::End, bell(262.0, 4.0), 0.9),
        ];
        Sound {
            out,
            music,
            clips,
            level: 0.1,
        }
    }

    pub fn cue(&self, c: Cue) {
        if let Some((_, clip, gain)) = self.clips.iter().find(|x| x.0 == c) {
            self.out.play(
                clip,
                Hear {
                    gain: *gain,
                    ..Hear::default()
                },
            );
        }
    }

    pub fn mute(&self, on: bool) {
        self.out.volume(if on { 0.0 } else { 1.0 });
    }

    pub fn frame(&mut self, m: Mood, dt: f32) {
        self.level += (m.tension.clamp(0.0, 1.0) - self.level) * (dt / 8.0).min(1.0);
        self.music.set(Param::Intensity, self.level);
        self.music.set(Param::Place, 0.35 + 0.3 * m.late);
        self.music.frame(dt);
    }
}
