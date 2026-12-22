//! What a part asks for. No recipe, port, signal path or instrument hit.
//! A join is marked on the arriving note (as in the catalogue phrases).
use crate::pattern::form::Placed;
use crate::pattern::score::{Fretted, Glide, Part, Struck, Vel, Voiced};
use crate::pattern::time::{Refused, refuse};
use dsp::Touch;
use synth::instruments::{Kind as Role, node};
use std::any::Any;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub joined: bool,
    pub accent: bool,
    pub short: bool,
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

    pub(crate) fn overlaps(&self, span: crate::pattern::time::Span) -> Result<bool, Refused> {
        fn any<'a, T: 'a>(
            notes: impl Iterator<Item = &'a Placed<T>>,
            span: crate::pattern::time::Span,
        ) -> Result<bool, Refused> {
            for n in notes {
                if n.at < span.to() && n.at.plus(n.len)? > span.from() {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        match self {
            Self::Notes(_, voices) => any(voices.iter().flatten(), span),
            Self::Drums(notes) => any(notes.iter(), span),
            Self::Sweeps(notes) => any(notes.iter(), span),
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

fn note<T>(n: &Placed<T>, pitch: f32, vel: Vel, intent: Intent) -> Placed<Note> {
    Placed {
        at: n.at,
        len: n.len,
        v: Note { pitch, vel, intent },
    }
}

pub(crate) fn strings(
    g: node::Guitar,
    notes: &[Placed<Fretted>],
    bpm: f64,
) -> Result<Line, Refused> {
    // Taking a second track does not change the chair the player occupies.
    let role = node::guitar::PRESETS
        .iter()
        .find(|p| {
            let mut patch = p.patch;
            patch.double = g.patch.double;
            patch == g.patch
        })
        .ok_or_else(|| Refused("no role for this guitar patch".into()))?
        .kind;
    let line = notes
        .iter()
        .map(|n| {
            let v = &n.v;
            let short = n.len.to_f64() * 240.0 / bpm < f64::from(g.patch.palm);
            note(
                n,
                v.pitch.get() as f32,
                v.vel,
                Intent {
                    joined: v.touch == Touch::Tremolo,
                    accent: v.touch == Touch::Picked && v.vel.get() >= 0.9,
                    short: v.touch == Touch::Muted
                        || (short && matches!(v.touch, Touch::Picked | Touch::Up)),
                    glide: v.glide,
                },
            )
        })
        .collect();
    Line::pitched(role, line)
}

impl Part {
    /// Pitch and intent before orchestration. Tape is audio, not a line.
    pub fn line(&self, bpm: f64) -> Result<Line, Refused> {
        match self {
            Part::Tape { .. } => refuse("a take on tape has no written line"),
            Part::Voiced { voice, .. } => voice.music(bpm),
            Part::Kit(k) => Ok(Line::Drums(k.notes.clone())),
            Part::Guitars(g) => strings(g.guitar, &g.notes, bpm),
            Part::Pads(p) => Line::pitched(
                Role::Pad,
                p.notes
                    .iter()
                    .map(|n| note(n, n.v.pitch.get() as f32, n.v.vel, Intent::default()))
                    .collect(),
            ),
            Part::Wobble(w) => {
                let mut until = None;
                let mut line = Vec::new();
                for n in &w.notes {
                    let intent = Intent {
                        joined: until == Some(n.at),
                        glide: n.v.glide,
                        ..Intent::default()
                    };
                    line.push(note(n, n.v.pitch.get() as f32, n.v.vel, intent));
                    until = Some(n.at.plus(n.len)?);
                }
                Line::pitched(Role::Bass, line)
            }
        }
    }
}

// A Voiced recipe can be any synth::song::Kind, even one outside the catalogue.
// Read known hit families without tightening the score's open construction
// bound. Refuse an unknown hit rather than guessing its pitch from its name.
pub(crate) fn voiced<K: synth::song::Kind>(v: &Voiced<K>) -> Result<Line, Refused> {
    let recipe = &v.recipe as &dyn Any;
    if let Some(riser) = (v as &dyn Any).downcast_ref::<Voiced<node::Riser>>() {
        return Ok(Line::Sweeps(
            riser
                .notes
                .iter()
                .map(|n| {
                    let h = n.v.hit;
                    let (from_hz, to_hz) = match h.way {
                        node::Way::Up => (h.low, h.high),
                        node::Way::Down => (h.high, h.low),
                    };
                    Placed {
                        at: n.at,
                        len: n.len,
                        v: Sweep {
                            from_hz,
                            to_hz,
                            vel: n.v.vel,
                        },
                    }
                })
                .collect(),
        ));
    }
    if recipe.is::<node::Kit>() {
        let mut drums = Vec::new();
        for n in &v.notes {
            let Some(h) = (&n.v.hit as &dyn Any).downcast_ref::<node::Stroke>() else {
                return refuse("kit with no stroke");
            };
            drums.push(Placed {
                at: n.at,
                len: n.len,
                v: Struck {
                    vel: n.v.vel,
                    drum: h.drum,
                    tune: h.tune,
                    roll: (h.roll > 0.0).then_some(h.roll),
                },
            });
        }
        return Ok(Line::Drums(drums));
    }
    let mut role = if recipe.is::<node::Nylon>() {
        Role::Chords
    } else if let Some(row) = recipe.downcast_ref::<node::Lutes>() {
        row.preset.kind()
    } else if let Some(row) = recipe.downcast_ref::<node::Hands>() {
        row.played.kind()
    } else if recipe.is::<node::Tonewheels>() {
        synth::instruments::Played::Hammond.kind()
    } else if let Some(row) = recipe.downcast_ref::<node::Modelled>() {
        row.model.role()
    } else {
        Role::Lead
    };
    let mut line = Vec::new();
    for n in &v.notes {
        let mut intent = Intent {
            glide: n.v.glide,
            ..Intent::default()
        };
        let hit = &n.v.hit as &dyn Any;
        let pitch = if let Some(h) = hit.downcast_ref::<node::Tone>() {
            intent.joined = h.legato;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Pick>() {
            intent.joined = h.legato;
            intent.short = h.touch == Touch::Muted;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Bow>() {
            intent.joined = h.slur;
            intent.short = h.bowing == dsp::Bowing::Staccato;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Keyed>() {
            role = Role::Chords;
            intent.short = h.touch == dsp::piano::Touch::Staccato;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Struck>() {
            intent.accent = h.stroke == dsp::struck::Stroke::Hard;
            intent.short = h.stroke == dsp::struck::Stroke::Dead;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Sung>() {
            role = Role::Pad;
            intent.joined = h.sing == dsp::sung::Sing::Legato;
            intent.short = h.sing == dsp::sung::Sing::Staccato;
            h.pitch
        } else if let Some(node::Fingered::Note { pitch, .. }) = hit.downcast_ref() {
            *pitch
        } else if let Some(h) = hit.downcast_ref::<node::Swell>() {
            role = Role::Pad;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Wub>() {
            role = Role::Bass;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Boom>() {
            role = Role::Bass;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Key>() {
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Plucked>() {
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Bleep>() {
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Sounded>() {
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Blow<dsp::Breath>>() {
            intent.joined = h.breath == dsp::Breath::Slur;
            intent.short = h.breath == dsp::Breath::Staccato;
            h.pitch
        } else if let Some(h) = hit.downcast_ref::<node::Blow<dsp::Blowing>>() {
            intent.joined = h.breath == dsp::Blowing::Slur;
            intent.short = h.breath == dsp::Blowing::Staccato;
            h.pitch
        } else {
            return refuse(format!("no pitched note or drum for {:?}", n.v.hit));
        };
        line.push(note(n, pitch, n.v.vel, intent));
    }
    macro_rules! preset {
        ($($kind:ty),+) => { $(
            if let Some(row) = recipe.downcast_ref::<$kind>() {
                role = row.preset.kind;
            }
        )+ };
    }
    preset!(
        node::Band,
        node::Supersaws,
        node::Strings,
        node::Bars,
        node::PipePads,
        node::PipePedal,
        node::Pipes,
        node::Brass,
        node::Woodwind,
        node::FmSynth,
        node::WaveSynth,
        node::AcidSynth,
        node::Chip
    );
    Line::pitched(role, line)
}
