//! What the parts were last heard to sound: each one's scope read once a
//! frame (its trace, its peak and the peak it holds), and the master the
//! same way (the mix as it leaves for the sound card), with its RMS. Read
//! once a frame, before the frame is laid out, so the shapes only draw.

use super::View;
use crate::scope::{MASTER, METERS, Meter, WAVE};

/// Points of a part's trace.
pub const TRACE: usize = 160;
/// Seconds a peak is held before it falls, and the seconds it halves in.
const HOLD: f32 = 0.9;
const FALL: f32 = 0.25;

/// A peak held: the loudest lately, falling after a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    pub peak: f32,
    age: f32,
}

impl Held {
    /// It after `dt` seconds in which the level was `now`: never under
    /// the level, never rising but to it.
    pub fn after(self, now: f32, dt: f32) -> Held {
        if now >= self.peak {
            return Held {
                peak: now,
                age: 0.0,
            };
        }
        let age = self.age + dt;
        let fall = match age > HOLD {
            true => 0.5f32.powf(dt / FALL),
            false => 1.0,
        };
        Held {
            peak: (self.peak * fall).max(now),
            age,
        }
    }
}

/// One part as it was last heard.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// Its loudest sample since the frame before, and that held.
    pub peak: f32,
    pub held: Held,
    /// Its trace, begun where it crossed zero going up.
    pub trace: Vec<f32>,
}

/// The mix as it was last heard.
#[derive(Clone, Debug, Default)]
pub struct Master {
    /// The lowest and the highest of each column of its last moments.
    pub columns: Vec<(f32, f32)>,
    pub peak: f32,
    pub rms: f32,
    pub held: Held,
}

/// Every part heard (by its place in the song), and the master.
#[derive(Default)]
pub struct Ears {
    pub voices: Vec<Heard>,
    pub master: Master,
}

impl Ears {
    pub fn of(&self, part: usize) -> Option<&Heard> {
        self.voices.get(part)
    }
}

/// A level in dB as a share of a meter that shows the top `range` dB.
pub fn meter(level: f32, range: f32) -> f32 {
    let db = 20.0 * level.max(1e-6).log10();
    ((db + range) / range).clamp(0.0, 1.0)
}

/// A level in dB, said.
pub fn db(level: f32) -> String {
    match level > 1e-4 {
        true => format!("{:+.1}", 20.0 * level.log10()),
        false => "-inf".to_string(),
    }
}

/// A scope's last moments as a trace of [`TRACE`] points that begins
/// where the wave first crosses zero going up (so a steady tone stands
/// still), into `trace`.
fn traced(meter: &Meter, trace: &mut Vec<f32>) {
    let wave = meter.wave();
    let search = WAVE - TRACE;
    let rising = |w: &[f32]| matches!(w, [a, b] if *a <= 0.0 && *b > 0.0);
    let start = wave.windows(2).take(search).position(rising).unwrap_or(0);
    trace.clear();
    trace.extend(wave.iter().skip(start).take(TRACE));
}

impl View {
    /// Every scope read once, `dt` seconds after the last time: the parts'
    /// traces and peaks, and the master's.
    pub fn listen(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        let parts = self.sheet.parts.len().min(METERS.len());
        let playing = self.playing;
        let ears = &mut self.ears;
        ears.voices.resize_with(parts, Heard::default);
        for (voice, meter) in ears.voices.iter_mut().zip(&METERS) {
            let peak = meter.take_peak();
            voice.peak = if playing { peak } else { 0.0 };
            voice.held = voice.held.after(voice.peak, dt);
            traced(meter, &mut voice.trace);
            if !playing {
                voice.trace.clear();
            }
        }
        let master = &mut ears.master;
        let wave = MASTER.wave();
        let peak = MASTER.take_peak();
        master.columns.clear();
        if playing {
            master.columns.extend(
                wave.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|[a, b]| (a.min(*b).min(0.0), a.max(*b).max(0.0))),
            );
        }
        let squares: f32 = wave.iter().map(|x| x * x).sum();
        let rms = (squares / WAVE as f32).sqrt();
        (master.peak, master.rms) = match playing {
            true => (peak, rms),
            false => (0.0, 0.0),
        };
        master.held = master.held.after(master.peak, dt);
    }
}
