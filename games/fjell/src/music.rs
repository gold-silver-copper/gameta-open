//! The music of a run: songs written and played by fjell's band through
//! the shared music crates' door ([`compose::door::Music`]). Nothing is composed,
//! synthesised or mixed here; the game only picks its players ([`band`])
//! and says what the run is like ([`Moment`]), as the door's parameters,
//! and the door moves the music there over [`PACE`] bars.
//!
//! The band is black metal's (its composer, tremolo guitars, bass, blast
//! drummer and lead) over dungeon synth's dark pad. At rest the guitars
//! play alone, softly, over the pad (in the song's open passage, where
//! its guitars may be gone, the pad alone); the bass and the drums come in
//! as the run gathers, and the lead above ordinary fast skiing. Danger (a
//! fall through the air, an avalanche) is heard at once as a crash of the
//! kit; the band then fills toward it.

use compose::door::{Hit, Music, Param, When, chair};
use synth::play::Out;

/// How gradually the music follows the run: the bars a parameter takes
/// across its whole range (the owner: changes over bars, not with every turn).
/// At 8 the band's level jumped 10.5 dB in half a second as parts joined on a
/// three-minute descent; at 16, 4.7 dB at most (`fjell --trial descent`).
pub const PACE: f32 = 16.0;
/// How long the run's intensity takes to follow how hard it is going, s:
/// the music hears of a hard run as it gathers, not from the first turn
/// (the owner: "way too fast way too quick, just from normal skiing"). It
/// went 0.61 / 0.70 / 0.90 at 10 / 20 / 30 s into a descent with none.
pub const FOLLOW: f32 = 20.0;
/// The drum danger strikes, the first of these the band's drummer has: a
/// rock kit's crash, or a kettle drummer's war drum or kettle drum.
const ALARM: [&str; 3] = ["crash", "war drum", "kettle drum"];

/// Who writes and plays fjell's songs, and the intensity each chair comes
/// in at: the guitars and the pad whatever the run (the title, a cairn:
/// every section of a black metal song has one of them or both), the
/// bass and the drums below ordinary fast skiing (the middle), the lead
/// above it.
pub fn band() -> compose::door::Band {
    let mut band = compose::door::Band::of(&compose::door::BLACK_METAL);
    if let Some(pad) = compose::door::DUNGEON_SYNTH.players.get(chair::PAD) {
        band = band.with(chair::PAD, *pad);
    }
    band.joining(chair::BASS, 0.3)
        .joining(chair::DRUMS, 0.4)
        .joining(chair::LEAD, 0.6)
}

/// What the run is like now, as the music hears of it, each 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// How hard it is going: speed, steepness, a storm, height.
    pub intensity: f32,
    /// A fall through the air, an avalanche on your heels, a fresh hurt.
    pub danger: f32,
    /// At a cairn, in the menus, or standing still a while.
    pub rest: bool,
    /// 0 the valley .. 1 the summits: the room opens the higher you are.
    pub altitude: f32,
}

/// The band at the door.
pub struct Band {
    music: Music,
    /// How hard the run has been going lately.
    intensity: f32,
    /// Danger has been struck, and has not fallen away since.
    alarmed: bool,
}

impl Band {
    /// Songs from `seed` on `out`.
    pub fn start(out: &Out, seed: u32) -> Band {
        Band::of(out, &band(), seed)
    }

    /// The band with only `chairs` played, for tests: the songs are
    /// written, and no other chair has a note. With none, for the game's
    /// own tests, which listen to nothing.
    #[cfg(test)]
    pub fn of_chairs(out: &Out, seed: u32, chairs: &[usize]) -> Band {
        let mut few = band();
        for (chair, seat) in few.players.iter_mut().enumerate() {
            if !chairs.contains(&chair) {
                *seat = compose::door::Player::silent("nobody", seat.strikes);
            }
        }
        Band::of(out, &few, seed)
    }

    fn of(out: &Out, band: &compose::door::Band, seed: u32) -> Band {
        let mut music = Music::start(out, band, u64::from(seed));
        music.pace(PACE);
        Band {
            music,
            intensity: 0.0,
            alarmed: false,
        }
    }

