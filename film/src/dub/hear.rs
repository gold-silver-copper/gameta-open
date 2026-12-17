//! What the visuals hear in a frame, worked out once from the jukebox's
//! [`Snapshot`] for both views: the song's own cues as envelopes (a kick
//! flashes on the kick), each part's level, the section and how far into
//! it, how far a build has risen.
//!
//! The parts' levels come from the music's stems; while a song has none
//! (all zero) they are guessed from the bands instead, so the visuals move
//! either way.

use super::compose::Kind;
use super::player::{BANDS, Snapshot};

/// One frame of the music, as the visuals use it.
#[derive(Clone, Copy, Debug)]
pub struct Hear {
    /// Beats into the song.
    pub beat: f32,
    pub bpm: f32,
    /// Each part, 0..1: the kick's and the snare's envelopes (from the cues
    /// and their stems), the bass, the lead, the pads.
    pub kick: f32,
    pub snare: f32,
    pub bass: f32,
    pub lead: f32,
    pub pad: f32,
    /// The wub's LFO (0..1) while a wub note plays, else 0.
    pub wub: f32,
    /// How far a build has risen, 0..1.
    pub build: f32,
    pub kind: Kind,
    /// The section's start and end, in beats.
    pub start: f32,
    pub end: f32,
    pub seed: u64,
}

impl Hear {
    pub fn energy(&self) -> f32 {
        self.kind.energy()
    }

    /// 0..1 through the section.
    pub fn progress(&self) -> f32 {
        ((self.beat - self.start) / (self.end - self.start).max(1.0)).clamp(0.0, 1.0)
    }

    /// Beats since the section began.
    pub fn since(&self) -> f32 {
        (self.beat - self.start).max(0.0)
    }

    /// The song's hue, 0..1.
    pub fn hue(&self) -> f32 {
        (self.seed % 1000) as f32 / 1000.0
    }
}

/// The mean of bands `from..to`.
fn mean(bands: &[f32; BANDS], from: usize, to: usize) -> f32 {
    let s = bands.get(from..to).unwrap_or(&[]);
    s.iter().sum::<f32>() / s.len().max(1) as f32
}

/// What the visuals hear of `snap`.
pub fn hear(snap: &Snapshot) -> Hear {
    let m = &snap.meters;
    let beat = m.beat;
    let ago = |hits: &[f32]| {
        let i = hits.partition_point(|&h| h <= beat);
        i.checked_sub(1).and_then(|j| hits.get(j)).map_or(99.0, |h| beat - h)
    };
    let cues = &snap.cues;
    let st = m.stems;
    let kick = (-ago(&cues.kicks) * 5.0).exp().max(st.kick);
    let snare = (-ago(&cues.snares) * 4.0).exp().max(st.snare);
    let wub = cues
        .wubs
        .iter()
        .find(|w| beat >= w.0 && beat < w.1)
        .map_or(0.0, |w| 0.5 - 0.5 * ((beat - w.0) * w.2 * std::f32::consts::TAU).cos());
    let sec = cues.sections.partition_point(|s| s.0 <= beat).saturating_sub(1);
    let (start, kind) = cues.sections.get(sec).copied().unwrap_or((0.0, Kind::Intro));
    let end = cues.sections.get(sec + 1).map_or(start + 32.0, |s| s.0);
    // no stems yet: the bands stand in (low for the bass, the upper middle
    // for the lead, the lower middle for the pads)
    let silent = st.bass + st.lead + st.pad < 1e-4;
    let lift = |v: f32, floor: f32| ((v - floor) / (1.0 - floor)).clamp(0.0, 1.0);
    let (bass, lead, pad) = if silent {
        (lift(mean(&m.bands, 1, 6), 0.35), lift(mean(&m.bands, 13, 18), 0.3), lift(mean(&m.bands, 8, 13), 0.3))
    } else {
        (st.bass, st.lead, st.pad)
    };
    let rising = if kind == Kind::Build { ((beat - start) / (end - start).max(1.0)).clamp(0.0, 1.0) } else { 0.0 };
    Hear {
        beat,
        bpm: snap.bpm,
        kick,
        snare,
        bass,
        lead,
        pad,
        wub,
        build: m.build.max(rising),
        kind,
        start,
        end,
        seed: m.seed,
    }
}
