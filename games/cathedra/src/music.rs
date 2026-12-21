//! The walk's music and footsteps, played by the door (`audio/door`). Each
//! frame the game says where the walker stands ([`Place`]: under a roof or
//! not, in a church or not, how large the space, how high up) and the door
//! moves the music there over bars: dungeon synth everywhere, written and
//! played by the town's band in the streets and by the church's inside a
//! church (slow, the organ's pedal under a pad and a lead, no harpsichord
//! and no drums), one song crossing into the other's at the door; the room
//! as large as the space; the band thinner in a small space and up the
//! tower, layer by layer ([`town`], [`church`]). A footstep is a hit on the
//! music's drums, in the music's room.
//!
//! Nothing here but [`place`] knows the world.

use crate::walk::EYE;
use crate::world::World;
use compose::door::{Band, Hit, Param, Setting, When, chair};
use glam::Vec3;
use synth::play::Out;

/// The room over the walker's head, metres, that counts as the largest
/// space there is: a great nave's vault.
const VAULT: f32 = 34.0;
/// Metres between footsteps.
const STRIDE: f32 = 0.78;
/// How loud the music is under the pause sheet.
const UNDER: f32 = 0.3;
/// The drum a footstep is, the first of these the band's drummer has: a
/// rock kit's kick, or the kettle drummer's (dungeon synth's, baroque's)
/// kettle drum.
const FOOTFALL: [&str; 2] = ["kick", "kettle drum"];

/// The tempi a church's songs are held to, quarter notes a minute: the
/// slow end of what the dungeon synth composer writes.
pub const CHURCH_TEMPO: (f32, f32) = (60.0, 72.0);

/// Who writes and plays the town's songs: dungeon synth's own band. In
/// the open square all of it plays ([`Place::intensity`] is 0.75 there);
/// in a street where walls stand close (0.61) the drums and the pedal
/// are out, and in the smallest space the consort too: the pad and the
/// harpsichord are left, where the song has them. (The consort comes in
/// before the pedal: a song opens on its theme over the pedal alone,
/// and where one of the two is all that plays it is the theme, never a
/// bass note held by itself.)
pub fn town() -> Band {
    Band::of(&compose::door::DUNGEON_SYNTH)
        .joining(chair::LEAD, 0.6)
        .joining(chair::DRUMS, 0.7)
        .joining(chair::BASS, 0.7)
}

/// Who writes and plays a church's: the same band, slow, with the
/// harpsichord and the drums never coming in. In the nave all the rest
/// plays ([`Place::intensity`] is 0.8 there); in an aisle or a chapel the
/// pedal is going or gone, and up the tower stair and in the belfry (0.5 to 0.6) the
/// consort too: the pad alone where the song has it, thinner the
/// higher, else the theme.
pub fn church() -> Band {
    let never = 2.0;
    Band {
        setting: Setting {
            tempo: Some(CHURCH_TEMPO),
            ..Setting::default()
        },
        ..town()
    }
    .joining(chair::RIFF, never)
    .joining(chair::DRUMS, never)
    .joining(chair::LEAD, 0.65)
    .joining(chair::BASS, 0.8)
}
/// Bars a change takes: a crossing from one place to another.
const PACE: f32 = 4.0;

/// Where the walker stands, each measure 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Under a roof (1) or in the open (0).
    pub inside: f32,
    /// In a church (1), or a house, a shop, the street (0).
    pub sacred: f32,
    /// How large the space is: a stair turret, an aisle, the nave; a
    /// street, the square.
    pub space: f32,
    /// How high the walker has climbed: the floor, the belfry.
    pub height: f32,
}

impl Place {
    pub const SQUARE: Place = Place {
        inside: 0.0,
        sacred: 0.0,
        space: 1.0,
        height: 0.0,
    };
    pub const NAVE: Place = Place {
        inside: 1.0,
        sacred: 1.0,
        space: 1.0,
        height: 0.0,
    };

    /// In a church: the church's band plays.
    fn church(self) -> bool {
        self.inside >= 0.5 && self.sacred >= 0.5
    }

