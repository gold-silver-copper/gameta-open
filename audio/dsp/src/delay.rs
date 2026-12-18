//! Echoes: a stereo delay whose repeats can bounce from side to side.

use crate::filter::{Biquad, Mode, OnePole};
use crate::part::{Part, Table};
use crate::ring::QuietRing;
use crate::smooth::{coef, glide};

/// The longest echo, in seconds.
pub const LONGEST: f32 = 2.0;

/// Seconds a new delay time takes to arrive (most of the way): a time
/// turned while repeats sound bends them in pitch, as a tape echo does,
/// and never clicks.
const GLIDE: f32 = 0.05;

/// A stereo echo. Each side has its line; every repeat goes round a
/// feedback path that loses its lows under `LOW` (a high-pass, so the
/// repeats never pile up into mud) and its highs over `TONE` (a low-pass, a
/// tape's or a bucket brigade's top), keeping `FEEDBACK` of what it was.
/// `PING` 0 keeps each side's repeats on its side; at 1 both inputs go in on
/// the left and each repeat crosses to the other side (a ping-pong), between
/// them a blend. `TIME` (seconds, up to [`LONGEST`]) glides to a new value
/// over some 50 ms. What it gives is the repeats alone (mix it with
/// [`crate::WetDry`], or send to it).
#[derive(Clone, Debug)]
pub struct Echo {
    rate: f32,
    lines: [QuietRing; 2],
    low: [Biquad; 2],
    tone: [OnePole; 2],
    /// The time now (samples) and where it glides to.
    time: f32,
    target: f32,
    glide: f32,
    feedback: f32,
    ping: f32,
}

crate::params!(Echo {
    TIME: Seconds = Audio(0.001, 2.0, 0.25),
    FEEDBACK: Ratio = Audio(0.0, 0.98, 0.4),
    LOW: Hz = Block(10.0, 2_000.0, 150.0),
    TONE: Hz = Block(500.0, 20_000.0, 6_000.0),
    PING: Ratio = Block(0.0, 1.0, 1.0),
});

impl Echo {
    pub fn new(rate: f32) -> Echo {
        let rate = crate::rate(rate);
        let len = (LONGEST * rate) as usize + 8;
        let mut e = Echo {
            rate,
            lines: [QuietRing::new(len), QuietRing::new(len)],
            low: [Biquad::new(Mode::Highpass, rate); 2],
            tone: [OnePole::new(rate, 6_000.0); 2],
            time: 0.0,
            target: 0.0,
            glide: coef(rate, GLIDE),
            feedback: 0.0,
            ping: 0.0,
        };
        let d = Echo::TABLE.defaults();
        e.set(&d);
        e.time = e.target;
        e
    }

    /// Every bit of state is zero but the time, which has arrived.
    fn clean(&self) -> bool {
        self.lines.iter().all(QuietRing::silent)
            && self.low.iter().all(Biquad::quiet)
            && self.tone.iter().all(OnePole::quiet)
    }
}

impl Part for Echo {
    type Frame = [f32; 2];
    const PARAMS: Table = Echo::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [time, feedback, low, tone, ping, ..] = *p {
            for f in &mut self.low {
                f.set(&[low, 0.707, 0.0]);
            }
            for f in &mut self.tone {
                f.set(&[tone]);
            }
            self.ping = ping;
            self.track(&[time, feedback]);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [time, feedback, ..] = *p {
            self.target = time * self.rate;
            self.feedback = feedback;
            // (Asleep, nothing is heard of a glide: it has arrived.)
            if self.clean() {
                self.time = self.target;
            }
        }
    }

    fn run(&mut self, [xl, xr]: [f32; 2]) -> [f32; 2] {
        glide(&mut self.time, self.target, self.glide);
        if xl == 0.0 && xr == 0.0 && self.clean() {
            return [0.0, 0.0];
        }
        let [ll, lr] = &self.lines;
        // (Read before this frame is written: what was written `time` frames
        // ago is `time - 1` back.)
        let ago = self.time - 1.0;
        let (dl, dr) = (ll.ring.read(ago), lr.ring.read(ago));
        let [hl, hr] = &mut self.low;
        let [tl, tr] = &mut self.tone;
        let (fl, fr) = (tl.run(hl.run(dl)), tr.run(hr.run(dr)));
        let p = self.ping;
        let g = self.feedback;
        let into = [
            (1.0 - p) * xl + p * 0.5 * (xl + xr) + g * (p * fr + (1.0 - p) * fl),
            (1.0 - p) * xr + g * (p * fl + (1.0 - p) * fr),
        ];
        for (line, w) in self.lines.iter_mut().zip(into) {
            line.push(w);
        }
        [dl, dr]
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(QuietRing::clear);
        self.low.iter_mut().for_each(Biquad::reset);
        self.tone.iter_mut().for_each(OnePole::reset);
        self.time = self.target;
    }

    fn quiet(&self) -> bool {
        self.clean() && self.time == self.target
    }
}
