//! The choreography: where the camera is for each stretch of the song, cut
//! on the bar or the phrase from the song's sections, so the same beat of
//! the same song is always the same shot.
//!
//! Intros, breaks and outros hold a shot for a phrase (eight bars) and
//! move slowly; a build cuts every four bars, then two, then every bar as
//! it rises; a drop cuts every bar, opening on the whole wall. A section
//! change is a transition of the film's (ASCII cells, glitch into a drop,
//! the tube's power at a song's start); cuts inside a section are plain.

use super::super::compose::{Cues, Kind};

/// The cameras (lab.wgsl `look_dub` knows them by number).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cam {
    /// The whole desk from the room.
    Wide = 0,
    /// Along the desk at the screens' height.
    Track = 1,
    Tek = 2,
    Vt100 = 3,
    Pet = 4,
    Ibm = 5,
    Vt220 = 6,
    Adm = 7,
    Teletype = 8,
}

/// The film's transitions (post.wgsl): 0 a cut, 1 glitch, 2 ASCII cells,
/// 3 the tube's power.
pub const CUT: f32 = 0.0;
pub const GLITCH: f32 = 1.0;
pub const CELLS: f32 = 2.0;
pub const POWER: f32 = 3.0;

/// One shot: from `start` to `end` (beats), its camera, a number 0..1 that
/// varies the camera (side, height, which way it moves), and the
/// transitions at its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub start: f32,
    pub end: f32,
    pub cam: Cam,
    pub vary: f32,
    pub fx_in: f32,
    pub fx_out: f32,
}

/// A shot's length in beats, `k` (0..1) through a section of `kind`.
fn length(kind: Kind, k: f32) -> f32 {
    match kind {
        Kind::Drop => 4.0,
        Kind::Build if k < 0.5 => 16.0,
        Kind::Build if k < 0.75 => 8.0,
        Kind::Build => 4.0,
        Kind::Intro | Kind::Break | Kind::Outro => 32.0,
    }
}

/// The transition into a section of `kind` (`first`: the song's start).
fn into(kind: Kind, first: bool) -> f32 {
    match kind {
        _ if first => POWER,
        Kind::Drop => GLITCH,
        Kind::Build | Kind::Break => CELLS,
        Kind::Intro | Kind::Outro => GLITCH,
    }
}

fn mix(seed: u64, at: f32) -> u64 {
    let mut z = seed ^ (at.to_bits() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The cameras a section of `kind` picks from.
fn cams(kind: Kind) -> &'static [Cam] {
    use Cam::*;
    match kind {
        Kind::Intro => &[Wide, Track, Tek, Teletype, Vt100, Ibm],
        Kind::Build => &[Tek, Vt100, Ibm, Pet, Adm, Vt220],
        Kind::Drop => &[Tek, Vt100, Pet, Ibm, Vt220, Adm, Teletype, Track, Wide],
        Kind::Break => &[Track, Wide, Vt220, Teletype, Ibm, Pet],
        Kind::Outro => &[Wide, Track, Teletype, Tek],
    }
}

/// The camera of the shot starting at `at` in a section of `kind`; a
/// drop opens on the whole wall.
fn pick(seed: u64, kind: Kind, at: f32, opens: bool) -> Cam {
    if opens && kind == Kind::Drop {
        return Cam::Wide;
    }
    let from = cams(kind);
    let i = (mix(seed, at) % from.len().max(1) as u64) as usize;
    from.get(i).copied().unwrap_or(Cam::Wide)
}

/// The shot playing at `beat` of the song with `cues` (song `seed`).
pub fn shot(cues: &Cues, seed: u64, beat: f32) -> Shot {
    let secs = &cues.sections;
    let i = secs.partition_point(|s| s.0 <= beat).saturating_sub(1);
    let (start, kind) = secs.get(i).copied().unwrap_or((0.0, Kind::Intro));
    let next = secs.get(i + 1).copied();
    let end = next.map_or(f32::MAX, |s| s.0);
    let span = next.map_or(64.0, |s| s.0 - start).max(1.0);
    // the section's shots, from its start to the one playing
    let mut a = start;
    let mut prev = None;
    loop {
        let b = (a + length(kind, (a - start) / span)).min(end);
        let opens = a <= start;
        let mut cam = pick(seed, kind, a, opens);
        if Some(cam) == prev {
            // never the same camera twice running
            let from = cams(kind);
            let j = from.iter().position(|c| *c == cam).unwrap_or(0);
            cam = from.get((j + 1) % from.len().max(1)).copied().unwrap_or(Cam::Wide);
        }
        if beat < b || b >= end {
            let fx_in = if opens { into(kind, i == 0 && start <= 0.0) } else { CUT };
            let fx_out = match next {
                Some((s, k)) if b >= s => into(k, false),
                _ => CUT,
            };
            let vary = (mix(seed ^ 0x5eed, a) % 1000) as f32 / 1000.0;
            return Shot { start: a, end: b.min(a + 64.0), cam, vary, fx_in, fx_out };
        }
        prev = Some(cam);
        a = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Cues {
        Cues {
            sections: vec![(0.0, Kind::Intro), (32.0, Kind::Build), (64.0, Kind::Drop), (128.0, Kind::Break), (160.0, Kind::Outro)],
            ..Cues::default()
        }
    }

    #[test]
    fn cuts_quicken_through_a_build_and_a_drop_opens_wide_on_a_glitch() {
        let c = song();
        let lens: Vec<f32> = [33.0, 49.0, 57.0, 61.0].iter().map(|&b| shot(&c, 7, b)).map(|s| s.end - s.start).collect();
        assert_eq!(lens, vec![16.0, 8.0, 4.0, 4.0]);
        let drop = shot(&c, 7, 64.5);
        assert_eq!((drop.cam, drop.fx_in, drop.start), (Cam::Wide, GLITCH, 64.0));
        // the build's last shot glitches out into it
        assert_eq!(shot(&c, 7, 63.0).fx_out, GLITCH);
        // the song opens with the tube's power
        assert_eq!(shot(&c, 7, 0.0).fx_in, POWER);
        // a shot's camera is never the one before it
        for b in 64..127 {
            let s = shot(&c, 7, b as f32);
            let before = shot(&c, 7, s.start - 0.5);
            assert!(s.start <= b as f32 && (b as f32) < s.end);
            if before.start >= 64.0 {
                assert_ne!(before.cam, s.cam);
            }
        }
    }
}