    /// The door's measure of the room (0 dry .. 1 the largest): stone that
    /// rings longer the larger it is; a house's room, shorter; the open
    /// air between houses, a little.
    fn room(self) -> f32 {
        if self.church() {
            0.45 + 0.55 * self.space
        } else if self.inside >= 0.5 {
            0.15 + 0.25 * self.space
        } else {
            0.2 + 0.15 * self.space
        }
    }

    /// How much is played: as written in the nave and the square, thinner
    /// in a small space and high up.
    fn intensity(self) -> f32 {
        let small = 1.0 - self.space;
        if self.church() {
            0.8 - 0.2 * self.height - 0.1 * small
        } else {
            0.75 - 0.2 * small
        }
    }
}

/// What is underfoot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    /// A church's or a house's floor.
    Flags,
    /// The streets' and the square's paving.
    Setts,
}

impl Surface {
    /// What is underfoot at `at`, as the world is today: a floor under
    /// every roof, setts in the open.
    pub fn under(at: Place) -> Surface {
        if at.inside > 0.5 {
            Surface::Flags
        } else {
            Surface::Setts
        }
    }
}

/// Where a walker with their feet at `feet` stands, for the music, read
/// from the world round them: under a roof on a church's lot is in the
/// church (any church of the town); the space is as large as there is
/// room over the walker's head (a stair, an aisle, the nave's vault);
/// how high is how far up they are between the church's lowest floor and
/// its highest (the belfry's). Anywhere else is the town, a street where
/// walls stand close.
pub fn place(world: &World, feet: Vec3) -> Place {
    let eye = feet + Vec3::Y * EYE;
    let over = world.solid.headroom(eye);
    let church = world.church(feet.x, feet.z);
    let (Some(over), Some((floor, top))) = (over, church) else {
        // A street, or the square close under its houses, is less open.
        let close = world.solid.push(feet + Vec3::Y * 5.0, 4.5).is_some();
        return Place {
            inside: if over.is_some() { 1.0 } else { 0.0 },
            sacred: 0.0,
            space: if close { 0.3 } else { 1.0 },
            height: 0.0,
        };
    };
    Place {
        inside: 1.0,
        sacred: 1.0,
        space: (over / VAULT).clamp(0.08, 1.0),
        height: ((feet.y - floor) / (top - floor).max(1.0)).clamp(0.0, 1.0),
    }
}

pub struct Music {
    out: Out,
    door: compose::door::Music,
    /// Whether the church's band is the one asked for.
    in_church: bool,
    /// The metres walked at the last footstep, and which foot it was.
    strode: f32,
    left: bool,
}

impl Music {
    /// Starts the music of the town of `seed`, the walker standing at
    /// `at`; `audible`: on the system's sound, or (a scripted run) in silence.
    pub fn start(audible: bool, seed: u64, at: Place) -> Music {
        let out = if audible { Out::start() } else { Out::silent() };
        Music::on(out, seed, at)
    }

    /// The same on `out`.
    pub fn on(out: Out, seed: u64, at: Place) -> Music {
        let in_church = at.church();
        let first = if in_church { church() } else { town() };
        let mut door = compose::door::Music::start(&out, &first, seed);
        door.pace(PACE);
        // The other band's song is made ahead: a church door has its
        // song at once, either way.
        door.expect(&[town(), church()]);
        let mut music = Music {
            out,
            door,
            in_church,
            strode: 0.0,
            left: false,
        };
        music.aim(at);
        music
    }

    /// The door's measures from where the walker stands. Through a
    /// church's door, either way, the song crosses into one of the other
    /// band's on the next bar line.
    fn aim(&mut self, at: Place) {
        self.door.set(Param::Place, at.room());
        self.door.set(Param::Intensity, at.intensity());
        if at.church() != self.in_church {
            self.in_church = at.church();
            let band = if self.in_church { church() } else { town() };
            self.door.band(&band);
            self.door.next_song();
        }
    }

    /// Once a frame of `dt` seconds: where the walker stands now; under the
    /// pause sheet the music sinks, and comes back when the walk goes on.
    pub fn frame(&mut self, at: Place, paused: bool, dt: f32) {
        self.aim(at);
        self.out.music_volume(if paused { UNDER } else { 1.0 });
        self.door.frame(dt);
    }

