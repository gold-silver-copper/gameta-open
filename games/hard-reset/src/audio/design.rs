use super::{Cue, Knob};
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tone {
    pub cue: Cue,
    pub hz: f32,
    pub bend: f32,
    pub seconds: f32,
    pub grit: f32,
    pub overtone: f32,
    pub gain: f32,
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub id: String,
    pub cues: Vec<Tone>,
}

impl Palette {
    pub fn valid(&self) -> bool {
        (1..=Cue::ALL.len()).contains(&self.cues.len())
            && self.cues.iter().all(|t| {
                self.cues.iter().filter(|v| v.cue == t.cue).count() == 1
                    && (30.0..=3000.0).contains(&t.hz)
                    && (20.0..=4000.0).contains(&(t.hz + t.bend))
                    && (0.02..=1.0).contains(&t.seconds)
                    && (0.0..=1.0).contains(&t.grit)
                    && (1.0..=6.0).contains(&t.overtone)
                    && t.hz.max(t.hz + t.bend) * t.overtone <= 12000.0
                    && (0.0..=1.0).contains(&t.gain)
            })
    }
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub id: String,
    pub rate: f32,
    pub transpose: i8,
    pub organ: f32,
    pub drums: f32,
    pub echo: f32,
    pub gain: f32,
}

impl Score {
    pub fn valid(&self) -> bool {
        (0.5..=1.5).contains(&self.rate)
            && (-12..=12).contains(&self.transpose)
            && [self.organ, self.drums, self.echo, self.gain]
                .into_iter()
                .all(|v| (0.0..=1.0).contains(&v))
    }
}

// Every intermediate combination is safe, including when a block straddles
// a change. Only the game thread sees the strings or converts semitones.
#[derive(Clone)]
pub(super) struct Controls([Knob; 6]);

impl Default for Controls {
    fn default() -> Self {
        Self(std::array::from_fn(|_| Knob::new(1.0)))
    }
}

impl Controls {
    pub fn select(&self, score: Option<&Score>) {
        let values = score.map_or([1.0; 6], |s| {
            [
                s.rate,
                2f32.powf(f32::from(s.transpose) / 12.0),
                s.organ,
                s.drums,
                s.echo,
                s.gain,
            ]
        });
        for (knob, value) in self.0.iter().zip(values) {
            knob.set(super::tail(value));
        }
    }
    pub fn read(&self) -> Tuning {
        let [rate, pitch, organ, drums, echo, gain] = self.0.each_ref().map(Knob::get);
        Tuning {
            rate,
            pitch,
            organ,
            drums,
            echo,
            gain,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Tuning {
    pub rate: f32,
    pub pitch: f32,
    pub organ: f32,
    pub drums: f32,
    pub echo: f32,
    pub gain: f32,
}
