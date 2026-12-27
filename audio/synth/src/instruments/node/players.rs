//! The catalogue rows with their own shapes, outside the voices family.
use super::{Guitar, Listed, Pad, Pick, Swell, Wobble, Wub};
use dsp::{Touch, Wobbling};

impl Listed for Guitar {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Pick)> {
        let pick = Pick::at(pitch);
        let mut hits = vec![
            ("picked", pick),
            ("up", pick.touch(Touch::Up)),
            ("muted", pick.touch(Touch::Muted)),
            ("tremolo", pick.touch(Touch::Tremolo)),
            ("harmonic", pick.touch(Touch::Harmonic)),
        ];
        if self.patch.glide > 0.0 {
            hits.push(("legato", pick.legato()));
        }
        hits
    }
    fn range(&self) -> (f32, f32) {
        // Compare Hz in the same direction as plays: no inverse rounding
        // error at the open string.
        let low = (0..=127).find(|p| dsp::hz(*p as f32) >= self.lowest);
        (low.unwrap_or(128) as f32, 127.0)
    }

    fn lasts(&self) -> bool {
        // (An amp turned up holds a string's note up as it fades.)
        self.patch.voicing.is_some_and(|v| v.gain >= 0.3)
    }
    fn mono(&self) -> bool {
        self.strings == Some(1)
    }
    fn polyphony(&self) -> Option<usize> {
        self.strings.map(usize::from)
    }
    fn legato(&self, hit: &Pick) -> bool {
        hit.legato
    }
    fn shape_name(&self) -> &'static str {
        "strings: a string a note, a rig after it"
    }
}

impl Listed for Wobble {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Wub)> {
        let note = Wub::at(pitch);
        vec![
            ("wub", note.mouth(Wobbling::Wub)),
            ("shut", note),
            ("open", note.mouth(Wobbling::Open)),
            ("two wubs", note.mouth(Wobbling::TwoWubs)),
        ]
    }
    fn range(&self) -> (f32, f32) {
        dsp::WobblePatch::RANGE
    }

    fn lasts(&self) -> bool {
        true
    }
    fn mono(&self) -> bool {
        true
    }
    fn legato(&self, _: &Wub) -> bool {
        true
    }
    fn shape_name(&self) -> &'static str {
        "wobble: one player, legato always"
    }
}

impl Listed for Pad {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Swell)> {
        vec![("swell", Swell { pitch })]
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 127.0)
    }

    fn lasts(&self) -> bool {
        true
    }
    fn mono(&self) -> bool {
        false
    }
    fn shape_name(&self) -> &'static str {
        "pad: a voice a note, an ensemble after it"
    }
}
