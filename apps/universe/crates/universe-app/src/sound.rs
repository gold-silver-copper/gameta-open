//! Quiet synthesized cues through gameta's one sound output: a zoom in rises, a zoom out
//! falls, an ingredient taken away drops low. No device is not an error: nothing is heard.
use std::f32::consts::TAU;
use std::time::Duration;
use synth::play::{Knob, Out, SR, Source};
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Hover,
    Press,
    In,
    Out,
    Off,
    On,
}
const CUES: [Cue; 6] = [Cue::Hover, Cue::Press, Cue::In, Cue::Out, Cue::Off, Cue::On];

/// Plucked sines: `notes` of (start seconds, frequency from, frequency to), each decaying.
fn render(seconds: f32, notes: &[(f32, f32, f32)], level: f32) -> Vec<f32> {
    let n = (seconds * SR) as usize;
    (0..n)
        .map(|i| i as f32 / SR)
        .map(|t| {
            let mut s = 0.;
            for &(start, from, to) in notes {
                let u = t - start;
                if u >= 0. {
                    let f = from + (to - from) * (u / seconds).min(1.);
                    let attack = (u / 0.004).min(1.);
                    s += (TAU * f * u).sin() * (-u * 12.).exp() * attack;
                }
            }
            // Fade the clip's last 10 ms so it ends at zero.
            s * level * ((seconds - t) / 0.01).clamp(0., 1.)
        })
        .collect()
}

fn clip(cue: Cue) -> Vec<f32> {
    match cue {
        Cue::Hover => render(0.04, &[(0., 2600., 2400.)], 0.03),
        Cue::Press => render(0.08, &[(0., 980., 720.)], 0.07),
        Cue::In => render(0.3, &[(0., 330., 660.), (0.06, 495., 990.)], 0.06),
        Cue::Out => render(0.3, &[(0., 660., 330.), (0.06, 990., 495.)], 0.06),
        Cue::Off => render(0.25, &[(0., 220., 165.)], 0.09),
        Cue::On => render(0.25, &[(0., 330., 440.)], 0.07),
    }
}

/// Every cue's clip, each started by a new count on its knob. Runs on the audio callback.
struct Clips {
    clips: Vec<Vec<f32>>,
    starts: Vec<Knob>,
    seen: Vec<f32>,
    at: Vec<usize>,
}

impl Source for Clips {
    fn add(&mut self, out: &mut [f32]) {
        for ((knob, seen), at) in self.starts.iter().zip(&mut self.seen).zip(&mut self.at) {
            let start = knob.get();
            if start != *seen {
                *seen = start;
                *at = 0;
            }
        }
        for (clip, at) in self.clips.iter().zip(&mut self.at) {
            for [l, r] in out.as_chunks_mut::<2>().0 {
                let Some(s) = clip.get(*at) else { break };
                *at += 1;
                *l += s;
                *r += s;
            }
        }
    }
}

struct Device {
    _out: Out,
    starts: Vec<Knob>,
    _clips: synth::play::Sound,
}

pub struct Sound {
    out: Option<Device>,
    pub muted: bool,
    last_seek: Option<Instant>,
}

impl Sound {
    /// No device: nothing heard.
    pub fn silent() -> Self {
        Self {
            out: None,
            muted: false,
            last_seek: None,
        }
    }
    /// The system's output (or silence where there is none).
    pub fn start(&mut self) {
        let out = Out::start();
        let starts: Vec<_> = CUES.iter().map(|_| Knob::new(0.)).collect();
        let clips = out.add(Clips {
            clips: CUES.map(clip).to_vec(),
            starts: starts.clone(),
            seen: vec![0.; CUES.len()],
            at: vec![usize::MAX; CUES.len()],
        });
        self.out = Some(Device {
            _out: out,
            starts,
            _clips: clips,
        });
    }
    pub fn cue(&mut self, cue: Cue) {
        if self.muted {
            return;
        }
        if let Some(d) = &self.out
            && let Some(knob) = CUES
                .iter()
                .position(|c| *c == cue)
                .and_then(|i| d.starts.get(i))
        {
            knob.set((knob.get() + 1.) % 65_536.);
        }
    }
    /// Play a seek cue, throttled to at most once every 80 ms so rapid scrubbing stays quiet.
    pub fn cue_seek(&mut self, cue: Cue) {
        if self.muted {
            return;
        }
        let now = Instant::now();
        if self
            .last_seek
            .is_some_and(|prev| now.saturating_duration_since(prev) < Duration::from_millis(80))
        {
            return;
        }
        self.last_seek = Some(now);
        self.cue(cue);
    }
}