    /// The walker's feet are on the ground, `walked` metres on it in all
    /// so far (less than before: another walker). A footstep on `surface`
    /// each stride's length: the kick of the band's drummer's kit (a kettle
    /// drum of kettle drums, [`FOOTFALL`]), whether
    /// or not the song playing has drums (some dungeon synth songs have
    /// none, and the church's never play).
    pub fn step(&mut self, walked: f32, surface: Surface) {
        self.strode = self.strode.min(walked);
        if walked - self.strode < STRIDE {
            return;
        }
        self.strode = walked;
        self.left = !self.left;
        let kit = self.door.voice(chair::DRUMS);
        let drum = kit.and_then(|kit| FOOTFALL.iter().find_map(|name| kit.drum(name)));
        let Some(drum) = drum else {
            return;
        };
        // Setts are rougher and duller underfoot than a flagged floor.
        let (loud, high) = match surface {
            Surface::Flags => (0.35, 0.6),
            Surface::Setts => (0.28, 0.35),
        };
        let hit = Hit {
            loud,
            pan: if self.left { -0.12 } else { 0.12 },
            far: 0.4,
            high,
            drum,
        };
        self.door.hit(chair::DRUMS, hit, When::Now);
    }

    /// The music of the town of `seed` on a walk through `places` (a place
    /// a second, walked at 1.3 m/s, its footsteps heard), rendered with no
    /// sound device as the device would play it (interleaved stereo).
    pub fn walk(seed: u64, places: &[Place]) -> Vec<f32> {
        let out = Out::manual();
        let first = places.first().copied().unwrap_or(Place::SQUARE);
        let mut music = Music::on(out.clone(), seed, first);
        music.door.settle();
        let mut sound = Vec::new();
        let frame = (synth::play::SR / 60.0) as usize;
        let mut walked = 0.0;
        for at in places {
            for _ in 0..60 {
                music.frame(*at, false, 1.0 / 60.0);
                walked += 1.3 / 60.0;
                music.step(walked, Surface::under(*at));
                music.door.await_next();
                sound.extend(out.advance(frame));
            }
        }
        sound
    }
}

/// `cathedra --music-wav PATH`: three minutes of the walk through the
/// square, the nave, up the tower and down, and out into a street, to a
/// WAV file (its first `seconds`, if given); and what the place was at
/// each part.
pub fn walk_wav(
    path: &std::path::Path,
    seed: u64,
    seconds: Option<usize>,
) -> Result<String, String> {
    let inside = |space: f32, height: f32| Place {
        space,
        height,
        ..Place::NAVE
    };
    // Each part: its name, its seconds, and where the walker is `t` into it.
    let parts = [
        ("the square", 40),
        ("the nave", 60),
        ("up the tower stair", 30),
        ("the belfry", 10),
        ("down the stair", 15),
        ("the nave", 5),
        ("a street", 20),
    ];
    let at = |part: usize, t: f32| match part {
        1 | 5 => Place::NAVE,
        2 => inside(0.12, t / 30.0),
        3 => inside(0.35, 1.0),
        4 => inside(0.12, 1.0 - t / 15.0),
        6 => Place {
            space: 0.3,
            ..Place::SQUARE
        },
        _ => Place::SQUARE,
    };
    let mut places = Vec::new();
    let mut said = String::new();
    for (part, (name, long)) in parts.into_iter().enumerate() {
        if seconds.is_some_and(|most| places.len() >= most) {
            break;
        }
        said.push_str(&format!("{:4} s: {name}\n", places.len()));
        places.extend((0..long).map(|t| at(part, t as f32)));
    }
    places.truncate(seconds.unwrap_or(places.len()));
    let sound = Music::walk(seed, &places);
    synth::play::wav::write(path, &sound).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A footstep sounds on the kettle drums of the town's and the church's
    /// band, and on baroque's timpani: never a kit with no drum of its
    /// name, the step dropped.
    #[test]
    fn a_footstep_strikes_a_drum_of_the_kettle_drums() {
        for band in [town(), church(), Band::of(&compose::door::BAROQUE)] {
            let strikes = band.players.get(chair::DRUMS).map(|p| p.strikes);
            let drum = strikes.and_then(|kit| FOOTFALL.iter().find_map(|name| kit.drum(name)));
            assert!(drum.is_some(), "{strikes:?}: no footstep");
        }
    }
}
