//! What a part asks for. No recipe, port, signal path or instrument hit.
//! A join is marked on the arriving note (as in the catalogue phrases).
use crate::pattern::form::Placed;
use crate::pattern::score::{Glide, Struck, Vel};
use crate::pattern::time::Refused;
use synth::instruments::Kind as Role;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub joined: bool,
    pub accent: bool,
    pub short: bool,
    /// One stroke of a tremolo: open, the hand going down and up.
    pub tremolo: bool,
    pub glide: Option<Glide>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub pitch: f32,
    pub vel: Vel,
    pub intent: Intent,
}

/// A moving band of noise: its centre travels between two frequencies.
/// Neither endpoint claims to be a pitched note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub from_hz: f32,
    pub to_hz: f32,
    pub vel: Vel,
}

/// One note at a time, in order. No instrument is assigned yet.
pub type Voice = Vec<Placed<Note>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Notes(Role, Vec<Voice>),
    Drums(Vec<Placed<Struck>>),
    Sweeps(Vec<Placed<Sweep>>),
}

impl Line {
    /// At each onset give the lowest new pitch the first free voice,
    /// breaking pitch ties in written order. Held notes stay where they
    /// started; a note ending on this onset frees its voice. A fresh
    /// voice is needed only when all earlier ones overlap the new note,
    /// so this uses exactly the maximum simultaneous demand.
    pub fn pitched(role: Role, mut notes: Voice) -> Result<Self, Refused> {
        notes.sort_by(|a, b| a.at.cmp(&b.at).then(a.v.pitch.total_cmp(&b.v.pitch)));
        let mut voices: Vec<Voice> = Vec::new();
        let mut ends = Vec::new();
        for n in notes {
            let end = n.at.plus(n.len)?;
            let free = ends
                .iter_mut()
                .zip(&mut voices)
                .find(|(to, _)| **to <= n.at);
            if let Some((to, voice)) = free {
                *to = end;
                voice.push(n);
            } else {
                ends.push(end);
                voices.push(vec![n]);
            }
        }
        Ok(Self::Notes(role, voices))
    }

    pub fn count(&self) -> usize {
        match self {
            Self::Notes(_, voices) => voices.iter().map(Vec::len).sum(),
            Self::Drums(notes) => notes.len(),
            Self::Sweeps(notes) => notes.len(),
        }
    }

    pub fn role(&self) -> Role {
        match self {
            Self::Notes(role, _) => *role,
            Self::Drums(_) => Role::Drums,
            Self::Sweeps(_) => Role::Colour,
        }
    }
}

#[test]
fn held_voices_stay_put_and_released_voices_take_the_next_chord_from_below() {
    use crate::pattern::time::Q;
    let note = |at, length, pitch| Placed {
        at: Q::bars(at),
        len: Q::bars(length),
        v: Note {
            pitch,
            vel: Vel::pct::<90>(),
            intent: Intent::default(),
        },
    };
    let (held, high) = (note(0, 2, 48.0), note(0, 1, 55.0));
    let (low, back) = (note(1, 1, 40.0), note(2, 1, 36.0));
    let source = vec![high.clone(), back.clone(), held.clone(), low.clone()];
    assert_eq!(
        Line::pitched(Role::Chords, source),
        Ok(Line::Notes(
            Role::Chords,
            vec![vec![held, back], vec![high, low]]
        ))
    );
}