    /// Once a frame, with the seconds since the last. The tempo is the
    /// song's own and never follows the run (the owner: the music raced
    /// with the skiing); how full the band is and how hard it plays does.
    /// The run's own intensity is heard as it gathers ([`FOLLOW`]). Danger
    /// is heard at once as a crash of the band's kit, on the frame it
    /// rises past a half (once, until it has fallen under a quarter);
    /// then the band fills toward it over the pace's bars.
    pub fn tell(&mut self, run: &Moment, dt: f32) {
        let number = |x: f32| {
            if x.is_finite() {
                x.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let now = if run.rest { 0.0 } else { number(run.intensity) };
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.intensity += (now - self.intensity) * (dt / FOLLOW).min(1.0);
        let danger = if run.rest { 0.0 } else { number(run.danger) };
        self.music.set(Param::Intensity, self.intensity.max(danger));
        if danger >= 0.5 && !self.alarmed {
            self.alarmed = true;
            let kit = self.music.voice(chair::DRUMS);
            let drum = kit.and_then(|kit| ALARM.iter().find_map(|name| kit.drum(name)));
            if let Some(drum) = drum {
                let crash = Hit {
                    loud: danger,
                    drum,
                    ..Hit::default()
                };
                self.music.hit(chair::DRUMS, crash, When::Now);
            }
        } else if danger < 0.25 {
            self.alarmed = false;
        }
        self.music
            .set(Param::Place, 0.3 + 0.5 * number(run.altitude));
        self.music.frame(dt);
    }

    /// How hard the run has been going lately, 0..1.
    pub fn intensity(&self) -> f32 {
        self.intensity
    }

    /// The section of the song heard now.
    pub fn section(&self) -> String {
        let at = self.music.beat().section;
        let form = &self.music.song().sections;
        form.get(at).map_or(String::new(), |s| s.name.to_string())
    }

    /// The tempo the music is played at now, beats a minute.
    pub fn bpm(&self) -> f32 {
        self.music.beat().bpm
    }

    /// With no sound device: the first song playing where the run starts.
    pub fn settle(&mut self) {
        self.music.settle();
    }

    /// With no sound device: waits for the next song to be made, so that
    /// a render that plays into it is the same every time.
    pub fn await_next(&mut self) {
        self.music.await_next();
    }

    /// With no sound device: the next `dt` seconds of sound, stereo.
    pub fn advance(&mut self, dt: f32) -> Vec<f32> {
        self.music.advance(dt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Danger strikes a drum of fjell's band's kit, and would of a kettle
    /// drummer's (dungeon synth's, baroque's): never one with no drum of
    /// its name, the cue dropped.
    #[test]
    fn danger_strikes_a_drum_of_any_kit() {
        let bands = [
            band(),
            compose::door::Band::of(&compose::door::DUNGEON_SYNTH),
            compose::door::Band::of(&compose::door::BAROQUE),
        ];
        for band in bands {
            let strikes = band.players.get(chair::DRUMS).map(|p| p.strikes);
            let drum = strikes.and_then(|kit| ALARM.iter().find_map(|name| kit.drum(name)));
            assert!(drum.is_some(), "{strikes:?}: no alarm");
        }
    }

    /// The music hears of a hard run as it gathers: ten seconds into one,
    /// the band is told well under half of it; a minute in, nearly all. And
    /// a rest (a cairn, a menu) takes it away again as gradually: a minute
    /// into one, nearly none of it is left.
    #[test]
    fn the_music_follows_the_run_as_it_gathers() -> Result<(), String> {
        let out = Out::manual();
        let mut band = Band::start(&out, 7);
        let hard = Moment {
            intensity: 0.9,
            ..Moment::default()
        };
        let mut told = Vec::new();
        for second in 0..120 {
            let run = Moment {
                rest: second >= 60,
                ..hard
            };
            for _ in 0..60 {
                band.tell(&run, 1.0 / 60.0);
            }
            told.push(band.intensity());
        }
        let at = |s: usize| told.get(s - 1).copied().unwrap_or(0.0);
        if at(10) > 0.4 || at(60) < 0.8 {
            return Err(format!("told {:.2} at 10 s, {:.2} at 60 s", at(10), at(60)));
        }
        if at(70) < 0.4 || at(120) > 0.1 {
            return Err(format!(
                "a rest from 60 s on: told {:.2} at 70 s, {:.2} at 120 s",
                at(70),
                at(120)
            ));
        }
        Ok(())
    }
}
