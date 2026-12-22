//! The catalogue rows with their own shapes, outside the voices family.
use super::{Art, Guitar, Listed, Pad, Swell, Tone, Wobble};

impl Listed for Guitar {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        let pick = Tone::at(pitch);
        let mut hits = vec![
            ("picked", pick),
            ("up", pick.art(Art::Up)),
            ("muted", pick.art(Art::Short)),
            ("tremolo", pick.art(Art::Tremolo)),
            ("harmonic", pick.art(Art::Harmonic)),
            ("finger", pick.art(Art::Finger)),
            ("dead", pick.art(Art::Dead)),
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
    fn mono(&self) -> bool {
        self.strings == Some(1)
    }
    fn polyphony(&self) -> Option<usize> {
        self.strings.map(usize::from)
    }
    fn shape_name(&self) -> &'static str {
        "strings: a string a note, a rig after it"
    }
}

impl Listed for Wobble {
    /// One note: how its mouth moves is a curve on it
    /// ([`super::wobble::gesture`]), or what is bound to its `MOUTH`.
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![("shut", Tone::at(pitch))]
    }
    fn range(&self) -> (f32, f32) {
        dsp::WobblePatch::RANGE
    }
    fn mono(&self) -> bool {
        true
    }
    fn legato(&self, _: &Tone) -> bool {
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
    fn mono(&self) -> bool {
        false
    }
    fn shape_name(&self) -> &'static str {
        "pad: a voice a note, an ensemble after it"
    }
}
